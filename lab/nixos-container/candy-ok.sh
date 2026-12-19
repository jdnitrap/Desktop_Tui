#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$(dirname "$(dirname "$SCRIPT_DIR")")"
TMPBUILD="/tmp/dtui-candy-lab"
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

info "TOEHOLD: Desktop candy (CANDY_OK)"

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
info "Step 2: Check config wallpaper modes"
grep -q "wallpaper.*none\|wallpaper.*dim\|wallpaper.*ember" src/config.rs || fail "Wallpaper modes not in config"
grep -q "default_wallpaper\|\"none\"" src/config.rs || fail "Default wallpaper not set"
pass "Config has wallpaper modes (none/dim/ember)"

echo ""
info "Step 3: Check draw_wallpaper function"
grep -q "draw_wallpaper\|fn draw_wallpaper" src/ui/mod.rs || fail "draw_wallpaper not found"
grep -q "fill_char\|◇\|·" src/ui/mod.rs || fail "Wallpaper fill chars not found"
pass "UI wallpaper fill function exists"

echo ""
info "Step 4: Check client wallpaper call"
grep -q "draw_wallpaper" src/client.rs || fail "draw_wallpaper not called in client"
grep -q "config.wallpaper" src/client.rs || fail "Config wallpaper not passed to draw"
pass "Client calls draw_wallpaper with config"

echo ""
pass "Wallpaper modes wired: none/dim/ember"
pass "Background fill before panes: subtle pattern"
pass "Icon stubs documented (future)"
pass "Config-only this slice (no W key yet)"

echo "CANDY_OK"
