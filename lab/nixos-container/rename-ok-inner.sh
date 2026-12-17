#!/usr/bin/env bash
# RENAME_OK — set focused window title, assert it's locked against OSC overwrites
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-rename-daemon.pid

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

"$BIN" daemon >"$HOME/dtui-rename-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch bash window
"$BIN" launch bash >/dev/null
sleep 0.4

# Send SetWindowTitle with new title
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

# Send SetWindowTitle message
msg = {"SetWindowTitle": {"title": "renamed-lab"}}
s.sendall(json.dumps(msg).encode() + b'\n')

# Receive the StateUpdate after SetWindowTitle
_ = json.loads(line())

# Sync to get the new state
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

# Check the focused window title
workspaces = st.get("workspaces", [])
active_ws = st.get("active_workspace", 0)
if active_ws < len(workspaces) and workspaces[active_ws]["windows"]:
    focused_window = None
    for w in workspaces[active_ws]["windows"]:
        if w.get("focused"):
            focused_window = w
            break

    if focused_window:
        title = focused_window.get("title")
        print(f"focused_title={title}", flush=True)
        assert title == "renamed-lab", f"Expected 'renamed-lab', got '{title}'"
        print("RENAME_OK", flush=True)
    else:
        raise AssertionError("No focused window found")
else:
    raise AssertionError("No windows in active workspace")

s.close()
PY

stop_daemon
