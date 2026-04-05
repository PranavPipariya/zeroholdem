#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# ── Colors ──────────────────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; CYAN='\033[0;36m'; NC='\033[0m'

cleanup() {
  echo ""
  echo -e "${YELLOW}Shutting down...${NC}"
  [ -n "${API_PID:-}" ] && kill "$API_PID" 2>/dev/null && echo "  Stopped backend (PID $API_PID)"
  [ -n "${WEB_PID:-}" ] && kill "$WEB_PID" 2>/dev/null && echo "  Stopped frontend (PID $WEB_PID)"
  wait 2>/dev/null
  echo -e "${GREEN}Done.${NC}"
}
trap cleanup EXIT INT TERM

# ── Step 1: Build backend (release) ────────────────────────────────
echo -e "${CYAN}[1/3] Building backend (release mode for fast crypto)...${NC}"
cargo build --release -p zeroholdem-demo-api 2>&1 | tail -3

# ── Step 2: Install frontend deps if needed ────────────────────────
echo -e "${CYAN}[2/3] Preparing frontend...${NC}"
if [ ! -d apps/web/node_modules ]; then
  (cd apps/web && npm install)
else
  echo "  node_modules present, skipping install"
fi

# ── Step 3: Launch both servers ────────────────────────────────────
echo -e "${CYAN}[3/3] Starting servers...${NC}"

# Kill anything already on our ports
lsof -ti:7070 2>/dev/null | xargs kill -9 2>/dev/null || true
lsof -ti:5173 2>/dev/null | xargs kill -9 2>/dev/null || true
sleep 1

# Start backend
./target/release/zeroholdem-demo-api > /tmp/zeroholdem-api.log 2>&1 &
API_PID=$!

# Wait for backend health
for i in {1..15}; do
  if curl -sf http://127.0.0.1:7070/api/health > /dev/null 2>&1; then
    break
  fi
  sleep 1
done

if ! curl -sf http://127.0.0.1:7070/api/health > /dev/null 2>&1; then
  echo -e "${RED}Backend failed to start. Check /tmp/zeroholdem-api.log${NC}"
  exit 1
fi
echo -e "  ${GREEN}Backend running on http://127.0.0.1:7070${NC}"

# Start frontend
(cd apps/web && npx vite --port 5173) > /tmp/zeroholdem-web.log 2>&1 &
WEB_PID=$!
sleep 3

if ! curl -sf http://localhost:5173 > /dev/null 2>&1; then
  echo -e "${RED}Frontend failed to start. Check /tmp/zeroholdem-web.log${NC}"
  exit 1
fi
echo -e "  ${GREEN}Frontend running on http://localhost:5173${NC}"

# ── Ready ──────────────────────────────────────────────────────────
echo ""
echo -e "${GREEN}════════════════════════════════════════════════════════════════${NC}"
echo -e "${GREEN}  ZeroHoldem is ready!${NC}"
echo -e "${GREEN}════════════════════════════════════════════════════════════════${NC}"
echo ""
echo -e "  ${CYAN}Open in browser:${NC}  http://localhost:5173"
echo ""
echo -e "  ${YELLOW}How to play:${NC}"
echo "    1. Open http://localhost:5173 in Browser A"
echo "    2. Click 'Create Room' → enter name → Create & Join"
echo "    3. Click 'Invite Link' to copy the room URL"
echo "    4. Open that URL in Browser B (or incognito window)"
echo "    5. Enter name → Join Room → play poker!"
echo ""
echo -e "  ${YELLOW}Privacy Track highlights visible in the UI:${NC}"
echo "    - Proof Panel: Schnorr key proofs, shuffle verification,"
echo "      cut-and-choose, ElGamal decrypt shares, Chaum-Pedersen DLEQ"
echo "    - Transcript: Merkle-chained, signature-verified relay log"
echo "    - All crypto runs client-side — no trusted dealer"
echo ""
echo -e "  Press ${RED}Ctrl+C${NC} to stop."
echo ""

# Keep script alive
wait
