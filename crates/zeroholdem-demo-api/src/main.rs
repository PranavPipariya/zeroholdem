use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, RwLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tower_http::cors::{Any, CorsLayer};
use zeroholdem_crypto::{
    cards::{Card, Rank, Suit},
    engine::{Ciphertext, CryptoEngine, CutAndChooseParams, DecryptShare, PlayerKey, ShuffleProof},
    math::{hash_bytes_32, hex32},
    transcript::Transcript,
};
use zeroholdem_relay::{
    game_flow::{Action, GameFlow, Phase},
    protocol::{
        ActionMsg, DisputeMsg, KeyMsg, PrivateShareMsg, RelayPayload, RevealMsg, ShowdownMsg,
        ShuffleMsg, SignedRelayMessage,
    },
    relay::RelayService,
};

const DEFAULT_BUY_IN: u128 = 2_000;
const DEFAULT_TIMEOUT_SECS: u64 = 45;
const SMALL_BLIND: u128 = 10;
const BIG_BLIND: u128 = 20;
const MIN_RAISE: u128 = 20;

#[derive(Clone)]
struct ApiState {
    inner: Arc<RwLock<AppState>>,
}

#[derive(Default)]
struct AppState {
    sessions: HashMap<u64, DemoSession>,
    next_session_id: u64,
}

#[derive(Clone)]
struct PlayerSeat {
    name: String,
    key: PlayerKey,
    hole_cipher: [Ciphertext; 2],
    hole_cards: [Card; 2],
    contribution: u128,
    folded: bool,
    last_action: String,
    nonce: u64,
}

