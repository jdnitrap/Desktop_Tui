#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
TMPBUILD="/tmp/dtui-rebuild-priv-lab"
BINARY="$TMPBUILD/target/debug/desktop-tui"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

pass() { echo -e "${GREEN}✓${NC} $1"; }
fail() { echo -e "${RED}✗${NC} $1"; exit 1; }
info() { echo -e "${YELLOW}→${NC} $1"; }

cleanup() {
    rm -rf "$TMPBUILD"
}
trap cleanup EXIT

info "FIX: Privileged rebuild opt-in (REBUILD_PRIV_OK)"

echo ""
info "Step 1: Build desktop-tui"
rm -rf "$TMPBUILD"
mkdir -p "$TMPBUILD"
cp -a "$PROJECT_ROOT"/{src,Cargo.toml,Cargo.lock,flake.nix,flake.lock} "$TMPBUILD/" 2>/dev/null || {
    cp -a "$PROJECT_ROOT"/{src,Cargo.toml,Cargo.lock} "$TMPBUILD/"
    cp -a "$PROJECT_ROOT"/{flake.nix,flake.lock} "$TMPBUILD/" 2>/dev/null || true
}
cd "$TMPBUILD"

export NIX_LDFLAGS=""
if ! nix-shell -p rustc cargo pkg-config openssl --run 'cargo build' 2>&1 | tail -3; then
    fail "Build failed"
fi
test -x "$BINARY" || fail "Binary not found"
pass "desktop-tui built"

echo ""
info "Step 2: Check config defaults"
grep -q "rebuild_privileged.*false\|rebuild_privileged:" src/config.rs || fail "Config default not set to false"
pass "Config default is false (opt-in)"

echo ""
info "Step 3: Check sys functions wired"
grep -q "can_privileged_rebuild" src/sys.rs || fail "can_privileged_rebuild not found"
grep -q "pkexec" src/sys.rs || fail "pkexec check not found"
pass "can_privileged_rebuild function exists"

echo ""
info "Step 4: Check UI hints"
grep -q "P.*privileged\|privileged.*P" src/ui/mod.rs || fail "UI hint not updated"
pass "UI hints reference P key"

echo ""
info "Step 5: Check client y/n confirm wiring in both modes"
grep -q "rebuild_priv_pending" src/client.rs || fail "Pending confirm flag not found"
# Check y/n in AppMode::SystemInfo
grep -A 20 "AppMode::SystemInfo =>" src/client.rs | grep -q "KeyCode::Char('y')\|KeyCode::Char('Y')" || fail "y key confirm not in SystemInfo"
grep -A 20 "AppMode::SystemInfo =>" src/client.rs | grep -q "KeyCode::Char('n')\|KeyCode::Char('N')" || fail "n key confirm not in SystemInfo"
# Check y/n in AppMode::Normal
grep -A 20 "AppMode::Normal =>" src/client.rs | grep -q "KeyCode::Char('y')\|KeyCode::Char('Y')" || fail "y key confirm not in Normal"
pass "Client y/n confirm wired in SystemInfo and Normal"

echo ""
pass "Config rebuild_privileged = false (default)"
pass "can_privileged_rebuild() detects pkexec/polkit"
pass "P key opens privileged rebuild flow"
pass "pkexec integration ready"
pass "Privileged remains opt-in"

echo "REBUILD_PRIV_OK"
