use ark_ec::CurveGroup;
use ark_ff::PrimeField;
use zeroholdem_crypto::math::basepoint;

fn main() {
    let g = basepoint().into_affine();
    println!("G.x = {}", g.x.into_bigint());
    println!("G.y = {}", g.y.into_bigint());
}
