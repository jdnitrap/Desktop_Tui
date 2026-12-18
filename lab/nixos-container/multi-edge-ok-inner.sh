#!/usr/bin/env bash
# MULTI_EDGE_OK — test multi-divider tile edge drag
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE="$HOME/dtui-multi-edge-daemon.pid"
LOGFILE="$HOME/dtui-multi-edge-daemon.log"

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

# Launch three bash windows (will trigger HSplit layout)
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
    return msg.get("StateUpdate") or msg

# Initial sync
assert b"Attached" in line()
s.sendall(b'"Sync"\n')
st = read_state()
print(f"[1] Initial state synced", flush=True)

# Check layout
layout = st.get("layout", "unknown")
print(f"[1a] Layout: {layout}", flush=True)
if layout != "hsplit":
    raise SystemExit(f"Expected HSplit layout, got {layout}")

# Check 3 windows
windows = st.get("workspaces", [{}])[0].get("windows", [])
if len(windows) != 3:
    raise SystemExit(f"Expected 3 windows, got {len(windows)}")
print(f"[2] Found 3 windows", flush=True)

# Note initial split_ratio and stack_weights
split_ratio = st.get("split_ratio", 5)
stack_weights = st.get("stack_weights", [])
print(f"[2a] Initial split_ratio={split_ratio}", flush=True)
print(f"[2b] Initial stack_weights={stack_weights}", flush=True)

# Terminal: 80x24, chrome_top=1, chrome_bottom=1
# Workspace: (0, 1, 80, 22)
# Pane 0: height = 22 * split_ratio / 10 = 22 * 5 / 10 = 11
# Pane 1 and 2: remaining 11 rows equally (if stack_weights empty)
# Divider 0 (between pane0 and pane1): y = ws_y + 11 = 1 + 11 = 12
# Divider 1 (between pane1 and pane2): y = ws_y + 11 + 5 = 1 + 16 = 17 (or 18 for pane1=6)

ws_y = 1
ws_h = 22
pane0_h = ws_h * split_ratio // 10
remaining_h = ws_h - pane0_h
pane1_h = remaining_h // 2
pane2_h = remaining_h - pane1_h

divider0_y = ws_y + pane0_h
divider1_y = ws_y + pane0_h + pane1_h

print(f"[3] Layout math: pane0_h={pane0_h}, pane1_h={pane1_h}, pane2_h={pane2_h}", flush=True)
print(f"[3a] Divider 0 at y={divider0_y}, Divider 1 at y={divider1_y}", flush=True)

# Drag second divider (between pane1 and pane2)
# Mouse Down on divider 1
print("[4] Testing second divider drag", flush=True)
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": divider1_y,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[4a] After Down on divider 1 (y={divider1_y})", flush=True)

# Mouse Drag down (to make pane1 smaller, pane2 bigger)
new_y = divider1_y - 2
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": new_y,
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
new_stack_weights = st.get("stack_weights", [])
print(f"[4b] After Drag (new_y={new_y}): stack_weights={new_stack_weights}", flush=True)

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": new_y,
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
final_stack_weights = st.get("stack_weights", [])
print(f"[4c] After Up: stack_weights={final_stack_weights}", flush=True)

# Assert stack_weights changed
if not final_stack_weights or final_stack_weights == stack_weights:
    if stack_weights:
        raise SystemExit(f"Expected stack_weights to change, but got {final_stack_weights}")
    else:
        # If initial stack_weights was empty, we should have created it
        if not final_stack_weights:
            raise SystemExit("stack_weights should have been created by drag")
        print(f"[5] stack_weights was created by first divider drag: {final_stack_weights}", flush=True)

print(f"[5] SUCCESS: stack_weights changed to {final_stack_weights}", flush=True)

# Now test that primary divider (divider 0) still works
print("[6] Testing primary divider drag", flush=True)
initial_split_ratio = st.get("split_ratio", 5)

# Mouse Down on divider 0
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": divider0_y,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[6a] After Down on divider 0 (y={divider0_y})", flush=True)

# Mouse Drag down (to make pane0 bigger)
new_divider0_y = divider0_y + 3
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": new_divider0_y,
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[6b] After Drag on divider 0", flush=True)

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": new_divider0_y,
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
new_split_ratio = st.get("split_ratio", 5)
print(f"[6c] After Up: split_ratio changed from {initial_split_ratio} to {new_split_ratio}", flush=True)

# Assert split_ratio changed
if new_split_ratio == initial_split_ratio:
    raise SystemExit(f"Expected split_ratio to change, but got {new_split_ratio}")

print(f"[7] SUCCESS: split_ratio changed from {initial_split_ratio} to {new_split_ratio}", flush=True)
print("MULTI_EDGE_OK", flush=True)
s.close()
PY

stop_daemon
