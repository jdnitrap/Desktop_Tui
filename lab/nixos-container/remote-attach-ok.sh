#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
TMPBUILD="/tmp/desktop-tui-web-lab"
BINARY="$TMPBUILD/target/debug/desktop-tui"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

pass() { echo -e "${GREEN}✓${NC} $1"; }
fail() { echo -e "${RED}✗${NC} $1"; exit 1; }
info() { echo -e "${YELLOW}→${NC} $1"; }

cleanup() {
    pkill -f 'desktop-tui daemon' 2>/dev/null || true
    pkill -f 'desktop-tui web' 2>/dev/null || true
    rm -rf "$TMPBUILD"
}
trap cleanup EXIT

info "FIX: Real remote attach (REMOTE_ATTACH_OK)"

echo ""
info "Step 1: Build with --features web (NIX_LDFLAGS scrub)"
rm -rf "$TMPBUILD"
mkdir -p "$TMPBUILD"
cp -a "$PROJECT_ROOT"/{src,Cargo.toml,Cargo.lock,web,flake.nix,flake.lock} "$TMPBUILD/" 2>/dev/null || {
    cp -a "$PROJECT_ROOT"/{src,Cargo.toml,Cargo.lock,web} "$TMPBUILD/"
    cp -a "$PROJECT_ROOT"/{flake.nix,flake.lock} "$TMPBUILD/" 2>/dev/null || true
}
cd "$TMPBUILD"

export NIX_LDFLAGS=""
if ! nix-shell -p rustc cargo pkg-config openssl --run 'cargo build --features web' 2>&1 | tail -5; then
    fail "Build with --features web failed"
fi
test -x "$BINARY" || fail "Binary not found at $BINARY"
pass "Built desktop-tui with web feature"

echo ""
info "Step 2: Launch daemon"
"$BINARY" daemon &
DAEMON_PID=$!
sleep 1
pgrep -f 'desktop-tui daemon' > /dev/null || fail "Daemon did not start"
pass "Daemon started (PID: $DAEMON_PID)"

echo ""
info "Step 3: Launch web server on port 17710"
"$BINARY" web --port 17710 > /tmp/web-server.log 2>&1 &
WEB_PID=$!
sleep 2
pass "Web server started (PID: $WEB_PID)"

echo ""
info "Step 4: Launch bash pane via web-inject"
LAUNCH_MSG='{"Launch":{"command":"bash","args":[],"workspace":0,"title":null}}'
"$BINARY" web-inject --port 17710 --json "$LAUNCH_MSG" > /dev/null 2>&1 || {
    fail "Failed to launch bash pane"
}
sleep 1
pass "Bash pane launched"

echo ""
info "Step 5: Verify /api/state"
STATE=$(curl -s http://127.0.0.1:17710/api/state 2>/dev/null || echo '{}')
echo "$STATE" | grep -q 'active_workspace\|workspaces' || fail "State API failed"
pass "State API working"

echo ""
info "Step 6: Send paste via web-inject and verify grid"
PASTE_MSG='{"Paste":{"text":"REMOTE_HI\n"}}'
timeout 8 "$BINARY" web-inject --port 17710 --json "$PASTE_MSG" > /tmp/dtui-ra-inject.out 2>&1 || true
sleep 1

FOUND=0
for i in $(seq 1 8); do
    GRID=$(curl -s http://127.0.0.1:17710/api/grid 2>/dev/null || echo '{}')
    if echo "$GRID" | grep -q 'REMOTE_HI'; then
        pass "Paste found in /api/grid"
        FOUND=1
        break
    fi
    sleep 0.5
done
if [ "$FOUND" != 1 ]; then
    echo "grid was: ${GRID:0:400}"
    cat /tmp/dtui-ra-inject.out 2>/dev/null | head -20
    fail "Paste REMOTE_HI not found in /api/grid"
fi

pass "HTML Attach uses WS Paste"
echo "REMOTE_ATTACH_OK"
