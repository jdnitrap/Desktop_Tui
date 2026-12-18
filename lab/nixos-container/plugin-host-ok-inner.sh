#!/usr/bin/env bash
set -euo pipefail

BIN="${1:-/repo/target/debug/desktop-tui}"

echo "=== Starting daemon ==="
"$BIN" daemon &
DAEMON_PID=$!
sleep 0.8

echo "=== Testing plugin-run with demo script ==="
if "$BIN" plugin-run /repo/examples/dtui-plugin-host-demo.sh; then
  echo "✓ Plugin demo succeeded"
else
  echo "✗ Plugin demo failed"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Verifying workspace 2 has bash ==="
STATE=$("$BIN" state)
ACTIVE_WS=$(echo "$STATE" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["active_workspace"])')
if [ "$ACTIVE_WS" == "2" ]; then
  echo "✓ Active workspace is 2"
else
  echo "✗ Active workspace is $ACTIVE_WS, expected 2"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up ==="
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "PLUGIN_HOST_OK"
echo "SMOKE_IPC_OK"
