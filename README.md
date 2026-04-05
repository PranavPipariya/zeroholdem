# ZeroHoldem

> **Dealerless, provably fair Texas Hold'em on Starknet.**
> Private hole cards. Verifiable shuffles. Proof-backed reveals. Cryptographic anti-cheating — no trusted server, no trusted dealer.

---

## What Is ZeroHoldem?

Traditional online poker requires trusting a central server to deal cards fairly. That trust is invisible and unverifiable. ZeroHoldem eliminates it entirely.

Both players jointly shuffle an encrypted deck using **mental poker** cryptography. Every shuffle, every dealt card, every reveal is backed by a zero-knowledge proof. The Starknet smart contract enforces phase transitions, holds escrow, anchors transcript roots, and settles payouts — deterministically and without a house.

**Privacy is not a feature. It is the game engine.**

---

## How It Works (Protocol Overview)

```
Player 1                         Player 2                    Starknet Contract
   │                                │                               │
   ├─ Register key (Schnorr proof) ─┤                               │
   │                                ├─ Register key (Schnorr proof)─┤
   │                                │                               │
   ├─ Shuffle encrypted deck ───────┤                               │
   │  (cut-and-choose ZK proof)     │                               │
   │                                ├─ Shuffle encrypted deck ──────┤
   │                                │  (cut-and-choose ZK proof)    │
   │                                │                               │
   │◄── Hole cards privately decrypted via Chaum-Pedersen shares ───┤
   │                                │                               │
   │◄────────── Flop / Turn / River publicly revealed ──────────────┤
   │                                │                               │
   │──────────────────── Showdown + settlement ─────────────────────►
```

### Step-by-step hand flow

1. **Key registration** — Each player commits a BabyJubJub public key with a Schnorr ownership proof verified by the contract.
2. **Deck creation** — A canonical 52-card deck is ElGamal-encrypted under the joint public key.
3. **Dual shuffle** — Player 1 shuffles and rerandomizes; Player 2 repeats. Each shuffle includes a cut-and-choose non-revealing proof so neither player can bias the order.
4. **Private dealing** — Each player's hole cards are decrypted using threshold decryption shares. Each share comes with a Chaum-Pedersen DLEQ proof of correctness.
5. **Community cards** — Flop, turn, and river are publicly decrypted with the same proof-backed share mechanism.
6. **Showdown** — Cards are submitted on-chain; hand evaluation is deterministic.
7. **Settlement** — The contract transfers ERC20 tokens from escrow to the winner. No discretion. No trust.

### Transcript model

Every protocol event extends a Poseidon hash chain over `(phase, actor, payload_hash, proof_hash, prev_root, timestamp)`. This chain is anchored on-chain, enabling post-game audits and dispute evidence verification.

---

## Repository Layout

```
zeroholdem/
├── crates/
│   ├── zeroholdem-crypto/      # Rust crypto engine
│   │   ├── cards.rs            # Deck encoding, Card/Rank/Suit types
│   │   ├── engine.rs           # ElGamal encryption, shuffle, CryptoEngine
│   │   ├── proofs.rs           # Schnorr + Chaum-Pedersen proof gen/verify
│   │   ├── hand_eval.rs        # Deterministic poker hand evaluator
│   │   ├── transcript.rs       # Poseidon hash-chain transcript
│   │   ├── poseidon.rs         # BN254/BabyJubJub Poseidon hash bridge
│   │   ├── math.rs             # Group arithmetic (BabyJubJub)
│   │   └── zk_prove.rs         # Circom witness export helpers
│   ├── zeroholdem-relay/       # Rust relay/message layer
│   │   ├── protocol.rs         # Signed message types, relay payload
│   │   ├── relay.rs            # RelayService + nonce/replay protection
│   │   └── game_flow.rs        # Phase state machine + betting logic
│   └── zeroholdem-demo-api/    # Rust Axum API server (interactive demo)
│       └── main.rs             # All REST endpoints, full hand orchestration
├── contracts/
│   └── src/
│       ├── zeroholdem.cairo     # Main game contract (escrow, phases, settlement)
│       ├── groth16_verifier.cairo  # Garaga-backed BN254 proof verifier
│       └── lib.cairo
├── apps/
│   └── web/                    # React + TypeScript frontend
│       └── src/                # Cinematic table UI, proof timeline, judge mode
├── zk/
│   ├── circuits/
│   │   ├── shuffle_verify.circom   # BabyJubJub ElGamal shuffle verifier
│   │   ├── cp_verify.circom        # Chaum-Pedersen DLEQ circuit
│   │   └── schnorr_verify.circom   # Schnorr key-ownership circuit
│   └── scripts/                # Groth16 setup, prove, verify, Garaga export
├── docs/
│   ├── protocol-architecture.md
│   ├── threat-model.md
│   ├── cryptographic-assumptions.md
│   ├── demo-script.md
│   └── win-gap-checklist.md
├── scripts/
│   └── run_demo_stack.sh       # One-command local demo launcher
├── Cargo.toml                  # Rust workspace
├── Makefile
└── README.md
```