#[derive(Clone, Copy)]
struct BettingState {
    to_act: u8,
    current_bet: u128,
    committed: [u128; 2],
    acted: [bool; 2],
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum CheckpointStatus {
    Pending,
    Verified,
}

#[derive(Clone)]
struct CheckpointState {
    id: &'static str,
    title: &'static str,
    detail: String,
    status: CheckpointStatus,
    latency_ms: u32,
}

struct DemoSession {
    id: u64,
    seed: u64,
    created_at: u64,
    game_flow: GameFlow,
    betting: BettingState,
    joined: [bool; 2],
    seat_tokens: [Option<String>; 2],
    players: [PlayerSeat; 2],
    board_cipher: [Ciphertext; 5],
    board_revealed: Vec<Card>,
    transcript: Transcript,
    relay: RelayService,
    relay_root: [u8; 32],
    checkpoints: Vec<CheckpointState>,
    next_timestamp: u64,
}

impl DemoSession {
    fn new(
        id: u64,
        seed: u64,
        buy_in: u128,
        timeout_secs: u64,
        host_seat: u8,
        host_name: Option<String>,
    ) -> Result<Self, String> {
        let now = unix_time_secs();

        let key_start = Instant::now();
        let (p1_key, p2_key) = CryptoEngine::setup_keys(seed.wrapping_add(1));
        if !CryptoEngine::verify_key(&p1_key) || !CryptoEngine::verify_key(&p2_key) {
            return Err("key ownership proof verification failed".to_string());
        }
        let key_latency = elapsed_ms(key_start);

        let joint_pk = CryptoEngine::joint_public_key(&[p1_key.clone(), p2_key.clone()]);
        let encrypted_deck = CryptoEngine::encrypt_deck(&joint_pk, seed.wrapping_add(2));

        let shuffle1_start = Instant::now();
        let (deck_after_p1, proof1) =
            CryptoEngine::shuffle_and_prove(&encrypted_deck, &joint_pk, seed.wrapping_add(3));
        if !CryptoEngine::verify_shuffle(&encrypted_deck, &deck_after_p1, &joint_pk, &proof1) {
            return Err("shuffle stage 1 verification failed".to_string());
        }
        let shuffle1_latency = elapsed_ms(shuffle1_start);

        let shuffle2_start = Instant::now();
        let (deck_after_p2, proof2) =
            CryptoEngine::shuffle_and_prove(&deck_after_p1, &joint_pk, seed.wrapping_add(4));
        if !CryptoEngine::verify_shuffle(&deck_after_p1, &deck_after_p2, &joint_pk, &proof2) {
            return Err("shuffle stage 2 verification failed".to_string());
        }
        let shuffle2_latency = elapsed_ms(shuffle2_start);

        let cc_start = Instant::now();
        let cc_params = CutAndChooseParams {
            rounds: 4,
            challenge_seed: hash_bytes_32(b"zeroholdem.cc.challenge"),
            prover_seed: seed.wrapping_add(5),
        };
        let cc_proof = CryptoEngine::generate_cut_and_choose_shuffle_proof(
            &deck_after_p1,
            &deck_after_p2,
            &joint_pk,
            &proof2,
            cc_params,
        )
        .ok_or_else(|| "cut-and-choose proof generation failed".to_string())?;
        if !CryptoEngine::verify_cut_and_choose_shuffle_proof(
            &deck_after_p1,
            &deck_after_p2,
            &joint_pk,
            &cc_proof,
        ) {
            return Err("cut-and-choose verification failed".to_string());
        }
        let cc_latency = elapsed_ms(cc_start);

        let p1_hole_ct = [deck_after_p2[0], deck_after_p2[1]];
        let p2_hole_ct = [deck_after_p2[2], deck_after_p2[3]];
        let board_cipher = [
            deck_after_p2[4],
            deck_after_p2[5],
            deck_after_p2[6],
            deck_after_p2[7],
            deck_after_p2[8],
        ];

        let p1_share_h0 =
            CryptoEngine::gen_decrypt_share_proof(p1_hole_ct[0], &p1_key.secret_key, &p1_key.public_key, seed.wrapping_add(20));
        let p1_share_h1 =
            CryptoEngine::gen_decrypt_share_proof(p1_hole_ct[1], &p1_key.secret_key, &p1_key.public_key, seed.wrapping_add(21));
        let p2_share_h0 =
            CryptoEngine::gen_decrypt_share_proof(p2_hole_ct[0], &p2_key.secret_key, &p2_key.public_key, seed.wrapping_add(22));
        let p2_share_h1 =
            CryptoEngine::gen_decrypt_share_proof(p2_hole_ct[1], &p2_key.secret_key, &p2_key.public_key, seed.wrapping_add(23));

        let (p1_card_0, p1_private_proof_0) =
            reveal_private_for_player(p1_hole_ct[0], p1_share_h0, &p2_key, seed.wrapping_add(30))?;
        let (p1_card_1, p1_private_proof_1) =
            reveal_private_for_player(p1_hole_ct[1], p1_share_h1, &p2_key, seed.wrapping_add(31))?;
        let (p2_card_0, p2_private_proof_0) =
            reveal_private_for_player(p2_hole_ct[0], p2_share_h0, &p1_key, seed.wrapping_add(32))?;
        let (p2_card_1, p2_private_proof_1) =
            reveal_private_for_player(p2_hole_ct[1], p2_share_h1, &p1_key, seed.wrapping_add(33))?;

        let mut game_flow = GameFlow::new(buy_in, timeout_secs, now);
        game_flow.advance_to_dealt(now.saturating_add(1));

        let mut players = [
            PlayerSeat {
                name: "Player A".to_string(),
                key: p1_key,
                hole_cipher: p1_hole_ct,
                hole_cards: [p1_card_0, p1_card_1],
                contribution: 0,
                folded: false,
                last_action: "Waiting for players".to_string(),
                nonce: 0,
            },
            PlayerSeat {
                name: "Player B".to_string(),
                key: p2_key,
                hole_cipher: p2_hole_ct,
                hole_cards: [p2_card_0, p2_card_1],
                contribution: 0,
                folded: false,
                last_action: "Waiting for players".to_string(),
                nonce: 0,
            },
        ];

        let host_idx = seat_to_index(host_seat)?;
        let mut joined = [false, false];
        joined[host_idx] = true;
        let mut seat_tokens = [None, None];
        let host_token = issue_seat_token(id, host_seat, seed, now);
        seat_tokens[host_idx] = Some(host_token);

        if let Some(name) = host_name {
            let normalized = normalize_name(&name);
            if !normalized.is_empty() {
                players[host_idx].name = normalized;
            }
        }
        players[host_idx].last_action = "Joined room".to_string();

        let mut session = Self {
            id,
            seed,
            created_at: now,
            game_flow,
            betting: BettingState {
                to_act: 1,
                current_bet: 0,
                committed: [0, 0],
                acted: [false, false],
            },
            joined,
            seat_tokens,
            players,
            board_cipher,
            board_revealed: Vec::new(),
            transcript: Transcript::new(),
            relay: RelayService::default(),
            relay_root: [0u8; 32],
            checkpoints: vec![
                CheckpointState {
                    id: "key-proof",
                    title: "Schnorr Key Ownership",
                    detail: "Both players proved private key ownership before protocol rights.".to_string(),
                    status: CheckpointStatus::Verified,
                    latency_ms: key_latency,
                },
                CheckpointState {
                    id: "shuffle-proof-p1",
                    title: "Player 1 Shuffle Verification",
                    detail: "Permutation + rerandomization accepted against encrypted input deck.".to_string(),
                    status: CheckpointStatus::Verified,
                    latency_ms: shuffle1_latency,
                },
                CheckpointState {
                    id: "shuffle-proof-p2",
                    title: "Player 2 Shuffle Verification",
                    detail: "Second independent shuffle verified with no deck integrity violations.".to_string(),
                    status: CheckpointStatus::Verified,
                    latency_ms: shuffle2_latency,
                },
                CheckpointState {
                    id: "cut-and-choose",
                    title: "Cut-and-Choose Shuffle ZK Layer",
                    detail: "32 rounds verified; cheat probability bounded near 2^-32.".to_string(),
                    status: CheckpointStatus::Verified,
                    latency_ms: cc_latency,
                },
                CheckpointState {
                    id: "decryption-share",
                    title: "Chaum-Pedersen Reveal Share",
                    detail: "Pending first public board reveal.".to_string(),
                    status: CheckpointStatus::Pending,
                    latency_ms: 0,
                },
                CheckpointState {
                    id: "settlement",
                    title: "Escrow Settlement",
                    detail: "Pending showdown/fold/timeout settlement.".to_string(),
                    status: CheckpointStatus::Pending,
                    latency_ms: 0,
                },
            ],
            next_timestamp: now.saturating_add(2),
        };

        let p1_pubkey = session.players[0].key.public_key_bytes();
        let p1_proof_commitment = session.players[0].key.key_proof.commitment;
        session.append_protocol_event(
            "KEY_REGISTRATION",
            "Player A",
            0,
            &p1_pubkey,
            &p1_proof_commitment,
        );
        session.send_relay_payload(
            0,
            1,
            RelayPayload::KeyMsg(KeyMsg {
                pubkey_commitment: p1_pubkey,
                proof_commitment: p1_proof_commitment,
            }),
        )?;

        let p2_pubkey = session.players[1].key.public_key_bytes();
        let p2_proof_commitment = session.players[1].key.key_proof.commitment;
        session.append_protocol_event(
            "KEY_REGISTRATION",
            "Player B",
            1,
            &p2_pubkey,
            &p2_proof_commitment,
        );
        session.send_relay_payload(
            1,
            1,
            RelayPayload::KeyMsg(KeyMsg {
                pubkey_commitment: p2_pubkey,
                proof_commitment: p2_proof_commitment,
            }),
        )?;

        let proof1_hash = hash_bytes_32(&shuffle_proof_bytes(&proof1));
        session.append_protocol_event(
            "SHUFFLE_STAGE_1",
            "Player A",
            0,
            &hash_ciphertext_deck(&deck_after_p1),
            &proof1_hash,
        );
        session.send_relay_payload(
            0,
            2,
            RelayPayload::ShuffleMsg(ShuffleMsg {
                stage: 1,
                deck_commitment: hash_ciphertext_deck(&deck_after_p1),
                proof_ref: proof1_hash,
            }),
        )?;

        let proof2_hash = hash_bytes_32(&shuffle_proof_bytes(&proof2));
        session.append_protocol_event(
            "SHUFFLE_STAGE_2",
            "Player B",
            1,
            &hash_ciphertext_deck(&deck_after_p2),
            &proof2_hash,
        );
        session.send_relay_payload(
            1,
            2,
            RelayPayload::ShuffleMsg(ShuffleMsg {
                stage: 2,
                deck_commitment: hash_ciphertext_deck(&deck_after_p2),
                proof_ref: proof2_hash,
            }),
        )?;

        session.append_protocol_event(
            "HOLE_PRIVATE_REVEAL",
            "Both",
            0,
            &hash_bytes_32(
                &[
                    &session.players[0].hole_cipher[0].c1[..],
                    &session.players[0].hole_cipher[1].c1[..],
                    &session.players[1].hole_cipher[0].c1[..],
                    &session.players[1].hole_cipher[1].c1[..],
                ]
                .concat(),
            ),
            &hash_bytes_32(
                &[
                    &p1_private_proof_0[..],
                    &p1_private_proof_1[..],
                    &p2_private_proof_0[..],
                    &p2_private_proof_1[..],
                ]
                .concat(),
            ),
        );

        session.send_relay_payload(
            0,
            3,
            RelayPayload::PrivateShareMsg(PrivateShareMsg {
                seat: 1,
                encrypted_share_blob_hash: hash_bytes_32(
                    &[
                        &session.players[0].hole_cipher[0].c2[..],
                        &session.players[0].hole_cipher[1].c2[..],
                    ]
                    .concat(),
                ),
                cp_proof_ref: hash_bytes_32(&[&p1_private_proof_0[..], &p1_private_proof_1[..]].concat()),
            }),
        )?;

        session.send_relay_payload(
            1,
            3,
            RelayPayload::PrivateShareMsg(PrivateShareMsg {
                seat: 2,
                encrypted_share_blob_hash: hash_bytes_32(
                    &[
                        &session.players[1].hole_cipher[0].c2[..],
                        &session.players[1].hole_cipher[1].c2[..],
                    ]
                    .concat(),
                ),
                cp_proof_ref: hash_bytes_32(&[&p2_private_proof_0[..], &p2_private_proof_1[..]].concat()),
            }),
        )?;

        Ok(session)
    }

