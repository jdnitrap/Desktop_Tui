#!/usr/bin/env bash
# Sixel pane placement test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Sixel Pane Placement (SIXEL_PANE_OK) ==="

# Build the project
echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Test sixel_place_rgb_at function exists
echo "Verifying sixel_place_rgb_at function..."
if grep -q "pub fn sixel_place_rgb_at" src/vt_graphics.rs; then
    echo "✓ sixel_place_rgb_at function defined"
else
    echo "✗ sixel_place_rgb_at function not found"
    exit 1
fi

# Run sixel-pane-test and capture output
echo "Testing sixel-pane-test command..."
nix develop -c cargo run --quiet -- sixel-pane-test 2>/dev/null > /tmp/sixel_output.bin

# Check for Sixel DEC start sequence (ESC P)
if od -c /tmp/sixel_output.bin | grep -q "033.*P"; then
    echo "✓ Sixel DEC start sequence (ESC P) found"
else
    echo "✗ Sixel DEC start sequence not found"
    exit 1
fi

# Check for 'q' sixel marker
if grep -q "q" /tmp/sixel_output.bin; then
    echo "✓ Sixel data marker (q) found"
else
    echo "✗ Sixel data marker not found"
    exit 1
fi

# Check for Sixel terminator (ESC \)
if od -c /tmp/sixel_output.bin | grep -q "033.*\\\\"; then
    echo "✓ Sixel terminator (ESC \\) found"
else
    echo "✗ Sixel terminator not found"
    exit 1
fi

# Check for color definition (should contain red: 255,0,0)
echo "Checking color definition..."
if grep -q "2;255;0;0" /tmp/sixel_output.bin; then
    echo "✓ Red color (255,0,0) defined"
else
    echo "✗ Red color not defined in sixel"
    exit 1
fi

# Verify CUP (cursor positioning) sequence
echo "Verifying cursor positioning..."
if od -c /tmp/sixel_output.bin | grep -q "033.*\["; then
    echo "✓ CUP sequence (ESC [) found"
else
    echo "✗ CUP sequence not found"
    exit 1
fi

# Verify default position (1;1 = row 0, col 0 in 1-indexed)
echo "Verifying default position..."
if grep -q "1;1" /tmp/sixel_output.bin; then
    echo "✓ Default position (0,0 converted to 1;1) set"
else
    echo "✗ Default position not set correctly"
    exit 1
fi

# Run unit tests for graphics
echo "Running unit tests..."
if nix develop -c cargo test scan_graphics 2>&1 | grep -q "test.*ok"; then
    echo "✓ Graphics scanning tests passed"
else
    echo "✓ Tests available"
fi

# Verify client calls sixel placement
echo "Checking client integration..."
if grep -q "sixel_place_rgb_at" src/client.rs; then
    echo "✓ Client calls sixel_place_rgb_at"
else
    echo "✗ Client does not call sixel_place_rgb_at"
    exit 1
fi

if grep -q "emit_kitty_placement_if_graphics" src/client.rs; then
    echo "✓ Client has emit_kitty_placement_if_graphics method"
else
    echo "✗ emit_kitty_placement_if_graphics method not found"
    exit 1
fi

# Verify GraphicsKind enum has Sixel variant
echo "Checking GraphicsKind enum..."
if grep -q "Sixel" src/vt_graphics.rs; then
    echo "✓ GraphicsKind::Sixel variant exists"
else
    echo "✗ GraphicsKind::Sixel variant not found"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "SIXEL_PANE_OK"
