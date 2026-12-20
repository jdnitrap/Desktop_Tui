#!/usr/bin/env bash
# PNG wallpaper decode → Kitty place — run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== PNG Wallpaper Support (PNG_WALL_OK) ==="

echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

echo "Checking wallpaper-png feature..."
if grep -q 'wallpaper-png' Cargo.toml && grep -q 'default = \["wallpaper-png"\]' Cargo.toml; then
    echo "✓ wallpaper-png in default features"
else
    echo "✗ wallpaper-png not default"
    exit 1
fi

echo "Running decode + place unit tests..."
if ! nix develop -c cargo test --quiet 'wallpaper::' 2>&1 | tee /tmp/png_wall_test.log | grep -q "test result: ok"; then
    echo "✗ Unit tests failed"
    cat /tmp/png_wall_test.log
    exit 1
fi
echo "✓ wallpaper:: unit tests ok"

echo "Running png-wall-test CLI..."
nix develop -c cargo run --quiet -- png-wall-test 2>/dev/null > /tmp/png_wall_out.bin

if ! od -An -tx1 /tmp/png_wall_out.bin | tr -s ' \n' ' ' | grep -q "1b 5f 47"; then
    # ESC _ G
    if ! grep -aPq '\x1b_G' /tmp/png_wall_out.bin; then
        echo "✗ Kitty APC start (ESC _ G) not found"
        od -c /tmp/png_wall_out.bin | head -5
        exit 1
    fi
fi
echo "✓ Kitty APC start (ESC _ G) found"

if ! grep -aq 'a=T,f=24,s=2,v=2' /tmp/png_wall_out.bin; then
    echo "✗ Kitty params a=T,f=24,s=2,v=2 missing"
    strings /tmp/png_wall_out.bin | head -5
    exit 1
fi
echo "✓ Kitty params s=2,v=2 (2×2 decode) found"

if ! grep -aq 'C=0,R=1' /tmp/png_wall_out.bin; then
    echo "✗ Kitty place C=0,R=1 missing"
    exit 1
fi
echo "✓ Place at C=0,R=1"

# Terminator ESC \
if ! od -An -tx1 /tmp/png_wall_out.bin | tr -s ' \n' ' ' | grep -q "1b 5c"; then
    if ! grep -aPq '\x1b\\' /tmp/png_wall_out.bin; then
        echo "✗ Kitty terminator (ESC \\) not found"
        exit 1
    fi
fi
echo "✓ Kitty terminator (ESC \\) found"

echo "Checking client integration..."
if ! grep -q "decode_png_wallpaper" src/client.rs; then
    echo "✗ Client does not call decode_png_wallpaper"
    exit 1
fi
if ! grep -q "kitty_place_png_at" src/client.rs; then
    echo "✗ Client does not call kitty_place_png_at"
    exit 1
fi
if ! grep -q "wallpaper_png_placed" src/client.rs; then
    echo "✗ Client does not track wallpaper_png_placed"
    exit 1
fi
# Must use returned (width, height) — not hardcoded height=24
if grep -qE 'let height = 24u32' src/client.rs; then
    echo "✗ Client hardcodes height=24 (must use decode dims)"
    exit 1
fi
echo "✓ Client wires decode → place with returned dims"

echo ""
echo "✓ All checks passed!"
echo "PNG_WALL_OK"
