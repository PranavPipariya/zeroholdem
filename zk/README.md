# ZeroHoldem ZK Workspace

This folder contains the Groth16/Circom proving lane for ZeroHoldem.

## Circuits

- `circuits/shuffle_verify.circom`
  - Proves output deck is a rerandomized permutation of input deck under BabyJubJub ElGamal.
  - Public: `in_c1`, `in_c2`, `out_c1`, `out_c2`, `joint_pk`
  - Witness: `perm`, `rerand`
- `circuits/cp_verify.circom`
  - Chaum-Pedersen verifier circuit.
- `circuits/schnorr_verify.circom`
  - Schnorr key-ownership verifier circuit.

## Toolchain Setup

```bash
cd zk
npm install
```

`circom` binary is required (installed in this environment via `cargo install --git https://github.com/iden3/circom.git circom`).

## Build

```bash
npm run build:all
```

## Groth16 Setup

```bash
# Schnorr and CP proven working end-to-end for setup + vk export
bash scripts/setup_groth16.sh schnorr_verify 15
bash scripts/setup_groth16.sh cp_verify 15

# Shuffle setup (larger circuit)
bash scripts/setup_groth16.sh shuffle_verify 20
```

The setup script downloads powers-of-tau artifacts, runs Groth16 setup, contributes entropy, and exports verification key JSON.

## Prove / Verify

```bash
bash scripts/prove.sh <circuit_name> <input_json>
bash scripts/verify.sh <circuit_name>
```

Outputs are written to `zk/artifacts/`.

## Notes

- Generator constants in circuits are aligned with Rust `math::basepoint()` values.
- Current Rust sigma proofs use SHA-based Fiat-Shamir transcripts; Circom verifier circuits currently use Poseidon-based challenge derivation. Unifying challenge transcript across Rust and circuits is the next required step before production hand proofs.
- Garaga export helper:
  - `bash scripts/export_garaga_verifier.sh <circuit_name> ../contracts/src/<name>.cairo`
  - `garaga` currently requires Python 3.10; this environment is on a newer Python runtime, so run Garaga inside a dedicated Python 3.10 virtualenv.
