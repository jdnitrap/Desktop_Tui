#!/usr/bin/env bash
# Overview/switcher polish test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

# Build the project
echo "Building desktop-tui..."
if nix develop -c cargo build --bin desktop-tui 2>&1 | grep -q "Finished"; then
    echo "✓ Build succeeded"
else
    echo "✗ Build failed"
    nix develop -c cargo build --bin desktop-tui
    exit 1
fi

# Verify accent styling for selected row
echo "Verifying accent styling for selected rows..."
if grep -q "Theme::style_button_active(theme)" src/ui/mod.rs && grep -q "filtered_idx == selected_filtered_idx" src/ui/mod.rs; then
    echo "✓ Accent styling found for selected rows"
else
    echo "✗ Accent styling not properly wired"
    exit 1
fi

# Verify empty state handling
echo "Verifying empty state message..."
if grep -q "No windows match" src/ui/mod.rs; then
    echo "✓ Empty state message found"
else
    echo "✗ Empty state message not found"
    exit 1
fi

# Verify focus mark (>) on selected row
echo "Verifying focus mark on selected row..."
if grep -q 'select_mark = if filtered_idx == selected_filtered_idx { ">" }' src/ui/mod.rs; then
    echo "✓ Focus mark found"
else
    echo "✗ Focus mark not properly implemented"
    exit 1
fi

# Verify kill key binding (x/d) in hints strip
echo "Verifying kill key in Switcher hints strip..."
if grep -q 'AppMode::Switcher.*x/d = kill' src/ui/mod.rs; then
    echo "✓ Kill key binding in Switcher hints strip"
else
    echo "✗ Kill key binding not in Switcher hints strip"
    exit 1
fi

# Verify kill key binding in footer
echo "Verifying kill key in footer..."
if grep -q "x/d kill" src/ui/mod.rs; then
    echo "✓ Kill key binding in footer"
else
    echo "✗ Kill key binding not in footer"
    exit 1
fi

# Verify kill key handler in switcher
echo "Verifying kill key handler..."
if grep -q "KeyCode::Char('x') | KeyCode::Char('d')" src/client.rs && grep -q "ClientMessage::FocusWindow" src/client.rs; then
    echo "✓ Kill key handler found"
else
    echo "✗ Kill key handler not properly implemented"
    exit 1
fi

# Verify filter clearing after kill
echo "Verifying filter refresh after kill..."
if grep -q "self.switcher_filter.clear()" src/client.rs; then
    echo "✓ Filter refresh after kill found"
else
    echo "✗ Filter refresh not found"
    exit 1
fi

# Verify close switcher when no windows left
echo "Verifying close switcher when no windows..."
if grep -q "has_windows\|!has_windows" src/client.rs && grep -q "AppMode::Normal" src/client.rs; then
    echo "✓ Close switcher logic found"
else
    echo "✗ Close switcher logic not found"
    exit 1
fi

echo "OVERVIEW_OK"
