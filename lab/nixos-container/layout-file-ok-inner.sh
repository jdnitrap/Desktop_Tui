#!/usr/bin/env bash
# LAYOUT_FILE_OK — test layout TOML file loading and application
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/desktop-tui"
PIDFILE=/tmp/dtui-layout-daemon.pid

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

# Create test layout files
cat > "$CONFIG_DIR/layouts/test.toml" <<'TOML'
layout = "master"
TOML

cat > "$CONFIG_DIR/layouts/monocle_ws1.toml" <<'TOML'
layout = "monocle"
workspace = 1
TOML

"$BIN" daemon >"$HOME/dtui-layout-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch three bash windows in workspace 0 (update_layout: 3+ → hsplit)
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

# Initial sync: 3 windows → hsplit (0|1 Single, 2 VSplit, 3+ HSplit)
assert b"Attached" in line()
s.sendall(b'"Sync"\n')
msg = json.loads(line())
if "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg
layout = st.get("layout")
print(f"initial layout={layout}", flush=True)
assert layout == "hsplit", f"Expected hsplit, got {layout}"

def read_state():
    msg = json.loads(line())
    while "Clipboard" in msg or "Notification" in msg:
        msg = json.loads(line())
    return msg.get("StateUpdate") or msg

# Apply master layout via IPC
s.sendall(b'{"ApplyLayout":{"name":"test","workspace":null}}\n')
st = read_state()
print(f"after apply master layout={st.get('layout')}", flush=True)
assert st.get("layout") == "master", f"Expected master, got {st.get('layout')}"

# Apply monocle layout (should work on ws0 even though config specifies ws1)
s.sendall(b'{"ApplyLayout":{"name":"monocle_ws1","workspace":null}}\n')
st = read_state()
print(f"after apply monocle layout={st.get('layout')}", flush=True)
assert st.get("layout") == "monocle", f"Expected monocle, got {st.get('layout')}"

print("LAYOUT_FILE_OK", flush=True)
s.close()
PY

stop_daemon
