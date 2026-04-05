//! Circomlib-compatible Poseidon hash over BN254 scalar field.
//!
//! Uses `light-poseidon` with `new_circom()` parameters, which are identical
//! to the constants used by circomlib's `poseidon.circom`.  This ensures that
//! Fiat-Shamir challenges computed in Rust match the ones produced inside
//! Groth16 circuits.

use ark_bn254::Fr as Bn254Fr;
use ark_ff::{BigInteger, PrimeField};
use light_poseidon::{Poseidon, PoseidonHasher};

/// Compute `Poseidon(inputs)` with circomlib-compatible parameters.
///
/// `inputs.len()` must be in 1..=12 (circomlib supports width 2..13).
/// Returns the hash as a BN254 scalar field element.
pub fn poseidon_hash(inputs: &[Bn254Fr]) -> Bn254Fr {
    let n = inputs.len();
    assert!(
        (1..=12).contains(&n),
        "circomlib Poseidon supports 1..=12 inputs, got {n}"
    );
    let mut hasher =
        Poseidon::<Bn254Fr>::new_circom(n).expect("circom parameters should exist for this width");
    hasher.hash(inputs).expect("poseidon hash should not fail")
}

/// Convert a BabyJubJub base-field element (`ark_ed_on_bn254::Fq`, which is
/// the same field as `ark_bn254::Fr`) into a `Bn254Fr` for Poseidon hashing.
///
/// Both fields have the same modulus so this is a lossless bitwise copy.
pub fn fq_to_bn254_fr(fq: &ark_ed_on_bn254::Fq) -> Bn254Fr {
    let bytes = fq.into_bigint().to_bytes_le();
    Bn254Fr::from_le_bytes_mod_order(&bytes)
}

/// Convert a BabyJubJub scalar field element (`Fr` of ed-on-bn254) into a
/// `Bn254Fr`.  The BabyJubJub scalar field is *smaller* than BN254's scalar
/// field, so this is also lossless.
pub fn bjj_scalar_to_bn254_fr(s: &ark_ed_on_bn254::Fr) -> Bn254Fr {
    let bytes = s.into_bigint().to_bytes_le();
    Bn254Fr::from_le_bytes_mod_order(&bytes)
}

/// Convert a `Bn254Fr` back to a BabyJubJub scalar field element.
/// This performs mod-reduction into the smaller subgroup order.
pub fn bn254_fr_to_bjj_scalar(f: &Bn254Fr) -> ark_ed_on_bn254::Fr {
    let bytes = f.into_bigint().to_bytes_le();
    ark_ed_on_bn254::Fr::from_le_bytes_mod_order(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ark_ff::One;

    #[test]
    fn poseidon_deterministic() {
        let a = Bn254Fr::from(1u64);
        let b = Bn254Fr::from(2u64);
        let h1 = poseidon_hash(&[a, b]);
        let h2 = poseidon_hash(&[a, b]);
        assert_eq!(h1, h2);
    }

    #[test]
    fn poseidon_different_inputs_differ() {
        let h1 = poseidon_hash(&[Bn254Fr::from(1u64), Bn254Fr::from(2u64)]);
        let h2 = poseidon_hash(&[Bn254Fr::from(1u64), Bn254Fr::from(3u64)]);
        assert_ne!(h1, h2);
    }

    #[test]
    fn fq_roundtrip() {
        let fq_val = ark_ed_on_bn254::Fq::from(42u64);
        let fr_val = fq_to_bn254_fr(&fq_val);
        assert_eq!(fr_val, Bn254Fr::from(42u64));
    }

    #[test]
    fn bjj_scalar_roundtrip() {
        let s = ark_ed_on_bn254::Fr::from(123u64);
        let fr = bjj_scalar_to_bn254_fr(&s);
        let back = bn254_fr_to_bjj_scalar(&fr);
        assert_eq!(s, back);
    }

    #[test]
    fn poseidon_single_input() {
        let h = poseidon_hash(&[Bn254Fr::one()]);
        // Just check it doesn't panic and returns a non-zero result
        assert_ne!(h, Bn254Fr::from(0u64));
    }
}
