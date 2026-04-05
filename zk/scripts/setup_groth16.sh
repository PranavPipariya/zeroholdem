#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <circuit_name> <ptau_power>"
  echo "Example: $0 shuffle_verify 20"
  exit 1
fi

CIRCUIT="$1"
PTAU_POWER="$2"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

R1CS="artifacts/${CIRCUIT}.r1cs"
PTAU="ptau/powersOfTau28_hez_final_${PTAU_POWER}.ptau"
ZKEY_0="artifacts/${CIRCUIT}_0000.zkey"
ZKEY_FINAL="artifacts/${CIRCUIT}.zkey"
VK_JSON="artifacts/${CIRCUIT}_vk.json"

if [ ! -f "$R1CS" ]; then
  echo "Missing ${R1CS}. Run: npm run build:all"
  exit 1
fi

mkdir -p ptau artifacts

if [ "${FORCE_PTAU:-0}" = "1" ] || [ ! -f "$PTAU" ]; then
  echo "Downloading ${PTAU}..."
  DOWNLOAD_OK=0
  for BASE in \
    "https://storage.googleapis.com/zkevm/ptau" \
    "https://hermez.s3-eu-west-1.amazonaws.com"
  do
    URL="${BASE}/powersOfTau28_hez_final_${PTAU_POWER}.ptau"
    if curl -fL "$URL" -o "$PTAU"; then
      DOWNLOAD_OK=1
      break
    fi
  done
  if [ "$DOWNLOAD_OK" -ne 1 ]; then
    echo "Unable to download powersOfTau file for power ${PTAU_POWER}"
    exit 1
  fi
fi

echo "Running Groth16 setup for ${CIRCUIT}..."
npx snarkjs groth16 setup "$R1CS" "$PTAU" "$ZKEY_0"

echo "Contributing entropy..."
npx snarkjs zkey contribute "$ZKEY_0" "$ZKEY_FINAL" \
  --name="ZeroHoldem deterministic contribution" \
  -e="zeroholdem-${CIRCUIT}-$(date +%s)"

echo "Exporting verification key..."
npx snarkjs zkey export verificationkey "$ZKEY_FINAL" "$VK_JSON"

echo "Done."
echo "  zkey: ${ZKEY_FINAL}"
echo "  vk:   ${VK_JSON}"
