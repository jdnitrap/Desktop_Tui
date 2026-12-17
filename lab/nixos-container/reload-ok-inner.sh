#!/usr/bin/env bash
# RELOAD_OK — write print theme config, desktop-tui reload, Sync theme==print
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/1000}"
export HOME="${HOME:-/home/tester}"
STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
PIDFILE=/tmp/dtui-reload-daemon.pid
CFG_DIR="$HOME/.config/desktop-tui"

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
mkdir -p "$CFG_DIR"
cat > "$CFG_DIR/config.toml" << 'TOML'
theme = "print"
active_workspace = 0
TOML

sleep 0.3
"$BIN" daemon >/tmp/dtui-reload-daemon.log 2>&1 &
echo $! >"$PIDFILE"
sleep 1.2

OUT=$("$BIN" reload 2>&1 || true)
echo "reload_cli=$OUT"
echo "$OUT" | grep -q RELOAD_OK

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
s.sendall(b'"Sync"\n')
msg = json.loads(line())
while "Clipboard" in msg or "Notification" in msg:
    msg = json.loads(line())
st = msg.get("StateUpdate") or msg
theme = st.get("theme")
print(f"theme={theme}", flush=True)
assert theme == "print", theme
print("RELOAD_OK", flush=True)
s.close()
PY

stop_daemon
# restore night default for other tests
cat > "$CFG_DIR/config.toml" << 'TOML'
theme = "night"
active_workspace = 0
TOML
