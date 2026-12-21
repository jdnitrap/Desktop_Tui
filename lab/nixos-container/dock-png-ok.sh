#!/usr/bin/env bash
set -euo pipefail

# DOCK_PNG_OK — Test PNG dock icon placement
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Dock PNG icons (DOCK_PNG_OK) ==="

echo "Building..."
if ! nix develop -c cargo build --quiet > /tmp/dock-png-build.log 2>&1; then
  echo "✗ Build failed"
  tail -20 /tmp/dock-png-build.log
  exit 1
fi
echo "✓ Build successful"

# CLI test: dock-png-test writes Kitty APC with tiny PNG (binary-safe)
echo "Testing dock-png-test CLI..."
nix develop -c cargo run --quiet -- dock-png-test > /tmp/dock_png_out.bin 2>/dev/null
if ! grep -aPq '\x1b_G' /tmp/dock_png_out.bin; then
  echo "✗ CLI failed to generate Kitty APC"
  od -c /tmp/dock_png_out.bin | head -5
  exit 1
fi
echo "✓ CLI writes Kitty APC"

if ! grep -aq 's=2,v=2' /tmp/dock_png_out.bin; then
  echo "✗ Kitty protocol missing s=2,v=2"
  exit 1
fi
echo "✓ Kitty protocol has s=2,v=2"

if ! grep -aq 'C=17,R=1' /tmp/dock_png_out.bin; then
  echo "✗ Kitty place C=17,R=1 missing"
  exit 1
fi
echo "✓ Place at C=17,R=1"

# Client uses workspace_chrome for dock row (not bare rows-1)
if ! grep -q 'workspace_chrome' src/client.rs || ! grep -q 'dock_row' src/client.rs; then
  echo "✗ Client must compute dock_row via workspace_chrome"
  exit 1
fi
echo "✓ dock_row via workspace_chrome"

# Grep-verify: config field exists
if grep -q "pub dock_icon_paths: Vec<String>" src/config.rs; then
  echo "✓ Config field dock_icon_paths exists"
else
  echo "✗ Config field missing"
  exit 1
fi

# Grep-verify: client fields exist
if grep -q "dock_png_placed: bool" src/client.rs; then
  echo "✓ Client field dock_png_placed exists"
else
  echo "✗ Client field dock_png_placed missing"
  exit 1
fi

if grep -q "dock_icon_paths: Vec<String>" src/client.rs; then
  echo "✓ Client field dock_icon_paths exists"
else
  echo "✗ Client field dock_icon_paths missing"
  exit 1
fi

# Grep-verify: kitty_place_png_at function exists
if grep -q "fn kitty_place_png_at" src/wallpaper.rs; then
  echo "✓ Function kitty_place_png_at exists"
else
  echo "✗ Function kitty_place_png_at missing"
  exit 1
fi

# Grep-verify: PNG placement logic in event loop
if grep -q "if !self.dock_png_placed && self.dock_icons && !self.dock_icon_paths.is_empty()" src/client.rs; then
  echo "✓ PNG placement logic in event loop"
else
  echo "✗ PNG placement logic missing"
  exit 1
fi

# All checks passed
echo ""
echo "DOCK_PNG_OK"
