#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "Usage: $0 <circuit_name>"
  echo "Example: $0 schnorr_verify"
  exit 1
fi

CIRCUIT="$1"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VK_JSON="artifacts/${CIRCUIT}_vk.json"
PROOF_JSON="artifacts/${CIRCUIT}.proof.json"
PUBLIC_JSON="artifacts/${CIRCUIT}.public.json"

if [ ! -f "$VK_JSON" ] || [ ! -f "$PROOF_JSON" ] || [ ! -f "$PUBLIC_JSON" ]; then
  echo "Missing one of: ${VK_JSON}, ${PROOF_JSON}, ${PUBLIC_JSON}"
  exit 1
fi

npx snarkjs groth16 verify "$VK_JSON" "$PUBLIC_JSON" "$PROOF_JSON"
