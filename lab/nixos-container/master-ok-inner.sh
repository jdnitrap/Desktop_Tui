#!/usr/bin/env bash
# MASTER_OK — cycle layout to master, assert StateUpdate.layout == "master"
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-master-daemon.pid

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

"$BIN" daemon >"$HOME/dtui-master-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

# Launch two bash windows (should start in vsplit)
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

# Initial sync to verify vsplit
assert b"Attached" in line()
s.sendall(b'"Sync"\n')
msg = json.loads(line())
if "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg
layout = st.get("layout")
print(f"initial layout={layout}", flush=True)
assert layout == "vsplit", f"Expected vsplit, got {layout}"

def read_state():
    msg = json.loads(line())
    while "Clipboard" in msg or "Notification" in msg:
        msg = json.loads(line())
    return msg.get("StateUpdate") or msg

# Alt+m: vsplit -> hsplit (Key replies with StateUpdate)
s.sendall(b'{"Key":{"key_code":"m","modifiers":4,"kind":"Press"}}\n')
st = read_state()
print(f"after 1 cycle layout={st.get('layout')}", flush=True)
assert st.get("layout") == "hsplit", st.get("layout")

# Alt+m: hsplit -> monocle
s.sendall(b'{"Key":{"key_code":"m","modifiers":4,"kind":"Press"}}\n')
st = read_state()
layout = st.get("layout")
print(f"after 2 cycles: layout={layout}", flush=True)
assert layout == "monocle", f"Expected monocle, got {layout}"

# Alt+m: monocle -> master
s.sendall(b'{"Key":{"key_code":"m","modifiers":4,"kind":"Press"}}\n')
st = read_state()
layout = st.get("layout")
print(f"after 3 cycles: layout={layout}", flush=True)
assert layout == "master", f"Expected master, got {layout}"

print("MASTER_OK", flush=True)
s.close()
PY

stop_daemon

