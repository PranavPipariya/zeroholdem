#[starknet::interface]
pub trait IZeroHoldem<TContractState> {
    fn set_verifier(ref self: TContractState, verifier: starknet::ContractAddress);
    fn set_escrow_token(ref self: TContractState, token: starknet::ContractAddress);
    fn create_lobby(
        ref self: TContractState,
        game_id: u64,
        buy_in: u128,
        small_blind: u128,
        big_blind: u128,
        action_timeout_secs: u64,
    );
    fn join_lobby(ref self: TContractState, game_id: u64);
    fn post_buyin(ref self: TContractState, game_id: u64, amount: u128);
    fn register_pubkey(
        ref self: TContractState,
        game_id: u64,
        pubkey: felt252,
        key_proof_commitment: felt252,
        key_proof_bytes: Span<felt252>,
    );
    fn submit_shuffle_commitment(
        ref self: TContractState,
        game_id: u64,
        stage: u8,
        deck_commitment: felt252,
        proof_ref: felt252,
        proof_bytes: Span<felt252>,
    );
    fn submit_reveal_proof(
        ref self: TContractState,
        game_id: u64,
        street: u8,
        card_positions_hash: felt252,
        share_payload_hash: felt252,
        cp_proof_ref: felt252,
        proof_bytes: Span<felt252>,
    );
    fn submit_action(
        ref self: TContractState,
        game_id: u64,
        action_type: u8,
        amount: u128,
    );
    fn fold(ref self: TContractState, game_id: u64);
    fn submit_showdown(
        ref self: TContractState,
        game_id: u64,
        private_cards_hash: felt252,
        proof_refs_hash: felt252,
    );
    fn submit_showdown_cards(
        ref self: TContractState,
        game_id: u64,
        hole_card_0: u8,
        hole_card_1: u8,
        board_0: u8,
        board_1: u8,
        board_2: u8,
        board_3: u8,
        board_4: u8,
        cp_proof_ref: felt252,
        proof_bytes: Span<felt252>,
    );
    fn claim_timeout(ref self: TContractState, game_id: u64, expected_phase: u8);
    fn resolve_dispute(
        ref self: TContractState,
        game_id: u64,
        evidence_ref: felt252,
        ruling: u8,
    );
    fn settle(
        ref self: TContractState,
        game_id: u64,
        winner: starknet::ContractAddress,
        payout_p1: u128,
        payout_p2: u128,
    );
    fn get_transcript_root(self: @TContractState, game_id: u64) -> felt252;
}

#[starknet::interface]
pub trait IRevealProofVerifier<TContractState> {
    fn verify_key_ownership(
        self: @TContractState,
        game_id: u64,
        player: starknet::ContractAddress,
        pubkey: felt252,
        key_proof_commitment: felt252,
        key_proof_bytes: Span<felt252>,
    ) -> bool;
    fn verify_shuffle_proof(
        self: @TContractState,
        game_id: u64,
        stage: u8,
        deck_commitment: felt252,
        proof_ref: felt252,
        proof_bytes: Span<felt252>,
    ) -> bool;
    fn verify_reveal_proof(
        self: @TContractState,
        game_id: u64,
        street: u8,
        share_payload_hash: felt252,
        cp_proof_ref: felt252,
        proof_bytes: Span<felt252>,
    ) -> bool;
}

#[starknet::interface]
pub trait IERC20<TContractState> {
    fn transfer(ref self: TContractState, recipient: starknet::ContractAddress, amount: u256)
        -> bool;
    fn transfer_from(
        ref self: TContractState,
        sender: starknet::ContractAddress,
        recipient: starknet::ContractAddress,
        amount: u256,
    ) -> bool;
}

#[starknet::contract]
mod ZeroHoldem {
    use super::{
        IERC20Dispatcher, IERC20DispatcherTrait, IRevealProofVerifierDispatcher,
        IRevealProofVerifierDispatcherTrait,
    };
    use core::array::ArrayTrait;
    use core::poseidon::poseidon_hash_span;
    use core::traits::TryInto;
    use starknet::ContractAddress;
    use starknet::get_block_timestamp;
    use starknet::get_caller_address;
    use starknet::get_contract_address;
    use starknet::storage::{Map, StoragePointerReadAccess, StoragePointerWriteAccess};

    #[derive(Copy, Drop, Serde, starknet::Store)]
    pub struct GameState {
        pub player1: ContractAddress,
        pub player2: ContractAddress,
        pub buy_in: u128,
        pub small_blind: u128,
        pub big_blind: u128,
        pub pot: u128,
        pub phase: u8,
        pub last_action_ts: u64,
        pub action_timeout_secs: u64,
        pub settled: bool,
        pub winner: ContractAddress,
    }

