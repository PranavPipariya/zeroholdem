use std::collections::{HashMap, HashSet};

use zeroholdem_crypto::engine::CryptoEngine;
use zeroholdem_crypto::math::hash_bytes_32;

use crate::protocol::SignedRelayMessage;

#[derive(Debug, Clone, Default)]
pub struct RelayGameState {
    pub transcript_root: [u8; 32],
    pub last_phase: u8,
    pub messages: Vec<SignedRelayMessage>,
}

#[derive(Debug, Default)]
pub struct RelayService {
    games: HashMap<u64, RelayGameState>,
    seen_nonces: HashSet<(u64, [u8; 32], u64)>, // (game_id, sender_pk, nonce)
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RelayError {
    InvalidSignature,
    Replay,
    PhaseRegression,
}

impl RelayService {
    pub fn accept_message(&mut self, msg: SignedRelayMessage) -> Result<[u8; 32], RelayError> {
        if !msg.verify() {
            return Err(RelayError::InvalidSignature);
        }

        let nonce_key = (msg.game_id, msg.sender_public_key, msg.nonce);
        if self.seen_nonces.contains(&nonce_key) {
            return Err(RelayError::Replay);
        }

        let game = self.games.entry(msg.game_id).or_default();
        if msg.phase < game.last_phase {
            return Err(RelayError::PhaseRegression);
        }

        let payload_hash = msg.payload_hash();
        let mut sig_blob = [0u8; 64];
        sig_blob[..32].copy_from_slice(&msg.sig.r);
        sig_blob[32..].copy_from_slice(&msg.sig.s);
        let proof_hash = hash_bytes_32(&sig_blob);

        let phase = format!("phase:{}", msg.phase);
        let actor = format!("pk:{}", hex::encode(msg.sender_public_key));
        let next_root = CryptoEngine::append_transcript_event(
            game.transcript_root,
            &phase,
            &actor,
            payload_hash,
            proof_hash,
            msg.timestamp,
        );

        game.transcript_root = next_root;
        game.last_phase = msg.phase;
        game.messages.push(msg);
        self.seen_nonces.insert(nonce_key);

        Ok(next_root)
    }

    pub fn game_state(&self, game_id: u64) -> Option<&RelayGameState> {
        self.games.get(&game_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ActionMsg, RelayPayload, SignedRelayMessage};
    use zeroholdem_crypto::engine::CryptoEngine;

    #[test]
    fn accepts_signed_message_and_advances_transcript() {
        let (p1, _) = CryptoEngine::setup_keys(900);

        let mut msg = SignedRelayMessage {
            version: 1,
            game_id: 7,
            phase: 3,
            sender_public_key: p1.public_key_bytes(),
            nonce: 1,
            timestamp: 10_000,
            payload: RelayPayload::ActionMsg(ActionMsg {
                action_type: 1,
                amount: 50,
            }),
            ..Default::default()
        };
        msg.sign(&p1.secret_key_bytes(), 901);

        let mut relay = RelayService::default();
        let root = relay
            .accept_message(msg)
            .expect("message should be accepted");
        assert_ne!(root, [0u8; 32]);

        let state = relay.game_state(7).expect("state exists");
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.transcript_root, root);
    }

    #[test]
    fn rejects_replay_nonce() {
        let (p1, _) = CryptoEngine::setup_keys(910);
        let mut relay = RelayService::default();

        let base = SignedRelayMessage {
            version: 1,
            game_id: 7,
            phase: 3,
            sender_public_key: p1.public_key_bytes(),
            nonce: 42,
            timestamp: 10_001,
            payload: RelayPayload::ActionMsg(ActionMsg {
                action_type: 0,
                amount: 0,
            }),
            ..Default::default()
        };

        let mut msg1 = base.clone();
        msg1.sign(&p1.secret_key_bytes(), 911);
        relay.accept_message(msg1).expect("first accepted");

        let mut msg2 = base;
        msg2.sign(&p1.secret_key_bytes(), 912);
        let err = relay
            .accept_message(msg2)
            .expect_err("replay must be rejected");
        assert_eq!(err, RelayError::Replay);
    }

    #[test]
    fn rejects_tampered_signature() {
        let (p1, _) = CryptoEngine::setup_keys(920);
        let mut relay = RelayService::default();

        let mut msg = SignedRelayMessage {
            version: 1,
            game_id: 8,
            phase: 1,
            sender_public_key: p1.public_key_bytes(),
            nonce: 1,
            timestamp: 10_002,
            payload: RelayPayload::ActionMsg(ActionMsg {
                action_type: 2,
                amount: 100,
            }),
            ..Default::default()
        };

        msg.sign(&p1.secret_key_bytes(), 921);
        if let RelayPayload::ActionMsg(v) = &mut msg.payload {
            v.amount = 101;
        }

        let err = relay
            .accept_message(msg)
            .expect_err("invalid sig must be rejected");
        assert_eq!(err, RelayError::InvalidSignature);
    }
}
