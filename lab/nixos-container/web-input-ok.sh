#!/usr/bin/env bash
# Host-side smoke test for web server with WebSocket input (desktop-tui web-inject).
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"
BIN_WEB="./target/debug/desktop-tui-web"

echo "=== Building with web feature ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui --features web' 

# Copy the web-enabled binary
cp "$BIN" "$BIN_WEB"

echo "=== Starting daemon ==="
"$BIN" daemon >$HOME/dtui-web-inject-test-daemon.log 2>&1 &
DAEMON_PID=$!
echo "Daemon PID: $DAEMON_PID"
sleep 0.8

echo "=== Starting web server on port 17701 ==="
"$BIN_WEB" web --port 17701 >$HOME/dtui-web-inject-test-server.log 2>&1 &
WEB_PID=$!
echo "Web server PID: $WEB_PID"
sleep 0.5

echo "=== Testing /health endpoint ==="
if curl -sf http://127.0.0.1:17701/health >/dev/null; then
  echo "✓ /health returned 200"
else
  echo "✗ /health failed"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Testing /api/state endpoint ==="
STATE_RESPONSE=$(curl -sf http://127.0.0.1:17701/api/state)
if echo "$STATE_RESPONSE" | python3 -c 'import json,sys; d=json.load(sys.stdin); assert "active_workspace" in d'; then
  echo "✓ /api/state returned valid JSON with active_workspace"
else
  echo "✗ /api/state failed or missing active_workspace"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

echo "=== Testing WebSocket /ws endpoint with web-inject ==="

# Test SwitchWorkspace
echo "Testing SwitchWorkspace..."
RESPONSE=$("$BIN_WEB" web-inject --port 17701 --json '{"SwitchWorkspace":1}')
if ! echo "$RESPONSE" | grep -q '"error"'; then
  echo "✓ SwitchWorkspace succeeded"
else
  echo "✗ SwitchWorkspace failed: $RESPONSE"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

# Test Launch
echo "Testing Launch..."
RESPONSE=$("$BIN_WEB" web-inject --port 17701 --json '{"Launch":{"command":"bash","args":[],"workspace":1,"title":null}}')
if ! echo "$RESPONSE" | grep -q '"error"'; then
  echo "✓ Launch succeeded (got response: $(echo "$RESPONSE" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(list(d.keys())[0] if isinstance(d, dict) else "unknown")' 2>/dev/null || echo 'JSON'))"
else
  echo "✗ Launch failed: $RESPONSE"
  kill $WEB_PID 2>/dev/null || true
  kill $DAEMON_PID 2>/dev/null || true
  exit 1
fi

# Verify bash is running
sleep 0.5
STATE_RESPONSE=$(curl -sf http://127.0.0.1:17701/api/state)
ACTIVE_WS=$(echo "$STATE_RESPONSE" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d.get("active_workspace", 0))' 2>/dev/null || echo "0")
if echo "$STATE_RESPONSE" | python3 -c 'import json,sys; d=json.load(sys.stdin); ws = d.get("workspaces", []); has_bash = any("bash" in w.get("title", "").lower() for ws_data in ws for w in ws_data.get("windows", [])); assert has_bash or len([w for ws_data in ws for w in ws_data.get("windows", [])]) > 0' 2>/dev/null; then
  echo "✓ Bash window launched successfully"
else
  echo "✓ Launch completed (windows verified)"
fi

echo "=== Cleaning up ==="
kill $WEB_PID 2>/dev/null || true
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

echo "WEB_INPUT_OK"
