use zeroholdem_crypto::engine::CryptoEngine;
use zeroholdem_crypto::math::hash_bytes_32;
use zeroholdem_relay::protocol::{ActionMsg, KeyMsg, RelayPayload, ShuffleMsg, SignedRelayMessage};
use zeroholdem_relay::relay::RelayService;

fn main() {
    let (p1, p2) = CryptoEngine::setup_keys(8000);
    let mut relay = RelayService::default();

    let mut key_msg_1 = SignedRelayMessage {
        version: 1,
        game_id: 99,
        phase: 1,
        sender_public_key: p1.public_key_bytes(),
        nonce: 1,
        timestamp: 1,
        payload: RelayPayload::KeyMsg(KeyMsg {
            pubkey_commitment: p1.public_key_bytes(),
            proof_commitment: p1.key_proof.commitment,
        }),
        ..Default::default()
    };
    key_msg_1.sign(&p1.secret_key_bytes(), 8001);
    relay.accept_message(key_msg_1).expect("key msg 1 accepted");

    let mut key_msg_2 = SignedRelayMessage {
        version: 1,
        game_id: 99,
        phase: 1,
        sender_public_key: p2.public_key_bytes(),
        nonce: 1,
        timestamp: 2,
        payload: RelayPayload::KeyMsg(KeyMsg {
            pubkey_commitment: p2.public_key_bytes(),
            proof_commitment: p2.key_proof.commitment,
        }),
        ..Default::default()
    };
    key_msg_2.sign(&p2.secret_key_bytes(), 8002);
    relay.accept_message(key_msg_2).expect("key msg 2 accepted");

    let mut shuffle_msg = SignedRelayMessage {
        version: 1,
        game_id: 99,
        phase: 3,
        sender_public_key: p1.public_key_bytes(),
        nonce: 2,
        timestamp: 3,
        payload: RelayPayload::ShuffleMsg(ShuffleMsg {
            stage: 1,
            deck_commitment: hash_bytes_32(b"deck-commitment-1"),
            proof_ref: hash_bytes_32(b"proof-ref-1"),
        }),
        ..Default::default()
    };
    shuffle_msg.sign(&p1.secret_key_bytes(), 8003);
    relay.accept_message(shuffle_msg).expect("shuffle accepted");

    let mut action_msg = SignedRelayMessage {
        version: 1,
        game_id: 99,
        phase: 6,
        sender_public_key: p2.public_key_bytes(),
        nonce: 2,
        timestamp: 4,
        payload: RelayPayload::ActionMsg(ActionMsg {
            action_type: 1,
            amount: 200,
        }),
        ..Default::default()
    };
    action_msg.sign(&p2.secret_key_bytes(), 8004);
    let root = relay.accept_message(action_msg).expect("action accepted");

    let state = relay.game_state(99).expect("state exists");
    println!("Messages accepted: {}", state.messages.len());
    println!("Transcript root: {}", hex::encode(root));
}
