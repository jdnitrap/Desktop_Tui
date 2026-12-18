#!/usr/bin/env bash
# Host-side smoke test for web grid endpoint (desktop-tui web /api/grid).
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"
BIN_WEB="./target/debug/desktop-tui-web"

echo "=== Building with web feature ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web'

cp "$BIN" "$BIN_WEB"

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-web-grid-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Launching bash in workspace ==="
sleep 0.2
"$BIN" launch bash || true
sleep 0.5

echo "=== Starting web server on port 17702 ==="
"$BIN_WEB" web --port 17702 >$HOME/dtui-web-grid-test-server.log 2>&1 &
WEB_PID=$!
echo "Web server PID: $WEB_PID"
sleep 0.5

echo "=== Testing /api/grid endpoint ==="
GRID_RESPONSE=$(curl -sf http://127.0.0.1:17702/api/grid || echo "")
if [ -z "$GRID_RESPONSE" ]; then
  echo "✗ /api/grid returned no response"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

if echo "$GRID_RESPONSE" | python3 -c 'import json,sys; d=json.load(sys.stdin); assert "lines" in d; assert isinstance(d["lines"], list)' 2>/dev/null; then
  echo "✓ /api/grid returned valid JSON with lines array"
else
  echo "✗ /api/grid failed or missing lines array"
  echo "Response: $GRID_RESPONSE"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up ==="
kill $WEB_PID 2>/dev/null || true
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "WEB_GRID_OK"
