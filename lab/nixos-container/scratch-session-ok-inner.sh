#!/usr/bin/env bash
# SCRATCH_SESSION_OK — toggle scratch → kill daemon → restart → verify scratch persisted
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-scratch-session-daemon.pid

stop_daemon() {
  "$BIN" kill >/dev/null 2>&1 || true
  if [[ -f "$PIDFILE" ]]; then
    local p
    p=$(cat "$PIDFILE" 2>/dev/null || true)
    if [[ -n "${p:-}" ]]; then
      kill "$p" 2>/dev/null || true
      sleep 0.2
      kill -9 "$p" 2>/dev/null || true
    fi
    rm -f "$PIDFILE" 2>/dev/null || true
  fi
  rm -f "${XDG_RUNTIME_DIR}/desktop-tui/socket" 2>/dev/null || true
}

stop_daemon
rm -rf "$STATE_DIR" 2>/dev/null || true
sleep 0.3

# Start daemon
"$BIN" daemon >"$HOME/dtui-scratch-session-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch a window in the workspace
"$BIN" launch bash >/dev/null
sleep 0.3

# Open scratch and verify it shows up
"$BIN" scratch >/dev/null
sleep 0.4

python3 - <<'PY'
import json, os, socket

path = os.environ["XDG_RUNTIME_DIR"] + "/desktop-tui/socket"
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(12)
s.connect(path)

def line():
    buf = b""
    while b"\n" not in buf:
        chunk = s.recv(4_000_000)
        if not chunk:
            raise SystemExit("eof")
        buf += chunk
    return buf.split(b"\n", 1)[0]

assert b"Attached" in line()
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

# Verify scratch is present
assert st.get("scratch") is not None, "scratch should be present"
print("scratch present before kill", flush=True)
s.close()
PY

sleep 0.4
stop_daemon
sleep 0.6

# Check the scratch was saved to session.json
echo "Session JSON after save:"
jq . "$STATE_DIR/session.json" || echo "No session.json found"

SAVED_SCRATCH=$(jq -r '.scratch // "null"' "$STATE_DIR/session.json")
echo "saved_scratch=$SAVED_SCRATCH"
test "$SAVED_SCRATCH" != "null"

# Restart daemon
"$BIN" daemon >"$HOME/dtui-scratch-session-daemon2.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 2.5

# Verify scratch is restored
python3 - <<'PY'
import json, os, socket

path = os.environ["XDG_RUNTIME_DIR"] + "/desktop-tui/socket"
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(20)
s.connect(path)

def line():
    buf = b""
    while b"\n" not in buf:
        chunk = s.recv(4_000_000)
        if not chunk:
            raise SystemExit("eof restore")
        buf += chunk
    return buf.split(b"\n", 1)[0]

assert b"Attached" in line()
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

# Verify scratch is restored
assert st.get("scratch") is not None, "scratch should be restored"
scratch = st.get("scratch")
print(f"restored scratch: title={scratch.get('title')}", flush=True)

s.close()
print("SCRATCH_SESSION_OK", flush=True)
PY

stop_daemon

echo "SCRATCH_SESSION_OK"
