#!/usr/bin/env bash
# FLOAT_PERSIST_OK — toggle float → kill daemon → restart → verify float persisted
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-float-persist-daemon.pid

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
"$BIN" daemon >"$HOME/dtui-float-persist-daemon.log" 2>&1 &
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

# Get current state to find window IDs
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

# Get first window ID and verify it's not floating initially
workspaces = st.get("workspaces", [])
active_ws = st.get("active_workspace", 0)
assert active_ws < len(workspaces), f"active_workspace {active_ws} out of range"
windows = workspaces[active_ws].get("windows", [])
assert len(windows) >= 2, f"Expected at least 2 windows, got {len(windows)}"

first_window_id = windows[0].get("id")
assert first_window_id, "First window has no id"
print(f"first_window_id={first_window_id}", flush=True)

initial_floating = windows[0].get("is_floating", False)
assert not initial_floating, f"Window should not be floating initially, but is_floating={initial_floating}"
print(f"Initial state: is_floating={initial_floating}", flush=True)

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

s.close()
print("Float toggle successful", flush=True)
PY

sleep 0.4
stop_daemon
sleep 0.6

# Check the is_floating flag was saved to session.json
echo "Session JSON after save:"
jq . "$STATE_DIR/session.json" || echo "No session.json found"

# Windows were in the active workspace (find which one has windows)
ACTIVE_WS=$(jq -r '.active_workspace // 0' "$STATE_DIR/session.json")
echo "active_workspace=$ACTIVE_WS"

SAVED_FLOATING=$(jq -r ".workspaces[$ACTIVE_WS].windows[0].is_floating // false" "$STATE_DIR/session.json")
echo "saved_is_floating=$SAVED_FLOATING"
test "$SAVED_FLOATING" = "true"

# Restart daemon
"$BIN" daemon >"$HOME/dtui-float-persist-daemon2.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 2.5

# Verify is_floating is restored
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

# Find which workspace has windows (should be the active one after restore)
workspaces = st.get("workspaces", [])
print(f"workspaces count={len(workspaces)}", flush=True)

# Check each workspace for the restored floating window
found_floating = False
for ws_idx, ws in enumerate(workspaces):
    wins = ws.get("windows", [])
    if wins:
        print(f"workspace {ws_idx}: {len(wins)} windows", flush=True)
        for w_idx, w in enumerate(wins):
            is_float = w.get("is_floating", False)
            print(f"  window {w_idx}: is_floating={is_float}", flush=True)
            if is_float:
                found_floating = True

assert found_floating, "Expected to find a restored floating window"

s.close()
print("FLOAT_PERSIST_OK", flush=True)
PY

stop_daemon

echo "FLOAT_PERSIST_OK"
