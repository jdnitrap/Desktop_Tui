#!/usr/bin/env bash
# Runs inside dtui-lab as tester. Tests plugin-abi-v0 contract.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
HELPER=/repo/examples/dtui-plugin-workspace.sh
test -x "$BIN"
test -x "$HELPER"
rm -rf "${HOME}/.local/state/desktop-tui"

PIDFILE="$HOME/dtui-plugin-daemon.pid"
LOGFILE="$HOME/dtui-plugin-daemon.log"
"$BIN" kill >/dev/null 2>&1 || true
if [[ -f "$PIDFILE" ]]; then
  kill "$(cat "$PIDFILE")" 2>/dev/null || true
  rm -f "$PIDFILE"
fi

echo "=== Start daemon ==="
"$BIN" daemon >"$LOGFILE" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.0

echo "=== Run plugin helper (workspace 1, launch bash) ==="
DTUI_BIN="$BIN" "$HELPER" 1
sleep 0.4

echo "=== Verify bash is on workspace 1 ==="
state_json=$("$BIN" state)
active_ws=$(echo "$state_json" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("active_workspace",""))')
if [[ "$active_ws" == "1" ]]; then
  echo "✓ Active workspace is 1"
else
  echo "✗ Expected workspace 1, got $active_ws"
  exit 1
fi

ps_output=$("$BIN" ps)
if echo "$ps_output" | grep -q bash; then
  echo "✓ bash window found in ps output"
else
  echo "✗ bash window not found"
  exit 1
fi

echo "=== Cleanup ==="
"$BIN" kill >/dev/null 2>&1 || true
sleep 0.3
rm -f "$PIDFILE"

echo "PLUGIN_OK"
