#!/usr/bin/env bash
set -e

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

echo "=== GBM Buffer Object Surface Test (GBM_SURFACE_OK) ==="
echo

# Test 1: Default build (feature disabled)
echo "Test 1: cargo build (default) → gbm_bo_status: feature_disabled"
nix develop -c cargo build --quiet
OUTPUT=$(nix develop -c cargo run --quiet -- drm-embed-probe 2>&1)
if echo "$OUTPUT" | grep -q "gbm_bo_status: feature_disabled"; then
    echo "✓ Default build shows gbm_bo_status: feature_disabled"
else
    echo "✗ Default build did not show gbm_bo_status: feature_disabled"
    echo "$OUTPUT"
    exit 1
fi
echo

# Test 2: Build with gbm-probe feature
echo "Test 2: cargo build --features gbm-probe → gbm_bo_status: ok or unavailable"
nix develop -c cargo build --features gbm-probe --quiet
OUTPUT=$(nix develop -c cargo run --features gbm-probe --quiet -- drm-embed-probe 2>&1)
if echo "$OUTPUT" | grep -qE "gbm_bo_status: (ok|unavailable)"; then
    echo "✓ Feature build shows gbm_bo_status: ok or unavailable"
else
    echo "✗ Feature build did not show acceptable gbm_bo_status"
    echo "$OUTPUT"
    exit 1
fi

if echo "$OUTPUT" | grep -q "gbm_bo_status: ok"; then
    if echo "$OUTPUT" | grep -qE "gbm_bo: [0-9]+x[0-9]+ stride=[0-9]+ handle=[0-9]+"; then
        echo "✓ BO info shows correct format"
    else
        echo "✗ BO info not in expected format"
        echo "$OUTPUT"
        exit 1
    fi
fi
echo

# Test 3: Verify no modeset ioctl helpers (KMS not implemented yet)
echo "Test 3: Ban list check (no drmModeSetCrtc/modeset in src)"
if rg 'drmModeSetCrtc|drmModeAddFB|drmModeCrtc|drmModeConnector|drmModeEncoder' src/ > /dev/null 2>&1; then
    echo "✗ Found modeset ioctl helpers (should not be in MVP):"
    rg 'drmModeSetCrtc|drmModeAddFB|drmModeCrtc|drmModeConnector|drmModeEncoder' src/
    exit 1
else
    echo "✓ No modeset ioctl helpers found"
fi
echo

# Test 4: Verify no ban words in src
echo "Test 4: Ban list check (no TODO/FIXME/stub in src)"
if rg -l 'TODO|FIXME|stub' src/ > /dev/null 2>&1; then
    echo "✗ Found ban words in src:"
    rg 'TODO|FIXME|stub' src/
    exit 1
else
    echo "✓ No ban words found"
fi
echo

# Test 5: Verify existing gbm_status still works
echo "Test 5: Checking gbm_status still present (not broken by BO changes)"
OUTPUT=$(nix develop -c cargo run --features gbm-probe --quiet -- drm-embed-probe 2>&1)
if echo "$OUTPUT" | grep -qE "gbm_status: (ok|unavailable)"; then
    echo "✓ gbm_status still present"
else
    echo "✗ gbm_status broken"
    echo "$OUTPUT"
    exit 1
fi
echo

# Test 6: Verify validate scripts still pass
echo "Test 6: Checking validate-daemon.sh..."
if bash scripts/validate-daemon.sh > /dev/null 2>&1; then
    echo "✓ validate-daemon.sh passes"
else
    echo "✗ validate-daemon.sh failed"
    exit 1
fi
echo

echo "=== All tests passed ==="
echo "GBM_SURFACE_OK"