---

## Tech Stack

| Layer | Technology |
|---|---|
| Crypto core | Rust, BabyJubJub (BN254-aligned), Schnorr, Chaum-Pedersen, ElGamal |
| Hash functions | Poseidon (on-chain / circuits), SHA-256 (relay transcript) |
| ZK circuits | Circom 2, Groth16, snarkjs |
| On-chain verifier | Garaga (BN254 Groth16 verifier for Starknet) |
| Smart contracts | Cairo 2, Starknet |
| Relay/API backend | Rust, Axum, Tokio |
| Frontend | React 18, TypeScript, Vite, Tailwind CSS |
| RNG | ChaCha20 CSPRNG |

---

## Prerequisites

| Tool | Purpose |
|---|---|
| Rust (stable) | Build crypto + relay + API |
| Node.js ≥ 18 + npm | Frontend and ZK toolchain |
| [Scarb](https://docs.swmansion.com/scarb/) | Cairo contract build tool |
| `circom` | ZK circuit compilation (optional, for ZK lane) |

---

## Quick Start

### One command — full local demo

```bash
./scripts/run_demo_stack.sh
```

This builds the Rust backend in release mode, installs frontend dependencies if needed, starts both servers, and prints the URL. Open `http://localhost:5173` in two browser windows to play.

### Manual startup

**Terminal 1 — Backend API:**
```bash
cargo run -p zeroholdem-demo-api
# Listens on http://127.0.0.1:7070
```

**Terminal 2 — Frontend:**
```bash
cd apps/web
npm install
npm run dev
# Listens on http://localhost:5173
```

### Makefile shortcuts

```bash
make test   # Run all Rust unit tests
make demo   # Launch full demo stack
make web    # Install frontend deps and start dev server
```

---

## Playing the Demo

1. Open `http://localhost:5173` in Browser A (or Tab 1).
2. Click **Create Room** → enter your name → Create & Join.
3. Click **Invite Link** to copy the room URL.
4. Open that URL in Browser B (incognito works).
5. Enter name → **Join Room**.
6. Both players now see the table. Use **Check/Call**, **Raise**, **Fold**, **All-In**.
7. **Claim Timeout** is available if the other player stalls (45-second window).
8. Toggle **Judge Mode** (right panel) at any time to inspect:
   - Schnorr key ownership proof status
   - Dual shuffle proof verification
   - Cut-and-choose challenge rounds
   - Chaum-Pedersen decryption share proofs
   - Live transcript root hash
   - Settlement status

---

## Running Tests

```bash
# Crypto engine unit tests (proofs, shuffle, hand eval, transcript)
cargo test -p zeroholdem-crypto

# Relay layer tests (signed messages, replay protection, game flow)
cargo test -p zeroholdem-relay

# Both
make test
```

---

## API Endpoints (local demo server)

All endpoints are served at `http://127.0.0.1:7070`.

| Method | Path | Description |
|---|---|---|
| `GET` | `/api/health` | Health check |
| `GET` | `/api/sessions` | List all active sessions |
| `POST` | `/api/session/start` | Create a new game session |
| `POST` | `/api/session/{id}/join` | Join an existing session |
| `GET` | `/api/session/{id}?seat=1\|2&token=<token>` | Get session state (seat-gated) |
| `POST` | `/api/session/{id}/action` | Submit a betting action `{ token, action, amount? }` |
| `POST` | `/api/session/{id}/timeout` | Claim timeout against a stalling opponent `{ token }` |

Actions: `"check_call"`, `"raise"` (with `amount`), `"fold"`, `"all_in"`.

---

## Cairo Contracts

### Build

```bash
cd contracts
scarb build
```

Requires Scarb with Starknet 2.6.0+.

### Deployment setup

After deployment, the contract owner must configure:

```
set_escrow_token(<ERC20_address>)
set_verifier(<Groth16Verifier_address>)
```

The `Groth16Verifier` contract must also be configured with the addresses of the three Garaga-generated circuit verifiers:

```
set_schnorr_verifier(<addr>)
set_shuffle_verifier(<addr>)
set_cp_verifier(<addr>)
```

### Key contract behaviors

- **Escrow** — Players lock ERC20 buy-ins via `transfer_from` at join time.
- **Phase gating** — Every entry point checks the current phase; out-of-order calls revert.
- **Proof verification** — Key registration, shuffle commitment, and reveal submissions are all routed through the external Groth16 verifier.
- **Transcript anchoring** — Each phase transition updates the on-chain Poseidon transcript root.
- **Settlement** — `settle` is callable by either player once `Showdown` is reached; deterministic hand evaluation controls payout direction.
- **Dispute resolution** — `resolve_dispute` enforces timeout claims with transcript evidence.

---

## ZK Circuits (`zk/`)

Three Circom circuits, each proven with Groth16 over BN254:

| Circuit | What it proves |
|---|---|
| `shuffle_verify.circom` | Output deck is a valid rerandomized permutation of input deck under BabyJubJub ElGamal |
| `cp_verify.circom` | Decryption share is correctly formed (Chaum-Pedersen DLEQ) |
| `schnorr_verify.circom` | Player knows the secret key behind a registered public key |

Challenge derivation in all circuits uses **Poseidon**, matching the Rust `proofs.rs` implementation exactly.

### ZK toolchain setup

```bash
cd zk
npm install
# circom binary must be on PATH
```

### Build circuits

```bash
npm run build:all
```

### Groth16 trusted setup

```bash
bash scripts/setup_groth16.sh schnorr_verify 15
bash scripts/setup_groth16.sh cp_verify 15
bash scripts/setup_groth16.sh shuffle_verify 20   # larger circuit
```

Downloads powers-of-tau, runs Groth16 setup, contributes entropy, and exports verification key JSON to `zk/artifacts/`.

### Prove and verify

```bash
bash scripts/prove.sh <circuit_name> <input_json>
bash scripts/verify.sh <circuit_name>
```

### Export Garaga Cairo verifier

```bash
bash scripts/export_garaga_verifier.sh <circuit_name> ../contracts/src/<name>.cairo
```

> Note: Garaga requires Python 3.10. Run inside a dedicated `python3.10` virtualenv.

---

## Security Model

### Guarantees

| Threat | Mitigation |
|---|---|
| Biased card shuffle | Cut-and-choose non-revealing proof; neither player sees the final permutation |
| Invalid decryption share | Chaum-Pedersen DLEQ proof per share, verified before acceptance |
| Replay attack on relay | Per-game `(game_id, sender_pubkey, nonce)` uniqueness enforced by relay layer |
| Phase desynchronization | Contract enforces strict phase ordering; out-of-order calls revert |
| Stalling / griefing | 45-second timeout mechanism with on-chain claim and dispute resolution |
| Dishonest settlement | Deterministic hand evaluation; no discretion at the settlement layer |

### Out of scope (current build)

- Off-protocol collusion between players
- Side-channel leaks from compromised client machines
- Human leakage (screensharing, screen recording)

### Cryptographic assumptions

- **Curve** — BabyJubJub (BN254-embedded), providing Starknet/Circom compatibility
- **Discrete log hardness** — Security of Schnorr, Chaum-Pedersen, and ElGamal
- **Collision resistance** — Poseidon (circuits + on-chain) and SHA-256 (relay transcript)
- **RNG** — ChaCha20 CSPRNG seeded via OS secure randomness

---

## Architecture Deep Dive

For full technical documentation see:

- [`docs/protocol-architecture.md`](docs/protocol-architecture.md) — System split and core hand flow
- [`docs/threat-model.md`](docs/threat-model.md) — In-scope/out-of-scope adversaries and mitigations
- [`docs/cryptographic-assumptions.md`](docs/cryptographic-assumptions.md) — Curve choices, proof systems, upgrade path
- [`docs/demo-script.md`](docs/demo-script.md) — 3-minute demo narrative for judges
- [`docs/win-gap-checklist.md`](docs/win-gap-checklist.md) — Remaining hardening items before production

---

## Roadmap

- [ ] Replace cut-and-choose shuffle proofs with succinct ZK shuffle proofs (lower verification cost, stronger formal guarantees)
- [ ] Deploy Garaga verifiers on Starknet Sepolia and wire live proof artifacts into contract calls
- [ ] Complete Garaga-backed key-ownership verification for `register_pubkey`
- [ ] Integration test: two players + relay + Starknet devnet in one script
- [ ] Benchmark proof generation/verification timings (`docs/benchmark-template.md`)
- [ ] Deploy on Starknet Sepolia and document contract addresses

---

## License

MIT
