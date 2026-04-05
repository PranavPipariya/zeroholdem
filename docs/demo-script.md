# 3-Minute Demo Script

## 0:00 - 0:25 Problem

"Traditional online poker requires trusting a server as dealer. Players cannot verify shuffle fairness or hidden-state integrity."

## 0:25 - 0:55 Solution

"ZeroHoldem removes the dealer. Both players jointly shuffle an encrypted deck, each critical action is proof-backed, and Starknet contracts enforce state and settlement."

## 0:55 - 1:45 Live Hand Core Flow

1. Two players join, post buy-ins, and register keys.
2. Player 1 and Player 2 each submit shuffle commitments/proofs.
3. Show cut-and-choose shuffle verification rounds passing while final permutation stays hidden.
4. Hole cards are decrypted privately with correctness proofs.
5. Flop/turn/river are revealed publicly with proof-backed shares.

## 1:45 - 2:20 Judge Moment

Turn on **Judge Mode** and point to:

- Key ownership proof pass.
- Dual shuffle proof pass.
- Cut-and-choose shuffle challenge rounds pass.
- Decryption-share proof pass.
- Transcript verification root.
- Settlement status.

## 2:20 - 3:00 Why It Wins Privacy Track

"This is not a cosmetic privacy app. Privacy-preserving cryptography is the game engine itself: private state, proof-backed fairness, and verifiable enforcement on Starknet." 
