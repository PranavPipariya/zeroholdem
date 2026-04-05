//! Groth16 proof generation via snarkjs CLI.
//!
//! Generates witness JSON matching the Circom circuit inputs, invokes
//! `snarkjs groth16 fullprove` (or witness + prove), and parses the output
//! proof into bytes suitable for on-chain verification via Garaga.

use crate::engine::Ciphertext;
use crate::math::{point_from_bytes, point_to_affine_coords, scalar_from_bytes, Point, ScalarField};
use crate::proofs::{ChaumPedersenProof, SchnorrProof};
use ark_ff::{BigInteger, PrimeField};
use std::path::PathBuf;
use std::process::Command;

/// Errors from ZK proof generation.
#[derive(Debug)]
pub enum ZkError {
    /// A point could not be decoded from bytes.
    InvalidPoint,
    /// snarkjs or node was not found.
    ToolNotFound(String),
    /// Witness generation or proving failed.
    ProvingFailed(String),
    /// Output file could not be read or parsed.
    OutputParse(String),
    /// IO error.
    Io(std::io::Error),
}

impl std::fmt::Display for ZkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ZkError::InvalidPoint => write!(f, "invalid curve point"),
            ZkError::ToolNotFound(t) => write!(f, "tool not found: {t}"),
            ZkError::ProvingFailed(msg) => write!(f, "proving failed: {msg}"),
            ZkError::OutputParse(msg) => write!(f, "output parse error: {msg}"),
            ZkError::Io(e) => write!(f, "io error: {e}"),
        }
    }
}

impl std::error::Error for ZkError {}

impl From<std::io::Error> for ZkError {
    fn from(e: std::io::Error) -> Self {
        ZkError::Io(e)
    }
}

/// Represents a raw Groth16 proof as JSON fields (a, b, c) plus public signals.
#[derive(Debug, Clone)]
pub struct Groth16Proof {
    pub proof_json: String,
    pub public_json: String,
}

/// Configuration for ZK proof generation.
#[derive(Debug, Clone)]
pub struct ZkConfig {
    /// Path to the `zk/` directory containing `artifacts/` and circuit WASM.
    pub zk_root: PathBuf,
    /// Temporary directory for witness/proof files. Defaults to `zk_root/tmp`.
    pub tmp_dir: PathBuf,
}

impl ZkConfig {
    pub fn new(zk_root: impl Into<PathBuf>) -> Self {
        let zk_root = zk_root.into();
        let tmp_dir = zk_root.join("tmp");
        Self { zk_root, tmp_dir }
    }

    fn wasm_path(&self, circuit: &str) -> PathBuf {
        self.zk_root
            .join("artifacts")
            .join(format!("{circuit}_js"))
            .join(format!("{circuit}.wasm"))
    }

    fn zkey_path(&self, circuit: &str) -> PathBuf {
        self.zk_root
            .join("artifacts")
            .join(format!("{circuit}.zkey"))
    }
}

fn field_to_decimal(fq: &ark_ed_on_bn254::Fq) -> String {
    let bytes = fq.into_bigint().to_bytes_le();
    num_bigint::BigUint::from_bytes_le(&bytes).to_string()
}

fn scalar_to_decimal(s: &ScalarField) -> String {
    let bytes = s.into_bigint().to_bytes_le();
    num_bigint::BigUint::from_bytes_le(&bytes).to_string()
}

fn point_coords_decimal(p: &Point) -> (String, String) {
    let (x, y) = point_to_affine_coords(p);
    (field_to_decimal(&x), field_to_decimal(&y))
}

/// Generate a Schnorr key-ownership proof as a Groth16 SNARK.
pub fn prove_schnorr(
    public_key: &Point,
    proof: &SchnorrProof,
    config: &ZkConfig,
) -> Result<Groth16Proof, ZkError> {
    let commitment = point_from_bytes(&proof.commitment).ok_or(ZkError::InvalidPoint)?;
    let response = scalar_from_bytes(&proof.response);

    let (pkx, pky) = point_coords_decimal(public_key);
    let (cx, cy) = point_coords_decimal(&commitment);
    let resp = scalar_to_decimal(&response);

    let input = format!(
        r#"{{"pk": ["{pkx}", "{pky}"], "commitment": ["{cx}", "{cy}"], "response": "{resp}"}}"#
    );

    run_snarkjs("schnorr_verify", &input, config)
}

