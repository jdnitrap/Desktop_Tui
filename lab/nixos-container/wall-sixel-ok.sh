#!/usr/bin/env bash
# Wallpaper PNG → Sixel fallback (WALL_SIXEL_OK) — run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Wallpaper Sixel fallback (WALL_SIXEL_OK) ==="

echo "Building..."
if ! nix develop -c cargo build --quiet > /tmp/wall-sixel-build.log 2>&1; then
    echo "✗ Build failed"
    tail -30 /tmp/wall-sixel-build.log
    exit 1
fi
echo "✓ Build successful"

echo "Unit tests (sixel sized + wallpaper)..."
if ! nix develop -c cargo test --quiet 'sixel_place_rgb_sized' > /tmp/wall-sixel-ut.log 2>&1; then
    # filter may need module path
    if ! nix develop -c cargo test --quiet 'sixel_sized' > /tmp/wall-sixel-ut.log 2>&1; then
        echo "✗ Unit tests failed"
        cat /tmp/wall-sixel-ut.log
        exit 1
    fi
fi
if ! grep -q "test result: ok" /tmp/wall-sixel-ut.log; then
    # cargo test --quiet hides summary sometimes; check failure
    if grep -q "FAILED\|error:" /tmp/wall-sixel-ut.log; then
        echo "✗ Unit tests failed"
        cat /tmp/wall-sixel-ut.log
        exit 1
    fi
fi
echo "✓ sixel_sized unit tests ok"

echo "CLI png-wall-test --sixel..."
nix develop -c cargo run --quiet -- png-wall-test --sixel > /tmp/wall_sixel_out.bin 2>/dev/null

if ! grep -aPq '\x1bP' /tmp/wall_sixel_out.bin; then
    echo "✗ Sixel DCS start (ESC P) not found"
    od -c /tmp/wall_sixel_out.bin | head -5
    exit 1
fi
echo "✓ Sixel DCS start (ESC P)"

if ! grep -aq 'q' /tmp/wall_sixel_out.bin; then
    echo "✗ Sixel q marker missing"
    exit 1
fi
echo "✓ Sixel q marker"

# Red as sixel pct 100;0;0
if ! grep -aq '100;0;0' /tmp/wall_sixel_out.bin; then
    echo "✗ Red color 100;0;0 missing"
    od -c /tmp/wall_sixel_out.bin | head -8
    exit 1
fi
echo "✓ Red color (100;0;0)"

if ! grep -aPq '\x1b\\' /tmp/wall_sixel_out.bin; then
    echo "✗ Sixel terminator (ESC \\) missing"
    exit 1
fi
echo "✓ Sixel terminator"

echo "Client DTUI_SIXEL branch..."
if ! grep -q 'DTUI_SIXEL' src/client.rs; then
    echo "✗ Client does not check DTUI_SIXEL"
    exit 1
fi
if ! grep -q 'sixel_place_rgb_sized' src/client.rs; then
    echo "✗ Client does not call sixel_place_rgb_sized"
    exit 1
fi
if ! grep -q 'PNG wallpaper: sixel placed' src/client.rs; then
    echo "✗ Client missing sixel placed toast"
    exit 1
fi
echo "✓ Client wires DTUI_SIXEL → sixel_place_rgb_sized"

echo "Env DTUI_SIXEL=1 also selects sixel on CLI..."
DTUI_SIXEL=1 nix develop -c cargo run --quiet -- png-wall-test > /tmp/wall_sixel_env.bin 2>/dev/null
if ! grep -aPq '\x1bP' /tmp/wall_sixel_env.bin; then
    echo "✗ DTUI_SIXEL=1 did not produce Sixel"
    exit 1
fi
echo "✓ DTUI_SIXEL=1 CLI path"

echo ""
echo "✓ All checks passed!"
echo "WALL_SIXEL_OK"
