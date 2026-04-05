#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <circuit_name> <output_cairo_path>"
  echo "Example: $0 shuffle_verify ../contracts/src/shuffle_verifier.cairo"
  exit 1
fi

CIRCUIT="$1"
OUTPUT_PATH="$2"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VK_JSON="artifacts/${CIRCUIT}_vk.json"
if [ ! -f "$VK_JSON" ]; then
  echo "Missing verification key: ${VK_JSON}"
  echo "Run setup first: bash scripts/setup_groth16.sh ${CIRCUIT} <ptau_power>"
  exit 1
fi

if ! command -v garaga >/dev/null 2>&1; then
  echo "garaga CLI not found."
  echo "Install in a Python 3.10 virtualenv, then retry."
  exit 1
fi

garaga gen --vk "$VK_JSON" --system groth16 --output "$OUTPUT_PATH"
echo "Generated Cairo verifier at ${OUTPUT_PATH}"
