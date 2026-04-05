use crate::engine::CryptoEngine;
use crate::math::{hash_bytes_32, point_from_bytes, point_to_bytes, Point, ScalarField, SecureRng};
use crate::proofs::{sign_message, verify_signature, Signature};

#[derive(Debug, Clone)]
pub struct TranscriptEvent {
    pub phase: String,
    pub actor: String,
    pub payload_hash: [u8; 32],
    pub proof_hash: [u8; 32],
    pub prev_root: [u8; 32],
    pub root: [u8; 32],
    pub timestamp: u64,
    pub sig: Signature,
    pub actor_public_key: [u8; 32],
}

#[derive(Debug, Default, Clone)]
pub struct Transcript {
    root: [u8; 32],
    events: Vec<TranscriptEvent>,
}

impl Transcript {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn root(&self) -> [u8; 32] {
        self.root
    }

    pub fn events(&self) -> &[TranscriptEvent] {
        &self.events
    }

    #[allow(clippy::too_many_arguments)]
    pub fn append(
        &mut self,
        phase: &str,
        actor: &str,
        payload: &[u8],
        proof_blob: &[u8],
        actor_secret_key: &ScalarField,
        actor_public_key: &Point,
        timestamp: u64,
        rng_seed: u64,
    ) -> [u8; 32] {
        let payload_hash = hash_bytes_32(payload);
        let proof_hash = hash_bytes_32(proof_blob);

        let root = CryptoEngine::append_transcript_event(
            self.root,
            phase,
            actor,
            payload_hash,
            proof_hash,
            timestamp,
        );

        let sig_msg = Self::signature_message(
            phase,
            actor,
            payload_hash,
            proof_hash,
            self.root,
            root,
            timestamp,
        );

        let mut rng = SecureRng::from_seed(rng_seed);
        let sig = sign_message(actor_secret_key, actor_public_key, &sig_msg, &mut rng);

        let event = TranscriptEvent {
            phase: phase.to_string(),
            actor: actor.to_string(),
            payload_hash,
            proof_hash,
            prev_root: self.root,
            root,
            timestamp,
            sig,
            actor_public_key: point_to_bytes(actor_public_key),
        };

        self.root = root;
        self.events.push(event);
        root
    }

    fn signature_message(
        phase: &str,
        actor: &str,
        payload_hash: [u8; 32],
        proof_hash: [u8; 32],
        prev_root: [u8; 32],
        root: [u8; 32],
        timestamp: u64,
    ) -> Vec<u8> {
        let mut msg = Vec::with_capacity(phase.len() + actor.len() + 32 * 4 + 32);
        msg.extend_from_slice(&(phase.len() as u64).to_le_bytes());
        msg.extend_from_slice(phase.as_bytes());
        msg.extend_from_slice(&(actor.len() as u64).to_le_bytes());
        msg.extend_from_slice(actor.as_bytes());
        msg.extend_from_slice(&payload_hash);
        msg.extend_from_slice(&proof_hash);
        msg.extend_from_slice(&prev_root);
        msg.extend_from_slice(&root);
        msg.extend_from_slice(&timestamp.to_le_bytes());
        msg
    }

    pub fn verify_chain(&self) -> bool {
        let mut prev_root = [0u8; 32];
        for ev in &self.events {
            if ev.prev_root != prev_root {
                return false;
            }

            let recomputed = CryptoEngine::append_transcript_event(
                prev_root,
                &ev.phase,
                &ev.actor,
                ev.payload_hash,
                ev.proof_hash,
                ev.timestamp,
            );
            if recomputed != ev.root {
                return false;
            }

            let Some(actor_public_key) = point_from_bytes(&ev.actor_public_key) else {
                return false;
            };

            let msg = Self::signature_message(
                &ev.phase,
                &ev.actor,
                ev.payload_hash,
                ev.proof_hash,
                ev.prev_root,
                ev.root,
                ev.timestamp,
            );
            if !verify_signature(&actor_public_key, &msg, &ev.sig) {
                return false;
            }

            prev_root = ev.root;
        }

        prev_root == self.root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::CryptoEngine;

    #[test]
    fn transcript_chain_verifies() {
        let (p1, _) = CryptoEngine::setup_keys(700);
        let mut transcript = Transcript::new();

        transcript.append(
            "key_registration",
            "player1",
            b"pk1",
            b"schnorr_proof",
            &p1.secret_key,
            &p1.public_key,
            1_000,
            701,
        );

        transcript.append(
            "shuffle",
            "player1",
            b"deck_commitment",
            b"shuffle_proof",
            &p1.secret_key,
            &p1.public_key,
            1_100,
            702,
        );

        assert!(transcript.verify_chain());
    }

    #[test]
    fn transcript_detects_tamper() {
        let (p1, _) = CryptoEngine::setup_keys(710);
        let mut transcript = Transcript::new();

        transcript.append(
            "reveal",
            "player1",
            b"card_data",
            b"cp_proof",
            &p1.secret_key,
            &p1.public_key,
            2_000,
            711,
        );

        assert!(transcript.verify_chain());

        let first = transcript.events.get_mut(0).expect("event exists");
        first.payload_hash[0] ^= 1;
        assert!(!transcript.verify_chain());
    }
}
