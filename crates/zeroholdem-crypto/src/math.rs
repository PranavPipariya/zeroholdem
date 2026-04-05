use ark_ec::{AffineRepr, CurveGroup, PrimeGroup};
use ark_ed_on_bn254::{EdwardsAffine, EdwardsProjective, Fq, Fr};
use ark_ff::{BigInteger, PrimeField, UniformRand, Zero};
use ark_serialize::{CanonicalDeserialize, CanonicalSerialize};
use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha20Rng;
use sha2::{Digest, Sha256, Sha512};

pub type Point = EdwardsProjective;
pub type ScalarField = Fr;

const POINT_BYTES: usize = 32;

pub fn basepoint() -> Point {
    EdwardsProjective::generator()
}

pub fn hash_bytes_32(bytes: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

pub fn hash_to_scalar(domain: &[u8], chunks: &[&[u8]]) -> ScalarField {
    let mut h = Sha512::new();
    h.update((domain.len() as u64).to_le_bytes());
    h.update(domain);
    for chunk in chunks {
        h.update((chunk.len() as u64).to_le_bytes());
        h.update(chunk);
    }

    let digest = h.finalize();
    ScalarField::from_le_bytes_mod_order(&digest)
}

pub fn hash_to_point(domain: &[u8], message: &[u8]) -> Point {
    // Hash-to-curve via try-and-increment over Edwards decoding + cofactor clearing.
    // Every candidate is multiplied by 8 to force it into the prime-order subgroup.
    for ctr in 0u32..u32::MAX {
        let mut blob = Vec::with_capacity(domain.len() + message.len() + 20);
        blob.extend_from_slice(&(domain.len() as u64).to_le_bytes());
        blob.extend_from_slice(domain);
        blob.extend_from_slice(&(message.len() as u64).to_le_bytes());
        blob.extend_from_slice(message);
        blob.extend_from_slice(&ctr.to_le_bytes());

        let digest = Sha512::digest(&blob);
        let Some(candidate_affine) = EdwardsAffine::from_random_bytes(&digest) else {
            continue;
        };
        let cleared = candidate_affine.into_group().mul_bigint([8_u64]);
        if cleared.is_zero() {
            continue;
        }

        let cleared_affine = cleared.into_affine();
        if cleared_affine.is_in_correct_subgroup_assuming_on_curve() {
            return cleared_affine.into_group();
        }
    }

    panic!("failed to hash to BabyJubJub point");
}

pub fn point_to_bytes(point: &Point) -> [u8; POINT_BYTES] {
    let mut out = [0u8; POINT_BYTES];
    point
        .into_affine()
        .serialize_compressed(&mut out[..])
        .expect("BabyJubJub compressed serialization must fit in 32 bytes");
    out
}

pub fn point_from_bytes(bytes: &[u8; POINT_BYTES]) -> Option<Point> {
    let affine = EdwardsAffine::deserialize_compressed(&bytes[..]).ok()?;
    if !affine.is_in_correct_subgroup_assuming_on_curve() {
        return None;
    }
    Some(affine.into_group())
}

pub fn scalar_to_bytes(scalar: &ScalarField) -> [u8; 32] {
    let mut out = [0u8; 32];
    let limbs = scalar.into_bigint().to_bytes_le();
    let n = limbs.len().min(32);
    out[..n].copy_from_slice(&limbs[..n]);
    out
}

pub fn scalar_from_bytes(bytes: &[u8; 32]) -> ScalarField {
    ScalarField::from_le_bytes_mod_order(bytes)
}

/// Extract the (x, y) affine coordinates of a BabyJubJub point as base-field
/// elements (`Fq`).  These are elements of BN254's scalar field.
pub fn point_to_affine_coords(point: &Point) -> (Fq, Fq) {
    let affine = point.into_affine();
    affine
        .xy()
        .expect("point should not be at infinity")
}

/// Return the affine (x, y) coordinates of the BabyJubJub generator.
pub fn basepoint_coords() -> (Fq, Fq) {
    point_to_affine_coords(&basepoint())
}

pub fn hex32(bytes: &[u8; 32]) -> String {
    hex::encode(bytes)
}

#[derive(Debug, Clone)]
pub struct SecureRng {
    inner: ChaCha20Rng,
}

impl SecureRng {
    pub fn from_seed(seed: u64) -> Self {
        let mut seed_material = [0u8; 32];
        seed_material[..8].copy_from_slice(&seed.to_le_bytes());
        let seeded = hash_bytes_32(&seed_material);
        Self {
            inner: ChaCha20Rng::from_seed(seeded),
        }
    }

    pub fn from_entropy() -> Self {
        let mut trng = rand::thread_rng();
        let inner = ChaCha20Rng::from_rng(&mut trng).expect("rng initialization should work");
        Self { inner }
    }

    pub fn random_scalar(&mut self) -> ScalarField {
        ScalarField::rand(&mut self.inner)
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        items.shuffle(&mut self.inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_roundtrip() {
        let p = hash_to_point(b"zeroholdem", b"card:0");
        let bytes = point_to_bytes(&p);
        let restored = point_from_bytes(&bytes).expect("point should decode");
        assert_eq!(p, restored);
    }

    #[test]
    fn hash_to_scalar_is_deterministic() {
        let a = hash_to_scalar(b"challenge", &[b"one", b"two"]);
        let b = hash_to_scalar(b"challenge", &[b"one", b"two"]);
        let c = hash_to_scalar(b"challenge", &[b"one", b"three"]);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn rng_shuffle_preserves_elements() {
        let mut rng = SecureRng::from_seed(77);
        let mut values = vec![1, 2, 3, 4, 5, 6];
        let original = values.clone();
        rng.shuffle(&mut values);
        assert_ne!(values, original);
        values.sort();
        assert_eq!(values, original);
    }
}
