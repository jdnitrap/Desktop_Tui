#!/usr/bin/env bash
# SESSION_LS_OK — ls command shows sessions with correct status (up/down)
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE_DEFAULT=/tmp/dtui-session-ls-default.pid
PIDFILE_WORK=/tmp/dtui-session-ls-work.pid

stop_daemon() {
  "$BIN" kill >/dev/null 2>&1 || true
  if [[ -f "$PIDFILE_DEFAULT" ]]; then
    local p
    p=$(cat "$PIDFILE_DEFAULT" 2>/dev/null || true)
    if [[ -n "${p:-}" ]]; then
      kill "$p" 2>/dev/null || true
      sleep 0.2
      kill -9 "$p" 2>/dev/null || true
    fi
    rm -f "$PIDFILE_DEFAULT" 2>/dev/null || true
  fi
  rm -f "${XDG_RUNTIME_DIR}/desktop-tui/socket" 2>/dev/null || true
}

stop_work_daemon() {
  if [[ -f "$PIDFILE_WORK" ]]; then
    local p
    p=$(cat "$PIDFILE_WORK" 2>/dev/null || true)
    if [[ -n "${p:-}" ]]; then
      DTUI_SESSION=work "$BIN" kill >/dev/null 2>&1 || true
      kill "$p" 2>/dev/null || true
      sleep 0.2
      kill -9 "$p" 2>/dev/null || true
    fi
    rm -f "$PIDFILE_WORK" 2>/dev/null || true
  fi
  rm -f "${XDG_RUNTIME_DIR}/desktop-tui/session-work/socket" 2>/dev/null || true
}

stop_daemon
stop_work_daemon
rm -rf "$STATE_DIR" 2>/dev/null || true
sleep 0.3

# Start default daemon
echo "=== Starting default daemon ==="
"$BIN" daemon >"$HOME/dtui-session-ls-default.log" 2>&1 &
echo $! >"$PIDFILE_DEFAULT"
sleep 1.2

# Check ls shows default up
echo "=== Checking ls with default daemon ==="
OUTPUT=$("$BIN" ls 2>&1)
echo "$OUTPUT"
echo "$OUTPUT" | grep -q "^default.*up"
echo "✓ default is up"

# Start work daemon
echo "=== Starting work daemon ==="
DTUI_SESSION=work "$BIN" daemon >"$HOME/dtui-session-ls-work.log" 2>&1 &
echo $! >"$PIDFILE_WORK"
sleep 1.2

echo "=== Checking ls with both daemons ==="
OUTPUT=$("$BIN" ls 2>&1)
echo "$OUTPUT"
echo "$OUTPUT" | grep -q "^default.*up"
echo "$OUTPUT" | grep -q "^work.*up"
echo "✓ both default and work are up"

# Kill default daemon only, leave work up
echo "=== Killing default daemon (keeping work up) ==="
stop_daemon
sleep 0.4

# Check ls shows default down, work still up
echo "=== Checking ls with only work daemon ==="
OUTPUT=$("$BIN" ls 2>&1)
echo "$OUTPUT"
echo "$OUTPUT" | grep -q "^default.*down"
echo "$OUTPUT" | grep -q "^work.*up"
echo "✓ only work is up, default is down"

# Test: ls from work session context (should still show correct status)
echo "=== Checking DTUI_SESSION=work ls (should show default down, work up) ==="
OUTPUT=$(DTUI_SESSION=work "$BIN" ls 2>&1)
echo "$OUTPUT"
echo "$OUTPUT" | grep -q "^default.*down"
echo "$OUTPUT" | grep -q "^work.*up"
echo "✓ from work session context: default is down, work is up (fix verified!)"

# Kill work daemon
echo "=== Killing work daemon ==="
stop_work_daemon
sleep 0.4

# Check ls shows work down and default still down
echo "=== Checking ls after killing work ==="
OUTPUT=$("$BIN" ls 2>&1)
echo "$OUTPUT"
echo "$OUTPUT" | grep -q "^default.*down"
echo "$OUTPUT" | grep -q "^work.*down"
echo "✓ both are down"

# Cleanup
stop_daemon

echo "SESSION_LS_OK"
