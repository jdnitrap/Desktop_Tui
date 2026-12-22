#!/usr/bin/env bash
set -e

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

echo "=== WASM Typed Call Test (WASM_CALL_OK) ==="
echo

# Build with wasm-plugins feature
echo "Building with wasm-plugins feature..."
nix develop -c cargo build --features wasm-plugins --quiet
echo "✓ Build successful"
echo

# Run plugin-load-wasm on the example module
echo "Running plugin-load-wasm on example module..."
OUTPUT=$(nix develop -c ./target/debug/desktop-tui plugin-load-wasm examples/dtui_plugin_hello_wasm/dtui_plugin_hello.wasm 2>&1)

# Check for hello ABI line
if echo "$OUTPUT" | grep -q "plugin-abi-v0:wasm-hello"; then
    echo "✓ ABI hello line found"
else
    echo "✗ ABI hello line missing"
    echo "$OUTPUT"
    exit 1
fi

# Check for add=5 line
if echo "$OUTPUT" | grep -q "^add=5$"; then
    echo "✓ add=5 output found"
else
    echo "✗ add=5 output missing or incorrect"
    echo "$OUTPUT"
    exit 1
fi
echo

# Verify ban list clean
echo "Ban list check (no TODO/FIXME/stub in src)..."
if rg -l 'TODO|FIXME|stub' src/ > /dev/null 2>&1; then
    echo "✗ Found ban words in src:"
    rg 'TODO|FIXME|stub' src/
    exit 1
else
    echo "✓ No ban words found"
fi
echo

# Verify existing plugin-load-wasm_command still present
echo "Checking plugin-load-wasm command presence..."
if grep -q "async fn plugin_load_wasm_command" src/main.rs; then
    echo "✓ plugin-load-wasm command still present"
else
    echo "✗ plugin-load-wasm command missing"
    exit 1
fi
echo

# Verify existing plugin-wasm-ok.sh expectations still work
echo "Verifying existing hello path still works..."
if echo "$OUTPUT" | grep -q "plugin-abi-v0:wasm-hello"; then
    echo "✓ Existing hello path works"
else
    echo "✗ Existing hello path broken"
    exit 1
fi
echo

echo "=== All tests passed ==="
echo "WASM_CALL_OK"
