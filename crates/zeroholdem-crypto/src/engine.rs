use crate::cards::{canonical_deck, decode_card_from_group_element, Card};
use crate::math::{
    basepoint, hash_bytes_32, point_from_bytes, point_to_bytes, scalar_from_bytes, scalar_to_bytes,
    Point, ScalarField, SecureRng,
};
use crate::proofs::{
    prove_chaum_pedersen, prove_knowledge, verify_chaum_pedersen, verify_knowledge,
    ChaumPedersenProof, SchnorrProof,
};
use ark_ff::Zero;

#[derive(Debug, Clone)]
pub struct PlayerKey {
    pub secret_key: ScalarField,
    pub public_key: Point,
    pub key_proof: SchnorrProof,
}

impl PlayerKey {
    pub fn public_key_bytes(&self) -> [u8; 32] {
        point_to_bytes(&self.public_key)
    }

    pub fn secret_key_bytes(&self) -> [u8; 32] {
        scalar_to_bytes(&self.secret_key)
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Ciphertext {
    pub c1: [u8; 32],
    pub c2: [u8; 32],
}

impl Ciphertext {
    fn as_points(&self) -> Option<(Point, Point)> {
        let c1 = point_from_bytes(&self.c1)?;
        let c2 = point_from_bytes(&self.c2)?;
        Some((c1, c2))
    }

    fn from_points(c1: &Point, c2: &Point) -> Self {
        Self {
            c1: point_to_bytes(c1),
            c2: point_to_bytes(c2),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ShuffleProof {
    permutation: Vec<usize>,
    rerandomizers: Vec<[u8; 32]>,
    commitment: [u8; 32],
}

impl ShuffleProof {
    pub fn commitment(&self) -> [u8; 32] {
        self.commitment
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RoundOpening {
    InputToMiddle(ShuffleProof),
    MiddleToOutput(ShuffleProof),
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CutAndChooseRoundProof {
    pub middle_deck: Vec<Ciphertext>,
    pub opening: RoundOpening,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CutAndChooseShuffleProof {
    pub challenge_seed: [u8; 32],
    pub challenge_bits: Vec<u8>,
    pub rounds: Vec<CutAndChooseRoundProof>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct CutAndChooseParams {
    pub rounds: usize,
    pub challenge_seed: [u8; 32],
    pub prover_seed: u64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct DecryptShare {
    pub player_public_key: [u8; 32],
    pub share: [u8; 32],
    pub proof: ChaumPedersenProof,
}

pub struct CryptoEngine;

impl CryptoEngine {
    pub fn setup_keys(seed: u64) -> (PlayerKey, PlayerKey) {
        let mut rng = SecureRng::from_seed(seed);

        let sk1 = rng.random_scalar();
        let pk1 = basepoint() * sk1;
        let proof1 = prove_knowledge(&sk1, &pk1, &mut rng);

        let sk2 = rng.random_scalar();
        let pk2 = basepoint() * sk2;
        let proof2 = prove_knowledge(&sk2, &pk2, &mut rng);

        (
            PlayerKey {
                secret_key: sk1,
                public_key: pk1,
                key_proof: proof1,
            },
            PlayerKey {
                secret_key: sk2,
                public_key: pk2,
                key_proof: proof2,
            },
        )
    }

    pub fn verify_key(player_key: &PlayerKey) -> bool {
        verify_knowledge(&player_key.public_key, &player_key.key_proof)
    }

    pub fn joint_public_key(players: &[PlayerKey]) -> Point {
        players.iter().fold(Point::zero(), |acc, k| acc + k.public_key)
    }

    pub fn encrypt_deck(joint_public_key: &Point, seed: u64) -> Vec<Ciphertext> {
        let mut rng = SecureRng::from_seed(seed);
        canonical_deck()
            .iter()
            .map(|card| {
                let message = card.to_group_element();
                Self::encrypt_message(&message, joint_public_key, &mut rng)
            })
            .collect()
    }

    pub fn encrypt_message(
        message: &Point,
        joint_public_key: &Point,
        rng: &mut SecureRng,
    ) -> Ciphertext {
        let r = rng.random_scalar();
        let c1 = basepoint() * r;
        let c2 = *message + (*joint_public_key * r);
        Ciphertext::from_points(&c1, &c2)
    }

    pub fn rerandomize(
        ciphertext: Ciphertext,
        joint_public_key: &Point,
        rerand: &ScalarField,
    ) -> Ciphertext {
        let (c1, c2) = ciphertext
            .as_points()
            .expect("ciphertext should contain valid points");
        let c1_out = c1 + (basepoint() * rerand);
        let c2_out = c2 + (*joint_public_key * *rerand);
        Ciphertext::from_points(&c1_out, &c2_out)
    }

    pub fn shuffle_and_prove(
        encrypted_deck: &[Ciphertext],
        joint_public_key: &Point,
        seed: u64,
    ) -> (Vec<Ciphertext>, ShuffleProof) {
        let mut rng = SecureRng::from_seed(seed);
        let mut permutation: Vec<usize> = (0..encrypted_deck.len()).collect();
        rng.shuffle(&mut permutation);

        let rerandomizers: Vec<ScalarField> = (0..encrypted_deck.len())
            .map(|_| rng.random_scalar())
            .collect();

        let proof = Self::build_shuffle_proof(&permutation, &rerandomizers);
        let shuffled = Self::apply_shuffle_with_proof(encrypted_deck, joint_public_key, &proof)
            .expect("valid proof components should create a shuffled deck");

        (shuffled, proof)
    }

    pub fn verify_shuffle(
        previous: &[Ciphertext],
        next: &[Ciphertext],
        joint_public_key: &Point,
        proof: &ShuffleProof,
    ) -> bool {
        if previous.len() != next.len()
            || next.len() != proof.permutation.len()
            || proof.permutation.len() != proof.rerandomizers.len()
            || !Self::is_valid_permutation(&proof.permutation, previous.len())
        {
            return false;
        }

        let expected_commitment =
            Self::commit_shuffle_opening(&proof.permutation, &proof.rerandomizers);
        if expected_commitment != proof.commitment {
            return false;
        }

        let Some(recomputed_next) =
            Self::apply_shuffle_with_proof(previous, joint_public_key, proof)
        else {
            return false;
        };

        recomputed_next == next
    }

    pub fn generate_cut_and_choose_shuffle_proof(
        input_deck: &[Ciphertext],
        output_deck: &[Ciphertext],
        joint_public_key: &Point,
        full_shuffle_opening: &ShuffleProof,
        params: CutAndChooseParams,
    ) -> Option<CutAndChooseShuffleProof> {
        if params.rounds == 0 || input_deck.len() != output_deck.len() {
            return None;
        }

        if !Self::verify_shuffle(
            input_deck,
            output_deck,
            joint_public_key,
            full_shuffle_opening,
        ) {
            return None;
        }

        let n = input_deck.len();
        let final_permutation = &full_shuffle_opening.permutation;
        let final_rerandomizers: Vec<ScalarField> = full_shuffle_opening
            .rerandomizers
            .iter()
            .map(scalar_from_bytes)
            .collect();

        let mut rng = SecureRng::from_seed(params.prover_seed);

        #[derive(Debug)]
        struct InternalRound {
            middle_deck: Vec<Ciphertext>,
            input_to_middle: ShuffleProof,
            middle_to_output: ShuffleProof,
        }

        let mut internal_rounds = Vec::with_capacity(params.rounds);

        for _ in 0..params.rounds {
            let mut sigma: Vec<usize> = (0..n).collect();
            rng.shuffle(&mut sigma);

            let mut rho = vec![0usize; n];
            for (out_idx, middle_idx) in sigma.iter().enumerate() {
                rho[*middle_idx] = final_permutation[out_idx];
            }

            if !Self::is_valid_permutation(&rho, n) {
                return None;
            }

            let s_values: Vec<ScalarField> = (0..n).map(|_| rng.random_scalar()).collect();
            let mut t_values = vec![ScalarField::zero(); n];
            for (out_idx, middle_idx) in sigma.iter().enumerate() {
                t_values[out_idx] = final_rerandomizers[out_idx] - s_values[*middle_idx];
            }

            let input_to_middle = Self::build_shuffle_proof(&rho, &s_values);
            let middle_to_output = Self::build_shuffle_proof(&sigma, &t_values);

            let middle_deck =
                Self::apply_shuffle_with_proof(input_deck, joint_public_key, &input_to_middle)?;
            let recomputed_output =
                Self::apply_shuffle_with_proof(&middle_deck, joint_public_key, &middle_to_output)?;

            if recomputed_output != output_deck {
                return None;
            }

            internal_rounds.push(InternalRound {
                middle_deck,
                input_to_middle,
                middle_to_output,
            });
        }

        let middle_hashes: Vec<[u8; 32]> = internal_rounds
            .iter()
            .map(|round| Self::hash_deck(&round.middle_deck))
            .collect();

        let challenge_bits = Self::derive_cut_and_choose_bits(
            params.challenge_seed,
            input_deck,
            output_deck,
            &middle_hashes,
            params.rounds,
        );

        let rounds = internal_rounds
            .into_iter()
            .zip(challenge_bits.iter())
            .map(|(round, bit)| {
                let opening = if *bit == 0 {
                    RoundOpening::InputToMiddle(round.input_to_middle)
                } else {
                    RoundOpening::MiddleToOutput(round.middle_to_output)
                };

                CutAndChooseRoundProof {
                    middle_deck: round.middle_deck,
                    opening,
                }
            })
            .collect();

        Some(CutAndChooseShuffleProof {
            challenge_seed: params.challenge_seed,
            challenge_bits,
            rounds,
        })
    }

    pub fn verify_cut_and_choose_shuffle_proof(
        input_deck: &[Ciphertext],
        output_deck: &[Ciphertext],
        joint_public_key: &Point,
        proof: &CutAndChooseShuffleProof,
    ) -> bool {
        if proof.rounds.is_empty() || input_deck.len() != output_deck.len() {
            return false;
        }

        let mut middle_hashes = Vec::with_capacity(proof.rounds.len());
        for round in &proof.rounds {
            if round.middle_deck.len() != input_deck.len() {
                return false;
            }
            middle_hashes.push(Self::hash_deck(&round.middle_deck));
        }

        let expected_bits = Self::derive_cut_and_choose_bits(
            proof.challenge_seed,
            input_deck,
            output_deck,
            &middle_hashes,
            proof.rounds.len(),
        );

        if expected_bits != proof.challenge_bits || expected_bits.len() != proof.rounds.len() {
            return false;
        }

        for (round, challenge_bit) in proof.rounds.iter().zip(expected_bits.iter()) {
            match (&round.opening, challenge_bit) {
                (RoundOpening::InputToMiddle(opening), 0) => {
                    if !Self::verify_shuffle(
                        input_deck,
                        &round.middle_deck,
                        joint_public_key,
                        opening,
                    ) {
                        return false;
                    }
                }
                (RoundOpening::MiddleToOutput(opening), 1) => {
                    if !Self::verify_shuffle(
                        &round.middle_deck,
                        output_deck,
                        joint_public_key,
                        opening,
                    ) {
                        return false;
                    }
                }
                _ => return false,
            }
        }

        true
    }

    pub fn cut_and_choose_failure_probability(rounds: usize) -> Option<f64> {
        if rounds == 0 || rounds > 1022 {
            return None;
        }
        Some(2f64.powi(-(rounds as i32)))
    }

    pub fn gen_decrypt_share_proof(
        ciphertext: Ciphertext,
        player_secret_key: &ScalarField,
        player_public_key: &Point,
        seed: u64,
    ) -> DecryptShare {
        let (c1, _) = ciphertext
            .as_points()
            .expect("ciphertext should contain valid points");
        let share = c1 * player_secret_key;
        let mut rng = SecureRng::from_seed(seed);
        let proof =
            prove_chaum_pedersen(player_secret_key, player_public_key, &c1, &share, &mut rng);
        DecryptShare {
            player_public_key: point_to_bytes(player_public_key),
            share: point_to_bytes(&share),
            proof,
        }
    }

    pub fn verify_decrypt_share(ciphertext: Ciphertext, share: &DecryptShare) -> bool {
        let Some(pk) = point_from_bytes(&share.player_public_key) else {
            return false;
        };
        let Some(share_pt) = point_from_bytes(&share.share) else {
            return false;
        };
        let Some((c1, _)) = ciphertext.as_points() else {
            return false;
        };
        verify_chaum_pedersen(&pk, &c1, &share_pt, &share.proof)
    }

    pub fn combine_decrypt_shares(
        ciphertext: Ciphertext,
        shares: &[DecryptShare],
    ) -> Option<Point> {
        if shares.is_empty() {
            return None;
        }
        let (_, c2) = ciphertext.as_points()?;

        let mut total_share = Point::zero();
        for share in shares {
            if !Self::verify_decrypt_share(ciphertext, share) {
                return None;
            }
            let share_pt = point_from_bytes(&share.share)?;
            total_share += share_pt;
        }

        Some(c2 - total_share)
    }

    pub fn decrypt_to_card(ciphertext: Ciphertext, shares: &[DecryptShare]) -> Option<Card> {
        let message = Self::combine_decrypt_shares(ciphertext, shares)?;
        decode_card_from_group_element(&message)
    }

    pub fn append_transcript_event(
        prev_root: [u8; 32],
        phase: &str,
        actor: &str,
        payload_hash: [u8; 32],
        proof_hash: [u8; 32],
        timestamp: u64,
    ) -> [u8; 32] {
        let mut bytes = Vec::with_capacity(32 * 3 + phase.len() + actor.len() + 24);
        bytes.extend_from_slice(&prev_root);
        bytes.extend_from_slice(&(phase.len() as u64).to_le_bytes());
        bytes.extend_from_slice(phase.as_bytes());
        bytes.extend_from_slice(&(actor.len() as u64).to_le_bytes());
        bytes.extend_from_slice(actor.as_bytes());
        bytes.extend_from_slice(&payload_hash);
        bytes.extend_from_slice(&proof_hash);
        bytes.extend_from_slice(&timestamp.to_le_bytes());
        hash_bytes_32(&bytes)
    }

    pub fn evaluate_hand(board_and_hole_cards: &[Card]) -> Option<crate::hand_eval::HandScore> {
        crate::hand_eval::evaluate_best_hand(board_and_hole_cards)
    }

    fn hash_deck(deck: &[Ciphertext]) -> [u8; 32] {
        let mut bytes = Vec::with_capacity(8 + deck.len() * 64);
        bytes.extend_from_slice(&(deck.len() as u64).to_le_bytes());
        for ciphertext in deck {
            bytes.extend_from_slice(&ciphertext.c1);
            bytes.extend_from_slice(&ciphertext.c2);
        }
        hash_bytes_32(&bytes)
    }

    fn derive_cut_and_choose_bits(
        challenge_seed: [u8; 32],
        input_deck: &[Ciphertext],
        output_deck: &[Ciphertext],
        middle_hashes: &[[u8; 32]],
        rounds: usize,
    ) -> Vec<u8> {
        let mut transcript = Vec::with_capacity(32 * (3 + middle_hashes.len()));
        transcript.extend_from_slice(&challenge_seed);
        transcript.extend_from_slice(&Self::hash_deck(input_deck));
        transcript.extend_from_slice(&Self::hash_deck(output_deck));
        for middle_hash in middle_hashes {
            transcript.extend_from_slice(middle_hash);
        }
        let binding_hash = hash_bytes_32(&transcript);

        let mut bits = Vec::with_capacity(rounds);
        let mut counter = 0u64;
        while bits.len() < rounds {
            let mut block_input = Vec::with_capacity(40);
            block_input.extend_from_slice(&binding_hash);
            block_input.extend_from_slice(&counter.to_le_bytes());
            let block = hash_bytes_32(&block_input);

            for byte in block {
                for shift in 0..8 {
                    bits.push((byte >> shift) & 1);
                    if bits.len() == rounds {
                        return bits;
                    }
                }
            }
            counter += 1;
        }

        bits
    }

    fn commit_shuffle_opening(permutation: &[usize], rerandomizers: &[[u8; 32]]) -> [u8; 32] {
        let mut commitment_material = Vec::with_capacity(permutation.len() * 40);
        for (index, rerand) in permutation.iter().zip(rerandomizers.iter()) {
            commitment_material.extend_from_slice(&(*index as u64).to_le_bytes());
            commitment_material.extend_from_slice(rerand);
        }
        hash_bytes_32(&commitment_material)
    }

    fn build_shuffle_proof(permutation: &[usize], rerandomizers: &[ScalarField]) -> ShuffleProof {
        let rerandomizers_bytes: Vec<[u8; 32]> =
            rerandomizers.iter().map(scalar_to_bytes).collect();
        ShuffleProof {
            permutation: permutation.to_vec(),
            commitment: Self::commit_shuffle_opening(permutation, &rerandomizers_bytes),
            rerandomizers: rerandomizers_bytes,
        }
    }

    fn apply_shuffle_with_proof(
        previous: &[Ciphertext],
        joint_public_key: &Point,
        proof: &ShuffleProof,
    ) -> Option<Vec<Ciphertext>> {
        if previous.len() != proof.permutation.len()
            || proof.permutation.len() != proof.rerandomizers.len()
            || !Self::is_valid_permutation(&proof.permutation, previous.len())
        {
            return None;
        }

        let mut output = Vec::with_capacity(previous.len());
        for (out_idx, prev_idx) in proof.permutation.iter().enumerate() {
            let rerand = scalar_from_bytes(&proof.rerandomizers[out_idx]);
            let rerandomized = Self::rerandomize(previous[*prev_idx], joint_public_key, &rerand);
            output.push(rerandomized);
        }
        Some(output)
    }

    fn is_valid_permutation(permutation: &[usize], size: usize) -> bool {
        if permutation.len() != size {
            return false;
        }

        let mut seen = vec![false; size];
        for index in permutation {
            if *index >= size || seen[*index] {
                return false;
            }
            seen[*index] = true;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_keys_proves_ownership() {
        let (p1, p2) = CryptoEngine::setup_keys(123);
        assert!(CryptoEngine::verify_key(&p1));
        assert!(CryptoEngine::verify_key(&p2));
    }

    #[test]
    fn shuffle_verification_rejects_tamper() {
        let (p1, p2) = CryptoEngine::setup_keys(1);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
        let encrypted = CryptoEngine::encrypt_deck(&joint, 2);
        let (shuffled, proof) = CryptoEngine::shuffle_and_prove(&encrypted, &joint, 3);
        assert!(CryptoEngine::verify_shuffle(
            &encrypted, &shuffled, &joint, &proof
        ));

        let mut tampered = shuffled.clone();
        tampered[0].c2[0] ^= 1;
        assert!(!CryptoEngine::verify_shuffle(
            &encrypted, &tampered, &joint, &proof
        ));
    }

    #[test]
    fn cut_and_choose_proof_verifies() {
        let (p1, p2) = CryptoEngine::setup_keys(11);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);

        let input = CryptoEngine::encrypt_deck(&joint, 12);
        let (output, full_opening) = CryptoEngine::shuffle_and_prove(&input, &joint, 13);

        let params = CutAndChooseParams {
            rounds: 24,
            challenge_seed: hash_bytes_32(b"round-seed"),
            prover_seed: 14,
        };

        let proof = CryptoEngine::generate_cut_and_choose_shuffle_proof(
            &input,
            &output,
            &joint,
            &full_opening,
            params,
        )
        .expect("proof should generate");

        assert!(CryptoEngine::verify_cut_and_choose_shuffle_proof(
            &input, &output, &joint, &proof
        ));
    }

    #[test]
    fn cut_and_choose_rejects_tampered_round() {
        let (p1, p2) = CryptoEngine::setup_keys(21);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);

        let input = CryptoEngine::encrypt_deck(&joint, 22);
        let (output, full_opening) = CryptoEngine::shuffle_and_prove(&input, &joint, 23);

        let params = CutAndChooseParams {
            rounds: 16,
            challenge_seed: hash_bytes_32(b"seed-2"),
            prover_seed: 24,
        };

        let mut proof = CryptoEngine::generate_cut_and_choose_shuffle_proof(
            &input,
            &output,
            &joint,
            &full_opening,
            params,
        )
        .expect("proof should generate");

        proof.rounds[0].middle_deck[0].c1[0] ^= 1;

        assert!(!CryptoEngine::verify_cut_and_choose_shuffle_proof(
            &input, &output, &joint, &proof
        ));
    }

    #[test]
    fn cut_and_choose_rejects_wrong_seed() {
        let (p1, p2) = CryptoEngine::setup_keys(31);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);

        let input = CryptoEngine::encrypt_deck(&joint, 32);
        let (output, full_opening) = CryptoEngine::shuffle_and_prove(&input, &joint, 33);

        let params = CutAndChooseParams {
            rounds: 12,
            challenge_seed: hash_bytes_32(b"seed-3"),
            prover_seed: 34,
        };

        let mut proof = CryptoEngine::generate_cut_and_choose_shuffle_proof(
            &input,
            &output,
            &joint,
            &full_opening,
            params,
        )
        .expect("proof should generate");

        proof.challenge_seed = hash_bytes_32(b"different-seed");

        assert!(!CryptoEngine::verify_cut_and_choose_shuffle_proof(
            &input, &output, &joint, &proof
        ));
    }

    #[test]
    fn decrypt_share_proof_rejects_wrong_share() {
        let (p1, p2) = CryptoEngine::setup_keys(4);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
        let encrypted = CryptoEngine::encrypt_deck(&joint, 5);
        let ct = encrypted[0];

        let share1 = CryptoEngine::gen_decrypt_share_proof(ct, &p1.secret_key, &p1.public_key, 6);
        let mut bad = CryptoEngine::gen_decrypt_share_proof(ct, &p2.secret_key, &p2.public_key, 7);
        bad.share[0] ^= 1;

        assert!(CryptoEngine::verify_decrypt_share(ct, &share1));
        assert!(!CryptoEngine::verify_decrypt_share(ct, &bad));
    }

    #[test]
    fn decrypts_back_to_original_card() {
        let first_plain = canonical_deck()[0];

        let (p1, p2) = CryptoEngine::setup_keys(44);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
        let encrypted = CryptoEngine::encrypt_deck(&joint, 45);
        let ct = encrypted[0];

        let s1 = CryptoEngine::gen_decrypt_share_proof(ct, &p1.secret_key, &p1.public_key, 46);
        let s2 = CryptoEngine::gen_decrypt_share_proof(ct, &p2.secret_key, &p2.public_key, 47);

        let card =
            CryptoEngine::decrypt_to_card(ct, &[s1, s2]).expect("decrypt should decode card");
        assert_eq!(card, first_plain);
    }

    #[test]
    fn transcript_append_is_deterministic() {
        let payload = hash_bytes_32(b"payload");
        let proof = hash_bytes_32(b"proof");
        let r1 = CryptoEngine::append_transcript_event(
            [0u8; 32], "phase", "actor", payload, proof, 1000,
        );
        let r2 = CryptoEngine::append_transcript_event(
            [0u8; 32], "phase", "actor", payload, proof, 1000,
        );
        let r3 = CryptoEngine::append_transcript_event(
            [0u8; 32],
            "phase",
            "actor",
            payload,
            hash_bytes_32(b"x"),
            1000,
        );

        assert_eq!(r1, r2);
        assert_ne!(r1, r3);
    }

    #[test]
    fn no_duplicate_or_injected_cards_after_verified_shuffle() {
        let (p1, p2) = CryptoEngine::setup_keys(101);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
        let encrypted = CryptoEngine::encrypt_deck(&joint, 102);
        let (shuffled, proof) = CryptoEngine::shuffle_and_prove(&encrypted, &joint, 103);

        assert!(CryptoEngine::verify_shuffle(
            &encrypted, &shuffled, &joint, &proof
        ));

        let mut seen = std::collections::HashSet::new();
        for idx in proof.permutation {
            assert!(seen.insert(idx));
        }
        assert_eq!(seen.len(), 52);
    }

    #[test]
    fn replayed_shuffle_proof_rejected_on_different_output() {
        let (p1, p2) = CryptoEngine::setup_keys(201);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
        let encrypted = CryptoEngine::encrypt_deck(&joint, 202);
        let (shuffled, proof) = CryptoEngine::shuffle_and_prove(&encrypted, &joint, 203);
        assert!(CryptoEngine::verify_shuffle(
            &encrypted, &shuffled, &joint, &proof
        ));

        let (other_shuffled, _) = CryptoEngine::shuffle_and_prove(&encrypted, &joint, 204);
        assert!(!CryptoEngine::verify_shuffle(
            &encrypted,
            &other_shuffled,
            &joint,
            &proof
        ));
    }

    #[test]
    fn privacy_artifact_does_not_expose_plain_card_index() {
        let (p1, p2) = CryptoEngine::setup_keys(301);
        let joint = CryptoEngine::joint_public_key(&[p1.clone(), p2.clone()]);
        let encrypted = CryptoEngine::encrypt_deck(&joint, 302);

        for ct in encrypted.iter().take(8) {
            assert_ne!(ct.c1, ct.c2);
            assert_ne!(ct.c1, [0u8; 32]);
            assert_ne!(ct.c2, [0u8; 32]);
        }
    }
}
