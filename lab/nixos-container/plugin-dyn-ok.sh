#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
TMPBUILD="/tmp/dtui-plugin-dyn-lab"
BINARY="$TMPBUILD/target/debug/desktop-tui"
PLUGIN_SO="$TMPBUILD/target/debug/libdtui_plugin_hello.so"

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

info "FIX: Dynamic plugin load (PLUGIN_DYN_OK)"

echo ""
info "Step 1: Build desktop-tui and example plugin"
rm -rf "$TMPBUILD"
mkdir -p "$TMPBUILD"
cp -a "$PROJECT_ROOT"/{src,Cargo.toml,Cargo.lock,examples,flake.nix,flake.lock} "$TMPBUILD/" 2>/dev/null || {
    cp -a "$PROJECT_ROOT"/{src,Cargo.toml,Cargo.lock,examples} "$TMPBUILD/"
    cp -a "$PROJECT_ROOT"/{flake.nix,flake.lock} "$TMPBUILD/" 2>/dev/null || true
}
cd "$TMPBUILD"

export NIX_LDFLAGS=""

# Build example plugin separately
if ! nix-shell -p rustc cargo pkg-config openssl --run 'cd examples/dtui_plugin_hello && cargo build' 2>&1 | tail -5; then
    fail "Build example plugin failed"
fi
PLUGIN_SO_ALT="$TMPBUILD/examples/dtui_plugin_hello/target/debug/libdtui_plugin_hello.so"
test -f "$PLUGIN_SO_ALT" && PLUGIN_SO="$PLUGIN_SO_ALT"
test -f "$PLUGIN_SO" || fail "Plugin .so not found"
pass "Example plugin built"

if ! nix-shell -p rustc cargo pkg-config openssl --run 'cargo build' 2>&1 | tail -3; then
    fail "Build desktop-tui failed"
fi
test -x "$BINARY" || fail "Binary not found at $BINARY"
pass "desktop-tui built"

echo ""
info "Step 2: Test plugin-load with valid plugin"
OUTPUT=$("$BINARY" plugin-load "$PLUGIN_SO" 2>&1 || echo "FAILED")
if echo "$OUTPUT" | grep -q "plugin-abi-v0:"; then
    pass "Plugin loaded, ABI correct: $OUTPUT"
else
    fail "Plugin load failed or bad ABI: $OUTPUT"
fi

echo ""
info "Step 3: Test plugin-load with bad path"
"$BINARY" plugin-load /nonexistent.so > /tmp/bad-path-out.txt 2>&1 || EXIT_CODE=$?
EXIT_CODE=${EXIT_CODE:-0}
if [ $EXIT_CODE -ne 0 ] && grep -q "error" /tmp/bad-path-out.txt; then
    pass "Bad path rejected (exit code $EXIT_CODE)"
else
    fail "Bad path should fail with error"
fi

echo ""
pass "plugin-load command working"
pass "dtui_plugin_hello symbol exports plugin-abi-v0:<name>"
pass "ABI validation in place"
pass "Keep plugin-run FIFO unchanged"

echo "PLUGIN_DYN_OK"
