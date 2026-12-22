#!/usr/bin/env bash
set -e

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

echo "=== WASM Host ABI Import Test (WASM_HOST_OK) ==="
echo

# Build with wasm-plugins feature
echo "Building with wasm-plugins feature..."
nix develop -c cargo build --features wasm-plugins --quiet
echo "✓ Build successful"
echo

# Run plugin-load-wasm
echo "Running plugin-load-wasm on example module..."
OUTPUT=$(nix develop -c ./target/debug/desktop-tui plugin-load-wasm examples/dtui_plugin_hello_wasm/dtui_plugin_hello.wasm 2>&1)

# Check for hello line
if echo "$OUTPUT" | grep -q "plugin-abi-v0:wasm-hello"; then
    echo "✓ ABI hello line found"
else
    echo "✗ ABI hello line missing"
    echo "$OUTPUT"
    exit 1
fi

# Check for add=5
if echo "$OUTPUT" | grep -q "^add=5$"; then
    echo "✓ add=5 output found"
else
    echo "✗ add=5 output missing"
    echo "$OUTPUT"
    exit 1
fi

# Check for host_abi=1
if echo "$OUTPUT" | grep -q "^host_abi=1$"; then
    echo "✓ host_abi=1 output found"
else
    echo "✗ host_abi=1 output missing"
    echo "$OUTPUT"
    exit 1
fi

echo

# Ban list check
echo "Ban list check..."
if rg -l 'TODO|FIXME|stub' src/ > /dev/null 2>&1; then
    echo "✗ Found ban words in src:"
    rg 'TODO|FIXME|stub' src/
    exit 1
else
    echo "✓ No ban words found"
fi

echo

# Verify existing wasm-call-ok path still works
echo "Verifying WASM_CALL_OK compatibility..."
if echo "$OUTPUT" | grep -q "plugin-abi-v0:wasm-hello"; then
    echo "✓ Existing hello path works"
else
    echo "✗ Existing hello path broken"
    exit 1
fi

echo

echo "=== All tests passed ==="
echo "WASM_HOST_OK"
