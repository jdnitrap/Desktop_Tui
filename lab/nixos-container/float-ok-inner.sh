#!/usr/bin/env bash
# FLOAT_OK — toggle floating window via CLI, verify is_floating field in StateUpdate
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

# Launch 3 windows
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
assert len(windows) >= 3, f"Expected at least 3 windows, got {len(windows)}"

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
print(f"After first toggle: is_floating={is_floating}", flush=True)

# Toggle float back to tiled
s.sendall(json.dumps({"ToggleFloat": {"window_id": first_window_id}}).encode() + b"\n")
st = read_state()

windows = st.get("workspaces", [])[active_ws].get("windows", [])
target_window = next((w for w in windows if w.get("id") == first_window_id), None)
assert target_window, f"Window {first_window_id} not found after toggle back"
is_floating = target_window.get("is_floating", False)
assert not is_floating, f"Window should be tiled after toggle back, but is_floating={is_floating}"
print(f"After second toggle: is_floating={is_floating}", flush=True)

print("FLOAT_OK", flush=True)
s.close()
PY

stop_daemon
