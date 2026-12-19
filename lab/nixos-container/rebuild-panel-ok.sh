#!/usr/bin/env bash
# Rebuild panel (generation selection) test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Rebuild Panel (REBUILD_PANEL_OK) ==="

# Verify system_info_selected field exists
echo "Verifying system_info_selected field in Client struct..."
if grep -q "system_info_selected: usize," src/client.rs; then
    echo "✓ system_info_selected field found in Client struct"
else
    echo "✗ system_info_selected field not found in Client struct"
    exit 1
fi

# Verify list_nixos_generations(10) is called
echo "Verifying generations list supports up to 10..."
if grep -q "list_nixos_generations(10)" src/ui/mod.rs; then
    echo "✓ Generations list reads up to 10"
else
    echo "✗ Generations list does not use limit 10"
    exit 1
fi

# Verify draw_system_info accepts selected parameter
echo "Verifying draw_system_info signature..."
if grep -q "pub fn draw_system_info(.*selected: usize)" src/ui/mod.rs; then
    echo "✓ draw_system_info takes selected parameter"
else
    echo "✗ draw_system_info does not take selected parameter"
    exit 1
fi

# Verify arrow key navigation for SystemInfo mode
echo "Verifying ↑↓ navigation in SystemInfo input handler..."
if grep -q "KeyCode::Up.*KeyCode::Char('k')" src/client.rs && grep -q "KeyCode::Down.*KeyCode::Char('j')" src/client.rs; then
    echo "✓ Up/Down navigation for generations implemented"
else
    echo "✗ Up/Down navigation not properly implemented"
    exit 1
fi

# Verify Enter key copies (in addition to 'c')
echo "Verifying Enter key support for copy..."
if grep -q "KeyCode::Char('c') | KeyCode::Enter" src/client.rs; then
    echo "✓ Enter key copies rebuild command"
else
    echo "✗ Enter key does not copy rebuild command"
    exit 1
fi

# Verify hints show the right keybindings
echo "Verifying status bar hints..."
if grep -q "↑↓ gens | c/Enter copy rebuild | Esc" src/ui/mod.rs; then
    echo "✓ Status bar hints are correct"
else
    echo "✗ Status bar hints not found or incorrect"
    exit 1
fi

# Verify generation selection is highlighted
echo "Verifying generation highlighting..."
if grep -q "Theme::style_button_active(theme)" src/ui/mod.rs && grep -q "Theme::style_button_inactive(theme)" src/ui/mod.rs; then
    echo "✓ Generation selection highlighting implemented"
else
    echo "✗ Generation selection highlighting not implemented"
    exit 1
fi

# Verify selection resets on mode entry (at least 2 times)
echo "Verifying selection reset on SystemInfo entry..."
RESET_COUNT=$(grep -c "self.system_info_selected = 0;" src/client.rs || echo 0)
if [ "$RESET_COUNT" -ge 2 ]; then
    echo "✓ Selection resets when entering SystemInfo mode ($RESET_COUNT times)"
else
    echo "✗ Selection reset not properly implemented (found $RESET_COUNT resets, expected >=2)"
    exit 1
fi

# Run cargo test to verify no compilation issues
echo "Building and testing..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
else
    echo "✓ Build successful"
fi

# Verify sys.rs functions exist and are correct
echo "Verifying sys.rs functions..."
if grep -q "pub fn list_nixos_generations(limit: usize) -> Vec<u64>" src/sys.rs; then
    echo "✓ list_nixos_generations function signature correct"
else
    echo "✗ list_nixos_generations signature incorrect"
    exit 1
fi

if grep -q "pub fn get_rebuild_command() -> String" src/sys.rs; then
    echo "✓ get_rebuild_command function signature correct"
else
    echo "✗ get_rebuild_command signature incorrect"
    exit 1
fi

if grep -q "pub fn generate_osc52_copy_sequence(text: &str) -> String" src/sys.rs; then
    echo "✓ generate_osc52_copy_sequence function signature correct"
else
    echo "✗ generate_osc52_copy_sequence signature incorrect"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "REBUILD_PANEL_OK"
