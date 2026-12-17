#!/usr/bin/env bash
# RESTORE_TITLE_OK — rename window → kill daemon → restart → verify title persisted
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-restore-title-daemon.pid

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
rm -rf "$HOME/.config/desktop-tui"
sleep 0.3

# Start daemon
"$BIN" daemon >"$HOME/dtui-restore-title-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch bash window
"$BIN" launch bash >/dev/null
sleep 0.4

# Rename the window and verify title is set
python3 - <<'PY'
import json, os, socket, time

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

# Send SetWindowTitle message
msg = {"SetWindowTitle": {"title": "test-restore-title"}}
s.sendall(json.dumps(msg).encode() + b'\n')

# Receive the StateUpdate after SetWindowTitle
_ = json.loads(line())

# Sync to get the new state
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

# Verify the title was set
workspaces = st.get("workspaces", [])
active_ws = st.get("active_workspace", 0)
if active_ws < len(workspaces) and workspaces[active_ws]["windows"]:
    for w in workspaces[active_ws]["windows"]:
        if w.get("focused"):
            title = w.get("title")
            print(f"set_title={title}", flush=True)
            assert title == "test-restore-title", f"Expected 'test-restore-title', got '{title}'"
            break

s.close()
print("Title set successfully", flush=True)
PY

sleep 0.4
stop_daemon
sleep 0.6

# Check the title was saved to session.json and title_locked is true
SAVED_TITLE=$(jq -r '.workspaces[0].windows[0].title // empty' "$STATE_DIR/session.json")
echo "saved_title=$SAVED_TITLE"
test "$SAVED_TITLE" = "test-restore-title"

SAVED_LOCKED=$(jq -r '.workspaces[0].windows[0].title_locked // false' "$STATE_DIR/session.json")
echo "saved_title_locked=$SAVED_LOCKED"
test "$SAVED_LOCKED" = "true"

# Restart daemon
"$BIN" daemon >"$HOME/dtui-restore-title-daemon2.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 2.5

# Verify title is restored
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

wins = st.get("workspaces", [{}])[0].get("windows", [])
print(f"after_restore n_windows={len(wins)}", flush=True)
assert len(wins) >= 1, f"expected restored window, got {len(wins)}"

# Verify the title was restored
restored_title = wins[0].get("title")
print(f"restored_title={restored_title}", flush=True)
assert restored_title == "test-restore-title", f"Expected 'test-restore-title', got '{restored_title}'"

s.close()
print("RESTORE_TITLE_OK", flush=True)
PY

stop_daemon

# Verify that title_locked is still persisted in session.json after restart
RESTORED_LOCKED=$(jq -r '.workspaces[0].windows[0].title_locked // false' "$STATE_DIR/session.json")
echo "restored_title_locked=$RESTORED_LOCKED"
test "$RESTORED_LOCKED" = "true"

echo "RESTORE_TITLE_OK"
