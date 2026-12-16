#!/usr/bin/env bash
# RESTORE_CWD_OK — launch bash → cd /tmp → kill → assert cwd saved → restart → window restored
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-cwd-daemon.pid

stop_daemon() {
  "$BIN" kill >/dev/null 2>&1 || true
  if [[ -f "$PIDFILE" ]]; then
    local p
    p=$(cat "$PIDFILE" 2>/dev/null || true)
    if [[ -n "${p:-}" ]]; then
      kill "$p" 2>/dev/null || true
      sleep 0.3
      kill -9 "$p" 2>/dev/null || true
    fi
    rm -f "$PIDFILE"
  fi
  rm -f "${XDG_RUNTIME_DIR}/desktop-tui/socket"
}

stop_daemon
rm -rf "$STATE_DIR"
sleep 0.4

"$BIN" daemon >/tmp/dtui-cwd-daemon.log 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

"$BIN" launch bash >/dev/null
sleep 0.5

python3 - <<'PY'
import json, os, socket, time

path = os.environ["XDG_RUNTIME_DIR"] + "/desktop-tui/socket"
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(15)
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
# Paste does not reply with StateUpdate (daemon continues); just inject and wait for shell cd.
s.sendall(b'{"Paste":{"text":"cd /tmp\\n"}}\n')
time.sleep(0.8)
s.close()
PY

sleep 0.4
stop_daemon
sleep 0.6

CWD=$(jq -r '.workspaces[0].windows[0].cwd // empty' "$STATE_DIR/session.json")
echo "saved cwd=$CWD"
# Allow /tmp or resolved real path
case "$CWD" in
  /tmp|/tmp/) ;;
  *)
    # realpath comparison
    REAL=$(readlink -f /tmp)
    test "$CWD" = "$REAL"
    ;;
esac

"$BIN" daemon >/tmp/dtui-cwd-daemon2.log 2>&1 &
echo $! >"$PIDFILE"
sleep 2.5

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
if "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg
wins = st.get("workspaces", [{}])[0].get("windows", [])
print(f"after restore n_windows={len(wins)}", flush=True)
assert len(wins) >= 1, f"expected restored window, got {len(wins)}"
s.close()
print("RESTORE_CWD_OK", flush=True)
PY

stop_daemon
