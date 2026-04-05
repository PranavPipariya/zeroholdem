/// Groth16 proof verifier implementing IRevealProofVerifier.
///
/// Dispatches to Garaga-generated BN254 verifier contracts for each circuit:
///   - schnorr_verifier: key ownership (schnorr_verify.circom)
///   - cp_verifier:      decryption share reveal (cp_verify.circom)
///   - shuffle_verifier: card shuffle (shuffle_verify.circom)
///
/// proof_bytes contains full_proof_with_hints as produced by
/// `garaga calldata` — consumed directly by verify_groth16_proof_bn254().

#[starknet::interface]
pub trait IGroth16VerifierBN254<TContractState> {
    fn verify_groth16_proof_bn254(
        self: @TContractState,
        full_proof_with_hints: Span<felt252>,
    ) -> Result<Span<u256>, felt252>;
}

#[starknet::interface]
pub trait IVerifierConfig<TContractState> {
    fn set_schnorr_verifier(ref self: TContractState, addr: starknet::ContractAddress);
    fn set_shuffle_verifier(ref self: TContractState, addr: starknet::ContractAddress);
    fn set_cp_verifier(ref self: TContractState, addr: starknet::ContractAddress);
    fn get_schnorr_verifier(self: @TContractState) -> starknet::ContractAddress;
    fn get_shuffle_verifier(self: @TContractState) -> starknet::ContractAddress;
    fn get_cp_verifier(self: @TContractState) -> starknet::ContractAddress;
}

#[starknet::contract]
mod Groth16Verifier {
    use super::{IGroth16VerifierBN254Dispatcher, IGroth16VerifierBN254DispatcherTrait};
    use starknet::ContractAddress;
    use starknet::storage::{StoragePointerReadAccess, StoragePointerWriteAccess};

    const ZERO_FELT: felt252 = 0;

    #[storage]
    struct Storage {
        owner: ContractAddress,
        schnorr_verifier: ContractAddress,
        shuffle_verifier: ContractAddress,
        cp_verifier: ContractAddress,
    }

    #[constructor]
    fn constructor(ref self: ContractState, owner: ContractAddress) {
        self.owner.write(owner);
    }

    fn assert_owner(self: @ContractState, caller: ContractAddress) {
        assert(caller == self.owner.read(), 'NOT_OWNER');
    }

    fn require_addr(addr: ContractAddress) -> ContractAddress {
        let zero: ContractAddress = ZERO_FELT.try_into().unwrap();
        assert(addr != zero, 'VERIFIER_NOT_SET');
        addr
    }

    fn call_garaga(addr: ContractAddress, proof_bytes: Span<felt252>) -> bool {
        let verifier = IGroth16VerifierBN254Dispatcher { contract_address: addr };
        match verifier.verify_groth16_proof_bn254(proof_bytes) {
            Result::Ok(_) => true,
            Result::Err(_) => false,
        }
    }

    #[abi(embed_v0)]
    impl VerifierConfigImpl of super::IVerifierConfig<ContractState> {
        fn set_schnorr_verifier(ref self: ContractState, addr: ContractAddress) {
            assert_owner(@self, starknet::get_caller_address());
            self.schnorr_verifier.write(addr);
        }

        fn set_shuffle_verifier(ref self: ContractState, addr: ContractAddress) {
            assert_owner(@self, starknet::get_caller_address());
            self.shuffle_verifier.write(addr);
        }

        fn set_cp_verifier(ref self: ContractState, addr: ContractAddress) {
            assert_owner(@self, starknet::get_caller_address());
            self.cp_verifier.write(addr);
        }

        fn get_schnorr_verifier(self: @ContractState) -> ContractAddress {
            self.schnorr_verifier.read()
        }

        fn get_shuffle_verifier(self: @ContractState) -> ContractAddress {
            self.shuffle_verifier.read()
        }

        fn get_cp_verifier(self: @ContractState) -> ContractAddress {
            self.cp_verifier.read()
        }
    }

    #[abi(embed_v0)]
    impl RevealProofVerifierImpl of super::super::zeroholdem::IRevealProofVerifier<ContractState> {
        fn verify_key_ownership(
            self: @ContractState,
            game_id: u64,
            player: ContractAddress,
            pubkey: felt252,
            key_proof_commitment: felt252,
            key_proof_bytes: Span<felt252>,
        ) -> bool {
            let addr = require_addr(self.schnorr_verifier.read());
            call_garaga(addr, key_proof_bytes)
        }

        fn verify_shuffle_proof(
            self: @ContractState,
            game_id: u64,
            stage: u8,
            deck_commitment: felt252,
            proof_ref: felt252,
            proof_bytes: Span<felt252>,
        ) -> bool {
            let addr = require_addr(self.shuffle_verifier.read());
            call_garaga(addr, proof_bytes)
        }

        fn verify_reveal_proof(
            self: @ContractState,
            game_id: u64,
            street: u8,
            share_payload_hash: felt252,
            cp_proof_ref: felt252,
            proof_bytes: Span<felt252>,
        ) -> bool {
            let addr = require_addr(self.cp_verifier.read());
            call_garaga(addr, proof_bytes)
        }
    }
}
