#!/usr/bin/env bash
set -euo pipefail

BIN="${1:-/repo/target/debug/desktop-tui}"

echo "=== Testing scan-graphics with preview ==="

# Create a Kitty graphics sequence with size info
KITTY_SEQ=$'\x1b_Ga=T;s=256;v=200;data\x1b\\'

# Pipe to scan-graphics and capture output
OUTPUT=$(echo -n "$KITTY_SEQ" | "$BIN" scan-graphics)

echo "Output:"
echo "$OUTPUT"

# Check for required markers
if echo "$OUTPUT" | grep -q "^kitty$"; then
    echo "✓ Detected kitty graphics"
else
    echo "✗ Failed to detect kitty"
    exit 1
fi

if echo "$OUTPUT" | grep -q "^preview:$"; then
    echo "✓ Found preview section"
else
    echo "✗ No preview section"
    exit 1
fi

if echo "$OUTPUT" | grep -q "Kitty.*256.*200"; then
    echo "✓ Preview shows size info"
else
    echo "✗ Preview missing size"
    exit 1
fi

if echo "$OUTPUT" | grep -q "▁▂▃▄"; then
    echo "✓ Preview shows half-blocks"
else
    echo "✗ Preview missing half-blocks"
    exit 1
fi

echo "GRAPHICS_DRAW_OK"
echo "SMOKE_IPC_OK"
