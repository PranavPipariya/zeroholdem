# Benchmark Table Template

Use this table with real measurements from your demo hardware.

| Component | Workload | Mean (ms) | P95 (ms) | Notes |
|---|---:|---:|---:|---|
| Key proof generation | Schnorr (per player) | TBD | TBD | Offchain Rust |
| Shuffle stage proof generation | 52-card deck | TBD | TBD | Per player |
| Shuffle proof verification | 52-card deck | TBD | TBD | Offchain verifier |
| Cut-and-choose shuffle proof generation | 32 rounds | TBD | TBD | Non-revealing shuffle proof layer |
| Cut-and-choose shuffle verification | 32 rounds | TBD | TBD | Soundness bound ~2^-32 |
| Decryption share proof generation | Per card | TBD | TBD | Chaum-Pedersen |
| Decryption share proof verification | Per card | TBD | TBD | Offchain + onchain reference |
| Transcript append | Per event | TBD | TBD | Hash-chain update |
| Contract tx latency | Phase transition | TBD | TBD | Starknet testnet |
| End-to-end hand duration | Full hand | TBD | TBD | From lobby to settlement |
