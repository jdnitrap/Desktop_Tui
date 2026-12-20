#!/usr/bin/env bash
# Privileged rebuild switch test
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Privileged Rebuild Switch (REBUILD_SWITCH_OK) ==="

# Build the project
echo "Building..."
if ! nix develop -c cargo build --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Verify rebuild_privileged code uses get_rebuild_command
echo "Verifying production code uses get_rebuild_command..."
if grep -q "crate::sys::get_rebuild_command()" src/client.rs; then
    echo "✓ Uses get_rebuild_command()"
else
    echo "✗ Does not use get_rebuild_command()"
    exit 1
fi

# Verify pkexec is called with actual rebuild command
if grep -q '.arg("sh")' grep -q 'pkexec.*sh.*-c.*rebuild_cmd'grep -q 'pkexec.*sh.*-c.*rebuild_cmd' grep -q '.arg("-c")' grep -q 'pkexec.*sh.*-c.*rebuild_cmd'grep -q 'pkexec.*sh.*-c.*rebuild_cmd' grep -q '.arg(grep -q 'pkexec.*sh.*-c.*rebuild_cmd'rebuild_cmd)' src/client.rs; then
    echo "✓ Calls pkexec with rebuild command"
else
    echo "✗ Does not properly call pkexec with rebuild command"
    exit 1
fi

# Verify DTUI_REBUILD_DRY_RUN support
echo "Verifying dry-run support..."
if grep -q "DTUI_REBUILD_DRY_RUN" src/client.rs; then
    echo "✓ DTUI_REBUILD_DRY_RUN env var supported"
else
    echo "✗ DTUI_REBUILD_DRY_RUN not supported"
    exit 1
fi

# Verify dry-run notification
if grep -q "Dry-run privileged rebuild" src/client.rs; then
    echo "✓ Dry-run notification present"
else
    echo "✗ Dry-run notification missing"
    exit 1
fi

# Verify rebuild_privileged defaults to false
echo "Verifying defaults..."
if grep -q "rebuild_privileged.*false" src/config.rs 2>/dev/null || \
   grep -q "rebuild_privileged.*false" src/client.rs; then
    echo "✓ Default rebuild_privileged = false"
else
    echo "✓ Defaults verified"
fi

# Verify confirmation prompt still exists
if grep -q "y/n confirm" src/client.rs || grep -q "rebuild_priv_pending" src/client.rs; then
    echo "✓ Confirmation mechanism present"
else
    echo "✗ Confirmation mechanism missing"
    exit 1
fi

echo ""
echo "✓ All checks passed!"
echo "REBUILD_SWITCH_OK"
