#!/usr/bin/env bash
# Host-side test for web Bearer token authentication.
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"

echo "=== Building with web feature ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web' 2>&1 | grep -E "(Finished|Compiling)" | tail -1

rm -rf ~/.local/state/desktop-tui

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-web-auth-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Starting web server WITH token on port 17705 ==="
"$BIN" web --port 17705 --token test-secret-token >$HOME/dtui-web-auth-test-server1.log 2>&1 &
WEB_PID1=$!
echo "Web server PID: $WEB_PID1"
sleep 0.5

echo "=== Test 1: /health should work without token ==="
if curl -sf http://127.0.0.1:17705/health >/dev/null 2>&1; then
  echo "✓ /health accessible without token (200)"
else
  echo "✗ /health failed"
  kill $WEB_PID1 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 2: /api/state without token should fail ==="
HTTP_CODE=$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:17705/api/state)
if [ "$HTTP_CODE" = "401" ]; then
  echo "✓ /api/state returns 401 without token"
else
  echo "✗ /api/state returned $HTTP_CODE (expected 401)"
  kill $WEB_PID1 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 3: /api/state with correct token should work ==="
if curl -sf -H 'Authorization: Bearer test-secret-token' http://127.0.0.1:17705/api/state >/dev/null 2>&1; then
  echo "✓ /api/state accessible with correct token (200)"
else
  echo "✗ /api/state failed with correct token"
  kill $WEB_PID1 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 4: /api/state with wrong token should fail ==="
HTTP_CODE=$(curl -s -o /dev/null -w '%{http_code}' -H 'Authorization: Bearer wrong-token' http://127.0.0.1:17705/api/state)
if [ "$HTTP_CODE" = "401" ]; then
  echo "✓ /api/state returns 401 with wrong token"
else
  echo "✗ /api/state returned $HTTP_CODE (expected 401)"
  kill $WEB_PID1 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Test 5: /api/grid with correct token should work ==="
if curl -sf -H 'Authorization: Bearer test-secret-token' http://127.0.0.1:17705/api/grid >/dev/null 2>&1; then
  echo "✓ /api/grid accessible with correct token (200)"
else
  echo "✗ /api/grid failed with correct token"
  kill $WEB_PID1 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Stopping first server ==="
kill $WEB_PID1 2>/dev/null || true
sleep 0.5

echo "=== Starting web server WITHOUT token on port 17706 ==="
"$BIN" web --port 17706 >$HOME/dtui-web-auth-test-server2.log 2>&1 &
WEB_PID2=$!
echo "Web server PID: $WEB_PID2"
sleep 0.5

echo "=== Test 6: /api/state without token (server has no token) should work ==="
if curl -sf http://127.0.0.1:17706/api/state >/dev/null 2>&1; then
  echo "✓ /api/state accessible without token when server has no token (200)"
else
  echo "✗ /api/state failed on no-token server"
  kill $WEB_PID2 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up first part ==="
kill $WEB_PID2 2>/dev/null || true
sleep 0.3

echo "=== Test 7: web-inject with --token should work ==="
"$BIN" web --port 17707 --token test-secret-token >$HOME/dtui-web-auth-test-server3.log 2>&1 &
WEB_PID3=$!
sleep 0.5

INJECT_RESULT=$("$BIN" web-inject --port 17707 --token test-secret-token --json '{"Sync":null}' 2>&1)
if echo "$INJECT_RESULT" | grep -q "StateUpdate\|active_workspace"; then
  echo "✓ web-inject with --token succeeded"
else
  echo "✗ web-inject with --token failed"
  echo "Response: $INJECT_RESULT"
  kill $WEB_PID3 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Verifying response contains active_workspace ==="
if echo "$INJECT_RESULT" | python3 -c "import json,sys; d=json.loads(sys.stdin.read()); assert 'active_workspace' in str(d) or 'StateUpdate' in str(d); print('✓ Response contains state data')" 2>/dev/null; then
  echo "✓ Response contains state data with active_workspace"
else
  echo "✗ Response doesn't contain expected data"
  kill $WEB_PID3 $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Cleaning up ==="
kill $WEB_PID3 $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "WEB_AUTH_OK"
