#!/usr/bin/env bash
# Focus mode test - run on host
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

# Verify unit test exists
echo "Verifying focus_mode_chrome unit test..."
if grep -q "fn test_focus_mode_chrome_calculation" src/wm.rs; then
    echo "✓ Focus mode chrome calculation test found"
else
    echo "✗ Focus mode chrome calculation test not found"
    exit 1
fi

# Run the unit test
echo "Running focus_mode_chrome unit test..."
if nix develop -c cargo test focus_mode_chrome 2>&1 | grep -q "test.*focus_mode_chrome.*ok"; then
    echo "✓ Focus mode chrome calculation test passed"
else
    echo "✗ Focus mode chrome calculation test failed"
    nix develop -c cargo test focus_mode_chrome
    exit 1
fi

# Verify 'z' is in the hints
echo "Verifying 'z = focus' in hints..."
if grep -q "z = focus" src/ui/mod.rs; then
    echo "✓ Focus mode (z) keybinding in hints"
else
    echo "✗ Focus mode (z) keybinding not in hints"
    exit 1
fi

echo "FOCUS_MODE_OK"
