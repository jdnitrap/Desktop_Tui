#!/usr/bin/env bash
# LIVE app catalogue validation — not grep-only.
# Asserts: daemon launch → PATH binary runs → ps shows it → kill clean.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
TMPBUILD="/tmp/desktop-tui-apps-live"
BINARY="$TMPBUILD/target/debug/desktop-tui"
RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp}"
SOCKET_FILE="$RUNTIME_DIR/desktop-tui/socket"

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

echo "=== LIVE app catalogue validation ==="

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
if ! nix-shell -p rustc cargo pkg-config openssl --run 'cargo build' > /tmp/desktop-tui-apps-build.log 2>&1; then
  tail -40 /tmp/desktop-tui-apps-build.log || true
  fail "cargo build failed"
fi
test -x "$BINARY" || fail "binary missing"
pass "Build ok"

echo ""
echo "=== Start daemon ==="
pkill -f 'desktop-tui daemon' 2>/dev/null || true
sleep 0.3
rm -f "$SOCKET_FILE"
rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/desktop-tui"
"$BINARY" daemon >/tmp/desktop-tui-apps-daemon.log 2>&1 &
DAEMON_PID=$!
for _ in $(seq 1 50); do
  if [[ -S "$SOCKET_FILE" ]] && kill -0 "$DAEMON_PID" 2>/dev/null; then
    break
  fi
  sleep 0.05
done
kill -0 "$DAEMON_PID" 2>/dev/null || {
  cat /tmp/desktop-tui-apps-daemon.log || true
  fail "daemon exited early"
}
[[ -S "$SOCKET_FILE" ]] || fail "socket not created"
pass "Daemon up (pid $DAEMON_PID)"

echo ""
echo "=== Launch bash via app discovery ==="
LAUNCH_OUT=$("$BINARY" launch bash 2>&1) || fail "launch bash failed"
echo "$LAUNCH_OUT"
sleep 1
pass "Launch bash issued"

echo ""
echo "=== Verify bash in ps output ==="
# launch already printed the window list; also query ps synchronously (same as validate-daemon).
PS_OUT=$("$BINARY" ps 2>&1) || fail "ps failed: $PS_OUT"
echo "$PS_OUT"
echo "$PS_OUT" | grep -qi "bash" || fail "bash not found in ps output"
pass "bash is running and visible to ps"

echo ""
echo "=== Kill daemon cleanly ==="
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
pass "LIVE app discovery validation complete"
echo "============================================"
