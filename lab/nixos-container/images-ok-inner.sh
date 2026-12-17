#!/usr/bin/env bash
# Graphics protocol detection test: scan-graphics CLI.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"

echo "=== Testing scan-graphics CLI ==="

# Test Kitty detection
echo -n "Kitty: "
printf '\x1b_Ga=T,f=100;AA\x1b\\' | "$BIN" scan-graphics | grep -q "kitty" && echo "PASS" || (echo "FAIL"; exit 1)

# Test Sixel detection
echo -n "Sixel: "
printf '\x1bPq"1;1;1;1#0;2;0;0;0#0~~~\x1b\\' | "$BIN" scan-graphics | grep -q "sixel" && echo "PASS" || (echo "FAIL"; exit 1)

# Test no graphics
echo -n "No graphics: "
printf 'hello world' | "$BIN" scan-graphics | grep -q "none" && echo "PASS" || (echo "FAIL"; exit 1)

# Test mixed graphics (should detect both)
echo -n "Mixed: "
result=$(printf 'text\x1b_Ga=T;AA\x1b\\\\more\x1bPq"1;1#0~\x1b\\\\end' | "$BIN" scan-graphics)
echo "$result" | grep -q "kitty" && echo "$result" | grep -q "sixel" && echo "PASS" || (echo "FAIL"; exit 1)

echo "IMAGES_OK"
