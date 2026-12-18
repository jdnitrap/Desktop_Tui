#!/usr/bin/env bash
# Host-side test for web grid endpoint with window_id query param.
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"

echo "=== Building with web feature ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web'

rm -rf ~/.local/state/desktop-tui

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-web-grid2-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Launching shell 1 (AAAAA) ==="
"$BIN" launch sh -c 'echo AAAAA; sleep 60' >$HOME/dtui-web-grid2-test-launch1.txt 2>&1 || true
sleep 0.3

echo "=== Launching shell 2 (BBBBB) ==="
"$BIN" launch sh -c 'echo BBBBB; sleep 60' >$HOME/dtui-web-grid2-test-launch2.txt 2>&1 || true
sleep 0.5

echo "=== Starting web server on port 17703 ==="
"$BIN" web --port 17703 >$HOME/dtui-web-grid2-test-server.log 2>&1 &
WEB_PID=$!
echo "Web server PID: $WEB_PID"
sleep 0.5

echo "=== Fetching state to get window IDs ==="
STATE=$(curl -sf http://127.0.0.1:17703/api/state || echo "{}")
echo "State: $STATE"
WINDOW_IDS=$(echo "$STATE" | python3 -c 'import json,sys; d=json.load(sys.stdin); ids=[]; [ids.extend([w["id"] for w in ws["windows"]]) for ws in d.get("workspaces", [])]; print(" ".join(ids))')
echo "Window IDs: $WINDOW_IDS"

if [ -z "$WINDOW_IDS" ]; then
  echo "✗ No windows found in state"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

WINDOW_ID_ARRAY=($WINDOW_IDS)
if [ ${#WINDOW_ID_ARRAY[@]} -lt 2 ]; then
  echo "✗ Expected at least 2 windows, got ${#WINDOW_ID_ARRAY[@]}"
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

WINDOW_ID_1="${WINDOW_ID_ARRAY[0]}"
WINDOW_ID_2="${WINDOW_ID_ARRAY[1]}"

echo "Window 1: $WINDOW_ID_1"
echo "Window 2: $WINDOW_ID_2"

echo "=== Testing /api/grid (focused window) ==="
GRID_FOCUSED=$(curl -sf http://127.0.0.1:17703/api/grid || echo "")
if [ -z "$GRID_FOCUSED" ]; then
  echo "✗ /api/grid returned no response"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi
echo "Focused grid: $GRID_FOCUSED"

echo "=== Testing /api/grid?window_id=$WINDOW_ID_2 ==="
GRID_WINDOW2=$(curl -sf "http://127.0.0.1:17703/api/grid?window_id=$WINDOW_ID_2" || echo "")
if [ -z "$GRID_WINDOW2" ]; then
  echo "✗ /api/grid?window_id=$WINDOW_ID_2 returned no response"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi
echo "Window 2 grid: $GRID_WINDOW2"

echo "=== Verifying window_id in response ==="
if python3 -c "import json,sys; d=json.loads('''$GRID_WINDOW2'''); assert d.get('window_id') == '''$WINDOW_ID_2''', f'Expected {'''$WINDOW_ID_2'''} but got {d.get(\"window_id\")}'; print('✓ window_id matches query parameter')" 2>/dev/null; then
  echo "✓ window_id in response matches query parameter"
else
  echo "✗ window_id in response does not match query parameter"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Testing invalid window_id (should return 404) ==="
INVALID_RESPONSE=$(curl -s -w "\n%{http_code}" http://127.0.0.1:17703/api/grid?window_id=invalid-window-id || echo "")
HTTP_CODE=$(echo "$INVALID_RESPONSE" | tail -1)
if [ "$HTTP_CODE" = "404" ]; then
  echo "✓ Invalid window_id returns 404"
else
  echo "✗ Expected 404 for invalid window_id, got $HTTP_CODE"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up ==="
kill $WEB_PID 2>/dev/null || true
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "WEB_GRID2_OK"
