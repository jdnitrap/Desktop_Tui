#!/usr/bin/env bash
set -e

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

echo "=== GBM/EGL Probe Test (GBM_PROBE_OK) ==="
echo

# Test 1: Default build (feature disabled)
echo "Test 1: cargo build (default) → gbm_status: feature_disabled"
nix develop -c cargo build --quiet
OUTPUT=$(nix develop -c cargo run --quiet -- drm-embed-probe 2>&1)
if echo "$OUTPUT" | grep -q "gbm_status: feature_disabled"; then
    echo "✓ Default build shows gbm_status: feature_disabled"
else
    echo "✗ Default build did not show gbm_status: feature_disabled"
    echo "$OUTPUT"
    exit 1
fi
echo

# Test 2: Build with gbm-probe feature
echo "Test 2: cargo build --features gbm-probe → gbm_status: ok or unavailable"
nix develop -c cargo build --features gbm-probe --quiet
OUTPUT=$(nix develop -c cargo run --features gbm-probe --quiet -- drm-embed-probe 2>&1)
if echo "$OUTPUT" | grep -qE "gbm_status: (ok|unavailable)"; then
    echo "✓ Feature build shows gbm_status: ok or unavailable"
else
    echo "✗ Feature build did not show acceptable gbm_status"
    echo "$OUTPUT"
    exit 1
fi
echo

# Test 3: Verify no ban words in src
echo "Test 3: Ban list check (no TODO/FIXME/stub in src)"
if rg -l 'TODO|FIXME|stub' src/ > /dev/null 2>&1; then
    echo "✗ Found ban words in src:"
    rg 'TODO|FIXME|stub' src/
    exit 1
else
    echo "✓ No ban words found"
fi
echo

# Test 4: Verify validate scripts still pass
echo "Test 4: Checking validate-daemon.sh..."
if bash scripts/validate-daemon.sh > /dev/null 2>&1; then
    echo "✓ validate-daemon.sh passes"
else
    echo "✗ validate-daemon.sh failed"
    exit 1
fi
echo

echo "=== All tests passed ==="
echo "GBM_PROBE_OK"
