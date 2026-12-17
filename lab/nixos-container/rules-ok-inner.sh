#!/usr/bin/env bash
# RULES_OK — launch bash with workspace rule, assert it appears on workspace 2
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE="$HOME/dtui-rules-daemon.pid"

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
mkdir -p "$CONFIG_DIR"
sleep 0.3

# Write config with window rule
cat > "$CONFIG_DIR/config.toml" <<'EOF'
theme = "night"

[[rules]]
command = "bash"
workspace = 2
EOF

"$BIN" daemon >"$HOME/dtui-rules-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch bash window (should go to workspace 2)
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

assert b"Attached" in line()

# Sync to get the current state
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg

# Check active_workspace and that workspace 2 has a window
active_ws = st.get("active_workspace")
workspaces = st.get("workspaces", [])

print(f"active_workspace={active_ws}", flush=True)
print(f"num_workspaces={len(workspaces)}", flush=True)

# Should be on workspace 2
assert active_ws == 2, f"Expected active_workspace=2, got {active_ws}"

# Workspace 2 should have at least one window
assert len(workspaces) > 2, f"Expected at least 3 workspaces, got {len(workspaces)}"
ws2_windows = workspaces[2].get("windows", [])
assert len(ws2_windows) > 0, f"Expected at least one window in workspace 2, got {len(ws2_windows)}"

print("RULES_OK", flush=True)
s.close()
PY

stop_daemon
