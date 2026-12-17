#!/usr/bin/env bash
# BROADCAST_OK — toggle broadcast via CLI, assert StateUpdate.broadcast
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-broadcast-daemon.pid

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
    rm -f "$PIDFILE"
  fi
  rm -f "${XDG_RUNTIME_DIR}/desktop-tui/socket"
}

stop_daemon
rm -rf "$STATE_DIR"
sleep 0.3

"$BIN" daemon >/tmp/dtui-broadcast-daemon.log 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch two bash windows
"$BIN" launch bash >/dev/null
sleep 0.4
"$BIN" launch bash >/dev/null
sleep 0.4

# Toggle broadcast on
OUT=$("$BIN" broadcast 2>&1 || true)
echo "broadcast_on=$OUT"
echo "$OUT" | grep -q BROADCAST_OK

# Check that broadcast is on in the state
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
if "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg
assert st.get("broadcast") is True, f"Expected broadcast=true, got {st.get('broadcast')}"
print("broadcast=true confirmed", flush=True)
s.close()
PY

# Toggle broadcast off
OUT=$("$BIN" broadcast 2>&1 || true)
echo "broadcast_off=$OUT"
echo "$OUT" | grep -q BROADCAST_OK

# Check that broadcast is off in the state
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
if "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg
assert st.get("broadcast") is False, f"Expected broadcast=false, got {st.get('broadcast')}"
print("BROADCAST_OK", flush=True)
s.close()
PY

stop_daemon
