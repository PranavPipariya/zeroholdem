# ZeroHoldem Threat Model

## Security Goals

- No trusted dealer needed for fairness.
- No duplicate/injected/missing cards in final dealt sequence.
- Hole cards remain private unless protocol requires reveal.
- Public reveals and decryption shares are verifiably correct.
- Stalling or malformed submissions can be resolved by timeouts/disputes.

## In-Scope Adversaries

- **Dishonest player attempting deck manipulation**
  - Mitigation: sequential shuffle verification with non-revealing cut-and-choose rounds against committed transformations.
- **Dishonest player sending invalid decryption share**
  - Mitigation: Chaum-Pedersen proof verification per share.
- **Replay attacker on relay channel**
  - Mitigation: per-game nonce uniqueness and signature verification.
- **Phase desynchronization attacks**
  - Mitigation: contract phase checks and transcript-root anchoring.

## Out-of-Scope Adversaries

- Off-protocol collusion between players.
- Side-channel leaks from compromised clients.
- Human leakage (screensharing, recording private cards).

## Known Hardening Gaps (Current Build)

- Shuffle proof uses cut-and-choose privacy-preserving verification; upgrading to succinct ZK shuffle proofs would further strengthen guarantees and verifier efficiency.
- Contract payout transfer logic is represented as state transitions; token transfer integration must be added for production deployment.
- Onchain proof verification is wired through external verifier hooks and requires full Garaga verifier deployment for production readiness.
