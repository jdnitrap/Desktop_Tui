#!/usr/bin/env bash
# Host-side smoke test for web server (desktop-tui web).
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"
BIN_WEB="./target/debug/desktop-tui-web"

echo "=== Building with web feature ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web' 

# Copy the web-enabled binary
cp "$BIN" "$BIN_WEB"

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-web-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Starting web server on port 17700 ==="
"$BIN_WEB" web --port 17700 >$HOME/dtui-web-test-server.log 2>&1 &
WEB_PID=$!
echo "Web server PID: $WEB_PID"
sleep 0.5

echo "=== Testing /health endpoint ==="
if curl -sf http://127.0.0.1:17700/health >/dev/null; then
  echo "✓ /health returned 200"
else
  echo "✗ /health failed"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Testing /api/state endpoint ==="
STATE_RESPONSE=$(curl -sf http://127.0.0.1:17700/api/state)
if echo "$STATE_RESPONSE" | python3 -c 'import json,sys; d=json.load(sys.stdin); assert "active_workspace" in d'; then
  echo "✓ /api/state returned valid JSON with active_workspace"
else
  echo "✗ /api/state failed or missing active_workspace"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up ==="
kill $WEB_PID 2>/dev/null || true
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "WEB_OK"
echo "SMOKE_IPC_OK"
