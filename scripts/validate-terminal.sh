#!/usr/bin/env bash
# LOCKED live validation — do not replace with source greps.
# Asserts: daemon → launch ANSI markers → dump-grid colors → clean kill.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
TMPBUILD="/tmp/desktop-tui-terminal-live"
BINARY="$TMPBUILD/target/debug/desktop-tui"
RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp}"
SOCKET_FILE="$RUNTIME_DIR/desktop-tui/socket"
RED_FG=16711680   # 0xff0000
GREEN_FG=65280    # 0x00ff00

GREEN='\033[0;32m'
RED='\033[0;31m'
NC='\033[0m'
pass() { echo -e "${GREEN}PASS${NC}: $1"; }
fail() { echo -e "${RED}FAIL${NC}: $1"; exit 1; }

cleanup() {
  pkill -f 'desktop-tui daemon' 2>/dev/null || true
  rm -rf "$TMPBUILD"
}
trap cleanup EXIT

echo "=== Live ANSI / dump-grid validation (LOCKED) ==="

echo ""
echo "=== Ban list ==="
if rg -n 'TODO|FIXME|simplified|for later|Phase 2|could be|stub' "$PROJECT_ROOT/src/"; then
  fail "Ban list hits in src/"
fi
pass "Ban list clean"

echo ""
echo "=== Build ==="
rm -rf "$TMPBUILD"
mkdir -p "$TMPBUILD"
cp -a "$PROJECT_ROOT/src" "$PROJECT_ROOT/Cargo.toml" "$PROJECT_ROOT/Cargo.lock" "$TMPBUILD/"
cp -a "$PROJECT_ROOT/flake.nix" "$PROJECT_ROOT/flake.lock" "$TMPBUILD/" 2>/dev/null || true
cd "$TMPBUILD"
if ! nix-shell -p rustc cargo pkg-config openssl --run 'cargo build' > /tmp/desktop-tui-term-build.log 2>&1; then
  tail -40 /tmp/desktop-tui-term-build.log || true
  fail "cargo build failed"
fi
test -x "$BINARY" || fail "binary missing"
pass "Build ok"

echo ""
echo "=== Start daemon ==="
pkill -f 'desktop-tui daemon' 2>/dev/null || true
sleep 0.3
rm -f "$SOCKET_FILE"
# Fresh session so restore does not leave stale windows
rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
"$BINARY" daemon >/tmp/desktop-tui-term-daemon.log 2>&1 &
DAEMON_PID=$!
for _ in $(seq 1 50); do
  if [[ -S "$SOCKET_FILE" ]] && kill -0 "$DAEMON_PID" 2>/dev/null; then
    break
  fi
  sleep 0.05
done
kill -0 "$DAEMON_PID" 2>/dev/null || {
  cat /tmp/desktop-tui-term-daemon.log || true
  fail "daemon exited early"
}
[[ -S "$SOCKET_FILE" ]] || fail "socket not created"
pass "Daemon up (pid $DAEMON_PID)"

echo ""
echo "=== Launch ANSI markers ==="
# Stable argv (avoid shell-quoting hell on -c strings)
MARK_SCRIPT="/tmp/desktop-tui-ansi-mark.sh"
cat > "$MARK_SCRIPT" << 'EOF'
#!/bin/sh
printf '\033[31mRED_MARKER\033[0m\n'
printf '\033[1;32mGREEN_BOLD\033[0m\n'
sleep 60
EOF
chmod +x "$MARK_SCRIPT"
"$BINARY" launch "$MARK_SCRIPT" || fail "launch failed"
sleep 1.5
pass "Launch issued"

echo ""
echo "=== dump-grid assertions ==="
DUMP_FILE="/tmp/desktop-tui-dump-grid.jsonl"
if ! "$BINARY" dump-grid >"$DUMP_FILE" 2>/tmp/desktop-tui-dump-grid.err; then
  cat /tmp/desktop-tui-dump-grid.err || true
  fail "dump-grid failed"
fi
[[ -s "$DUMP_FILE" ]] || fail "dump-grid produced no output"
head -5 "$DUMP_FILE" || true
CELL_LINES=$(wc -l <"$DUMP_FILE")
echo "... ($CELL_LINES cell lines)"

for ch in R E D _ M A K; do
  rg -q "\"c\":\"$ch\"" "$DUMP_FILE" || fail "missing char '$ch' from RED_MARKER in dump-grid"
done
pass "RED_MARKER characters present"

rg -q "\"c\":\"R\",\"fg\":$RED_FG" "$DUMP_FILE" || {
  rg '"c":"R"' "$DUMP_FILE" | head -5 || true
  fail "no cell 'R' with fg=$RED_FG (0xff0000)"
}
pass "Red fg on R (fg=$RED_FG)"

rg -q "\"c\":\"G\",\"fg\":$GREEN_FG,\"bg\":[0-9]+,\"bold\":true" "$DUMP_FILE" || {
  rg '"c":"G"' "$DUMP_FILE" | head -5 || true
  fail "no cell 'G' with fg=$GREEN_FG and bold=true"
}
pass "Green bold on G (fg=$GREEN_FG bold=true)"

echo ""
echo "=== Kill daemon (no SIGKILL) ==="
"$BINARY" kill || fail "kill command failed"
for _ in $(seq 1 40); do
  kill -0 "$DAEMON_PID" 2>/dev/null || break
  sleep 0.05
done
if kill -0 "$DAEMON_PID" 2>/dev/null; then
  fail "daemon pid $DAEMON_PID still alive after kill (no SIGKILL allowed)"
fi
if pgrep -f 'desktop-tui daemon' >/dev/null; then
  fail "desktop-tui daemon still in process list"
fi
if [[ -e "$SOCKET_FILE" ]]; then
  fail "socket still exists: $SOCKET_FILE"
fi
pass "Daemon stopped cleanly"

echo ""
echo "============================================"
pass "LIVE ANSI dump-grid validation complete"
echo "============================================"