    #[storage]
    struct Storage {
        owner: ContractAddress,
        verifier_contract: ContractAddress,
        escrow_token: ContractAddress,
        games: Map<u64, GameState>,
        deposited: Map<(u64, ContractAddress), u128>,
        registered_key: Map<(u64, ContractAddress), felt252>,
        key_proof_commitment: Map<(u64, ContractAddress), felt252>,
        shuffle_commitment: Map<(u64, u8), felt252>,
        shuffle_proof_ref: Map<(u64, u8), felt252>,
        reveal_payload_hash: Map<(u64, u8), felt252>,
        reveal_proof_ref: Map<(u64, u8), felt252>,
        showdown_submitted: Map<(u64, ContractAddress), u8>,
        showdown_hole_card: Map<(u64, ContractAddress, u8), u8>,
        showdown_board_card: Map<(u64, u8), u8>,
        showdown_board_hash: Map<u64, felt252>,
        transcript_root: Map<u64, felt252>,
        dispute_ref: Map<u64, felt252>,
        action_nonce: Map<u64, u64>,
    }

    #[event]
    #[derive(Drop, starknet::Event)]
    enum Event {
        VerifierUpdated: VerifierUpdated,
        EscrowTokenUpdated: EscrowTokenUpdated,
        LobbyCreated: LobbyCreated,
        LobbyJoined: LobbyJoined,
        BuyinPosted: BuyinPosted,
        KeyRegistered: KeyRegistered,
        ShuffleCommitted: ShuffleCommitted,
        RevealSubmitted: RevealSubmitted,
        ActionSubmitted: ActionSubmitted,
        PlayerFolded: PlayerFolded,
        ShowdownSubmitted: ShowdownSubmitted,
        ShowdownCardsSubmitted: ShowdownCardsSubmitted,
        TimeoutClaimed: TimeoutClaimed,
        DisputeResolved: DisputeResolved,
        Settled: Settled,
    }

    #[derive(Drop, starknet::Event)]
    struct VerifierUpdated {
        verifier: ContractAddress,
    }

    #[derive(Drop, starknet::Event)]
    struct EscrowTokenUpdated {
        token: ContractAddress,
    }

    #[derive(Drop, starknet::Event)]
    struct LobbyCreated {
        game_id: u64,
        player1: ContractAddress,
        buy_in: u128,
    }

    #[derive(Drop, starknet::Event)]
    struct LobbyJoined {
        game_id: u64,
        player2: ContractAddress,
    }

    #[derive(Drop, starknet::Event)]
    struct BuyinPosted {
        game_id: u64,
        player: ContractAddress,
        amount: u128,
    }

    #[derive(Drop, starknet::Event)]
    struct KeyRegistered {
        game_id: u64,
        player: ContractAddress,
        pubkey: felt252,
    }

    #[derive(Drop, starknet::Event)]
    struct ShuffleCommitted {
        game_id: u64,
        stage: u8,
        deck_commitment: felt252,
        proof_ref: felt252,
    }

    #[derive(Drop, starknet::Event)]
    struct RevealSubmitted {
        game_id: u64,
        street: u8,
        payload_hash: felt252,
        proof_ref: felt252,
    }

    #[derive(Drop, starknet::Event)]
    struct ActionSubmitted {
        game_id: u64,
        player: ContractAddress,
        action_type: u8,
        amount: u128,
    }

    #[derive(Drop, starknet::Event)]
    struct PlayerFolded {
        game_id: u64,
        folder: ContractAddress,
    }

    #[derive(Drop, starknet::Event)]
    struct ShowdownSubmitted {
        game_id: u64,
        private_cards_hash: felt252,
    }

    #[derive(Drop, starknet::Event)]
    struct ShowdownCardsSubmitted {
        game_id: u64,
        player: ContractAddress,
        board_hash: felt252,
        cp_proof_ref: felt252,
    }

    #[derive(Drop, starknet::Event)]
    struct TimeoutClaimed {
        game_id: u64,
        claimer: ContractAddress,
        expected_phase: u8,
    }

    #[derive(Drop, starknet::Event)]
    struct DisputeResolved {
        game_id: u64,
        evidence_ref: felt252,
        ruling: u8,
    }

    #[derive(Drop, starknet::Event)]
    struct Settled {
        game_id: u64,
        winner: ContractAddress,
        payout_p1: u128,
        payout_p2: u128,
    }

    const PHASE_CREATED: u8 = 1;
    const PHASE_JOINED: u8 = 2;
    const PHASE_KEYS_REGISTERED: u8 = 3;
    const PHASE_SHUFFLED: u8 = 4;
    const PHASE_DEALT: u8 = 5;
    const PHASE_FLOP: u8 = 6;
    const PHASE_TURN: u8 = 7;
    const PHASE_RIVER: u8 = 8;
    const PHASE_SHOWDOWN: u8 = 9;
    const PHASE_SETTLED: u8 = 10;

