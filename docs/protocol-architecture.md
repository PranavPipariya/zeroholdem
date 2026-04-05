# ZeroHoldem Protocol Architecture

## System Split

- **Rust cryptographic core** (`zeroholdem-crypto`)
  - Canonical deck encoding and encrypted dealing.
  - Sequential shuffle + rerandomization with verifier-side proof checks.
  - Non-revealing cut-and-choose shuffle proof generation/verification.
  - Schnorr key-ownership proofs.
  - Chaum-Pedersen decryption-share correctness proofs.
  - Transcript hash-chain events and deterministic hand evaluation.
- **Rust relay layer** (`zeroholdem-relay`)
  - Signed protocol messages across phases.
  - Replay protection with `(game_id, sender_pubkey, nonce)` uniqueness.
  - Transcript root advancement for auditable offchain communication.
- **Cairo contract layer** (`contracts`)
  - Lobby creation/join, escrow accounting, and phase transitions.
  - Transcript-root anchoring and commitment slots for shuffle/reveal references.
  - External verifier hook for shuffle and reveal proof acceptance.
  - Timeout claims, dispute recording, and settlement endpoint.
- **Web client** (`apps/web`)
  - Cinematic table for judge-facing demo quality.
  - Proof timeline and transcript verification table.
  - Judge mode overlay for instant track-fit comprehension.

## Core Hand Flow

1. Both players register keys with ownership proof commitments.
2. Canonical encrypted deck is created.
3. Player 1 shuffles/re-randomizes and submits proof references.
4. Player 2 shuffles/re-randomizes and submits proof references.
5. Hole cards are privately decrypted through proof-backed decryption shares.
6. Flop, turn, river are publicly revealed with proof-backed shares.
7. Showdown reveals and hand evaluation determine winner.
8. Contract settlement enforces payout.

## Transcript Model

Each event extends a hash chain over:

- `phase`
- `actor`
- `payload_hash`
- `proof_hash`
- `prev_root`
- `timestamp`

This supports post-game audit and dispute evidence consistency.
