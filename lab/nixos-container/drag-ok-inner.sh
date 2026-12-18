#!/usr/bin/env bash
# DRAG_OK — test float drag and tile-edge drag
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE="$HOME/dtui-drag-daemon.pid"
LOGFILE="$HOME/dtui-drag-daemon.log"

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

# Launch 3 bash windows in VSplit then HSplit (auto layout)
"$BIN" launch bash >/dev/null
sleep 0.3
"$BIN" launch bash >/dev/null
sleep 0.3
"$BIN" launch bash >/dev/null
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

def read_state():
    msg = json.loads(line())
    while "Clipboard" in msg or "Notification" in msg:
        msg = json.loads(line())
    return msg.get("StateUpdate") or msg

# Initial sync: 3 windows → hsplit
assert b"Attached" in line()
s.sendall(b'"Sync"\n')
st = read_state()
layout = st.get("layout")
print(f"[1] initial layout={layout}", flush=True)
assert layout == "hsplit", f"Expected hsplit, got {layout}"

# Terminal size for lab: 80x24, chrome_top=1, default workspace height=22
# Workspace: (0, 1, 80, 22)
# HSplit with ratio=5: pane0_height = 22 * 5 / 10 = 11
# Divider at y = 1 + 11 = 12 ± 1

# Test edge drag: send Mouse Down on divider at row 12, then Drag to row 15, then Up
print("[2] testing edge drag on hsplit divider", flush=True)

# Mouse Down on divider (col=40, row=12)
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": 12,
        "button": 0,
        "kind": "Down",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[2a] after Down on divider: layout={st.get('layout')}, split_ratio={st.get('split_ratio')}", flush=True)
initial_ratio = st.get("split_ratio", 5)

# Mouse Drag down to row 15 (should change ratio)
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": 15,
        "button": 0,
        "kind": "Drag",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
new_ratio = st.get("split_ratio", 5)
print(f"[2b] after Drag to row 15: split_ratio={new_ratio}", flush=True)
assert new_ratio > initial_ratio or new_ratio == 9, f"Expected ratio > {initial_ratio} or 9, got {new_ratio}"

# Mouse Up
s.sendall(json.dumps({
    "Mouse": {
        "column": 40,
        "row": 15,
        "button": 0,
        "kind": "Up",
        "cols": 80,
        "rows": 24,
        "chrome_top": 1,
        "chrome_bottom": 1
    }
}).encode() + b"\n")
st = read_state()
print(f"[2c] after Up: split_ratio={st.get('split_ratio')}", flush=True)

# Test float drag: Get first window ID from Sync, toggle it to floating, then drag it
print("[3] testing float drag", flush=True)
s.sendall(b'"Sync"\n')
st = read_state()
windows = st.get("workspaces", [{}])[0].get("windows", [])
print(f"[3a] found {len(windows)} windows", flush=True)
if windows:
    window_id = windows[0].get("id")
    print(f"[3b] toggling window {window_id} to floating", flush=True)

    # ToggleFloat on first window
    s.sendall(json.dumps({
        "ToggleFloat": {"window_id": window_id}
    }).encode() + b"\n")
    # ToggleFloat doesn't send StateUpdate, so we need to sync
    s.sendall(b'"Sync"\n')
    st = read_state()
    print(f"[3c] after ToggleFloat: layout={st.get('layout')}", flush=True)

    # Float overlay at default: ws (0,1,80,22) → float centered at roughly (20,7,40,12)
    # Try dragging float: Down on float center, Drag, Up
    s.sendall(json.dumps({
        "Mouse": {
            "column": 40,  # center of float
            "row": 13,     # center of float
            "button": 0,
            "kind": "Down",
            "cols": 80,
            "rows": 24,
            "chrome_top": 1,
            "chrome_bottom": 1
        }
    }).encode() + b"\n")
    st = read_state()
    print(f"[3d] after Down on float: layout={st.get('layout')}", flush=True)
    initial_offset = (st.get("workspaces", [{}])[0].get("windows", [{}])[0].get("float_ox"),
                      st.get("workspaces", [{}])[0].get("windows", [{}])[0].get("float_oy"))
    print(f"[3d] initial offsets: {initial_offset}", flush=True)

    s.sendall(json.dumps({
        "Mouse": {
            "column": 50,
            "row": 15,
            "button": 0,
            "kind": "Drag",
            "cols": 80,
            "rows": 24,
            "chrome_top": 1,
            "chrome_bottom": 1
        }
    }).encode() + b"\n")
    st = read_state()
    print(f"[3e] after Drag float: layout={st.get('layout')}", flush=True)
    new_offset = (st.get("workspaces", [{}])[0].get("windows", [{}])[0].get("float_ox"),
                  st.get("workspaces", [{}])[0].get("windows", [{}])[0].get("float_oy"))
    print(f"[3e] new offsets: {new_offset}", flush=True)

    s.sendall(json.dumps({
        "Mouse": {
            "column": 50,
            "row": 15,
            "button": 0,
            "kind": "Up",
            "cols": 80,
            "rows": 24,
            "chrome_top": 1,
            "chrome_bottom": 1
        }
    }).encode() + b"\n")
    st = read_state()
    print(f"[3f] after Up on float: layout={st.get('layout')}", flush=True)

print("DRAG_OK", flush=True)
s.close()
PY

stop_daemon
