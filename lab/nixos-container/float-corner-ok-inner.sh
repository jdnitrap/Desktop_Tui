#!/usr/bin/env bash
# FLOAT_CORNER_OK — test float window corner resize (both axes)
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE="$HOME/dtui-corner-daemon.pid"
LOGFILE="$HOME/dtui-corner-daemon.log"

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

# Initial state: check default float_w and float_h
st = read_state()
w = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
initial_float_w = w.get("float_w")
initial_float_h = w.get("float_h")
print(f"[4] Initial float_w={initial_float_w}, float_h={initial_float_h}", flush=True)

# Default float width is half of 80 = 40, min 40, max 80 → 40
# Default float height is half of 22 = 11, min 10, max 22 → 11
expected_default_w = 40
expected_default_h = 11
if initial_float_w is None:
    actual_default_w = expected_default_w
else:
    actual_default_w = initial_float_w
if initial_float_h is None:
    actual_default_h = expected_default_h
else:
    actual_default_h = initial_float_h
print(f"[4] Actual default: w={actual_default_w}, h={actual_default_h}", flush=True)

# TEST 1: SE corner drag - should increase both width and height
print("[5] Testing SE corner drag (should increase w and h)", flush=True)

# Float rect is centered at (20, 7) with size 40x11
# SE corner is at (20+40-1, 7+11-1) = (59, 17)
# Drag from (59, 17) to (70, 20)
# dx = +11, dy = +3

