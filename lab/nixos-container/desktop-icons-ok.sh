#!/usr/bin/env bash
set -euo pipefail

# DESKTOP_ICONS_OK — Test desktop icon grid rendering and click handling
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Desktop icons (DESKTOP_ICONS_OK) ==="

echo "Building..."
if ! nix develop -c cargo build --quiet > /tmp/desktop-icons-build.log 2>&1; then
  echo "✗ Build failed"
  tail -20 /tmp/desktop-icons-build.log
  exit 1
fi
echo "✓ Build successful"

# Config field validation
echo "Checking config structure..."
if grep -q "pub struct DesktopIcon" src/config.rs; then
  echo "✓ DesktopIcon struct exists"
else
  echo "✗ DesktopIcon struct missing"
  exit 1
fi

if grep -q "pub desktop_icons: Vec<DesktopIcon>" src/config.rs; then
  echo "✓ Config field desktop_icons exists"
else
  echo "✗ Config field desktop_icons missing"
  exit 1
fi

# Rendering module validation
echo "Checking rendering module..."
if grep -q "pub fn draw_desktop_icons" src/desktop_icons.rs; then
  echo "✓ draw_desktop_icons function exists"
else
  echo "✗ draw_desktop_icons function missing"
  exit 1
fi

if grep -q "pub fn layout_icons" src/desktop_icons.rs; then
  echo "✓ layout_icons function exists"
else
  echo "✗ layout_icons function missing"
  exit 1
fi

if grep -q "pub fn hit_test" src/desktop_icons.rs; then
  echo "✓ hit_test function exists"
else
  echo "✗ hit_test function missing"
  exit 1
fi

# Client integration validation
echo "Checking client integration..."
if grep -q "desktop_icons: Vec<crate::config::DesktopIcon>" src/client.rs; then
  echo "✓ Client field desktop_icons exists"
else
  echo "✗ Client field desktop_icons missing"
  exit 1
fi

if grep -q "crate::desktop_icons::draw_desktop_icons" src/client.rs; then
  echo "✓ Client calls draw_desktop_icons"
else
  echo "✗ Client doesn't call draw_desktop_icons"
  exit 1
fi

if grep -q "crate::desktop_icons::hit_test" src/client.rs; then
  echo "✓ Client calls hit_test for click handling"
else
  echo "✗ Client doesn't call hit_test"
  exit 1
fi

# CLI command validation
echo "Checking CLI command..."
if grep -q '"desktop-icons-test"' src/main.rs; then
  echo "✓ CLI command desktop-icons-test registered"
else
  echo "✗ CLI command not registered"
  exit 1
fi

if grep -q "fn desktop_icons_test_command" src/main.rs; then
  echo "✓ CLI command handler exists"
else
  echo "✗ CLI command handler missing"
  exit 1
fi

# CLI test: desktop-icons-test shows grid info
echo "Testing desktop-icons-test CLI..."
OUTPUT=$(nix develop -c cargo run --quiet -- desktop-icons-test 2>/dev/null || true)
if echo "$OUTPUT" | grep -q "Desktop icons count"; then
  echo "✓ CLI reports desktop icons count"
else
  echo "✗ CLI output missing icon count"
  echo "Output: $OUTPUT"
  exit 1
fi

if echo "$OUTPUT" | grep -q "Grid cells"; then
  echo "✓ CLI reports grid cells"
else
  echo "✗ CLI output missing grid cells"
  exit 1
fi

# Validation: 12-icon cap
if grep -q "max_icons = (ICON_GRID_COLS \* ICON_GRID_ROWS) as usize" src/desktop_icons.rs; then
  echo "✓ Icon grid capped at ICON_GRID_COLS * ICON_GRID_ROWS"
else
  echo "✗ Icon grid cap logic missing"
  exit 1
fi

# Check for no stub/TODO comments
if grep -qE "(TODO|FIXME|stub)" src/desktop_icons.rs; then
  echo "✗ Found TODO/FIXME/stub in desktop_icons.rs"
  grep -nE "(TODO|FIXME|stub)" src/desktop_icons.rs | head -3
  exit 1
fi
echo "✓ No stub/TODO/FIXME in desktop_icons.rs"

# Unit tests: must have passed tests
echo "Running unit tests..."
TEST_OUTPUT=$(nix develop -c cargo test desktop_icons 2>&1)

if echo "$TEST_OUTPUT" | grep -q "test result: ok"; then
  PASSED=$(echo "$TEST_OUTPUT" | grep -oP 'test result: ok\. \K\d+' | head -1)
  if [ -n "$PASSED" ] && [ "$PASSED" -gt 0 ]; then
    echo "✓ Unit tests passed ($PASSED passed)"
  else
    echo "✗ No unit tests found"
    exit 1
  fi
else
  echo "✗ Unit tests FAILED"
  echo "$TEST_OUTPUT" | tail -20
  exit 1
fi

# Assert click handler guards on tiled_count == 0
echo "Checking click guard..."
if grep -q "let tiled_count = workspace.windows.iter().filter(|w| !w.is_floating).count();" src/client.rs; then
  echo "✓ Client checks tiled_count"
else
  echo "✗ Client missing tiled_count check"
  exit 1
fi

if grep -q "if tiled_count == 0" src/client.rs; then
  echo "✓ Client gates icon click on tiled_count == 0"
else
  echo "✗ Client missing tiled_count == 0 guard"
  exit 1
fi

# Assert PNG place wiring
echo "Checking PNG placement wiring..."
if grep -q "crate::wallpaper::decode_png_wallpaper(path, 16, 16)" src/client.rs && \
   grep -q "self.desktop_icons\[cell_idx\].icon" src/client.rs; then
  echo "✓ PNG decode wired for desktop icons"
else
  echo "✗ PNG decode not wired"
  exit 1
fi

if grep -q "crate::wallpaper::kitty_place_png_at" src/client.rs && \
   grep -q "cell.x" src/client.rs && grep -q "cell.y" src/client.rs; then
  echo "✓ Kitty place wired for desktop icon cells"
else
  echo "✗ Kitty place not wired"
  exit 1
fi

if grep -q "desktop_icons_png_placed" src/client.rs; then
  echo "✓ PNG placement flag exists"
else
  echo "✗ PNG placement flag missing"
  exit 1
fi

# All checks passed
echo ""
echo "DESKTOP_ICONS_OK"