/// Generate a Chaum-Pedersen DLEQ proof as a Groth16 SNARK.
pub fn prove_chaum_pedersen(
    public_key: &Point,
    c1: &Point,
    share: &Point,
    proof: &ChaumPedersenProof,
    config: &ZkConfig,
) -> Result<Groth16Proof, ZkError> {
    let proof_a = point_from_bytes(&proof.a).ok_or(ZkError::InvalidPoint)?;
    let proof_b = point_from_bytes(&proof.b).ok_or(ZkError::InvalidPoint)?;
    let response = scalar_from_bytes(&proof.response);

    let (pkx, pky) = point_coords_decimal(public_key);
    let (c1x, c1y) = point_coords_decimal(c1);
    let (sx, sy) = point_coords_decimal(share);
    let (ax, ay) = point_coords_decimal(&proof_a);
    let (bx, by) = point_coords_decimal(&proof_b);
    let resp = scalar_to_decimal(&response);

    let input = format!(
        r#"{{"pk": ["{pkx}", "{pky}"], "c1": ["{c1x}", "{c1y}"], "share": ["{sx}", "{sy}"], "proof_a": ["{ax}", "{ay}"], "proof_b": ["{bx}", "{by}"], "response": "{resp}"}}"#
    );

    run_snarkjs("cp_verify", &input, config)
}

/// Generate a shuffle proof as a Groth16 SNARK.
///
/// `perm` and `rerand` are the private witnesses (permutation indices and
/// rerandomization scalars).
pub fn prove_shuffle(
    input_deck: &[Ciphertext],
    output_deck: &[Ciphertext],
    joint_public_key: &Point,
    perm: &[usize],
    rerand: &[ScalarField],
    config: &ZkConfig,
) -> Result<Groth16Proof, ZkError> {
    assert_eq!(input_deck.len(), 52);
    assert_eq!(output_deck.len(), 52);
    assert_eq!(perm.len(), 52);
    assert_eq!(rerand.len(), 52);

    fn coords_array(deck: &[Ciphertext], component: usize) -> Vec<Vec<String>> {
        deck.iter()
            .map(|ct| {
                let bytes = if component == 0 { &ct.c1 } else { &ct.c2 };
                let p = point_from_bytes(bytes).expect("valid ciphertext point");
                let (x, y) = point_to_affine_coords(&p);
                vec![field_to_decimal(&x), field_to_decimal(&y)]
            })
            .collect()
    }

    let (jpkx, jpky) = point_coords_decimal(joint_public_key);

    // Build JSON manually to match circuit signal names
    let in_c1: Vec<Vec<String>> = coords_array(input_deck, 0);
    let in_c2: Vec<Vec<String>> = coords_array(input_deck, 1);
    let out_c1: Vec<Vec<String>> = coords_array(output_deck, 0);
    let out_c2: Vec<Vec<String>> = coords_array(output_deck, 1);

    let perm_strs: Vec<String> = perm.iter().map(|p| p.to_string()).collect();
    let rerand_strs: Vec<String> = rerand.iter().map(|r| scalar_to_decimal(r)).collect();

    let perm_list = perm_strs.join(", ");
    let rerand_list = rerand_strs
        .iter()
        .map(|s| format!("\"{}\"", s))
        .collect::<Vec<_>>()
        .join(", ");

    let input = format!(
        "{{\"in_c1\": {}, \"in_c2\": {}, \"out_c1\": {}, \"out_c2\": {}, \"joint_pk\": [\"{}\", \"{}\"], \"perm\": [{}], \"rerand\": [{}]}}",
        format_coord_array(&in_c1),
        format_coord_array(&in_c2),
        format_coord_array(&out_c1),
        format_coord_array(&out_c2),
        jpkx,
        jpky,
        perm_list,
        rerand_list,
    );

    run_snarkjs("shuffle_verify", &input, config)
}

