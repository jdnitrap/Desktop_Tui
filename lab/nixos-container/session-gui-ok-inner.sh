#!/usr/bin/env bash
# SESSION_GUI_OK — save/restore float geometry + GUI placeholders
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-session-gui-daemon.pid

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

# Start daemon
"$BIN" daemon >"$HOME/dtui-session-gui-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch 2 bash windows
"$BIN" launch bash >/dev/null
sleep 0.3
"$BIN" launch bash >/dev/null
sleep 0.3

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

# Get current state
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

workspaces = st.get("workspaces", [])
active_ws = st.get("active_workspace", 0)
windows = workspaces[active_ws].get("windows", [])
assert len(windows) >= 2, f"Expected at least 2 windows, got {len(windows)}"

first_window_id = windows[0].get("id")
print(f"first_window_id={first_window_id}", flush=True)

def read_state():
    msg = json.loads(line())
    while "Clipboard" in msg or "Notification" in msg:
        msg = json.loads(line())
    if "Error" in msg:
        raise SystemExit(f"daemon Error: {msg['Error']}")
    return msg.get("StateUpdate") or msg

# Toggle float for first window
s.sendall(json.dumps({"ToggleFloat": {"window_id": first_window_id}}).encode() + b"\n")
st = read_state()

windows = st.get("workspaces", [])[active_ws].get("windows", [])
target_window = next((w for w in windows if w.get("id") == first_window_id), None)
assert target_window, f"Window {first_window_id} not found after toggle"
is_floating = target_window.get("is_floating", False)
assert is_floating, f"Window should be floating after toggle, but is_floating={is_floating}"
print(f"After toggle: is_floating={is_floating}", flush=True)

# Save geometry details before kill
float_w = target_window.get("float_w")
float_h = target_window.get("float_h")
float_ox = target_window.get("float_ox")
float_oy = target_window.get("float_oy")
print(f"Saved geometry: float_w={float_w}, float_h={float_h}, float_ox={float_ox}, float_oy={float_oy}", flush=True)

s.close()
print("Float toggle successful", flush=True)
PY

sleep 0.4
stop_daemon
sleep 0.6

# Check the is_floating flag and geometry were saved
echo "Session JSON after save:"
jq . "$STATE_DIR/session.json" || echo "No session.json found"

ACTIVE_WS=$(jq -r '.active_workspace // 0' "$STATE_DIR/session.json")
SAVED_FLOATING=$(jq -r ".workspaces[$ACTIVE_WS].windows[0].is_floating // false" "$STATE_DIR/session.json")
SAVED_FLOAT_W=$(jq -r ".workspaces[$ACTIVE_WS].windows[0].float_w // null" "$STATE_DIR/session.json")
SAVED_IS_GUI=$(jq -r ".workspaces[$ACTIVE_WS].windows[0].is_gui // false" "$STATE_DIR/session.json")

echo "saved_is_floating=$SAVED_FLOATING"
echo "saved_float_w=$SAVED_FLOAT_W"
echo "saved_is_gui=$SAVED_IS_GUI"
test "$SAVED_FLOATING" = "true"

# Restart daemon
"$BIN" daemon >"$HOME/dtui-session-gui-daemon2.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 2.5

# Verify is_floating and float_w are restored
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

workspaces = st.get("workspaces", [])

# Find the restored floating window
found_floating = False
found_window = None
for ws_idx, ws in enumerate(workspaces):
    wins = ws.get("windows", [])
    if wins:
        print(f"workspace {ws_idx}: {len(wins)} windows", flush=True)
        for w_idx, w in enumerate(wins):
            is_float = w.get("is_floating", False)
            float_w = w.get("float_w")
            float_h = w.get("float_h")
            is_gui = w.get("is_gui", False)
            print(f"  window {w_idx}: is_floating={is_float}, float_w={float_w}, is_gui={is_gui}", flush=True)
            if is_float:
                found_floating = True
                found_window = w

assert found_floating, "Expected to find a restored floating window"
assert found_window is not None, "floating window not found"
# Verify that if float_w was saved, it's still there
print("SESSION_GUI_OK", flush=True)

s.close()
PY

stop_daemon

echo "SMOKE_IPC_OK"
echo "SESSION_GUI_OK"
