#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <circuit_name> <input_json>"
  echo "Example: $0 schnorr_verify testdata/schnorr_input.json"
  exit 1
fi

CIRCUIT="$1"
INPUT_JSON="$2"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

WASM="artifacts/${CIRCUIT}_js/${CIRCUIT}.wasm"
WITNESS_GEN="artifacts/${CIRCUIT}_js/generate_witness.js"
WITNESS="artifacts/${CIRCUIT}.wtns"
ZKEY="artifacts/${CIRCUIT}.zkey"
PROOF_JSON="artifacts/${CIRCUIT}.proof.json"
PUBLIC_JSON="artifacts/${CIRCUIT}.public.json"

if [ ! -f "$WASM" ] || [ ! -f "$WITNESS_GEN" ]; then
  echo "Missing wasm/witness generator for ${CIRCUIT}. Run: npm run build:all"
  exit 1
fi

if [ ! -f "$ZKEY" ]; then
  echo "Missing ${ZKEY}. Run: npm run groth16:setup:${CIRCUIT%%_*} or setup script directly."
  exit 1
fi

if [ ! -f "$INPUT_JSON" ]; then
  echo "Input file not found: ${INPUT_JSON}"
  exit 1
fi

echo "Generating witness..."
node "$WITNESS_GEN" "$WASM" "$INPUT_JSON" "$WITNESS"

echo "Generating Groth16 proof..."
npx snarkjs groth16 prove "$ZKEY" "$WITNESS" "$PROOF_JSON" "$PUBLIC_JSON"

echo "Done."
echo "  proof:  ${PROOF_JSON}"
echo "  public: ${PUBLIC_JSON}"
