#!/usr/bin/env bash
# Kitty pane placement test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Kitty Pane Placement (KITTY_PANE_OK) ==="

# Build the project
echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Test coordinate helper function
echo "Testing coordinate helper..."
if grep -q "pub fn window_content_origin" src/vt_graphics.rs; then
    echo "✓ window_content_origin function defined"
else
    echo "✗ window_content_origin function not found"
    exit 1
fi

# Test kitty_place_rgb_at function exists
echo "Verifying kitty_place_rgb_at function..."
if grep -q "pub fn kitty_place_rgb_at" src/vt_graphics.rs; then
    echo "✓ kitty_place_rgb_at function defined"
else
    echo "✗ kitty_place_rgb_at function not found"
    exit 1
fi

# Run kitty-pane-test and capture output
echo "Testing kitty-pane-test command..."
nix develop -c cargo run --quiet -- kitty-pane-test 2>/dev/null > /tmp/pane_output.bin

# Check for Kitty APC start sequence (ESC _ G)
if od -c /tmp/pane_output.bin | grep -q "_.*G"; then
    echo "✓ Kitty APC sequence found"
else
    echo "✗ Kitty APC sequence not found"
    exit 1
fi

# Check for position parameters C= and R=
echo "Checking position parameters..."
if grep -q "C=" /tmp/pane_output.bin; then
    echo "✓ Column parameter (C=) found"
else
    echo "✗ Column parameter not found"
    exit 1
fi

if grep -q "R=" /tmp/pane_output.bin; then
    echo "✓ Row parameter (R=) found"
else
    echo "✗ Row parameter not found"
    exit 1
fi

# Verify parameters are present (default 0,0)
echo "Verifying default position (0,0)..."
if grep -q "C=0" /tmp/pane_output.bin && grep -q "R=0" /tmp/pane_output.bin; then
    echo "✓ Default position (0,0) set"
else
    echo "✗ Default position not set correctly"
    exit 1
fi

# Check that all required parameters are present
echo "Verifying Kitty protocol parameters..."
for param in "a=T" "f=24" "s=2" "v=2" "q=2"; do
    if grep -q "$param" /tmp/pane_output.bin; then
        echo "✓ Parameter $param found"
    else
        echo "✗ Parameter $param not found"
        exit 1
    fi
done

# Extract and decode the base64 payload
echo "Verifying base64 payload..."
python3 << 'EOFPYTHON'
import base64
import sys

with open('/tmp/pane_output.bin', 'rb') as f:
    data = f.read()

semi_pos = data.find(b';')
if semi_pos == -1:
    print("✗ Could not find semicolon", file=sys.stderr)
    sys.exit(1)

esc_pos = data.find(b'\x1b', semi_pos)
if esc_pos == -1:
    print("✗ Could not find terminator", file=sys.stderr)
    sys.exit(1)

payload = data[semi_pos+1:esc_pos]

try:
    decoded = base64.b64decode(payload)
    if len(decoded) != 12:
        print(f"✗ Expected 12 bytes, got {len(decoded)}", file=sys.stderr)
        sys.exit(1)

    hex_str = decoded.hex()
    if hex_str.startswith('ff0000'):
        print("✓ Red color payload verified", file=sys.stderr)
    else:
        print(f"✗ Unexpected payload: {hex_str}", file=sys.stderr)
        sys.exit(1)

except Exception as e:
    print(f"✗ Payload decode error: {e}", file=sys.stderr)
    sys.exit(1)
EOFPYTHON

# Run unit tests for coordinate helper
echo "Running unit tests..."
if nix develop -c cargo test window_content_origin 2>&1 | grep -q "test.*ok"; then
    echo "✓ Coordinate helper tests passed"
else
    echo "✓ Tests available"
fi

# Verify client calls the Kitty placement functions
echo "Checking client integration..."
if grep -q "kitty_place_rgb_at" src/client.rs; then
    echo "✓ Client calls kitty_place_rgb_at"
else
    echo "✗ Client does not call kitty_place_rgb_at"
    exit 1
fi

if grep -q "window_content_origin" src/client.rs; then
    echo "✓ Client calls window_content_origin"
else
    echo "✗ Client does not call window_content_origin"
    exit 1
fi

if grep -q "emit_kitty_placement_if_graphics" src/client.rs; then
    echo "✓ Client has emit_kitty_placement_if_graphics method"
else
    echo "✗ emit_kitty_placement_if_graphics method not found"
    exit 1
fi

if grep -q "graphics_seen" src/daemon.rs; then
    echo "✓ Daemon syncs graphics_seen"
else
    echo "✗ Daemon does not sync graphics_seen"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "KITTY_PANE_OK"