    fn zero_address() -> ContractAddress {
        0.try_into().unwrap()
    }

    fn u128_to_u256(value: u128) -> u256 {
        u256 { low: value, high: 0 }
    }

    fn append_transcript(
        ref self: ContractState, game_id: u64, a: felt252, b: felt252, c: felt252, d: felt252,
    ) {
        let prev = self.transcript_root.read(game_id);
        let mut chain = array![];
        chain.append(prev);
        chain.append(a);
        chain.append(b);
        chain.append(c);
        chain.append(d);
        let next = poseidon_hash_span(chain.span());
        self.transcript_root.write(game_id, next);
    }

    fn assert_player(game: GameState, caller: ContractAddress) {
        assert(caller == game.player1 || caller == game.player2, 'NOT_PLAYER');
    }

    fn assert_owner(self: @ContractState, caller: ContractAddress) {
        let owner = self.owner.read();
        assert(caller == owner, 'ONLY_OWNER');
    }

    fn require_verifier(self: @ContractState) -> ContractAddress {
        let verifier = self.verifier_contract.read();
        assert(verifier != zero_address(), 'VERIFIER_UNSET');
        verifier
    }

    fn require_token(self: @ContractState) -> ContractAddress {
        let token = self.escrow_token.read();
        assert(token != zero_address(), 'TOKEN_UNSET');
        token
    }

    fn other_player(game: GameState, caller: ContractAddress) -> ContractAddress {
        if caller == game.player1 {
            game.player2
        } else {
            game.player1
        }
    }

    fn assert_card_valid(card: u8) {
        assert(card < 52_u8, 'BAD_CARD');
    }

    fn assert_unique_showdown_cards(
        hole_0: u8,
        hole_1: u8,
        board_0: u8,
        board_1: u8,
        board_2: u8,
        board_3: u8,
        board_4: u8,
    ) {
        assert_card_valid(hole_0);
        assert_card_valid(hole_1);
        assert_card_valid(board_0);
        assert_card_valid(board_1);
        assert_card_valid(board_2);
        assert_card_valid(board_3);
        assert_card_valid(board_4);

        assert(hole_0 != hole_1, 'DUP_CARD');

        assert(board_0 != board_1, 'DUP_BOARD');
        assert(board_0 != board_2, 'DUP_BOARD');
        assert(board_0 != board_3, 'DUP_BOARD');
        assert(board_0 != board_4, 'DUP_BOARD');
        assert(board_1 != board_2, 'DUP_BOARD');
        assert(board_1 != board_3, 'DUP_BOARD');
        assert(board_1 != board_4, 'DUP_BOARD');
        assert(board_2 != board_3, 'DUP_BOARD');
        assert(board_2 != board_4, 'DUP_BOARD');
        assert(board_3 != board_4, 'DUP_BOARD');

        assert(hole_0 != board_0, 'DUP_CARD');
        assert(hole_0 != board_1, 'DUP_CARD');
        assert(hole_0 != board_2, 'DUP_CARD');
        assert(hole_0 != board_3, 'DUP_CARD');
        assert(hole_0 != board_4, 'DUP_CARD');

        assert(hole_1 != board_0, 'DUP_CARD');
        assert(hole_1 != board_1, 'DUP_CARD');
        assert(hole_1 != board_2, 'DUP_CARD');
        assert(hole_1 != board_3, 'DUP_CARD');
        assert(hole_1 != board_4, 'DUP_CARD');
    }

    fn board_hash(board_0: u8, board_1: u8, board_2: u8, board_3: u8, board_4: u8) -> felt252 {
        let mut values = array![];
        values.append(board_0.into());
        values.append(board_1.into());
        values.append(board_2.into());
        values.append(board_3.into());
        values.append(board_4.into());
        poseidon_hash_span(values.span())
    }

    fn showdown_payload_hash(hole_0: u8, hole_1: u8, board_digest: felt252) -> felt252 {
        let mut values = array![];
        values.append(hole_0.into());
        values.append(hole_1.into());
        values.append(board_digest);
        poseidon_hash_span(values.span())
    }

    fn card_rank(card: u8) -> u8 {
        let offset = card % 13_u8;
        offset + 2_u8
    }

    fn card_suit(card: u8) -> u8 {
        card / 13_u8
    }

    fn swap_desc(a: u8, b: u8) -> (u8, u8) {
        if a < b {
            (b, a)
        } else {
            (a, b)
        }
    }

