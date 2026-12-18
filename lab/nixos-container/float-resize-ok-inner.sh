#!/usr/bin/env bash
# FLOAT_RESIZE_OK — test float window edge resize
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE="$HOME/dtui-resize-daemon.pid"
LOGFILE="$HOME/dtui-resize-daemon.log"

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
rm -rf "$CONFIG_DIR"
mkdir -p "$CONFIG_DIR/layouts"
sleep 0.3

"$BIN" daemon >"$LOGFILE" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch one bash window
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
    return msg.get("StateUpdate") or msg

# Initial sync
assert b"Attached" in line()
s.sendall(b'"Sync"\n')
st = read_state()
print(f"[1] Initial state synced", flush=True)

# Get window ID
windows = st.get("workspaces", [{}])[0].get("windows", [])
if not windows:
    raise SystemExit("No windows found")
window_id = windows[0].get("id")
print(f"[2] Found window {window_id}", flush=True)

# Toggle float
s.sendall(json.dumps({
    "ToggleFloat": {"window_id": window_id}
}).encode() + b"\n")
s.sendall(b'"Sync"\n')
st = read_state()
is_floating = st.get("workspaces", [{}])[0].get("windows", [{}])[0].get("is_floating", False)
print(f"[3] Toggled float: is_floating={is_floating}", flush=True)
if not is_floating:
    raise SystemExit("Window is not floating after toggle")

# Terminal: 80x24, chrome_top=1, chrome_bottom=1
# Workspace: (0, 1, 80, 22)
# Default float: half size ≈ (20, 7, 40, 11) → roughly (20, 7) to (60, 18)

# Initial state: check default float_w
st = read_state()
w = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
initial_float_w = w.get("float_w")
initial_float_h = w.get("float_h")
print(f"[4] Initial float_w={initial_float_w}, float_h={initial_float_h}", flush=True)

# Default float width is half of 80 = 40, min 40, max 80 → 40
expected_default_w = 40
if initial_float_w is None:
    actual_default_w = expected_default_w
else:
    actual_default_w = initial_float_w
print(f"[4] Actual default width for comparison: {actual_default_w}", flush=True)

# Drag right edge of float to the right
# Float right edge is at x = 20 + 40 = 60
# Drag from col=59 (edge) to col=70 (further right)
print("[5] Testing float edge resize (E edge drag)", flush=True)

# Mouse Down on right edge (col=59, row=13 center)
s.sendall(json.dumps({
    "Mouse": {
        "column": 59,
        "row": 13,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[5a] After Down on edge", flush=True)

# Mouse Drag to the right
s.sendall(json.dumps({
    "Mouse": {
        "column": 70,
        "row": 13,
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_after_drag = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_after = w_after_drag.get("float_w")
print(f"[5b] After Drag right: float_w={float_w_after}", flush=True)

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": 70,
        "row": 13,
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_final = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_final = w_final.get("float_w")
print(f"[5c] After Up: float_w={float_w_final}", flush=True)

# Assert float_w increased
if float_w_final is None or float_w_final <= actual_default_w:
    raise SystemExit(f"Expected float_w > {actual_default_w}, got {float_w_final}")

print(f"[6] SUCCESS: float_w increased from ~{actual_default_w} to {float_w_final}", flush=True)
print("FLOAT_RESIZE_OK", flush=True)
s.close()
PY

stop_daemon
