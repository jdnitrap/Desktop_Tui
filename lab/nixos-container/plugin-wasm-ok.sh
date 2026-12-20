#!/usr/bin/env bash
# WASM plugin load test - run on host with --features wasm-plugins
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== WASM Plugin Load (PLUGIN_WASM_OK) ==="

# Build with wasm-plugins feature
echo "Building with wasm-plugins feature..."
if ! nix develop -c cargo build --features wasm-plugins --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Verify WASM module exists and is not empty
WASM_PATH="examples/dtui_plugin_hello_wasm/dtui_plugin_hello.wasm"
if [ ! -f "$WASM_PATH" ] || [ ! -s "$WASM_PATH" ]; then
    echo "✗ WASM module not found or empty at $WASM_PATH"
    exit 1
fi
echo "✓ WASM module found"

# Verify it's a WASM binary (starts with 0x00 0x61 0x73 0x6d)
if head -c 4 "$WASM_PATH" | od -An -tx1 | grep -q "00 61 73 6d"; then
    echo "✓ WASM module has valid magic bytes"
else
    echo "✗ WASM module missing/invalid magic bytes"
    exit 1
fi

# Verify plugin_load_wasm_command reads from memory
if grep -q "memory.data" src/main.rs && grep -q "from_utf8" src/main.rs; then
    echo "✓ plugin_load_wasm reads from WASM memory"
else
    echo "✗ plugin_load_wasm does not read from memory"
    exit 1
fi

# Verify both exported functions are called
if grep -q "get_typed_func.*dtui_plugin_hello" src/main.rs && \
   grep -q "dtui_plugin_hello_len" src/main.rs; then
    echo "✓ Both exported functions called"
else
    echo "✗ Missing exported function calls"
    exit 1
fi

# Verify existing plugin-load still works
if grep -q "async fn plugin_load_command" src/main.rs; then
    echo "✓ plugin-load (.so) command still present"
else
    echo "✗ plugin-load command removed"
    exit 1
fi

# Verify proper error handling (non-zero exit on failures)
if grep -q 'std::process::exit(1)' src/main.rs; then
    echo "✓ Error handling exits non-zero"
else
    echo "✗ Error handling incomplete"
    exit 1
fi

echo ""
echo "→ Live plugin-load-wasm"
OUT=$(./target/debug/desktop-tui plugin-load-wasm examples/dtui_plugin_hello_wasm/dtui_plugin_hello.wasm 2>&1) || {
  echo "✗ CLI failed: $OUT"
  exit 1
}
echo "$OUT" | grep -q 'plugin-abi-v0:wasm-hello' || {
  echo "✗ unexpected output: $OUT"
  exit 1
}
echo "✓ Live load: $OUT"
./target/debug/desktop-tui plugin-load-wasm /no/such.wasm >/tmp/pw-bad.out 2>&1 && {
  echo "✗ bad path should fail"
  exit 1
}
echo "✓ Bad path exits non-zero"

echo ""
echo "✓ All checks passed!"
echo "PLUGIN_WASM_OK"
