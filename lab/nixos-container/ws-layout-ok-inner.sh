#!/usr/bin/env bash
# WS_LAYOUT_OK — test per-workspace layouts
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE=/tmp/dtui-ws-layout-daemon.pid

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

# Create layout files for testing
cat > "$CONFIG_DIR/layouts/master.toml" <<'TOML'
layout = "master"
TOML

cat > "$CONFIG_DIR/layouts/vsplit.toml" <<'TOML'
layout = "vsplit"
TOML

"$BIN" daemon >"$HOME/dtui-ws-layout-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch 2 bash windows in workspace 0 → auto vsplit (2 windows)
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

# Initial sync: 2 windows → vsplit
assert b"Attached" in line()
s.sendall(b'"Sync"\n')
st = read_state()
layout = st.get("layout")
ws_layouts = st.get("workspace_layouts", [])
print(f"[1] ws0 initial layout={layout}, workspace_layouts={ws_layouts}", flush=True)
assert layout == "vsplit", f"Expected vsplit, got {layout}"
assert ws_layouts[0] == "vsplit", f"Expected ws_layouts[0]='vsplit', got {ws_layouts[0]}"

# Apply master layout to workspace 0 via IPC
s.sendall(b'{"ApplyLayout":{"name":"master","workspace":0}}\n')
st = read_state()
layout = st.get("layout")
ws_layouts = st.get("workspace_layouts", [])
print(f"[2] after apply master to ws0: layout={layout}, workspace_layouts={ws_layouts}", flush=True)
assert layout == "master", f"Expected layout='master', got {layout}"
assert ws_layouts[0] == "master", f"Expected ws_layouts[0]='master', got {ws_layouts[0]}"

# Switch to workspace 1
s.sendall(b'{"SwitchWorkspace":1}\n')
st = read_state()
active_ws = st.get("active_workspace")
layout = st.get("layout")
ws_layouts = st.get("workspace_layouts", [])
print(f"[3] after switch to ws1: active_ws={active_ws}, layout={layout}, workspace_layouts={ws_layouts}", flush=True)
assert active_ws == 1, f"Expected active_workspace=1, got {active_ws}"
# ws1 starts empty (Single), so layout should be Single
assert layout == "single", f"Expected layout='single' on empty ws1, got {layout}"
# ws_layouts[1] should still be single
assert ws_layouts[1] == "single", f"Expected ws_layouts[1]='single', got {ws_layouts[1]}"

# Launch 2 bash on ws1 → vsplit
import subprocess
subprocess.run(["/repo/target/debug/desktop-tui", "launch", "bash"], check=True, capture_output=True)
subprocess.run(["sleep", "0.3"], check=True)
subprocess.run(["/repo/target/debug/desktop-tui", "launch", "bash"], check=True, capture_output=True)
subprocess.run(["sleep", "0.4"], check=True)

# Sync and check ws1 layout
s.sendall(b'"Sync"\n')
st = read_state()
layout = st.get("layout")
ws_layouts = st.get("workspace_layouts", [])
print(f"[4] after launch 2 bash on ws1: layout={layout}, workspace_layouts={ws_layouts}", flush=True)
assert layout == "vsplit", f"Expected layout='vsplit' with 2 windows on ws1, got {layout}"
assert ws_layouts[1] == "vsplit", f"Expected ws_layouts[1]='vsplit', got {ws_layouts[1]}"

# Verify ws0 layout is still master (not changed)
assert ws_layouts[0] == "master", f"Expected ws_layouts[0] to remain 'master', got {ws_layouts[0]}"

# Switch back to workspace 0
s.sendall(b'{"SwitchWorkspace":0}\n')
st = read_state()
active_ws = st.get("active_workspace")
layout = st.get("layout")
ws_layouts = st.get("workspace_layouts", [])
print(f"[5] after switch back to ws0: active_ws={active_ws}, layout={layout}, workspace_layouts={ws_layouts}", flush=True)
assert active_ws == 0, f"Expected active_workspace=0, got {active_ws}"
assert layout == "master", f"Expected layout='master' on ws0, got {layout}"
assert ws_layouts[0] == "master", f"Expected ws_layouts[0]='master', got {ws_layouts[0]}"

print("WS_LAYOUT_OK", flush=True)
s.close()
PY

stop_daemon
