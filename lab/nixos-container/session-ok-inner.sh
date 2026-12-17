#!/usr/bin/env bash
# Runs inside dtui-lab as tester. Invoked by wrapper.
# Tests named sessions isolation.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
rm -rf "${HOME}/.local/state/desktop-tui"
rm -rf "${XDG_RUNTIME_DIR}/desktop-tui"

echo "=== Start daemon with --session lab2 ==="
"$BIN" --session lab2 daemon >"$HOME/dtui-lab2-daemon.log" 2>&1 &
LAB2_PID=$!
echo $LAB2_PID >"$HOME/dtui-lab2-daemon.pid"
sleep 0.8

echo "=== Check default session socket does NOT exist ==="
if [[ -S "${XDG_RUNTIME_DIR}/desktop-tui/socket" ]]; then
  echo "ERROR: default session socket should not exist"
  exit 1
fi
echo "OK: default session socket absent"

echo "=== Check lab2 session socket exists ==="
if [[ ! -S "${XDG_RUNTIME_DIR}/desktop-tui/session-lab2/socket" ]]; then
  echo "ERROR: lab2 session socket not found at expected path"
  ls -la "${XDG_RUNTIME_DIR}/desktop-tui/" 2>&1 || true
  exit 1
fi
echo "OK: lab2 session socket exists"

echo "=== Launch bash in lab2 session ==="
"$BIN" --session lab2 launch bash >"$HOME/dtui-lab2-launch.txt"
cat "$HOME/dtui-lab2-launch.txt"
grep -q bash "$HOME/dtui-lab2-launch.txt" || {
  echo "ERROR: bash not in launch output"
  exit 1
}

echo "=== ps --session lab2 shows window ==="
"$BIN" --session lab2 ps >"$HOME/dtui-lab2-ps.txt"
cat "$HOME/dtui-lab2-ps.txt"
grep -q bash "$HOME/dtui-lab2-ps.txt" || {
  echo "ERROR: bash not in ps output for lab2"
  exit 1
}

echo "=== Default ps fails (no default daemon) ==="
if "$BIN" ps >"$HOME/dtui-default-ps.txt" 2>&1; then
  echo "WARN: default ps succeeded; checking output"
  if grep -q "Daemon not running" "$HOME/dtui-default-ps.txt"; then
    echo "OK: default ps says daemon not running"
  else
    echo "ERROR: default ps output unexpected"
    cat "$HOME/dtui-default-ps.txt"
    exit 1
  fi
else
  echo "OK: default ps failed as expected"
fi

echo "=== Check lab2 state dir created ==="
if [[ ! -d "${HOME}/.local/state/desktop-tui/sessions/lab2" ]]; then
  echo "ERROR: lab2 state dir not created"
  find "${HOME}/.local/state/desktop-tui" 2>/dev/null || true
  exit 1
fi
echo "OK: lab2 state dir exists"

echo "=== Kill lab2 daemon ==="
"$BIN" --session lab2 kill >"$HOME/dtui-lab2-kill.txt" 2>&1 || true
sleep 0.5

if [[ -f "$HOME/dtui-lab2-daemon.pid" ]] && kill -0 "$(cat "$HOME/dtui-lab2-daemon.pid")" 2>/dev/null; then
  echo "WARN: kill left daemon; sending TERM"
  kill "$(cat "$HOME/dtui-lab2-daemon.pid")" 2>/dev/null || true
  sleep 0.3
fi
rm -f "$HOME/dtui-lab2-daemon.pid"

echo "=== Verify socket cleaned up ==="
if [[ -S "${XDG_RUNTIME_DIR}/desktop-tui/session-lab2/socket" ]]; then
  echo "ERROR: lab2 socket not cleaned up"
  exit 1
fi
echo "OK: lab2 socket cleaned up"

echo "SESSION_OK"
