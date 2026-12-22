#!/usr/bin/env bash
set -e

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

echo "=== Float Corner Resize Test (FLOAT_CORNER_OK) ==="
echo

# Build first
echo "Building..."
nix develop -c cargo build --quiet
echo "✓ Build successful"
echo

# Run corner resize unit tests
echo "Test 1: Corner detection tests..."
TEST_OUTPUT=$(nix develop -c cargo test test_detect_float_edge_corner 2>&1 || true)
if echo "$TEST_OUTPUT" | grep -q "test result: ok"; then
    PASSED=$(echo "$TEST_OUTPUT" | grep -oE "[0-9]+ passed" | grep -oE "[0-9]+")
    echo "✓ Corner detection tests passed ($PASSED tests)"
else
    echo "✗ Corner detection tests failed"
    exit 1
fi
echo

# Run shared helper resize tests
echo "Test 2: Shared helper resize tests..."
TEST_OUTPUT=$(nix develop -c cargo test test_corner_resize 2>&1 || true)
if echo "$TEST_OUTPUT" | grep -q "test result: ok"; then
    PASSED=$(echo "$TEST_OUTPUT" | grep -oE "[0-9]+ passed" | grep -oE "[0-9]+")
    echo "✓ Resize tests passed ($PASSED tests)"
else
    echo "✗ Resize tests failed"
    exit 1
fi
echo

# Run all wm module tests that relate to float edges
echo "Test 3: Running all float edge-related tests..."
TEST_OUTPUT=$(nix develop -c cargo test wm::tests 2>&1 || true)
if echo "$TEST_OUTPUT" | grep -q "test result: ok"; then
    TOTAL=$(echo "$TEST_OUTPUT" | grep -oE "test result: ok\. [0-9]+" | grep -oE "[0-9]+")
    echo "✓ All wm tests passed ($TOTAL tests)"
else
    echo "✗ Some wm tests failed"
    echo "$TEST_OUTPUT" | tail -20
    exit 1
fi
echo

# Check ban list
echo "Test 4: Ban list check (no TODO/FIXME/stub in src)..."
if rg -l 'TODO|FIXME|stub' src/ > /dev/null 2>&1; then
    echo "✗ Found ban words in src:"
    rg 'TODO|FIXME|stub' src/
    exit 1
else
    echo "✓ No ban words found"
fi
echo

echo "=== All tests passed ==="
echo "FLOAT_CORNER_OK"