# Mouse Down on SE corner
s.sendall(json.dumps({
    "Mouse": {
        "column": 59,
        "row": 17,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[5a] After Down on SE corner", flush=True)

# Mouse Drag down and right
s.sendall(json.dumps({
    "Mouse": {
        "column": 70,
        "row": 20,
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_after_se_drag = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_after_se = w_after_se_drag.get("float_w")
float_h_after_se = w_after_se_drag.get("float_h")
print(f"[5b] After SE drag: float_w={float_w_after_se}, float_h={float_h_after_se}", flush=True)

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": 70,
        "row": 20,
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_final_se = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_final_se = w_final_se.get("float_w")
float_h_final_se = w_final_se.get("float_h")
print(f"[5c] After Up: float_w={float_w_final_se}, float_h={float_h_final_se}", flush=True)

# Assert both width and height increased
if float_w_final_se is None or float_w_final_se <= actual_default_w:
    raise SystemExit(f"SE drag: Expected float_w > {actual_default_w}, got {float_w_final_se}")
if float_h_final_se is None or float_h_final_se <= actual_default_h:
    raise SystemExit(f"SE drag: Expected float_h > {actual_default_h}, got {float_h_final_se}")

print(f"[6] SUCCESS: SE corner drag increased both axes", flush=True)
print(f"    w: {actual_default_w} → {float_w_final_se}", flush=True)
print(f"    h: {actual_default_h} → {float_h_final_se}", flush=True)

# TEST 2: NW corner drag - should decrease both width and height
print("[7] Testing NW corner drag (should decrease w and h)", flush=True)

# Reset float by dragging back approximately
# Current float is at (20, 7) with size now larger
# We'll drag NW corner down-right to shrink it back down

# Get current state
st = read_state()
w_current = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
curr_float_w = w_current.get("float_w") or actual_default_w
curr_float_h = w_current.get("float_h") or actual_default_h
curr_ox = w_current.get("float_ox") or 0
curr_oy = w_current.get("float_oy") or 0
# Base is at (20, 7), so actual position is (20 + ox, 7 + oy)
curr_x = 20 + curr_ox
curr_y = 7 + curr_oy
# NW corner is at (curr_x, curr_y)
print(f"[7] Current float: x={curr_x}, y={curr_y}, w={curr_float_w}, h={curr_float_h}", flush=True)

# Drag NW corner from (curr_x, curr_y) down-right to shrink
# Let's drag by dx=+10, dy=+3 to shrink
nw_start_col = curr_x
nw_start_row = curr_y
nw_end_col = nw_start_col + 10
nw_end_row = nw_start_row + 3

# Mouse Down on NW corner
s.sendall(json.dumps({
    "Mouse": {
        "column": nw_start_col,
        "row": nw_start_row,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[7a] After Down on NW corner", flush=True)

# Mouse Drag down and right to shrink
s.sendall(json.dumps({
    "Mouse": {
        "column": nw_end_col,
        "row": nw_end_row,
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_after_nw_drag = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_after_nw = w_after_nw_drag.get("float_w")
float_h_after_nw = w_after_nw_drag.get("float_h")
print(f"[7b] After NW drag: float_w={float_w_after_nw}, float_h={float_h_after_nw}", flush=True)

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": nw_end_col,
        "row": nw_end_row,
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_final_nw = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_final_nw = w_final_nw.get("float_w")
float_h_final_nw = w_final_nw.get("float_h")
print(f"[7c] After Up: float_w={float_w_final_nw}, float_h={float_h_final_nw}", flush=True)

# Assert both width and height decreased
if float_w_final_nw is None or float_w_final_nw >= float_w_final_se:
    raise SystemExit(f"NW drag: Expected float_w < {float_w_final_se}, got {float_w_final_nw}")
if float_h_final_nw is None or float_h_final_nw >= float_h_final_se:
    raise SystemExit(f"NW drag: Expected float_h < {float_h_final_se}, got {float_h_final_nw}")

print(f"[8] SUCCESS: NW corner drag decreased both axes", flush=True)
print(f"    w: {float_w_final_se} → {float_w_final_nw}", flush=True)
print(f"    h: {float_h_final_se} → {float_h_final_nw}", flush=True)

# TEST 3: Verify min size enforcement (10x3)
print("[9] Testing minimum size enforcement (10x3)", flush=True)

# Try to drag NW to make window smaller than min
# Get current state
st = read_state()
w_current = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
curr_float_w = w_current.get("float_w") or 10
curr_float_h = w_current.get("float_h") or 3
curr_ox = w_current.get("float_ox") or 0
curr_oy = w_current.get("float_oy") or 0
curr_x = 20 + curr_ox
curr_y = 7 + curr_oy
print(f"[9] Current: x={curr_x}, y={curr_y}, w={curr_float_w}, h={curr_float_h}", flush=True)

# Drag NW corner aggressively to try to go below min (10x3)
# If current size is exactly min, drag should not change it
# If current size is larger, drag should stop at min
aggressive_dx = 100  # Very large shrink attempt
aggressive_dy = 100

# Mouse Down on NW
s.sendall(json.dumps({
    "Mouse": {
        "column": curr_x,
        "row": curr_y,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()

# Drag way beyond boundaries
s.sendall(json.dumps({
    "Mouse": {
        "column": min(80, curr_x + aggressive_dx),
        "row": min(24, curr_y + aggressive_dy),
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_after_min_test = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_after_min = w_after_min_test.get("float_w")
float_h_after_min = w_after_min_test.get("float_h")

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": min(80, curr_x + aggressive_dx),
        "row": min(24, curr_y + aggressive_dy),
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
w_final_min = st.get("workspaces", [{}])[0].get("windows", [{}])[0]
float_w_final_min = w_final_min.get("float_w")
float_h_final_min = w_final_min.get("float_h")
print(f"[9] After aggressive drag: float_w={float_w_final_min}, float_h={float_h_final_min}", flush=True)

# Assert minimum size is enforced
if float_w_final_min is not None and float_w_final_min < 10:
    raise SystemExit(f"Min width not enforced: got {float_w_final_min} (min is 10)")
if float_h_final_min is not None and float_h_final_min < 3:
    raise SystemExit(f"Min height not enforced: got {float_h_final_min} (min is 3)")

print(f"[10] SUCCESS: Minimum size (10x3) enforced", flush=True)
print(f"     Final size: w={float_w_final_min}, h={float_h_final_min}", flush=True)

print(f"[11] All corner resize tests passed!", flush=True)
print("FLOAT_CORNER_OK", flush=True)
s.close()
PY

stop_daemon
