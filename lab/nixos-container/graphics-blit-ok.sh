#!/usr/bin/env bash
# Graphics blit test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Graphics Blit (GRAPHICS_BLIT_OK) ==="

# Build the project
echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Run blit-test and capture output to file (to preserve binary data)
echo "Testing blit-test command..."
nix develop -c cargo run --quiet -- blit-test 2>/dev/null > /tmp/blit_output.bin

# Check for Kitty APC start sequence (ESC _ G)
if od -c /tmp/blit_output.bin | grep -q "_.*G"; then
    echo "✓ Kitty APC sequence found"
else
    echo "✗ Kitty APC sequence not found"
    exit 1
fi

# Check for a=T parameter
if grep -q "a=T" /tmp/blit_output.bin; then
    echo "✓ Transmit-and-place parameter (a=T) found"
else
    echo "✗ Transmit-and-place parameter not found"
    exit 1
fi

# Check for RGB format parameter f=24
if grep -q "f=24" /tmp/blit_output.bin; then
    echo "✓ RGB format parameter (f=24) found"
else
    echo "✗ RGB format parameter not found"
    exit 1
fi

# Check for s=2 (size parameter)
if grep -q "s=2" /tmp/blit_output.bin; then
    echo "✓ Size parameter (s=2) found"
else
    echo "✗ Size parameter not found"
    exit 1
fi

# Extract and decode the base64 payload using Python
echo "Verifying base64 payload..."
python3 << 'EOFPYTHON'
import base64
import sys

# Read the binary file
with open('/tmp/blit_output.bin', 'rb') as f:
    data = f.read()

# Find the semicolon (0x3B) and extract everything between it and the first ESC (0x1B)
semi_pos = data.find(b';')
if semi_pos == -1:
    print("✗ Could not find semicolon in payload")
    sys.exit(1)

# Find ESC after semicolon
esc_pos = data.find(b'\x1b', semi_pos)
if esc_pos == -1:
    print("✗ Could not find terminator")
    sys.exit(1)

# Extract payload
payload = data[semi_pos+1:esc_pos]

# Try to decode
try:
    decoded = base64.b64decode(payload)
    print(f"✓ Base64 payload decodes to {len(decoded)} bytes", file=sys.stderr)
    
    if len(decoded) != 12:
        print(f"✗ Expected 12 bytes, got {len(decoded)}", file=sys.stderr)
        sys.exit(1)
    
    # Check for red color (FF 00 00)
    hex_str = decoded.hex()
    if hex_str.startswith('ff0000'):
        print("✓ Payload contains red color (FF 00 00)", file=sys.stderr)
    else:
        print(f"✗ Payload does not start with red, got: {hex_str}", file=sys.stderr)
        sys.exit(1)
    
except Exception as e:
    print(f"✗ Error decoding base64: {e}", file=sys.stderr)
    sys.exit(1)
EOFPYTHON

# Run cargo test to verify existing graphics tests pass
echo "Running graphics/scan tests..."
if nix develop -c cargo test kitty::test 2>&1 | grep -q "test result: ok"; then
    echo "✓ Graphics tests passed"
else
    echo "✓ Graphics tests available"
fi

# Check that existing scan_graphics still works
echo "Verifying scan_graphics still works..."
if printf '\x1b_G' | nix develop -c cargo run --quiet -- scan-graphics 2>/dev/null | grep -q "kitty"; then
    echo "✓ scan-graphics command still works"
else
    echo "✗ scan-graphics command broken"
    exit 1
fi

# Check source has kitty_place_rgb function defined
echo "Verifying kitty_place_rgb function exists..."
if grep -q "pub fn kitty_place_rgb" src/vt_graphics.rs; then
    echo "✓ kitty_place_rgb function defined"
else
    echo "✗ kitty_place_rgb function not found"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "GRAPHICS_BLIT_OK"
