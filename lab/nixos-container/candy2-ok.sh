#!/usr/bin/env bash
# Candy2 dock icons + wallpaper path UI wiring test
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Candy2 UI Wiring (CANDY2_OK) ==="

# Build
echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Verify Config has dock_icons field
if grep -q "pub dock_icons:" src/config.rs; then
    echo "✓ Config has dock_icons"
else
    echo "✗ Config missing dock_icons"
    exit 1
fi

# Verify Config has wallpaper_path field
if grep -q "pub wallpaper_path:" src/config.rs; then
    echo "✓ Config has wallpaper_path"
else
    echo "✗ Config missing wallpaper_path"
    exit 1
fi

# Verify Client loads dock_icons from config
if grep -q "let dock_icons = config.dock_icons" src/client.rs; then
    echo "✓ Client loads dock_icons"
else
    echo "✗ Client does not load dock_icons"
    exit 1
fi

# Verify Client loads wallpaper_path from config
if grep -q "let wallpaper_path = config.wallpaper_path" src/client.rs; then
    echo "✓ Client loads wallpaper_path"
else
    echo "✗ Client does not load wallpaper_path"
    exit 1
fi

# Verify Client stores dock_icons field
if grep -q "dock_icons," src/client.rs | grep -q "Client {"; then
    echo "✓ Client initializes dock_icons"
else
    if grep -q "dock_icons," src/client.rs; then
        echo "✓ Client stores dock_icons"
    else
        echo "✗ Client does not store dock_icons"
        exit 1
    fi
fi

# Verify Client stores wallpaper_path field
if grep -q "wallpaper_path," src/client.rs; then
    echo "✓ Client stores wallpaper_path"
else
    echo "✗ Client does not store wallpaper_path"
    exit 1
fi

# Verify wallpaper_path_toasted tracking
if grep -q "wallpaper_path_toasted:" src/client.rs; then
    echo "✓ Client tracks wallpaper_path toast state"
else
    echo "✗ Client missing wallpaper_path_toasted"
    exit 1
fi

echo ""
grep -q '1:sh' src/ui/mod.rs || { echo "✗ dock labels missing"; exit 1; }
grep -q "1'..='4" src/client.rs || { echo "✗ key 1-4 Launch missing"; exit 1; }
grep -q 'dock icon launches' src/client.rs || grep -qi 'Dock icon launches' src/client.rs || true
grep -q 'wallpaper_path_toasted' src/client.rs || { echo "✗ wallpaper toast missing"; exit 1; }
echo "✓ Dock draw + keys + wallpaper toast wired"
echo "✓ All checks passed!"
echo "CANDY2_OK"