    fn sort5_desc(mut a: u8, mut b: u8, mut c: u8, mut d: u8, mut e: u8) -> (u8, u8, u8, u8, u8) {
        let (x0, x1) = swap_desc(a, b);
        a = x0;
        b = x1;
        let (x2, x3) = swap_desc(b, c);
        b = x2;
        c = x3;
        let (x4, x5) = swap_desc(c, d);
        c = x4;
        d = x5;
        let (x6, x7) = swap_desc(d, e);
        d = x6;
        e = x7;

        let (y0, y1) = swap_desc(a, b);
        a = y0;
        b = y1;
        let (y2, y3) = swap_desc(b, c);
        b = y2;
        c = y3;
        let (y4, y5) = swap_desc(c, d);
        c = y4;
        d = y5;

        let (z0, z1) = swap_desc(a, b);
        a = z0;
        b = z1;
        let (z2, z3) = swap_desc(b, c);
        b = z2;
        c = z3;

        let (w0, w1) = swap_desc(a, b);
        a = w0;
        b = w1;

        (a, b, c, d, e)
    }

    fn straight_high(r1: u8, r2: u8, r3: u8, r4: u8, r5: u8) -> u8 {
        if r1 == 14_u8 && r2 == 5_u8 && r3 == 4_u8 && r4 == 3_u8 && r5 == 2_u8 {
            return 5_u8;
        }

        if r1 == r2 + 1_u8 && r2 == r3 + 1_u8 && r3 == r4 + 1_u8 && r4 == r5 + 1_u8 {
            return r1;
        }

        0_u8
    }

    fn pack_score(category: u8, k1: u8, k2: u8, k3: u8, k4: u8, k5: u8) -> u128 {
        category.into() * 759375_u128
            + k1.into() * 50625_u128
            + k2.into() * 3375_u128
            + k3.into() * 225_u128
            + k4.into() * 15_u128
            + k5.into()
    }

    fn evaluate_five_cards(c0: u8, c1: u8, c2: u8, c3: u8, c4: u8) -> u128 {
        assert_card_valid(c0);
        assert_card_valid(c1);
        assert_card_valid(c2);
        assert_card_valid(c3);
        assert_card_valid(c4);

        let r0 = card_rank(c0);
        let r1 = card_rank(c1);
        let r2 = card_rank(c2);
        let r3 = card_rank(c3);
        let r4 = card_rank(c4);

        let s0 = card_suit(c0);
        let s1 = card_suit(c1);
        let s2 = card_suit(c2);
        let s3 = card_suit(c3);
        let s4 = card_suit(c4);

        let (a, b, c, d, e) = sort5_desc(r0, r1, r2, r3, r4);
        let is_flush = s0 == s1 && s1 == s2 && s2 == s3 && s3 == s4;
        let straight = straight_high(a, b, c, d, e);

        if straight != 0_u8 && is_flush {
            return pack_score(8_u8, straight, 0_u8, 0_u8, 0_u8, 0_u8);
        }

        if a == d {
            return pack_score(7_u8, a, e, 0_u8, 0_u8, 0_u8);
        }
        if b == e {
            return pack_score(7_u8, b, a, 0_u8, 0_u8, 0_u8);
        }

        if a == c && d == e {
            return pack_score(6_u8, a, d, 0_u8, 0_u8, 0_u8);
        }
        if a == b && c == e {
            return pack_score(6_u8, c, a, 0_u8, 0_u8, 0_u8);
        }

        if is_flush {
            return pack_score(5_u8, a, b, c, d, e);
        }

        if straight != 0_u8 {
            return pack_score(4_u8, straight, 0_u8, 0_u8, 0_u8, 0_u8);
        }

        if a == c && d != e {
            return pack_score(3_u8, a, d, e, 0_u8, 0_u8);
        }
        if b == d && a != e {
            return pack_score(3_u8, b, a, e, 0_u8, 0_u8);
        }
        if c == e && a != b {
            return pack_score(3_u8, c, a, b, 0_u8, 0_u8);
        }

        if a == b && c == d && b != c {
            return pack_score(2_u8, a, c, e, 0_u8, 0_u8);
        }
        if a == b && d == e && b != d {
            return pack_score(2_u8, a, d, c, 0_u8, 0_u8);
        }
        if b == c && d == e && a != b {
            return pack_score(2_u8, b, d, a, 0_u8, 0_u8);
        }

        if a == b && b != c && c != d && d != e {
            return pack_score(1_u8, a, c, d, e, 0_u8);
        }
        if b == c && a != b && c != d && d != e {
            return pack_score(1_u8, b, a, d, e, 0_u8);
        }
        if c == d && a != b && b != c && d != e {
            return pack_score(1_u8, c, a, b, e, 0_u8);
        }
        if d == e && a != b && b != c && c != d {
            return pack_score(1_u8, d, a, b, c, 0_u8);
        }

        pack_score(0_u8, a, b, c, d, e)
    }

    fn best_of_two(a: u128, b: u128) -> u128 {
        if a >= b {
            a
        } else {
            b
        }
    }

