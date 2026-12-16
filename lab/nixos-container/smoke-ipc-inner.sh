#!/usr/bin/env bash
# Runs inside dtui-lab as tester. Invoked by smoke-ipc.sh.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
rm -rf "${HOME}/.local/state/desktop-tui"

if [[ -f /tmp/dtui-lab-daemon.pid ]]; then
  kill "$(cat /tmp/dtui-lab-daemon.pid)" 2>/dev/null || true
  rm -f /tmp/dtui-lab-daemon.pid
fi

"$BIN" daemon >/tmp/dtui-lab-daemon.log 2>&1 &
echo $! >/tmp/dtui-lab-daemon.pid
sleep 0.8

echo "=== ps (empty) ==="
"$BIN" ps | tee /tmp/dtui-lab-ps1.txt
grep -q "No windows running" /tmp/dtui-lab-ps1.txt

echo "=== launch bash ==="
"$BIN" launch bash >/tmp/dtui-lab-launch.txt
"$BIN" ps | tee /tmp/dtui-lab-ps2.txt
grep -q bash /tmp/dtui-lab-ps2.txt

echo "=== workspace Key CONTROL=2 ==="
python3 - <<'PY'
import json, os, socket
path = os.environ["XDG_RUNTIME_DIR"] + "/desktop-tui/socket"
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.settimeout(5)
s.connect(path)

def line():
    buf = b""
    while b"\n" not in buf:
        chunk = s.recv(2_000_000)
        if not chunk:
            raise SystemExit("eof")
        buf += chunk
    return buf.split(b"\n", 1)[0]

assert b"Attached" in line()
# crossterm KeyModifiers::CONTROL.bits() == 2
s.sendall(b'{"Key":{"key_code":"2","modifiers":2,"kind":"Press"}}\n')
msg = json.loads(line())
assert msg["StateUpdate"]["active_workspace"] == 1, msg["StateUpdate"]["active_workspace"]
print("active_workspace=1 OK")
s.close()
PY

echo "=== kill ==="
"$BIN" kill >/tmp/dtui-lab-kill.txt 2>&1 || true
sleep 0.5
if [[ -f /tmp/dtui-lab-daemon.pid ]] && kill -0 "$(cat /tmp/dtui-lab-daemon.pid)" 2>/dev/null; then
  echo "WARN: kill left daemon; sending TERM"
  kill "$(cat /tmp/dtui-lab-daemon.pid)" 2>/dev/null || true
  sleep 0.3
fi
rm -f /tmp/dtui-lab-daemon.pid
echo "SMOKE_IPC_OK"
