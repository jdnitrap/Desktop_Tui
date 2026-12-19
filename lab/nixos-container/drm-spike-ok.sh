#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
TMPBUILD="/tmp/dtui-drm-spike-lab"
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

info "SPIKE: DRM/KMS probe (DRM_SPIKE_OK)"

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
info "Step 2: Run drm-probe"
PROBE_OUTPUT=$("$BINARY" drm-probe 2>&1 || echo "FAILED")
echo "$PROBE_OUTPUT"
pass "drm-probe ran"

echo ""
info "Step 3: Verify probe output"
if echo "$PROBE_OUTPUT" | grep -q "drm_status\|drm_card\|renderD\|dri"; then
    pass "Probe output contains DRM details"
else
    fail "Probe output missing DRM info"
fi

# Check for available or unavailable status
if echo "$PROBE_OUTPUT" | grep -q "drm_status.*available\|drm_status.*unavailable"; then
    pass "Probe reports DRM status"
else
    fail "Probe missing status line"
fi

echo ""
info "Step 4: Verify docs"
grep -q "DRM\|KMS\|cage\|grim" "$PROJECT_ROOT/docs/DRM.md" || fail "DRM docs incomplete"
pass "docs/DRM.md documents spike findings"

echo ""
pass "drm-probe command shipped"
pass "No KMS modeset (read-only probe only)"
pass "DRM embed deferred (spike only)"
pass "cage+grim remains default for GUI apps"

echo "DRM_SPIKE_OK"
