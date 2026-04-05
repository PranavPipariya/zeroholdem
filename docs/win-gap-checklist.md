# Win-Critical Gap Checklist

This repository now avoids mock cryptography and compiles/tests end-to-end.
To maximize Privacy Track winning probability, close these remaining high-impact gaps:

1. Replace current non-revealing cut-and-choose shuffle proof with succinct ZK shuffle proofs to strengthen guarantees and reduce verifier overhead.
2. Deploy Garaga-generated verifier contract and call it from both `submit_shuffle_commitment` and `submit_reveal_proof` with live proof payloads.
3. Complete Garaga-backed key-ownership verification wiring for `register_pubkey` and deploy the verifier on Starknet.
4. Add integration test that runs two players + relay + Starknet devnet transactions in one script.
5. Benchmark proof generation/verification timings and populate `docs/benchmark-template.md` with measured values.
6. Deploy on Starknet Sepolia and document addresses + verifier configuration steps.

Completed recently:

- Contract transcript root now uses Poseidon hash chaining.
- `settle` and `resolve_dispute` arbitrary-caller vulnerabilities were removed.
- Contract escrow now uses real ERC20 `transfer_from`/`transfer` paths (buyins, bet top-ups, payouts).
- Added trustless settlement path with onchain showdown-card submission and deterministic hand evaluation.
- Crypto core curve migration completed: Ristretto255 -> BabyJubJub (BN254-friendly backend).
- Added Circom circuits and Groth16 setup pipeline (`zk/`) for shuffle, Schnorr, and Chaum-Pedersen verifiers.
