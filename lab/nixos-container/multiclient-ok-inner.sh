#!/usr/bin/env bash
# Multi-client attach test inside dtui-lab. Verifies two clients can attach and sync.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export BIN
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
export HOME="${HOME:-/home/tester}"
PIDFILE="$HOME/dtui-multiclient-daemon.pid"

"$BIN" kill >/dev/null 2>&1 || true
if [[ -f "$PIDFILE" ]]; then
  kill "$(cat "$PIDFILE")" 2>/dev/null || true
  rm -f "$PIDFILE"
fi
rm -rf "${HOME}/.local/state/desktop-tui"
rm -f "${XDG_RUNTIME_DIR}/desktop-tui/socket"
sleep 0.3

echo "=== Starting daemon ==="
"$BIN" daemon >"$HOME/dtui-multiclient-daemon.log" 2>&1 &
echo $! >"$PIDFILE"
sleep 1.0

echo "=== Testing multi-client attach ==="
python3 - <<'PY'
import json
import os
import socket
import time

XDG = os.environ.get("XDG_RUNTIME_DIR", "/run/user/1000")
BIN = os.environ.get("BIN", "/repo/target/debug/desktop-tui")
path = os.path.join(XDG, "desktop-tui", "socket")

def read_line(s):
    buf = b""
    while b"\n" not in buf:
        chunk = s.recv(2_000_000)
        if not chunk:
            raise SystemExit("eof")
        buf += chunk
    return buf.split(b"\n", 1)[0].decode("utf-8")

def read_state(s):
    while True:
        data = json.loads(read_line(s))
        if "StateUpdate" in data:
            return data["StateUpdate"]
        if "Clipboard" in data or "Notification" in data:
            continue
        raise SystemExit(f"unexpected: {data!r}")

print("Creating client A...")
client_a = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
client_a.settimeout(8)
client_a.connect(path)
assert "Attached" in read_line(client_a)
print("Client A: Attached OK")

print("Creating client B...")
client_b = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
client_b.settimeout(8)
client_b.connect(path)
assert "Attached" in read_line(client_b)
print("Client B: Attached OK")

print("Client A sends Sync...")
client_a.sendall(b'"Sync"\n')
read_state(client_a)
print("Client A: StateUpdate OK")

print("Client B sends Sync...")
client_b.sendall(b'"Sync"\n')
read_state(client_b)
print("Client B: StateUpdate OK")

print("Launching bash...")
assert os.system(f"{BIN} launch bash >/dev/null 2>&1") == 0
time.sleep(0.5)

print("Client A syncs after launch...")
client_a.sendall(b'"Sync"\n')
state = read_state(client_a)
win_count_a = sum(len(ws["windows"]) for ws in state["workspaces"])
assert win_count_a >= 1, win_count_a
print(f"Client A: sees {win_count_a} window(s) OK")

print("Client B syncs after launch...")
client_b.sendall(b'"Sync"\n')
state = read_state(client_b)
win_count_b = sum(len(ws["windows"]) for ws in state["workspaces"])
assert win_count_b >= 1, win_count_b
print(f"Client B: sees {win_count_b} window(s) OK")

print("Closing client A...")
client_a.sendall(b'"Detach"\n')
client_a.close()
time.sleep(0.3)

print("Client B syncs after client A detach...")
client_b.sendall(b'"Sync"\n')
read_state(client_b)
print("Client B: still works after client A detach OK")
client_b.close()
PY

echo "=== kill ==="
"$BIN" kill >"$HOME/dtui-multiclient-kill.txt" 2>&1 || true
sleep 0.5
if [[ -f "$PIDFILE" ]] && kill -0 "$(cat "$PIDFILE")" 2>/dev/null; then
  kill "$(cat "$PIDFILE")" 2>/dev/null || true
fi
rm -f "$PIDFILE"
echo "MULTICLIENT_OK"
