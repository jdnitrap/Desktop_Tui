#!/usr/bin/env bash
# FLOAT_HIT_OK — mouse hit-test for floating windows
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-float-daemon.pid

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
"$BIN" daemon >"$HOME/dtui-float-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch 3 windows (hsplit auto will create VSplit then HSplit)
"$BIN" launch bash >/dev/null
sleep 0.3
"$BIN" launch bash >/dev/null
sleep 0.3
"$BIN" launch bash >/dev/null
sleep 0.3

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

def read_state():
    msg = json.loads(line())
    while "Clipboard" in msg or "Notification" in msg:
        msg = json.loads(line())
    if "Error" in msg:
        raise SystemExit(f"daemon Error: {msg['Error']}")
    return msg.get("StateUpdate") or msg

assert b"Attached" in line()

# Sync to get current state
s.sendall(b'"Sync"\n')
st = read_state()

# Get first window ID
workspaces = st.get("workspaces", [])
active_ws = st.get("active_workspace", 0)
assert active_ws < len(workspaces), f"active_workspace {active_ws} out of range"
windows = workspaces[active_ws].get("windows", [])
assert len(windows) >= 3, f"Expected at least 3 windows, got {len(windows)}"

first_window_id = windows[0].get("id")
assert first_window_id, "First window has no id"
print(f"first_window_id={first_window_id}", flush=True)

# Toggle float for first window
s.sendall(json.dumps({"ToggleFloat": {"window_id": first_window_id}}).encode() + b"\n")
st = read_state()

windows = st.get("workspaces", [])[active_ws].get("windows", [])
target_window = next((w for w in windows if w.get("id") == first_window_id), None)
assert target_window, f"Window {first_window_id} not found after toggle"
assert target_window.get("is_floating", False), f"Window should be floating after toggle"
print(f"Window {first_window_id} is now floating", flush=True)

# For 80x24:
# Workspace: (0, 1, 80, 23) where x,y,w,h
# Float rect: (20, 7, 40, 11)
# Click in float overlay at (40, 12)
# Click outside float (tiled) at (0, 1)

# Send Left Down click on float overlay (should focus the floating window)
mouse_msg = {
    "Mouse": {
        "column": 40,
        "row": 12,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24
    }
}
s.sendall(json.dumps(mouse_msg).encode() + b"\n")
s.sendall(b'"Sync"\n')
st = read_state()

windows = st.get("workspaces", [])[active_ws].get("windows", [])
target_window = next((w for w in windows if w.get("id") == first_window_id), None)
assert target_window, f"Window {first_window_id} not found after float click"
assert target_window.get("focused", False), f"Floating window should be focused after click on float overlay, but focused={target_window.get('focused')}"
print(f"Floating window is focused after click on float overlay", flush=True)

# Send Left Down click outside float (tiled region at top-left)
mouse_msg = {
    "Mouse": {
        "column": 1,
        "row": 1,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24
    }
}
s.sendall(json.dumps(mouse_msg).encode() + b"\n")
s.sendall(b'"Sync"\n')
st = read_state()

windows = st.get("workspaces", [])[active_ws].get("windows", [])
target_window = next((w for w in windows if w.get("id") == first_window_id), None)
assert target_window, f"Window {first_window_id} not found after tiled click"
assert not target_window.get("focused", False), f"Floating window should not be focused after tiled click, but focused={target_window.get('focused')}"
print(f"Floating window is unfocused after tiled click", flush=True)

# Verify at least one tiled window is focused
tiled_focused = any(w.get("focused", False) and not w.get("is_floating", False) for w in windows)
assert tiled_focused, "Expected a tiled window to be focused after tiled click"
print(f"A tiled window is now focused", flush=True)

# Verify floating window is still floating
assert target_window.get("is_floating", False), f"Window should still be floating"
print(f"Window is still floating", flush=True)

print("FLOAT_HIT_OK", flush=True)
s.close()
PY

stop_daemon
