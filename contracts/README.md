# ZeroHoldem Cairo Contracts

## Purpose

This module enforces game-phase transitions, escrow accounting, transcript-root anchoring, timeout/dispute handling, and settlement for a heads-up dealerless poker flow.

## Main Contract

- `src/zeroholdem.cairo`
  - Admin setup: `set_escrow_token`, `set_verifier`
  - Lobby flow: `create_lobby`, `join_lobby`, `post_buyin`
  - Key flow: `register_pubkey` (accepts `key_proof_bytes: Span<felt252>`)
  - Shuffle flow: `submit_shuffle_commitment` (accepts `proof_bytes: Span<felt252>`)
  - Reveal flow: `submit_reveal_proof` (accepts `proof_bytes: Span<felt252>`)
  - Showdown card reveal: `submit_showdown_cards`
  - Betting/fold: `submit_action`, `fold`
  - Showdown/dispute/timeout: `submit_showdown`, `claim_timeout`, `resolve_dispute`
  - Settlement: `settle` (deterministic trustless winner computation + ERC20 payout transfer)

## Onchain Verifier Hook

A verifier contract must be configured through `set_verifier`.
Contract logic now rejects key/shuffle/reveal submissions when verifier is unset.
Verifier responsibilities:

- `register_pubkey` calls `verify_key_ownership(...)`.
- `submit_shuffle_commitment` calls `verify_shuffle_proof(...)`.
- `submit_reveal_proof` calls `verify_reveal_proof(...)`.
- `submit_showdown_cards` calls `verify_reveal_proof(...)` (showdown lane).

Verifier calls now receive both proof reference hash and the actual proof calldata (`Span<felt252>`), so contracts can enforce hash/data consistency and verify real proof bytes.

Both endpoints reject invalid proof submissions onchain.

This is the integration point for Garaga-backed shuffle and reveal/decryption proof verification.

## Escrow Token Flow

Escrow token must be configured through `set_escrow_token` before gameplay.

- `post_buyin` calls `ERC20.transfer_from(player, contract, amount)`.
- `submit_action` with positive `amount` calls `ERC20.transfer_from(player, contract, amount)`.
- `settle` calls `ERC20.transfer(...)` payouts according to deterministic winner/tie outcome.

## Build

```bash
cd contracts
scarb build
```

If `scarb` is not installed, follow: https://docs.swmansion.com/scarb/download