fn format_coord_array(arr: &[Vec<String>]) -> String {
    let inner: Vec<String> = arr
        .iter()
        .map(|pair| format!(r#"["{}", "{}"]"#, pair[0], pair[1]))
        .collect();
    format!("[{}]", inner.join(", "))
}

/// Run snarkjs to generate a Groth16 proof.
fn run_snarkjs(circuit: &str, input_json: &str, config: &ZkConfig) -> Result<Groth16Proof, ZkError> {
    std::fs::create_dir_all(&config.tmp_dir)?;

    let input_path = config.tmp_dir.join(format!("{circuit}_input.json"));
    let witness_path = config.tmp_dir.join(format!("{circuit}_witness.wtns"));
    let proof_path = config.tmp_dir.join(format!("{circuit}_proof.json"));
    let public_path = config.tmp_dir.join(format!("{circuit}_public.json"));

    std::fs::write(&input_path, input_json)?;

    // Step 1: Generate witness
    let wasm = config.wasm_path(circuit);
    let generate_witness = config
        .zk_root
        .join("artifacts")
        .join(format!("{circuit}_js"))
        .join("generate_witness.js");

    let witness_result = Command::new("node")
        .arg(&generate_witness)
        .arg(&wasm)
        .arg(&input_path)
        .arg(&witness_path)
        .output()?;

    if !witness_result.status.success() {
        let stderr = String::from_utf8_lossy(&witness_result.stderr);
        return Err(ZkError::ProvingFailed(format!(
            "witness generation failed: {stderr}"
        )));
    }

    // Step 2: Generate proof
    let zkey = config.zkey_path(circuit);
    let prove_result = Command::new("snarkjs")
        .args([
            "groth16",
            "prove",
            zkey.to_str().unwrap(),
            witness_path.to_str().unwrap(),
            proof_path.to_str().unwrap(),
            public_path.to_str().unwrap(),
        ])
        .output()?;

    if !prove_result.status.success() {
        let stderr = String::from_utf8_lossy(&prove_result.stderr);
        return Err(ZkError::ProvingFailed(format!(
            "snarkjs prove failed: {stderr}"
        )));
    }

    let proof_json = std::fs::read_to_string(&proof_path)?;
    let public_json = std::fs::read_to_string(&public_path)?;

    // Clean up temp files
    let _ = std::fs::remove_file(&input_path);
    let _ = std::fs::remove_file(&witness_path);
    let _ = std::fs::remove_file(&proof_path);
    let _ = std::fs::remove_file(&public_path);

    Ok(Groth16Proof {
        proof_json,
        public_json,
    })
}

/// Convert a Groth16 proof JSON (snarkjs format) into calldata suitable for
/// Garaga's on-chain verifier.  Returns a vector of felt252-compatible
/// decimal strings.
pub fn proof_to_calldata(proof: &Groth16Proof) -> Result<Vec<String>, ZkError> {
    // Parse proof JSON directly and extract the a, b, c coordinates.
    // snarkjs proof format:
    // { "pi_a": [x, y, "1"], "pi_b": [[x1,y1],[x2,y2],["1","0"]], "pi_c": [x, y, "1"] }
    parse_proof_to_felts(&proof.proof_json, &proof.public_json)
}

fn parse_proof_to_felts(proof_json: &str, public_json: &str) -> Result<Vec<String>, ZkError> {
    // Minimal JSON parsing without serde — extract string values between quotes
    // This is a simplified parser for snarkjs output format
    let mut felts = Vec::new();

    // Extract all quoted decimal strings from proof
    for s in extract_quoted_numbers(proof_json) {
        if s != "1" && s != "0" {
            felts.push(s);
        }
    }

    // Extract public signals
    for s in extract_quoted_numbers(public_json) {
        felts.push(s);
    }

    if felts.is_empty() {
        return Err(ZkError::OutputParse(
            "no field elements found in proof JSON".to_string(),
        ));
    }

    Ok(felts)
}

fn extract_quoted_numbers(json: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut chars = json.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '"' {
            let mut val = String::new();
            for inner in chars.by_ref() {
                if inner == '"' {
                    break;
                }
                val.push(inner);
            }
            // Check if it looks like a decimal number
            if !val.is_empty() && val.chars().all(|c| c.is_ascii_digit()) {
                results.push(val);
            }
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_numbers_from_json() {
        let json = r#"{"pi_a": ["123", "456", "1"], "foo": "bar"}"#;
        let nums = extract_quoted_numbers(json);
        assert_eq!(nums, vec!["123", "456", "1"]);
    }

    #[test]
    fn format_coord_array_works() {
        let arr = vec![
            vec!["1".to_string(), "2".to_string()],
            vec!["3".to_string(), "4".to_string()],
        ];
        let result = format_coord_array(&arr);
        assert_eq!(result, r#"[["1", "2"], ["3", "4"]]"#);
    }
}
