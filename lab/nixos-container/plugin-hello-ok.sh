#!/usr/bin/env bash
# Host-side test for PluginHello handshake.
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"

echo "=== Building ==="
nix develop -c cargo build 2>&1 | grep -E "(Compiling|Finished)" | tail -2

rm -rf ~/.local/state/desktop-tui

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-plugin-hello-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Test 1: Successful hello with host-demo example ==="
if "$BIN" plugin-run -- bash examples/dtui-plugin-host-demo.sh >/dev/null 2>&1; then
  echo "✓ host-demo plugin succeeded (exit 0)"
else
  EXIT_CODE=$?
  echo "✗ host-demo plugin failed with exit code $EXIT_CODE (expected 0)"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 2: Invalid ABI should exit 71 ==="
EXIT_CODE=$("$BIN" plugin-run -- sh -c 'echo "{\"PluginHello\":{\"abi\":\"wrong\",\"name\":\"test\"}}" > "$DTUI_PLUGIN_HELLO_FIFO"; sleep 1' || echo $?)
if [ "$EXIT_CODE" = "71" ]; then
  echo "✓ Invalid ABI exits with 71"
else
  echo "✗ Invalid ABI exited with $EXIT_CODE (expected 71)"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 3: Timeout should exit 71 ==="
EXIT_CODE=$("$BIN" plugin-run -- sh -c 'sleep 5' || echo $?)
if [ "$EXIT_CODE" = "71" ]; then
  echo "✓ Timeout exits with 71"
else
  echo "✗ Timeout exited with $EXIT_CODE (expected 71)"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 4: --no-hello skip should exit 0 ==="
if "$BIN" plugin-run --no-hello -- true >/dev/null 2>&1; then
  echo "✓ --no-hello skip succeeded (exit 0)"
else
  EXIT_CODE=$?
  echo "✗ --no-hello skip failed with exit code $EXIT_CODE (expected 0)"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 5: Verify SMOKE_IPC_OK still works ==="
rm -rf ~/.local/state/desktop-tui
kill $DAEMON_PID 2>/dev/null || true
sleep 0.3

"$BIN" daemon >$HOME/dtui-smoke-test.log 2>&1 &
DAEMON_PID=$!
sleep 0.8

if "$BIN" ps | grep -q "No windows running"; then
  echo "✓ SMOKE_IPC_OK check passed"
else
  echo "✗ SMOKE_IPC_OK check failed"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up ==="
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "PLUGIN_HELLO_OK"