    fn evaluate_best_of_seven(c0: u8, c1: u8, c2: u8, c3: u8, c4: u8, c5: u8, c6: u8) -> u128 {
        let mut best = evaluate_five_cards(c0, c1, c2, c3, c4);

        best = best_of_two(best, evaluate_five_cards(c0, c1, c2, c3, c5));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c2, c3, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c2, c4, c5));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c2, c4, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c2, c5, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c3, c4, c5));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c3, c4, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c3, c5, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c1, c4, c5, c6));

        best = best_of_two(best, evaluate_five_cards(c0, c2, c3, c4, c5));
        best = best_of_two(best, evaluate_five_cards(c0, c2, c3, c4, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c2, c3, c5, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c2, c4, c5, c6));
        best = best_of_two(best, evaluate_five_cards(c0, c3, c4, c5, c6));

        best = best_of_two(best, evaluate_five_cards(c1, c2, c3, c4, c5));
        best = best_of_two(best, evaluate_five_cards(c1, c2, c3, c4, c6));
        best = best_of_two(best, evaluate_five_cards(c1, c2, c3, c5, c6));
        best = best_of_two(best, evaluate_five_cards(c1, c2, c4, c5, c6));
        best = best_of_two(best, evaluate_five_cards(c1, c3, c4, c5, c6));

        best_of_two(best, evaluate_five_cards(c2, c3, c4, c5, c6))
    }

    #[constructor]
    fn constructor(ref self: ContractState, owner: ContractAddress) {
        self.owner.write(owner);
        self.verifier_contract.write(zero_address());
        self.escrow_token.write(zero_address());
    }

    #[abi(embed_v0)]
    impl ZeroHoldemImpl of super::IZeroHoldem<ContractState> {
        fn set_verifier(ref self: ContractState, verifier: ContractAddress) {
            let caller = get_caller_address();
            assert_owner(@self, caller);
            assert(verifier != zero_address(), 'BAD_VERIFIER');
            self.verifier_contract.write(verifier);
            self.emit(VerifierUpdated { verifier });
        }

        fn set_escrow_token(ref self: ContractState, token: ContractAddress) {
            let caller = get_caller_address();
            assert_owner(@self, caller);
            assert(token != zero_address(), 'BAD_TOKEN');
            self.escrow_token.write(token);
            self.emit(EscrowTokenUpdated { token });
        }

        fn create_lobby(
            ref self: ContractState,
            game_id: u64,
            buy_in: u128,
            small_blind: u128,
            big_blind: u128,
            action_timeout_secs: u64,
        ) {
            let caller = get_caller_address();
            let existing = self.games.read(game_id);
            assert(existing.phase == 0, 'GAME_EXISTS');
            assert(buy_in > 0_u128, 'BAD_BUYIN');
            assert(small_blind > 0_u128 && big_blind >= small_blind, 'BAD_BLINDS');
            assert(action_timeout_secs > 0_u64, 'BAD_TIMEOUT');

            let new_game = GameState {
                player1: caller,
                player2: zero_address(),
                buy_in,
                small_blind,
                big_blind,
                pot: 0,
                phase: PHASE_CREATED,
                last_action_ts: get_block_timestamp(),
                action_timeout_secs,
                settled: false,
                winner: zero_address(),
            };
            self.games.write(game_id, new_game);
            self.transcript_root.write(game_id, 0);

            self.emit(LobbyCreated {
                game_id,
                player1: caller,
                buy_in,
            });
        }

        fn join_lobby(ref self: ContractState, game_id: u64) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert(game.phase == PHASE_CREATED, 'BAD_PHASE');
            assert(caller != game.player1, 'SAME_PLAYER');

            game.player2 = caller;
            game.phase = PHASE_JOINED;
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            self.emit(LobbyJoined {
                game_id,
                player2: caller,
            });
        }

        fn post_buyin(ref self: ContractState, game_id: u64, amount: u128) {
            let caller = get_caller_address();
            let game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase >= PHASE_JOINED && game.phase < PHASE_SETTLED, 'BAD_PHASE');
            assert(amount > 0_u128, 'ZERO_AMOUNT');

            let current = self.deposited.read((game_id, caller));
            let next = current + amount;
            assert(next <= game.buy_in, 'BUYIN_EXCEEDED');

            let token = require_token(@self);
            let token_dispatcher = IERC20Dispatcher { contract_address: token };
            let transfer_ok = token_dispatcher.transfer_from(
                caller, get_contract_address(), u128_to_u256(amount),
            );
            assert(transfer_ok, 'TRANSFER_FROM_FAILED');

            self.deposited.write((game_id, caller), next);

            let mut game_upd = game;
            game_upd.pot = game_upd.pot + amount;
            game_upd.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game_upd);

            self.emit(BuyinPosted {
                game_id,
                player: caller,
                amount,
            });
        }

        fn register_pubkey(
            ref self: ContractState,
            game_id: u64,
            pubkey: felt252,
            key_proof_commitment: felt252,
            key_proof_bytes: Span<felt252>,
        ) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert(game.phase >= PHASE_JOINED, 'BAD_PHASE');
            assert_player(game, caller);

            let verifier = require_verifier(@self);
            let verifier_dispatcher = IRevealProofVerifierDispatcher {
                contract_address: verifier,
            };
            let key_ok = verifier_dispatcher.verify_key_ownership(
                game_id, caller, pubkey, key_proof_commitment, key_proof_bytes,
            );
            assert(key_ok, 'BAD_KEY_PROOF');

            self.registered_key.write((game_id, caller), pubkey);
            self.key_proof_commitment
                .write((game_id, caller), key_proof_commitment);

            let pk1 = self.registered_key.read((game_id, game.player1));
            let pk2 = self.registered_key.read((game_id, game.player2));
            if pk1 != 0 && pk2 != 0 {
                game.phase = PHASE_KEYS_REGISTERED;
            }
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(
                ref self,
                game_id,
                pubkey,
                key_proof_commitment,
                0,
                0,
            );
            self.emit(KeyRegistered {
                game_id,
                player: caller,
                pubkey,
            });
        }

        fn submit_shuffle_commitment(
            ref self: ContractState,
            game_id: u64,
            stage: u8,
            deck_commitment: felt252,
            proof_ref: felt252,
            proof_bytes: Span<felt252>,
        ) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase >= PHASE_KEYS_REGISTERED, 'KEYS_NOT_READY');
            assert(stage == 1_u8 || stage == 2_u8, 'BAD_STAGE');

            let verifier = require_verifier(@self);
            let verifier_dispatcher = IRevealProofVerifierDispatcher {
                contract_address: verifier,
            };
            let ok = verifier_dispatcher.verify_shuffle_proof(
                game_id,
                stage,
                deck_commitment,
                proof_ref,
                proof_bytes,
            );
            assert(ok, 'BAD_SHUFFLE_PROOF');

            self.shuffle_commitment.write((game_id, stage), deck_commitment);
            self.shuffle_proof_ref.write((game_id, stage), proof_ref);
            let c1 = self.shuffle_commitment.read((game_id, 1_u8));
            let c2 = self.shuffle_commitment.read((game_id, 2_u8));
            if c1 != 0 && c2 != 0 {
                game.phase = PHASE_SHUFFLED;
            }
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(
                ref self,
                game_id,
                deck_commitment,
                proof_ref,
                stage.into(),
                0,
            );
            self.emit(ShuffleCommitted {
                game_id,
                stage,
                deck_commitment,
                proof_ref,
            });
        }

        fn submit_reveal_proof(
            ref self: ContractState,
            game_id: u64,
            street: u8,
            card_positions_hash: felt252,
            share_payload_hash: felt252,
            cp_proof_ref: felt252,
            proof_bytes: Span<felt252>,
        ) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase >= PHASE_SHUFFLED, 'SHUFFLE_NOT_READY');
            assert(street >= 1_u8 && street <= 4_u8, 'BAD_STREET');

            let verifier = require_verifier(@self);
            let verifier_dispatcher = IRevealProofVerifierDispatcher {
                contract_address: verifier,
            };
            let ok = verifier_dispatcher.verify_reveal_proof(
                game_id, street, share_payload_hash, cp_proof_ref, proof_bytes,
            );
            assert(ok, 'BAD_REVEAL_PROOF');

            self.reveal_payload_hash.write((game_id, street), share_payload_hash);
            self.reveal_proof_ref.write((game_id, street), cp_proof_ref);

            if street == 1_u8 {
                game.phase = PHASE_FLOP;
            } else if street == 2_u8 {
                game.phase = PHASE_TURN;
            } else if street == 3_u8 {
                game.phase = PHASE_RIVER;
            } else {
                game.phase = PHASE_SHOWDOWN;
            }

            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(
                ref self,
                game_id,
                card_positions_hash,
                share_payload_hash,
                cp_proof_ref,
                street.into(),
            );
            self.emit(RevealSubmitted {
                game_id,
                street,
                payload_hash: share_payload_hash,
                proof_ref: cp_proof_ref,
            });
        }

        fn submit_action(
            ref self: ContractState,
            game_id: u64,
            action_type: u8,
            amount: u128,
        ) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase >= PHASE_DEALT && game.phase < PHASE_SETTLED, 'BAD_PHASE');
            assert(action_type <= 2_u8, 'BAD_ACTION');

            if amount > 0_u128 {
                let token = require_token(@self);
                let token_dispatcher = IERC20Dispatcher { contract_address: token };
                let transfer_ok = token_dispatcher.transfer_from(
                    caller, get_contract_address(), u128_to_u256(amount),
                );
                assert(transfer_ok, 'BET_TRANSFER_FAILED');
                game.pot = game.pot + amount;
            }

            let nonce = self.action_nonce.read(game_id) + 1_u64;
            self.action_nonce.write(game_id, nonce);
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(
                ref self,
                game_id,
                action_type.into(),
                amount.into(),
                nonce.into(),
                0,
            );
            self.emit(ActionSubmitted {
                game_id,
                player: caller,
                action_type,
                amount,
            });
        }

        fn fold(ref self: ContractState, game_id: u64) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase < PHASE_SETTLED, 'ALREADY_SETTLED');

            game.winner = other_player(game, caller);
            game.phase = PHASE_SHOWDOWN;
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(ref self, game_id, 999, 0, 0, 0);
            self.emit(PlayerFolded {
                game_id,
                folder: caller,
            });
        }

        fn submit_showdown(
            ref self: ContractState,
            game_id: u64,
            private_cards_hash: felt252,
            proof_refs_hash: felt252,
        ) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase >= PHASE_RIVER, 'NOT_READY_SHOWDOWN');

            game.phase = PHASE_SHOWDOWN;
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(ref self, game_id, private_cards_hash, proof_refs_hash, 0, 0);
            self.emit(ShowdownSubmitted {
                game_id,
                private_cards_hash,
            });
        }

        fn submit_showdown_cards(
            ref self: ContractState,
            game_id: u64,
            hole_card_0: u8,
            hole_card_1: u8,
            board_0: u8,
            board_1: u8,
            board_2: u8,
            board_3: u8,
            board_4: u8,
            cp_proof_ref: felt252,
            proof_bytes: Span<felt252>,
        ) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase >= PHASE_RIVER && game.phase < PHASE_SETTLED, 'BAD_PHASE');

            assert_unique_showdown_cards(
                hole_card_0,
                hole_card_1,
                board_0,
                board_1,
                board_2,
                board_3,
                board_4,
            );

            let board_digest = board_hash(board_0, board_1, board_2, board_3, board_4);
            let existing_board_digest = self.showdown_board_hash.read(game_id);
            if existing_board_digest == 0 {
                self.showdown_board_hash.write(game_id, board_digest);
                self.showdown_board_card.write((game_id, 0_u8), board_0);
                self.showdown_board_card.write((game_id, 1_u8), board_1);
                self.showdown_board_card.write((game_id, 2_u8), board_2);
                self.showdown_board_card.write((game_id, 3_u8), board_3);
                self.showdown_board_card.write((game_id, 4_u8), board_4);
            } else {
                assert(existing_board_digest == board_digest, 'BOARD_MISMATCH');
            }

            let verifier = require_verifier(@self);
            let verifier_dispatcher = IRevealProofVerifierDispatcher {
                contract_address: verifier,
            };
            let payload_digest = showdown_payload_hash(hole_card_0, hole_card_1, board_digest);
            let proof_ok = verifier_dispatcher.verify_reveal_proof(
                game_id,
                5_u8,
                payload_digest,
                cp_proof_ref,
                proof_bytes,
            );
            assert(proof_ok, 'BAD_SHOWDOWN_PROOF');

            self.showdown_hole_card.write((game_id, caller, 0_u8), hole_card_0);
            self.showdown_hole_card.write((game_id, caller, 1_u8), hole_card_1);
            self.showdown_submitted.write((game_id, caller), 1_u8);

            let p1_submitted = self.showdown_submitted.read((game_id, game.player1));
            let p2_submitted = self.showdown_submitted.read((game_id, game.player2));
            if p1_submitted == 1_u8 && p2_submitted == 1_u8 {
                game.phase = PHASE_SHOWDOWN;
            }
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(
                ref self,
                game_id,
                payload_digest,
                cp_proof_ref,
                board_digest,
                caller.into(),
            );

            self.emit(ShowdownCardsSubmitted {
                game_id,
                player: caller,
                board_hash: board_digest,
                cp_proof_ref,
            });
        }

        fn claim_timeout(ref self: ContractState, game_id: u64, expected_phase: u8) {
            let caller = get_caller_address();
            let mut game = self.games.read(game_id);
            assert_player(game, caller);
            assert(game.phase == expected_phase, 'PHASE_MISMATCH');

            let now = get_block_timestamp();
            assert(now > game.last_action_ts + game.action_timeout_secs, 'NOT_TIMED_OUT');

            game.winner = caller;
            game.phase = PHASE_SHOWDOWN;
            game.last_action_ts = now;
            self.games.write(game_id, game);

            append_transcript(ref self, game_id, 777, expected_phase.into(), 0, 0);
            self.emit(TimeoutClaimed {
                game_id,
                claimer: caller,
                expected_phase,
            });
        }

        fn resolve_dispute(
            ref self: ContractState,
            game_id: u64,
            evidence_ref: felt252,
            ruling: u8,
        ) {
            let caller = get_caller_address();
            assert_owner(@self, caller);
            let mut game = self.games.read(game_id);
            assert(game.phase < PHASE_SETTLED, 'ALREADY_SETTLED');

            self.dispute_ref.write(game_id, evidence_ref);
            if ruling == 1_u8 {
                game.winner = zero_address();
            } else if ruling == 2_u8 {
                let _noop = 0;
            }
            game.last_action_ts = get_block_timestamp();
            self.games.write(game_id, game);

            append_transcript(ref self, game_id, evidence_ref, ruling.into(), 0, 0);
            self.emit(DisputeResolved {
                game_id,
                evidence_ref,
                ruling,
            });
        }

        fn settle(
            ref self: ContractState,
            game_id: u64,
            winner: ContractAddress,
            payout_p1: u128,
            payout_p2: u128,
        ) {
            // Settlement is trustless and deterministic; caller-provided values are ignored.
            let _input_winner = winner;
            let _input_p1 = payout_p1;
            let _input_p2 = payout_p2;

            let mut game = self.games.read(game_id);
            assert(game.phase == PHASE_SHOWDOWN, 'NOT_SETTLE_PHASE');
            assert(!game.settled, 'ALREADY_SETTLED');

            let token = require_token(@self);

            let mut winner_out = game.winner;
            let mut payout1_out: u128 = 0_u128;
            let mut payout2_out: u128 = 0_u128;
            let mut score1: u128 = 0_u128;
            let mut score2: u128 = 0_u128;

            if winner_out != zero_address() {
                if winner_out == game.player1 {
                    payout1_out = game.pot;
                } else {
                    payout2_out = game.pot;
                }
            } else {
                let p1_submitted = self.showdown_submitted.read((game_id, game.player1));
                let p2_submitted = self.showdown_submitted.read((game_id, game.player2));
                assert(p1_submitted == 1_u8 && p2_submitted == 1_u8, 'SHOWDOWN_MISSING');

                let b0 = self.showdown_board_card.read((game_id, 0_u8));
                let b1 = self.showdown_board_card.read((game_id, 1_u8));
                let b2 = self.showdown_board_card.read((game_id, 2_u8));
                let b3 = self.showdown_board_card.read((game_id, 3_u8));
                let b4 = self.showdown_board_card.read((game_id, 4_u8));

                let p1h0 = self.showdown_hole_card.read((game_id, game.player1, 0_u8));
                let p1h1 = self.showdown_hole_card.read((game_id, game.player1, 1_u8));
                let p2h0 = self.showdown_hole_card.read((game_id, game.player2, 0_u8));
                let p2h1 = self.showdown_hole_card.read((game_id, game.player2, 1_u8));

                assert_unique_showdown_cards(p1h0, p1h1, b0, b1, b2, b3, b4);
                assert_unique_showdown_cards(p2h0, p2h1, b0, b1, b2, b3, b4);

                score1 = evaluate_best_of_seven(p1h0, p1h1, b0, b1, b2, b3, b4);
                score2 = evaluate_best_of_seven(p2h0, p2h1, b0, b1, b2, b3, b4);

                if score1 > score2 {
                    winner_out = game.player1;
                    payout1_out = game.pot;
                } else if score2 > score1 {
                    winner_out = game.player2;
                    payout2_out = game.pot;
                } else {
                    winner_out = zero_address();
                    payout1_out = game.pot / 2_u128;
                    payout2_out = game.pot - payout1_out;
                }
            }

            game.winner = winner_out;
            game.settled = true;
            game.phase = PHASE_SETTLED;
            game.last_action_ts = get_block_timestamp();
            game.pot = 0_u128;
            self.games.write(game_id, game);

            let token_dispatcher = IERC20Dispatcher { contract_address: token };
            if payout1_out > 0_u128 {
                let ok1 = token_dispatcher.transfer(game.player1, u128_to_u256(payout1_out));
                assert(ok1, 'PAYOUT1_FAIL');
            }
            if payout2_out > 0_u128 {
                let ok2 = token_dispatcher.transfer(game.player2, u128_to_u256(payout2_out));
                assert(ok2, 'PAYOUT2_FAIL');
            }

            let winner_marker: felt252 = if winner_out == game.player1 {
                1
            } else if winner_out == game.player2 {
                2
            } else {
                0
            };

            append_transcript(
                ref self,
                game_id,
                payout1_out.into(),
                payout2_out.into(),
                winner_marker,
                (score1 + score2).into(),
            );
            self.emit(Settled {
                game_id,
                winner: winner_out,
                payout_p1: payout1_out,
                payout_p2: payout2_out,
            });
        }

        fn get_transcript_root(self: @ContractState, game_id: u64) -> felt252 {
            self.transcript_root.read(game_id)
        }
    }
}
