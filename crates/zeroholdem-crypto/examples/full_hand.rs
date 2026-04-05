use zeroholdem_crypto::cards::Card;
use zeroholdem_crypto::engine::{
    Ciphertext, CryptoEngine, CutAndChooseParams, DecryptShare, PlayerKey,
};
use zeroholdem_crypto::math::{hash_bytes_32, hex32};
use zeroholdem_crypto::transcript::Transcript;

fn reveal_card_with_proofs(
    encrypted_card: Ciphertext,
    p1: &PlayerKey,
    p2: &PlayerKey,
    seed_base: u64,
) -> Card {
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
        seed_base + 1,
    );

    assert!(CryptoEngine::verify_decrypt_share(encrypted_card, &share1));
    assert!(CryptoEngine::verify_decrypt_share(encrypted_card, &share2));

    CryptoEngine::decrypt_to_card(encrypted_card, &[share1, share2]).expect("card should decrypt")
}

fn reveal_private_for_player(
    encrypted_card: Ciphertext,
    owner_share: DecryptShare,
    counterparty: &PlayerKey,
    seed: u64,
) -> Card {
    let counterparty_share = CryptoEngine::gen_decrypt_share_proof(
        encrypted_card,
        &counterparty.secret_key,
        &counterparty.public_key,
        seed,
    );
    assert!(CryptoEngine::verify_decrypt_share(
        encrypted_card,
        &counterparty_share
    ));

    CryptoEngine::decrypt_to_card(encrypted_card, &[owner_share, counterparty_share])
        .expect("private card should decrypt")
}

fn main() {
    println!("== ZeroHoldem Full Hand Demo ==");

    let (p1, p2) = CryptoEngine::setup_keys(42);
    assert!(CryptoEngine::verify_key(&p1));
    assert!(CryptoEngine::verify_key(&p2));
    println!("Key ownership proofs: verified");

    let joint_pk = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
    let deck_enc = CryptoEngine::encrypt_deck(&joint_pk, 43);

    let (deck_after_p1, proof1) = CryptoEngine::shuffle_and_prove(&deck_enc, &joint_pk, 44);
    assert!(CryptoEngine::verify_shuffle(
        &deck_enc,
        &deck_after_p1,
        &joint_pk,
        &proof1
    ));
    println!("Shuffle stage 1: verified");

    let (deck_after_p2, proof2) = CryptoEngine::shuffle_and_prove(&deck_after_p1, &joint_pk, 45);
    assert!(CryptoEngine::verify_shuffle(
        &deck_after_p1,
        &deck_after_p2,
        &joint_pk,
        &proof2
    ));
    println!("Shuffle stage 2: verified");

    let cc_params = CutAndChooseParams {
        rounds: 32,
        challenge_seed: hash_bytes_32(b"zeroholdem.verifier.challenge.seed"),
        prover_seed: 4600,
    };
    let cc_proof = CryptoEngine::generate_cut_and_choose_shuffle_proof(
        &deck_after_p1,
        &deck_after_p2,
        &joint_pk,
        &proof2,
        cc_params,
    )
    .expect("cut-and-choose proof generation should succeed");
    assert!(CryptoEngine::verify_cut_and_choose_shuffle_proof(
        &deck_after_p1,
        &deck_after_p2,
        &joint_pk,
        &cc_proof,
    ));
    let fail_prob =
        CryptoEngine::cut_and_choose_failure_probability(cc_params.rounds).unwrap_or(0.0);
    println!(
        "Cut-and-choose shuffle proof: {} rounds verified (cheat bound ~= {:.3e})",
        cc_params.rounds, fail_prob
    );

    let mut transcript = Transcript::new();
    transcript.append(
        "shuffle_stage_1",
        "player1",
        &proof1.commitment(),
        &proof1.commitment(),
        &p1.secret_key,
        &p1.public_key,
        1_000,
        46,
    );
    transcript.append(
        "shuffle_stage_2",
        "player2",
        &proof2.commitment(),
        &proof2.commitment(),
        &p2.secret_key,
        &p2.public_key,
        1_100,
        47,
    );

    let p1_hole_ct = [deck_after_p2[0], deck_after_p2[1]];
    let p2_hole_ct = [deck_after_p2[2], deck_after_p2[3]];
    let board_ct = [
        deck_after_p2[4],
        deck_after_p2[5],
        deck_after_p2[6],
        deck_after_p2[7],
        deck_after_p2[8],
    ];

    let p1_share_h0 =
        CryptoEngine::gen_decrypt_share_proof(p1_hole_ct[0], &p1.secret_key, &p1.public_key, 50);
    let p1_share_h1 =
        CryptoEngine::gen_decrypt_share_proof(p1_hole_ct[1], &p1.secret_key, &p1.public_key, 51);
    let p2_share_h0 =
        CryptoEngine::gen_decrypt_share_proof(p2_hole_ct[0], &p2.secret_key, &p2.public_key, 52);
    let p2_share_h1 =
        CryptoEngine::gen_decrypt_share_proof(p2_hole_ct[1], &p2.secret_key, &p2.public_key, 53);

    let p1_card_1 = reveal_private_for_player(p1_hole_ct[0], p1_share_h0, &p2, 54);
    let p1_card_2 = reveal_private_for_player(p1_hole_ct[1], p1_share_h1, &p2, 55);
    let p2_card_1 = reveal_private_for_player(p2_hole_ct[0], p2_share_h0, &p1, 56);
    let p2_card_2 = reveal_private_for_player(p2_hole_ct[1], p2_share_h1, &p1, 57);

    println!("Private hole cards revealed to owners with valid proofs.");

    let board = [
        reveal_card_with_proofs(board_ct[0], &p1, &p2, 60),
        reveal_card_with_proofs(board_ct[1], &p1, &p2, 62),
        reveal_card_with_proofs(board_ct[2], &p1, &p2, 64),
        reveal_card_with_proofs(board_ct[3], &p1, &p2, 66),
        reveal_card_with_proofs(board_ct[4], &p1, &p2, 68),
    ];

    println!(
        "Board revealed: {:?} {:?} {:?} {:?} {:?}",
        board[0], board[1], board[2], board[3], board[4]
    );

    let p1_cards = vec![
        p1_card_1, p1_card_2, board[0], board[1], board[2], board[3], board[4],
    ];
    let p2_cards = vec![
        p2_card_1, p2_card_2, board[0], board[1], board[2], board[3], board[4],
    ];

    let p1_score = CryptoEngine::evaluate_hand(&p1_cards).expect("score available");
    let p2_score = CryptoEngine::evaluate_hand(&p2_cards).expect("score available");

    let winner = if p1_score > p2_score {
        "Player 1"
    } else if p2_score > p1_score {
        "Player 2"
    } else {
        "Split Pot"
    };

    transcript.append(
        "showdown",
        "both",
        b"showdown_cards",
        b"decryption_proofs",
        &p1.secret_key,
        &p1.public_key,
        1_300,
        70,
    );

    println!("Winner: {}", winner);
    println!("Transcript root: {}", hex32(&transcript.root()));
    println!("Transcript valid: {}", transcript.verify_chain());
}
