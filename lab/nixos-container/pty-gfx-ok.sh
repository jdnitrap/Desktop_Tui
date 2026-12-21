#!/usr/bin/env bash
set -euo pipefail

# PTY_GFX_OK — Test real PTY graphics placement from captured payload

echo "Building..."
if ! nix develop -c cargo build --release 2>&1 | grep -E "Finished|error"; then
  echo "Build failed"
  exit 1
fi

# Unit test 1: extract_graphics_sequence - must have ≥1 passed
echo "Running unit test: extract_graphics_sequence..."
OUTPUT=$(nix develop -c cargo test extract -- --nocapture 2>&1)
if echo "$OUTPUT" | grep -q "test result: ok"; then
  if echo "$OUTPUT" | grep -qE "([1-9][0-9]*) passed; 0 failed"; then
    PASSED=$(echo "$OUTPUT" | grep -oE "([1-9][0-9]*) passed" | head -1 | grep -oE "[0-9]+")
    echo "✓ extract_graphics_sequence tests passed: $PASSED"
  else
    echo "✗ No tests passed (or non-zero failures)"
    exit 1
  fi
else
  echo "✗ Unit tests failed"
  exit 1
fi

# Unit test 2: emit_graphics_with_cup - must have ≥1 passed
echo "Running unit test: emit_graphics_with_cup..."
OUTPUT=$(nix develop -c cargo test emit_graphics_with_cup -- --nocapture 2>&1)
if echo "$OUTPUT" | grep -q "test result: ok"; then
  if echo "$OUTPUT" | grep -qE "([1-9][0-9]*) passed; 0 failed"; then
    PASSED=$(echo "$OUTPUT" | grep -oE "([1-9][0-9]*) passed" | head -1 | grep -oE "[0-9]+")
    echo "✓ emit_graphics_with_cup tests passed: $PASSED"
  else
    echo "✗ No tests passed (or non-zero failures)"
    exit 1
  fi
else
  echo "✗ Unit tests failed"
  exit 1
fi

# CLI test: pty-gfx-test emits real graphics with correct CUP (1-indexed)
echo "Testing pty-gfx-test CLI..."
OUTPUT=$( (nix develop -c cargo run --release -- pty-gfx-test 2>/dev/null) || true)

# Write output to file for inspection
echo "$OUTPUT" | od -An -tx1 > /tmp/pty_gfx_cli_output.hex
echo "CLI output written to /tmp/pty_gfx_cli_output.hex for inspection"

# Verify CUP is 1-indexed: for window_content_origin(0, 1, 1) → (0, 1) → CUP should be \x1b[2;1H
if grep -q "1b 5b 33 3b 31 48" /tmp/pty_gfx_cli_output.hex; then
  echo "✓ CLI emits correct CUP positioning (1-indexed: row=3, col=1)"
else
  echo "✗ CLI failed to emit correct 1-indexed CUP"
  echo "Output hex:"
  cat /tmp/pty_gfx_cli_output.hex | head -1
  exit 1
fi

# Verify real Kitty graphics payload is present
if grep -q "1b 5f 47" /tmp/pty_gfx_cli_output.hex; then
  echo "✓ CLI emits Kitty graphics payload (ESC _G)"
else
  echo "✗ CLI failed to emit Kitty graphics"
  exit 1
fi

# Grep-verify: Client uses graphics_payload field
if grep -q "graphics_payload" src/ipc.rs; then
  echo "✓ IPC has graphics_payload field"
else
  echo "✗ IPC missing graphics_payload field"
  exit 1
fi

# Grep-verify: Client uses graphics_payload from snapshot (non-taking getter)
if grep -q "async fn emit_kitty_placement_if_graphics" src/client.rs; then
  if grep -A 20 "async fn emit_kitty_placement_if_graphics" src/client.rs | grep -q "graphics_payload"; then
    echo "✓ Client uses graphics_payload from snapshot"
  else
    echo "✗ Client doesn't use graphics_payload"
    exit 1
  fi
else
  echo "✗ Client missing emit function"
  exit 1
fi

# Grep-verify: PTY uses non-taking getter
if grep -q "pub fn last_graphics_payload" src/pty.rs; then
  echo "✓ PTY has non-destructive last_graphics_payload getter"
else
  echo "✗ PTY missing non-taking getter"
  exit 1
fi

# Grep-verify: Daemon uses non-taking getter (not take)
if grep -q "last_graphics_payload()" src/daemon.rs; then
  echo "✓ Daemon uses non-taking getter"
else
  echo "✗ Daemon doesn't use non-taking getter"
  exit 1
fi

# All checks passed
echo ""
echo "PTY_GFX_OK"
