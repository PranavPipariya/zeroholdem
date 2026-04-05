use zeroholdem_crypto::math::{hash_bytes_32, point_from_bytes, scalar_from_bytes, SecureRng};
use zeroholdem_crypto::proofs::{sign_message, verify_signature, Signature};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KeyMsg {
    pub pubkey_commitment: [u8; 32],
    pub proof_commitment: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShuffleMsg {
    pub stage: u8,
    pub deck_commitment: [u8; 32],
    pub proof_ref: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PrivateShareMsg {
    pub seat: u8,
    pub encrypted_share_blob_hash: [u8; 32],
    pub cp_proof_ref: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RevealMsg {
    pub street: u8,
    pub card_positions_hash: [u8; 32],
    pub share_payload_hash: [u8; 32],
    pub proof_ref: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ActionMsg {
    pub action_type: u8,
    pub amount: u128,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShowdownMsg {
    pub private_cards_hash: [u8; 32],
    pub proof_refs_hash: [u8; 32],
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisputeMsg {
    pub evidence_ref: [u8; 32],
    pub expected_phase: u8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RelayPayload {
    KeyMsg(KeyMsg),
    ShuffleMsg(ShuffleMsg),
    PrivateShareMsg(PrivateShareMsg),
    RevealMsg(RevealMsg),
    ActionMsg(ActionMsg),
    ShowdownMsg(ShowdownMsg),
    DisputeMsg(DisputeMsg),
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SignedRelayMessage {
    pub version: u16,
    pub game_id: u64,
    pub phase: u8,
    pub sender_public_key: [u8; 32],
    pub nonce: u64,
    pub timestamp: u64,
    pub payload: RelayPayload,
    pub sig: Signature,
}

impl SignedRelayMessage {
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload_hash = self.payload_hash();

        let mut out = Vec::with_capacity(2 + 8 + 1 + 32 + 8 + 8 + 32);
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&self.game_id.to_le_bytes());
        out.push(self.phase);
        out.extend_from_slice(&self.sender_public_key);
        out.extend_from_slice(&self.nonce.to_le_bytes());
        out.extend_from_slice(&self.timestamp.to_le_bytes());
        out.extend_from_slice(&payload_hash);
        out
    }

    fn payload_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match &self.payload {
            RelayPayload::KeyMsg(v) => {
                out.push(1);
                out.extend_from_slice(&v.pubkey_commitment);
                out.extend_from_slice(&v.proof_commitment);
            }
            RelayPayload::ShuffleMsg(v) => {
                out.push(2);
                out.push(v.stage);
                out.extend_from_slice(&v.deck_commitment);
                out.extend_from_slice(&v.proof_ref);
            }
            RelayPayload::PrivateShareMsg(v) => {
                out.push(3);
                out.push(v.seat);
                out.extend_from_slice(&v.encrypted_share_blob_hash);
                out.extend_from_slice(&v.cp_proof_ref);
            }
            RelayPayload::RevealMsg(v) => {
                out.push(4);
                out.push(v.street);
                out.extend_from_slice(&v.card_positions_hash);
                out.extend_from_slice(&v.share_payload_hash);
                out.extend_from_slice(&v.proof_ref);
            }
            RelayPayload::ActionMsg(v) => {
                out.push(5);
                out.push(v.action_type);
                out.extend_from_slice(&v.amount.to_le_bytes());
            }
            RelayPayload::ShowdownMsg(v) => {
                out.push(6);
                out.extend_from_slice(&v.private_cards_hash);
                out.extend_from_slice(&v.proof_refs_hash);
            }
            RelayPayload::DisputeMsg(v) => {
                out.push(7);
                out.extend_from_slice(&v.evidence_ref);
                out.push(v.expected_phase);
            }
        }
        out
    }

    pub fn payload_hash(&self) -> [u8; 32] {
        hash_bytes_32(&self.payload_bytes())
    }

    pub fn sign(&mut self, sender_secret_key: &[u8; 32], seed: u64) {
        let secret_key = scalar_from_bytes(sender_secret_key);
        let public_key = point_from_bytes(&self.sender_public_key)
            .expect("sender_public_key must be a valid compressed BabyJubJub point");

        let mut rng = SecureRng::from_seed(seed);
        self.sig = sign_message(&secret_key, &public_key, &self.signing_bytes(), &mut rng);
    }

    pub fn verify(&self) -> bool {
        let Some(public_key) = point_from_bytes(&self.sender_public_key) else {
            return false;
        };
        verify_signature(&public_key, &self.signing_bytes(), &self.sig)
    }
}

impl Default for SignedRelayMessage {
    fn default() -> Self {
        Self {
            version: 1,
            game_id: 0,
            phase: 0,
            sender_public_key: [0u8; 32],
            nonce: 0,
            timestamp: 0,
            payload: RelayPayload::ActionMsg(ActionMsg {
                action_type: 0,
                amount: 0,
            }),
            sig: Signature {
                r: [0u8; 32],
                s: [0u8; 32],
            },
        }
    }
}