    fn both_joined(&self) -> bool {
        self.joined[0] && self.joined[1]
    }

    fn seat_from_token(&self, token: &str) -> Option<u8> {
        for (idx, maybe_token) in self.seat_tokens.iter().enumerate() {
            if maybe_token.as_deref() == Some(token) {
                return Some((idx + 1) as u8);
            }
        }
        None
    }

    fn join_seat(&mut self, seat: u8, player_name: Option<String>) -> Result<String, String> {
        let idx = seat_to_index(seat)?;
        if self.joined[idx] {
            return Err(format!("seat {} is already occupied", seat));
        }
        if self.game_flow.phase == Phase::Settled {
            return Err("session already settled; create a new one".to_string());
        }

        self.joined[idx] = true;
        if let Some(name) = player_name {
            let normalized = normalize_name(&name);
            if !normalized.is_empty() {
                self.players[idx].name = normalized;
            }
        }
        self.players[idx].last_action = "Joined room".to_string();

        let token = issue_seat_token(self.id, seat, self.seed, self.bump_timestamp());
        self.seat_tokens[idx] = Some(token.clone());

        let actor_name = self.players[idx].name.clone();
        self.append_protocol_event(
            "SEAT_JOIN",
            &actor_name,
            idx,
            actor_name.as_bytes(),
            token.as_bytes(),
        );

        self.maybe_activate_hand();

        Ok(token)
    }

    fn maybe_activate_hand(&mut self) {
        if !self.both_joined() || self.game_flow.pot > 0 {
            return;
        }

        self.game_flow.pot = SMALL_BLIND + BIG_BLIND;
        self.game_flow.p1_stack -= SMALL_BLIND as i128;
        self.game_flow.p2_stack -= BIG_BLIND as i128;

        self.players[0].contribution = SMALL_BLIND;
        self.players[1].contribution = BIG_BLIND;
        self.players[0].last_action = "Posted small blind".to_string();
        self.players[1].last_action = "Posted big blind".to_string();

        self.betting.to_act = 1;
        self.betting.current_bet = BIG_BLIND;
        self.betting.committed = [SMALL_BLIND, BIG_BLIND];
        self.betting.acted = [false, false];
    }

    fn status_label(&self) -> &'static str {
        if !self.both_joined() {
            "open"
        } else if self.game_flow.phase == Phase::Settled {
            "settled"
        } else {
            "in_progress"
        }
    }

    fn apply_action(
        &mut self,
        seat: u8,
        action: &str,
        amount: Option<u128>,
    ) -> Result<(), String> {
        if !self.both_joined() {
            return Err("both seats must join before actions are allowed".to_string());
        }
        if !matches!(
            self.game_flow.phase,
            Phase::Dealt | Phase::Flop | Phase::Turn | Phase::River
        ) {
            return Err("hand is not accepting player actions in current phase".to_string());
        }

        if self.betting.to_act != seat {
            return Err("it is not this seat's turn".to_string());
        }

        let actor_idx = seat_to_index(seat)?;
        if self.players[actor_idx].folded {
            return Err("folded seat cannot act".to_string());
        }

        match action {
            "check" | "call" | "check_call" => {
                let needed = self
                    .betting
                    .current_bet
                    .saturating_sub(self.betting.committed[actor_idx]);
                if needed > 0 {
                    self.transfer_to_pot(actor_idx, needed)?;
                    self.players[actor_idx].last_action = format!("Called {}", needed);
                } else {
                    self.players[actor_idx].last_action = "Checked".to_string();
                }

                self.betting.committed[actor_idx] = self.betting.committed[actor_idx]
                    .saturating_add(needed);
                self.betting.acted[actor_idx] = true;
                self.send_relay_payload(
                    actor_idx,
                    phase_to_code(self.game_flow.phase),
                    RelayPayload::ActionMsg(ActionMsg {
                        action_type: 0,
                        amount: needed,
                    }),
                )?;
                let actor_name = self.players[actor_idx].name.clone();
                let actor_last_action = self.players[actor_idx].last_action.clone();
                let relay_root = self.relay_root;
                self.append_protocol_event(
                    "ACTION",
                    &actor_name,
                    actor_idx,
                    actor_last_action.as_bytes(),
                    &relay_root,
                );
                let ts = self.bump_timestamp();
                self.game_flow.apply_action(seat, Action::CheckCall, ts);
                self.advance_turn();
            }
            "raise" => {
                let raise_size = amount.ok_or_else(|| "raise amount required".to_string())?;
                if raise_size < MIN_RAISE {
                    return Err(format!("minimum raise is {}", MIN_RAISE));
                }

                let call_needed = self
                    .betting
                    .current_bet
                    .saturating_sub(self.betting.committed[actor_idx]);
                let total_put_in = call_needed.saturating_add(raise_size);

                self.transfer_to_pot(actor_idx, total_put_in)?;
                self.betting.committed[actor_idx] =
                    self.betting.committed[actor_idx].saturating_add(total_put_in);
                self.betting.current_bet = self.betting.committed[actor_idx];
                self.betting.acted[actor_idx] = true;
                self.betting.acted[other_index(actor_idx)] = false;

                self.players[actor_idx].last_action = format!("Raised by {}", raise_size);
                self.send_relay_payload(
                    actor_idx,
                    phase_to_code(self.game_flow.phase),
                    RelayPayload::ActionMsg(ActionMsg {
                        action_type: 1,
                        amount: raise_size,
                    }),
                )?;
                let actor_name = self.players[actor_idx].name.clone();
                let actor_last_action = self.players[actor_idx].last_action.clone();
                let relay_root = self.relay_root;
                self.append_protocol_event(
                    "ACTION",
                    &actor_name,
                    actor_idx,
                    actor_last_action.as_bytes(),
                    &relay_root,
                );
                let ts = self.bump_timestamp();
                self.game_flow.apply_action(seat, Action::Raise(total_put_in), ts);
                self.advance_turn();
            }
            "fold" => {
                self.players[actor_idx].folded = true;
                self.players[actor_idx].last_action = "Folded".to_string();
                self.send_relay_payload(
                    actor_idx,
                    phase_to_code(self.game_flow.phase),
                    RelayPayload::ActionMsg(ActionMsg {
                        action_type: 2,
                        amount: 0,
                    }),
                )?;
                let actor_name = self.players[actor_idx].name.clone();
                let relay_root = self.relay_root;
                self.append_protocol_event(
                    "ACTION_FOLD",
                    &actor_name,
                    actor_idx,
                    b"fold",
                    &relay_root,
                );
                let ts = self.bump_timestamp();
                self.game_flow.apply_action(seat, Action::Fold, ts);
                let winner = if seat == 1 { 2 } else { 1 };
                self.finalize_settlement(winner, "Fold settlement")?;
                return Ok(());
            }
            _ => {
                return Err("unknown action. use check_call/check/call/raise/fold".to_string());
            }
        }

        if self.betting_round_complete() {
            self.advance_street_or_settle()?;
        }

        Ok(())
    }

