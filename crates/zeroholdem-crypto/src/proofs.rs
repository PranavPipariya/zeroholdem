use crate::math::{
    basepoint, basepoint_coords, hash_to_scalar, point_from_bytes, point_to_affine_coords,
    point_to_bytes, scalar_from_bytes, scalar_to_bytes, Point, ScalarField, SecureRng,
};
use crate::poseidon::{bn254_fr_to_bjj_scalar, fq_to_bn254_fr, poseidon_hash};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct SchnorrProof {
    pub commitment: [u8; 32],
    pub response: [u8; 32],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ChaumPedersenProof {
    pub a: [u8; 32],
    pub b: [u8; 32],
    pub response: [u8; 32],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Signature {
    pub r: [u8; 32],
    pub s: [u8; 32],
}

/// Schnorr challenge: `Poseidon(6)(Gx, Gy, pkx, pky, cx, cy)`
/// Matches `schnorr_verify.circom` exactly.
fn challenge_for_schnorr(public_key: &Point, commitment: &Point) -> ScalarField {
    let (gx, gy) = basepoint_coords();
    let (pkx, pky) = point_to_affine_coords(public_key);
    let (cx, cy) = point_to_affine_coords(commitment);

    let hash = poseidon_hash(&[
        fq_to_bn254_fr(&gx),
        fq_to_bn254_fr(&gy),
        fq_to_bn254_fr(&pkx),
        fq_to_bn254_fr(&pky),
        fq_to_bn254_fr(&cx),
        fq_to_bn254_fr(&cy),
    ]);
    bn254_fr_to_bjj_scalar(&hash)
}

/// Chaum-Pedersen challenge: `Poseidon(12)(Gx, Gy, pkx, pky, basex, basey,
/// targetx, targety, ax, ay, bx, by)`
/// Matches `cp_verify.circom` exactly.
fn challenge_for_cp(
    public_key: &Point,
    base: &Point,
    target: &Point,
    a: &Point,
    b: &Point,
) -> ScalarField {
    let (gx, gy) = basepoint_coords();
    let (pkx, pky) = point_to_affine_coords(public_key);
    let (basex, basey) = point_to_affine_coords(base);
    let (targetx, targety) = point_to_affine_coords(target);
    let (ax, ay) = point_to_affine_coords(a);
    let (bx, by) = point_to_affine_coords(b);

    let hash = poseidon_hash(&[
        fq_to_bn254_fr(&gx),
        fq_to_bn254_fr(&gy),
        fq_to_bn254_fr(&pkx),
        fq_to_bn254_fr(&pky),
        fq_to_bn254_fr(&basex),
        fq_to_bn254_fr(&basey),
        fq_to_bn254_fr(&targetx),
        fq_to_bn254_fr(&targety),
        fq_to_bn254_fr(&ax),
        fq_to_bn254_fr(&ay),
        fq_to_bn254_fr(&bx),
        fq_to_bn254_fr(&by),
    ]);
    bn254_fr_to_bjj_scalar(&hash)
}

pub fn prove_knowledge(
    secret_key: &ScalarField,
    public_key: &Point,
    rng: &mut SecureRng,
) -> SchnorrProof {
    let w = rng.random_scalar();
    let commitment = basepoint() * w;
    let c = challenge_for_schnorr(public_key, &commitment);
    let response = w + (c * secret_key);

    SchnorrProof {
        commitment: point_to_bytes(&commitment),
        response: scalar_to_bytes(&response),
    }
}

pub fn verify_knowledge(public_key: &Point, proof: &SchnorrProof) -> bool {
    let Some(commitment) = point_from_bytes(&proof.commitment) else {
        return false;
    };
    let response = scalar_from_bytes(&proof.response);
    let c = challenge_for_schnorr(public_key, &commitment);

    let lhs = basepoint() * response;
    let rhs = commitment + (*public_key * c);
    lhs == rhs
}

pub fn prove_chaum_pedersen(
    secret_key: &ScalarField,
    public_key: &Point,
    base: &Point,
    target: &Point,
    rng: &mut SecureRng,
) -> ChaumPedersenProof {
    let w = rng.random_scalar();
    let a = basepoint() * w;
    let b = *base * w;
    let c = challenge_for_cp(public_key, base, target, &a, &b);
    let response = w + (c * secret_key);

    ChaumPedersenProof {
        a: point_to_bytes(&a),
        b: point_to_bytes(&b),
        response: scalar_to_bytes(&response),
    }
}

pub fn verify_chaum_pedersen(
    public_key: &Point,
    base: &Point,
    target: &Point,
    proof: &ChaumPedersenProof,
) -> bool {
    let Some(a) = point_from_bytes(&proof.a) else {
        return false;
    };
    let Some(b) = point_from_bytes(&proof.b) else {
        return false;
    };

    let response = scalar_from_bytes(&proof.response);
    let c = challenge_for_cp(public_key, base, target, &a, &b);

    let lhs1 = basepoint() * response;
    let rhs1 = a + (*public_key * c);

    let lhs2 = *base * response;
    let rhs2 = b + (*target * c);

    lhs1 == rhs1 && lhs2 == rhs2
}

fn challenge_for_signature(public_key: &Point, r: &Point, msg: &[u8]) -> ScalarField {
    let g = point_to_bytes(&basepoint());
    let pk = point_to_bytes(public_key);
    let r_b = point_to_bytes(r);
    hash_to_scalar(b"schnorr.sig", &[&g, &pk, &r_b, msg])
}

pub fn sign_message(
    secret_key: &ScalarField,
    public_key: &Point,
    msg: &[u8],
    rng: &mut SecureRng,
) -> Signature {
    let k = rng.random_scalar();
    let r_pt = basepoint() * k;
    let e = challenge_for_signature(public_key, &r_pt, msg);
    let s = k + (e * secret_key);

    Signature {
        r: point_to_bytes(&r_pt),
        s: scalar_to_bytes(&s),
    }
}

pub fn verify_signature(public_key: &Point, msg: &[u8], sig: &Signature) -> bool {
    let Some(r_pt) = point_from_bytes(&sig.r) else {
        return false;
    };

    let s = scalar_from_bytes(&sig.s);
    let e = challenge_for_signature(public_key, &r_pt, msg);
    let lhs = basepoint() * s;
    let rhs = r_pt + (*public_key * e);
    lhs == rhs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{basepoint, SecureRng};

    #[test]
    fn schnorr_proof_validates() {
        let mut rng = SecureRng::from_seed(10);
        let sk = rng.random_scalar();
        let pk = basepoint() * sk;
        let proof = prove_knowledge(&sk, &pk, &mut rng);
        assert!(verify_knowledge(&pk, &proof));
    }

    #[test]
    fn cp_rejects_tampered_target() {
        let mut rng = SecureRng::from_seed(11);
        let sk = rng.random_scalar();
        let pk = basepoint() * sk;
        let base = basepoint() * rng.random_scalar();
        let target = base * sk;
        let proof = prove_chaum_pedersen(&sk, &pk, &base, &target, &mut rng);
        assert!(verify_chaum_pedersen(&pk, &base, &target, &proof));

        let tampered_target = target + basepoint();
        assert!(!verify_chaum_pedersen(&pk, &base, &tampered_target, &proof));
    }

    #[test]
    fn signature_round_trip() {
        let mut rng = SecureRng::from_seed(12);
        let sk = rng.random_scalar();
        let pk = basepoint() * sk;
        let msg = b"zeroholdem";
        let sig = sign_message(&sk, &pk, msg, &mut rng);
        assert!(verify_signature(&pk, msg, &sig));
        assert!(!verify_signature(&pk, b"tampered", &sig));
    }
}
