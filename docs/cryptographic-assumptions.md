# Cryptographic Assumptions and Delivery Posture

## Current Build Assumptions

- Group arithmetic runs on Curve25519 Ristretto via `curve25519-dalek`.
- Key ownership, decryption-share correctness, and relay signatures are Schnorr/Chaum-Pedersen based and tested end-to-end.
- Transcript roots and protocol message commitments use SHA-256 digesting with deterministic domain-separated input encoding.
- Entropy uses ChaCha20 CSPRNG seeded via secure RNG or deterministic seeds for reproducible tests.
- Shuffle fairness is proven without revealing the final deck permutation through a Fiat-Shamir cut-and-choose proof bundle, with configurable security rounds.

## Required Upgrades Before Production

- Upgrade cut-and-choose shuffle proofs to succinct zero-knowledge shuffle proofs for lower verification cost and stronger formal guarantees.
- Complete Garaga-backed onchain verifier deployment and connect live shuffle/reveal proof artifacts in contract calls.
- Add external cryptography audit and fuzzing budget for protocol hardening.

## Why This Still Qualifies for Hackathon

- Privacy technology is real and central: encrypted state, proof-backed decryption correctness, auditable transcript, dealerless shuffle protocol.
- The architecture is explicitly Starknet-oriented with contract enforcement and transcript anchoring.