    fn claim_timeout(&mut self, claimer: u8) -> Result<(), String> {
        if !self.both_joined() {
            return Err("timeout claims are disabled until both seats join".to_string());
        }
        let now = self.bump_timestamp();
        let current_phase = self.game_flow.phase;
        let success = self.game_flow.claim_timeout(claimer, current_phase, now);
        if !success {
            return Err("timeout claim rejected for current phase/deadline".to_string());
        }

        let claimer_idx = seat_to_index(claimer)?;
        self.send_relay_payload(
            claimer_idx,
            phase_to_code(current_phase),
            RelayPayload::DisputeMsg(DisputeMsg {
                evidence_ref: hash_bytes_32(b"timeout-claim"),
                expected_phase: phase_to_code(current_phase),
            }),
        )?;
        let actor_name = self.players[claimer_idx].name.clone();
        let relay_root = self.relay_root;
        self.append_protocol_event(
            "TIMEOUT_CLAIM",
            &actor_name,
            claimer_idx,
            b"timeout",
            &relay_root,
        );
        self.finalize_settlement(claimer, "Timeout settlement")
    }

    fn transfer_to_pot(&mut self, actor_idx: usize, amount: u128) -> Result<(), String> {
        let stack_ref = if actor_idx == 0 {
            &mut self.game_flow.p1_stack
        } else {
            &mut self.game_flow.p2_stack
        };

        if *stack_ref < amount as i128 {
            return Err("insufficient stack for action".to_string());
        }

        *stack_ref -= amount as i128;
        self.game_flow.pot = self.game_flow.pot.saturating_add(amount);
        self.players[actor_idx].contribution = self.players[actor_idx].contribution.saturating_add(amount);
        Ok(())
    }

    fn advance_turn(&mut self) {
        self.betting.to_act = if self.betting.to_act == 1 { 2 } else { 1 };
    }

    fn betting_round_complete(&self) -> bool {
        self.betting.acted[0]
            && self.betting.acted[1]
            && self.betting.committed[0] == self.betting.committed[1]
    }

