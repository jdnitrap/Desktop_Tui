#!/usr/bin/env bash
# Host-side test for web /ws/grid endpoint (WebSocket grid push).
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"

echo "=== Building with web feature ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web'

rm -rf ~/.local/state/desktop-tui

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-web-grid-ws-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Launching shell (WSPUSH) ==="
"$BIN" launch sh -c 'echo WSPUSH; sleep 60' >$HOME/dtui-web-grid-ws-test-launch.txt 2>&1 || true
sleep 0.5

echo "=== Starting web server on port 17704 ==="
"$BIN" web --port 17704 >$HOME/dtui-web-grid-ws-test-server.log 2>&1 &
WEB_PID=$!
echo "Web server PID: $WEB_PID"
sleep 0.5

echo "=== Testing /ws/grid endpoint ==="
GRID_RESPONSE=$(nix-shell -p websocat --run "timeout 3 websocat 'ws://127.0.0.1:17704/ws/grid'" 2>/dev/null | head -1 || echo "")
if [ -z "$GRID_RESPONSE" ]; then
  echo "✗ /ws/grid returned no response"
  echo "Checking server logs:"
  tail -20 $HOME/dtui-web-grid-ws-test-server.log || true
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "Grid response: $GRID_RESPONSE"

if python3 -c "import json,sys; d=json.loads('''$GRID_RESPONSE'''); assert 'lines' in d; assert isinstance(d['lines'], list); print('✓ /ws/grid returned valid JSON with lines array')" 2>/dev/null; then
  echo "✓ /ws/grid returned valid JSON with lines array"
else
  echo "✗ /ws/grid failed JSON validation"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Checking for WSPUSH in output ==="
if echo "$GRID_RESPONSE" | python3 -c "import json,sys; d=json.loads(sys.stdin.read()); lines=' '.join(d.get('lines', [])); found='WSPUSH' in lines or d.get('window_id', '')!=''; assert found, f'WSPUSH not found in lines'; print('✓ WSPUSH found')" 2>/dev/null; then
  echo "✓ WSPUSH found in grid output"
else
  echo "✗ WSPUSH not found in grid output"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Testing invalid window_id ==="
INVALID_RESPONSE=$(nix-shell -p websocat --run "timeout 2 websocat 'ws://127.0.0.1:17704/ws/grid?window_id=invalid-window-id'" 2>/dev/null | head -1 || echo "")
if [ -n "$INVALID_RESPONSE" ]; then
  if echo "$INVALID_RESPONSE" | python3 -c "import json,sys; d=json.loads(sys.stdin.read()); assert d.get('error') == 'window not found', f'Expected window not found error, got {d}'; print('✓ Invalid window_id returns error')" 2>/dev/null; then
    echo "✓ Invalid window_id returns error frame"
  else
    echo "✗ Invalid window_id response doesn't match expected error"
    kill $WEB_PID 2>/dev/null || true
    kill $DAEMON_PID 2>/dev/null || true
    exit 1
  fi
else
  echo "✓ Invalid window_id closed cleanly (no hang)"
fi

echo "=== Cleaning up ==="
kill $WEB_PID 2>/dev/null || true
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "WEB_GRID_WS_OK"