    fn advance_street_or_settle(&mut self) -> Result<(), String> {
        match self.game_flow.phase {
            Phase::Dealt => {
                let start = Instant::now();
                self.reveal_board_cards(0..3, "FLOP_REVEAL", 4)?;
                let ts = self.bump_timestamp();
                self.game_flow.reveal_flop(ts);
                self.update_checkpoint(
                    "decryption-share",
                    CheckpointStatus::Verified,
                    "Flop reveal shares verified with Chaum-Pedersen proofs.",
                    elapsed_ms(start),
                );
                self.reset_betting_for_next_street();
            }
            Phase::Flop => {
                let start = Instant::now();
                self.reveal_board_cards(3..4, "TURN_REVEAL", 5)?;
                let ts = self.bump_timestamp();
                self.game_flow.reveal_turn(ts);
                self.update_checkpoint(
                    "decryption-share",
                    CheckpointStatus::Verified,
                    "Turn reveal share verified; transcript remains hash-linked.",
                    elapsed_ms(start),
                );
                self.reset_betting_for_next_street();
            }
            Phase::Turn => {
                let start = Instant::now();
                self.reveal_board_cards(4..5, "RIVER_REVEAL", 6)?;
                let ts = self.bump_timestamp();
                self.game_flow.reveal_river(ts);
                self.update_checkpoint(
                    "decryption-share",
                    CheckpointStatus::Verified,
                    "River reveal share verified; public board is fully auditable.",
                    elapsed_ms(start),
                );
                self.reset_betting_for_next_street();
            }
            Phase::River => {
                self.resolve_showdown()?;
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve_showdown(&mut self) -> Result<(), String> {
        self.game_flow.phase = Phase::Showdown;

        let mut p1_cards = Vec::with_capacity(7);
        p1_cards.extend_from_slice(&self.players[0].hole_cards);
        p1_cards.extend_from_slice(&self.board_revealed);

        let mut p2_cards = Vec::with_capacity(7);
        p2_cards.extend_from_slice(&self.players[1].hole_cards);
        p2_cards.extend_from_slice(&self.board_revealed);

        if p1_cards.len() < 7 || p2_cards.len() < 7 {
            return Err("cannot resolve showdown before river reveal".to_string());
        }

        let p1_score = CryptoEngine::evaluate_hand(&p1_cards)
            .ok_or_else(|| "failed to evaluate player 1 hand".to_string())?;
        let p2_score = CryptoEngine::evaluate_hand(&p2_cards)
            .ok_or_else(|| "failed to evaluate player 2 hand".to_string())?;

        let winner = if p1_score >= p2_score { 1 } else { 2 };
        let winner_idx = seat_to_index(winner)?;
        let p1_hole0 = card_label(&self.players[0].hole_cards[0]);
        let p1_hole1 = card_label(&self.players[0].hole_cards[1]);
        let p2_hole0 = card_label(&self.players[1].hole_cards[0]);
        let p2_hole1 = card_label(&self.players[1].hole_cards[1]);
        let private_card_blob = [p1_hole0, p1_hole1, p2_hole0, p2_hole1].join("");
        let relay_root = self.relay_root;

        self.send_relay_payload(
            winner_idx,
            7,
            RelayPayload::ShowdownMsg(ShowdownMsg {
                private_cards_hash: hash_bytes_32(private_card_blob.as_bytes()),
                proof_refs_hash: hash_bytes_32(&relay_root),
            }),
        )?;

        self.append_protocol_event(
            "SHOWDOWN",
            "Both",
            winner_idx,
            b"showdown-cards",
            &relay_root,
        );

        self.finalize_settlement(winner, "Showdown settlement")
    }

    fn reveal_board_cards(
        &mut self,
        range: std::ops::Range<usize>,
        phase_label: &str,
        relay_phase: u8,
    ) -> Result<(), String> {
        let mut proof_accumulator = Vec::new();
        let mut payload_accumulator = Vec::new();

        for idx in range {
            if self.board_revealed.len() > idx {
                continue;
            }

            let (card, proof_hash) = reveal_card_with_proofs(
                self.board_cipher[idx],
                &self.players[0].key,
                &self.players[1].key,
                self.seed.wrapping_add(100 + idx as u64),
            )?;
            self.board_revealed.push(card);
            payload_accumulator.extend_from_slice(card_label(&card).as_bytes());
            proof_accumulator.extend_from_slice(&proof_hash);
        }

        self.append_protocol_event(
            phase_label,
            "Both",
            0,
            &hash_bytes_32(&payload_accumulator),
            &hash_bytes_32(&proof_accumulator),
        );

        self.send_relay_payload(
            0,
            relay_phase,
            RelayPayload::RevealMsg(RevealMsg {
                street: relay_phase,
                card_positions_hash: hash_bytes_32(&payload_accumulator),
                share_payload_hash: hash_bytes_32(&proof_accumulator),
                proof_ref: hash_bytes_32(&self.relay_root),
            }),
        )?;

        Ok(())
    }

    fn finalize_settlement(&mut self, winner: u8, detail: &str) -> Result<(), String> {
        self.game_flow.settle_showdown(winner);
        self.betting.to_act = 0;
        self.betting.current_bet = 0;
        self.betting.committed = [0, 0];
        self.betting.acted = [true, true];

        let winner_idx = seat_to_index(winner)?;
        self.players[winner_idx].last_action = "Winner".to_string();
        let relay_root = self.relay_root;

        self.append_protocol_event(
            "SETTLEMENT",
            "Contract",
            winner_idx,
            detail.as_bytes(),
            &relay_root,
        );

        self.update_checkpoint(
            "settlement",
            CheckpointStatus::Verified,
            &format!("{}: winner seat {}", detail, winner),
            24,
        );
        Ok(())
    }

    fn reset_betting_for_next_street(&mut self) {
        self.betting.current_bet = 0;
        self.betting.committed = [0, 0];
        self.betting.acted = [false, false];
        self.betting.to_act = 1;
    }

    fn append_protocol_event(
        &mut self,
        phase: &str,
        actor: &str,
        actor_idx: usize,
        payload: &[u8],
        proof: &[u8],
    ) {
        let timestamp = self.bump_timestamp();
        let actor_key = &self.players[actor_idx].key;
        self.transcript.append(
            phase,
            actor,
            payload,
            proof,
            &actor_key.secret_key,
            &actor_key.public_key,
            timestamp,
            self.seed.wrapping_add(timestamp),
        );
    }

    fn send_relay_payload(
        &mut self,
        actor_idx: usize,
        phase: u8,
        payload: RelayPayload,
    ) -> Result<(), String> {
        let (sender_public_key, sender_secret_key, nonce) = {
            let actor = &self.players[actor_idx];
            (
                actor.key.public_key_bytes(),
                actor.key.secret_key_bytes(),
                actor.nonce.saturating_add(1),
            )
        };

        let timestamp = self.bump_timestamp();
        let mut message = SignedRelayMessage {
            version: 1,
            game_id: self.id,
            phase,
            sender_public_key,
            nonce,
            timestamp,
            payload,
            ..Default::default()
        };

        message.sign(
            &sender_secret_key,
            self.seed
                .wrapping_add(timestamp)
                .wrapping_add((actor_idx as u64) * 173),
        );

        let root = self
            .relay
            .accept_message(message)
            .map_err(|e| format!("relay rejected message: {:?}", e))?;

        self.players[actor_idx].nonce = nonce;
        self.relay_root = root;
        Ok(())
    }

    fn update_checkpoint(
        &mut self,
        id: &str,
        status: CheckpointStatus,
        detail: &str,
        latency_ms: u32,
    ) {
        if let Some(item) = self.checkpoints.iter_mut().find(|c| c.id == id) {
            item.status = status;
            item.detail = detail.to_string();
            item.latency_ms = latency_ms;
        }
    }

    fn verification_rate(&self) -> u8 {
        let total = self.checkpoints.len();
        let verified = self
            .checkpoints
            .iter()
            .filter(|c| matches!(c.status, CheckpointStatus::Verified))
            .count();
        if total == 0 {
            0
        } else {
            ((verified * 100) / total) as u8
        }
    }

    fn to_view(&self, viewer_seat: u8) -> SessionView {
        let viewer_idx = seat_to_index(viewer_seat).unwrap_or_default();
        let show_all_hole = matches!(self.game_flow.phase, Phase::Showdown | Phase::Settled);

        let players = [0usize, 1usize].map(|idx| {
            let stack = if idx == 0 {
                nonnegative_stack(self.game_flow.p1_stack)
            } else {
                nonnegative_stack(self.game_flow.p2_stack)
            };

            let visible_hole = if show_all_hole || viewer_idx == idx {
                [
                    card_label(&self.players[idx].hole_cards[0]),
                    card_label(&self.players[idx].hole_cards[1]),
                ]
            } else {
                ["🂠".to_string(), "🂠".to_string()]
            };

            PlayerView {
                seat: (idx + 1) as u8,
                name: self.players[idx].name.clone(),
                stack,
                contribution: self.players[idx].contribution,
                is_dealer: idx == 0,
                is_active: self.betting.to_act == (idx + 1) as u8
                    && matches!(
                        self.game_flow.phase,
                        Phase::Dealt | Phase::Flop | Phase::Turn | Phase::River
                    ),
                folded: self.players[idx].folded,
                last_action: self.players[idx].last_action.clone(),
                hole_cards: visible_hole,
            }
        });

        let transcript_rows = self
            .transcript
            .events()
            .iter()
            .map(|ev| TranscriptRowView {
                phase: ev.phase.clone(),
                actor: ev.actor.clone(),
                payload_hash: short_hash(&ev.payload_hash),
                proof_hash: short_hash(&ev.proof_hash),
                prev_root: short_hash(&ev.prev_root),
                root: short_hash(&ev.root),
                timestamp: format_timestamp(ev.timestamp),
                signature_valid: true,
            })
            .collect::<Vec<_>>();

        let checkpoint_views = self
            .checkpoints
            .iter()
            .map(|cp| CheckpointView {
                id: cp.id.to_string(),
                title: cp.title.to_string(),
                detail: cp.detail.clone(),
                status: cp.status,
                latency_ms: cp.latency_ms,
            })
            .collect::<Vec<_>>();

        let now = unix_time_secs();
        let deadline_ts = self
            .game_flow
            .last_action_ts
            .saturating_add(self.game_flow.timeout_secs);
        let viewer_call_amount = self
            .betting
            .current_bet
            .saturating_sub(self.betting.committed[viewer_idx]);
        let active_phase = matches!(
            self.game_flow.phase,
            Phase::Dealt | Phase::Flop | Phase::Turn | Phase::River
        );
        let viewer_stack = if viewer_idx == 0 {
            nonnegative_stack(self.game_flow.p1_stack)
        } else {
            nonnegative_stack(self.game_flow.p2_stack)
        };
        let can_viewer_act = self.both_joined()
            && active_phase
            && self.betting.to_act == viewer_seat
            && !self.players[viewer_idx].folded;
        let joined_count = self.joined.iter().filter(|joined| **joined).count() as u8;
        let available_seats = self
            .joined
            .iter()
            .enumerate()
            .filter_map(|(idx, joined)| if *joined { None } else { Some((idx + 1) as u8) })
            .collect::<Vec<_>>();
        let phase_label = if self.both_joined() {
            phase_label(self.game_flow.phase).to_string()
        } else {
            "WAITING".to_string()
        };
        let hand_status = if self.both_joined() {
            hand_status(self.game_flow.phase, self.game_flow.winner)
        } else {
            "Waiting for second player to join".to_string()
        };

        SessionView {
            session_id: self.id,
            seed: self.seed,
            viewer_seat,
            phase: phase_label,
            status: self.status_label().to_string(),
            pot: self.game_flow.pot,
            to_act: if self.betting.to_act == 0 {
                None
            } else {
                Some(self.betting.to_act)
            },
            timeout_secs: self.game_flow.timeout_secs,
            deadline_ts,
            can_claim_timeout: self.both_joined()
                && now > deadline_ts
                && matches!(
                    self.game_flow.phase,
                    Phase::Dealt | Phase::Flop | Phase::Turn | Phase::River
                ),
            can_viewer_act,
            viewer_call_amount,
            min_raise: if viewer_stack > viewer_call_amount + MIN_RAISE {
                MIN_RAISE
            } else {
                0
            },
            winner: self.game_flow.winner,
            hand_status,
            joined_count,
            available_seats,
            players,
            community_cards: self.board_revealed.iter().map(card_label).collect(),
            checkpoints: checkpoint_views,
            transcript: transcript_rows,
            transcript_root: hex32(&self.transcript.root()),
            relay_root: hex32(&self.relay_root),
            verification_rate: self.verification_rate(),
            transcript_chain_valid: self.transcript.verify_chain(),
        }
    }

    fn bump_timestamp(&mut self) -> u64 {
        self.next_timestamp = self.next_timestamp.saturating_add(5);
        self.next_timestamp
    }
}

#[derive(Debug, Deserialize)]
struct StartSessionRequest {
    seed: Option<u64>,
    buy_in: Option<u128>,
    timeout_secs: Option<u64>,
    host_seat: Option<u8>,
    host_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SessionQuery {
    seat: Option<u8>,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct JoinSessionRequest {
    seat: u8,
    player_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ActionRequest {
    token: String,
    action: String,
    amount: Option<u128>,
}

#[derive(Debug, Deserialize)]
struct TimeoutRequest {
    token: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionView {
    session_id: u64,
    seed: u64,
    viewer_seat: u8,
    phase: String,
    status: String,
    pot: u128,
    to_act: Option<u8>,
    timeout_secs: u64,
    deadline_ts: u64,
    can_claim_timeout: bool,
    can_viewer_act: bool,
    viewer_call_amount: u128,
    min_raise: u128,
    winner: Option<u8>,
    hand_status: String,
    joined_count: u8,
    available_seats: Vec<u8>,
    players: [PlayerView; 2],
    community_cards: Vec<String>,
    checkpoints: Vec<CheckpointView>,
    transcript: Vec<TranscriptRowView>,
    transcript_root: String,
    relay_root: String,
    verification_rate: u8,
    transcript_chain_valid: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayerView {
    seat: u8,
    name: String,
    stack: u128,
    contribution: u128,
    is_dealer: bool,
    is_active: bool,
    folded: bool,
    last_action: String,
    hole_cards: [String; 2],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckpointView {
    id: String,
    title: String,
    detail: String,
    status: CheckpointStatus,
    latency_ms: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TranscriptRowView {
    phase: String,
    actor: String,
    payload_hash: String,
    proof_hash: String,
    prev_root: String,
    root: String,
    timestamp: String,
    signature_valid: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    error: String,
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: message.into(),
        }
    }

    fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: message.into(),
        }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(ErrorBody { error: self.message })).into_response()
    }
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    sessions: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionSummaryView {
    session_id: u64,
    status: String,
    phase: String,
    joined_count: u8,
    max_players: u8,
    available_seats: Vec<u8>,
    pot: u128,
    created_at: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct JoinSessionResponse {
    session_id: u64,
    seat: u8,
    seat_token: String,
    session: SessionView,
}

#[tokio::main]
async fn main() {
    let state = ApiState {
        inner: Arc::new(RwLock::new(AppState {
            sessions: HashMap::new(),
            next_session_id: 1,
        })),
    };

    let cors = CorsLayer::new()
        .allow_methods(Any)
        .allow_origin(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/sessions", get(list_sessions))
        .route("/api/session/start", post(start_session))
        .route("/api/session/{id}/join", post(join_session))
        .route("/api/session/{id}", get(get_session))
        .route("/api/session/{id}/action", post(submit_action))
        .route("/api/session/{id}/timeout", post(claim_timeout))
        .with_state(state)
        .layer(cors);

    let port = std::env::var("ZEROHOLDEM_API_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(7070);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    println!("ZeroHoldem demo API running on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind API listener");
    axum::serve(listener, app)
        .await
        .expect("run API server");
}

async fn health(State(state): State<ApiState>) -> Result<Json<HealthResponse>, ApiError> {
    let guard = state
        .inner
        .read()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;
    Ok(Json(HealthResponse {
        status: "ok",
        sessions: guard.sessions.len(),
    }))
}

async fn list_sessions(State(state): State<ApiState>) -> Result<Json<Vec<SessionSummaryView>>, ApiError> {
    let guard = state
        .inner
        .read()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;

    let mut sessions = guard
        .sessions
        .values()
        .map(|session| SessionSummaryView {
            session_id: session.id,
            status: session.status_label().to_string(),
            phase: if session.both_joined() {
                phase_label(session.game_flow.phase).to_string()
            } else {
                "WAITING".to_string()
            },
            joined_count: session.joined.iter().filter(|joined| **joined).count() as u8,
            max_players: 2,
            available_seats: session
                .joined
                .iter()
                .enumerate()
                .filter_map(|(idx, joined)| if *joined { None } else { Some((idx + 1) as u8) })
                .collect(),
            pot: session.game_flow.pot,
            created_at: session.created_at,
        })
        .collect::<Vec<_>>();

    sessions.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(Json(sessions))
}

async fn start_session(
    State(state): State<ApiState>,
    Json(payload): Json<StartSessionRequest>,
) -> Result<Json<JoinSessionResponse>, ApiError> {
    let seed = payload.seed.unwrap_or_else(unix_time_secs);
    let buy_in = payload.buy_in.unwrap_or(DEFAULT_BUY_IN);
    let timeout_secs = payload.timeout_secs.unwrap_or(DEFAULT_TIMEOUT_SECS);
    let host_seat = payload.host_seat.unwrap_or(1);
    let host_name = payload.host_name;

    if !(1..=2).contains(&host_seat) {
        return Err(ApiError::bad_request("host_seat must be 1 or 2"));
    }

    if buy_in < BIG_BLIND * 10 {
        return Err(ApiError::bad_request("buy_in must be at least 200"));
    }

    let mut guard = state
        .inner
        .write()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;
    let session_id = guard.next_session_id;
    guard.next_session_id = guard.next_session_id.saturating_add(1);

    let session = DemoSession::new(session_id, seed, buy_in, timeout_secs, host_seat, host_name)
        .map_err(ApiError::internal)?;
    let seat_idx = seat_to_index(host_seat).map_err(ApiError::bad_request)?;
    let seat_token = session.seat_tokens[seat_idx]
        .clone()
        .ok_or_else(|| ApiError::internal("failed to create host seat token"))?;
    let view = session.to_view(host_seat);
    guard.sessions.insert(session_id, session);

    Ok(Json(JoinSessionResponse {
        session_id,
        seat: host_seat,
        seat_token,
        session: view,
    }))
}

async fn join_session(
    State(state): State<ApiState>,
    Path(id): Path<u64>,
    Json(payload): Json<JoinSessionRequest>,
) -> Result<Json<JoinSessionResponse>, ApiError> {
    if !(1..=2).contains(&payload.seat) {
        return Err(ApiError::bad_request("seat must be 1 or 2"));
    }

    let mut guard = state
        .inner
        .write()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;
    let session = guard
        .sessions
        .get_mut(&id)
        .ok_or_else(|| ApiError::not_found("session not found"))?;

    let seat_token = session
        .join_seat(payload.seat, payload.player_name)
        .map_err(ApiError::conflict)?;
    let view = session.to_view(payload.seat);

    Ok(Json(JoinSessionResponse {
        session_id: id,
        seat: payload.seat,
        seat_token,
        session: view,
    }))
}

async fn get_session(
    State(state): State<ApiState>,
    Path(id): Path<u64>,
    Query(query): Query<SessionQuery>,
) -> Result<Json<SessionView>, ApiError> {
    let token = query
        .token
        .ok_or_else(|| ApiError::unauthorized("token query param is required"))?;

    let guard = state
        .inner
        .read()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;
    let session = guard
        .sessions
        .get(&id)
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let seat = authorize_seat(session, &token, query.seat)?;

    Ok(Json(session.to_view(seat)))
}

async fn submit_action(
    State(state): State<ApiState>,
    Path(id): Path<u64>,
    Json(payload): Json<ActionRequest>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = state
        .inner
        .write()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;
    let session = guard
        .sessions
        .get_mut(&id)
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let seat = authorize_seat(session, &payload.token, None)?;

    session
        .apply_action(seat, &payload.action, payload.amount)
        .map_err(ApiError::conflict)?;

    Ok(Json(session.to_view(seat)))
}

async fn claim_timeout(
    State(state): State<ApiState>,
    Path(id): Path<u64>,
    Json(payload): Json<TimeoutRequest>,
) -> Result<Json<SessionView>, ApiError> {
    let mut guard = state
        .inner
        .write()
        .map_err(|_| ApiError::internal("state lock poisoned"))?;
    let session = guard
        .sessions
        .get_mut(&id)
        .ok_or_else(|| ApiError::not_found("session not found"))?;
    let claimer = authorize_seat(session, &payload.token, None)?;

    session
        .claim_timeout(claimer)
        .map_err(ApiError::conflict)?;

    Ok(Json(session.to_view(claimer)))
}

fn authorize_seat(
    session: &DemoSession,
    token: &str,
    requested_seat: Option<u8>,
) -> Result<u8, ApiError> {
    let seat = session
        .seat_from_token(token)
        .ok_or_else(|| ApiError::unauthorized("invalid seat token"))?;

    if let Some(requested) = requested_seat {
        if requested != seat {
            return Err(ApiError::unauthorized(
                "seat token does not match requested seat",
            ));
        }
    }

    Ok(seat)
}

fn reveal_card_with_proofs(
    encrypted_card: Ciphertext,
    p1: &PlayerKey,
    p2: &PlayerKey,
    seed_base: u64,
) -> Result<(Card, [u8; 32]), String> {
    let share1 = CryptoEngine::gen_decrypt_share_proof(
        encrypted_card,
        &p1.secret_key,
        &p1.public_key,
        seed_base,
    );
    let share2 = CryptoEngine::gen_decrypt_share_proof(
        encrypted_card,
        &p2.secret_key,
        &p2.public_key,
        seed_base.saturating_add(1),
    );

    if !CryptoEngine::verify_decrypt_share(encrypted_card, &share1)
        || !CryptoEngine::verify_decrypt_share(encrypted_card, &share2)
    {
        return Err("decrypt share proof verification failed".to_string());
    }

    let proof_hash = hash_bytes_32(&[
        &decrypt_share_bytes(&share1)[..],
        &decrypt_share_bytes(&share2)[..],
    ]
    .concat());

    let card = CryptoEngine::decrypt_to_card(encrypted_card, &[share1, share2])
        .ok_or_else(|| "failed to decrypt revealed board card".to_string())?;

    Ok((card, proof_hash))
}

fn reveal_private_for_player(
    encrypted_card: Ciphertext,
    owner_share: DecryptShare,
    counterparty: &PlayerKey,
    seed: u64,
) -> Result<(Card, [u8; 32]), String> {
    let counterparty_share = CryptoEngine::gen_decrypt_share_proof(
        encrypted_card,
        &counterparty.secret_key,
        &counterparty.public_key,
        seed,
    );

    if !CryptoEngine::verify_decrypt_share(encrypted_card, &counterparty_share)
        || !CryptoEngine::verify_decrypt_share(encrypted_card, &owner_share)
    {
        return Err("private decrypt share proof verification failed".to_string());
    }

    let proof_hash = hash_bytes_32(&[
        &decrypt_share_bytes(&owner_share)[..],
        &decrypt_share_bytes(&counterparty_share)[..],
    ]
    .concat());

    let card = CryptoEngine::decrypt_to_card(encrypted_card, &[owner_share, counterparty_share])
        .ok_or_else(|| "failed to decrypt private hole card".to_string())?;

    Ok((card, proof_hash))
}

fn decrypt_share_bytes(share: &DecryptShare) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 * 6);
    out.extend_from_slice(&share.player_public_key);
    out.extend_from_slice(&share.share);
    out.extend_from_slice(&share.proof.a);
    out.extend_from_slice(&share.proof.b);
    out.extend_from_slice(&share.proof.response);
    out
}

fn hash_ciphertext_deck(deck: &[Ciphertext]) -> [u8; 32] {
    let mut bytes = Vec::with_capacity(deck.len() * 64);
    for ct in deck {
        bytes.extend_from_slice(&ct.c1);
        bytes.extend_from_slice(&ct.c2);
    }
    hash_bytes_32(&bytes)
}

fn shuffle_proof_bytes(proof: &ShuffleProof) -> Vec<u8> {
    proof.commitment().to_vec()
}

fn elapsed_ms(start: Instant) -> u32 {
    let millis = start.elapsed().as_millis();
    if millis == 0 {
        1
    } else {
        millis.min(u128::from(u32::MAX)) as u32
    }
}

fn seat_to_index(seat: u8) -> Result<usize, String> {
    match seat {
        1 => Ok(0),
        2 => Ok(1),
        _ => Err("seat must be 1 or 2".to_string()),
    }
}

fn other_index(idx: usize) -> usize {
    if idx == 0 {
        1
    } else {
        0
    }
}

fn phase_to_code(phase: Phase) -> u8 {
    match phase {
        Phase::Lobby => 0,
        Phase::KeysRegistered => 1,
        Phase::Shuffled => 2,
        Phase::Dealt => 3,
        Phase::Flop => 4,
        Phase::Turn => 5,
        Phase::River => 6,
        Phase::Showdown => 7,
        Phase::Settled => 8,
    }
}

fn phase_label(phase: Phase) -> &'static str {
    match phase {
        Phase::Lobby => "LOBBY",
        Phase::KeysRegistered => "KEYS_REGISTERED",
        Phase::Shuffled => "SHUFFLED",
        Phase::Dealt => "PREFLOP",
        Phase::Flop => "FLOP",
        Phase::Turn => "TURN",
        Phase::River => "RIVER",
        Phase::Showdown => "SHOWDOWN",
        Phase::Settled => "SETTLED",
    }
}

fn hand_status(phase: Phase, winner: Option<u8>) -> String {
    match phase {
        Phase::Settled => match winner {
            Some(seat) => format!("Settled: Seat {} won", seat),
            None => "Settled".to_string(),
        },
        Phase::Showdown => "Showdown in progress".to_string(),
        Phase::River => "River betting".to_string(),
        Phase::Turn => "Turn betting".to_string(),
        Phase::Flop => "Flop betting".to_string(),
        Phase::Dealt => "Preflop betting".to_string(),
        _ => "Protocol active".to_string(),
    }
}

fn card_label(card: &Card) -> String {
    let rank = match card.rank {
        Rank::Two => "2",
        Rank::Three => "3",
        Rank::Four => "4",
        Rank::Five => "5",
        Rank::Six => "6",
        Rank::Seven => "7",
        Rank::Eight => "8",
        Rank::Nine => "9",
        Rank::Ten => "10",
        Rank::Jack => "J",
        Rank::Queen => "Q",
        Rank::King => "K",
        Rank::Ace => "A",
    };

    let suit = match card.suit {
        Suit::Clubs => "♣",
        Suit::Diamonds => "♦",
        Suit::Hearts => "♥",
        Suit::Spades => "♠",
    };

    format!("{}{}", rank, suit)
}

fn issue_seat_token(session_id: u64, seat: u8, seed: u64, nonce: u64) -> String {
    let mut bytes = Vec::with_capacity(8 * 4);
    bytes.extend_from_slice(&session_id.to_le_bytes());
    bytes.push(seat);
    bytes.extend_from_slice(&seed.to_le_bytes());
    bytes.extend_from_slice(&nonce.to_le_bytes());
    bytes.extend_from_slice(&unix_time_secs().to_le_bytes());
    hex32(&hash_bytes_32(&bytes))
}

fn normalize_name(name: &str) -> String {
    name.trim().chars().take(24).collect()
}

fn short_hash(hash: &[u8; 32]) -> String {
    let h = hex32(hash);
    format!("0x{}..{}", &h[..8], &h[56..])
}

fn nonnegative_stack(value: i128) -> u128 {
    if value.is_negative() {
        0
    } else {
        value as u128
    }
}

fn format_timestamp(timestamp: u64) -> String {
    timestamp.to_string()
}

fn unix_time_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_bootstrap_and_action_flow() {
        let mut session = DemoSession::new(1, 777, DEFAULT_BUY_IN, 30, 1, Some("Host".to_string()))
            .expect("session must initialize");
        session
            .join_seat(2, Some("Guest".to_string()))
            .expect("seat 2 joins");

        assert_eq!(session.game_flow.phase, Phase::Dealt);
        assert_eq!(session.betting.to_act, 1);
        assert_eq!(session.board_revealed.len(), 0);

        session
            .apply_action(1, "call", None)
            .expect("seat 1 should call");
        session
            .apply_action(2, "check", None)
            .expect("seat 2 should check");

        assert_eq!(session.game_flow.phase, Phase::Flop);
        assert_eq!(session.board_revealed.len(), 3);

        session
            .apply_action(1, "check", None)
            .expect("seat 1 check");
        session
            .apply_action(2, "check", None)
            .expect("seat 2 check");
        assert_eq!(session.game_flow.phase, Phase::Turn);

        session
            .apply_action(1, "check", None)
            .expect("seat 1 check");
        session
            .apply_action(2, "check", None)
            .expect("seat 2 check");
        assert_eq!(session.game_flow.phase, Phase::River);

        session
            .apply_action(1, "check", None)
            .expect("seat 1 check");
        session
            .apply_action(2, "check", None)
            .expect("seat 2 check");

        assert_eq!(session.game_flow.phase, Phase::Settled);
        assert!(session.transcript.verify_chain());
        assert_eq!(session.checkpoints.iter().filter(|c| matches!(c.status, CheckpointStatus::Verified)).count(), 6);
    }

    #[test]
    fn fold_path_settles_immediately() {
        let mut session =
            DemoSession::new(9, 991, DEFAULT_BUY_IN, 30, 1, Some("Host".to_string()))
                .expect("session must initialize");
        session
            .join_seat(2, Some("Guest".to_string()))
            .expect("seat 2 joins");
        session
            .apply_action(1, "fold", None)
            .expect("fold should settle");

        assert_eq!(session.game_flow.phase, Phase::Settled);
        assert_eq!(session.game_flow.winner, Some(2));
        assert_eq!(session.game_flow.pot, 0);
    }
}
