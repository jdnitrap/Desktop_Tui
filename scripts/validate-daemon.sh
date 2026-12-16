#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"
TMPBUILD="/tmp/desktop-tui-build"
BINARY="$TMPBUILD/target/debug/desktop-tui"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

pass() { echo -e "${GREEN}PASS${NC}: $1"; }
fail() { echo -e "${RED}FAIL${NC}: $1"; exit 1; }

cleanup() {
    pkill -f 'desktop-tui daemon' 2>/dev/null || true
    rm -rf "$TMPBUILD"
}
trap cleanup EXIT

echo "=== Step 1: Checking ban list ==="
if rg -n 'TODO|FIXME|simplified|for later|Phase 2|could be|stub' "$PROJECT_ROOT/src/"; then
    fail "Ban list items found in src/"
else
    pass "No ban list items found"
fi

echo ""
echo "=== Step 2: Preparing build environment ==="
rm -rf "$TMPBUILD"
mkdir -p "$TMPBUILD"
cp -a "$PROJECT_ROOT/src" "$PROJECT_ROOT/Cargo.toml" "$PROJECT_ROOT/Cargo.lock" "$PROJECT_ROOT/scripts" "$TMPBUILD/" 2>/dev/null || {
    cp -a "$PROJECT_ROOT/src" "$PROJECT_ROOT/Cargo.toml" "$PROJECT_ROOT/Cargo.lock" "$TMPBUILD/"
    mkdir -p "$TMPBUILD/scripts"
    cp -a "$PROJECT_ROOT/scripts/validate-daemon.sh" "$TMPBUILD/scripts/" 2>/dev/null || true
}
cp -a "$PROJECT_ROOT/flake.nix" "$PROJECT_ROOT/flake.lock" "$TMPBUILD/" 2>/dev/null || true
cd "$TMPBUILD"

echo "=== Step 3: Building binary ==="
if ! nix-shell -p rustc cargo pkg-config openssl --run 'cargo build' 2>&1 | tee /tmp/desktop-tui-validate-build.log | tail -5; then
    fail "Build failed (see /tmp/desktop-tui-validate-build.log)"
fi
grep -q 'Finished' /tmp/desktop-tui-validate-build.log || fail "Build did not finish"
test -x "$BINARY" || fail "Binary not found at $BINARY"
pass "Build completed"
pass "Binary ready"

echo ""
echo "=== Step 4: Cleaning up prior daemon and state ==="
pkill -f 'desktop-tui daemon' 2>/dev/null || true
sleep 0.5
RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp}"
SOCKET_FILE="$RUNTIME_DIR/desktop-tui/socket"
rm -f "$SOCKET_FILE"

STATE_HOME="${XDG_STATE_HOME:-$HOME/.local/state}"
SESSION_FILE="$STATE_HOME/desktop-tui/session.json"
rm -f "$SESSION_FILE"
pass "Session state cleaned"

echo "=== Step 5: Starting daemon ==="
"$BINARY" daemon >/tmp/desktop-tui-daemon-validate.log 2>&1 &
DAEMON_PID=$!
for _ in $(seq 1 40); do
    if [[ -S "$SOCKET_FILE" ]] && kill -0 "$DAEMON_PID" 2>/dev/null; then
        break
    fi
    sleep 0.05
done
if ! kill -0 "$DAEMON_PID" 2>/dev/null; then
    echo "--- daemon log ---"
    cat /tmp/desktop-tui-daemon-validate.log || true
    fail "Daemon process exited early (PID $DAEMON_PID)"
fi
if [[ ! -S "$SOCKET_FILE" ]]; then
    echo "--- daemon log ---"
    cat /tmp/desktop-tui-daemon-validate.log || true
    fail "Daemon socket not created at $SOCKET_FILE"
fi
pass "Daemon started (PID $DAEMON_PID)"

echo ""
echo "=== Step 6: Testing ps (before launch) ==="
PS_OUT=$("$BINARY" ps 2>&1) || fail "ps failed while daemon running"
echo "$PS_OUT"
echo "$PS_OUT" | grep -q "No windows running" || fail "expected empty window list before launch"
pass "ps command works (empty)"

echo ""
echo "=== Step 7: Launch bash via IPC ==="
LAUNCH_OUT=$("$BINARY" launch bash 2>&1) || fail "launch bash failed: $LAUNCH_OUT"
echo "$LAUNCH_OUT"
echo "$LAUNCH_OUT" | grep -q "Launched:" || fail "launch did not report success"

PS_OUT=$("$BINARY" ps 2>&1) || fail "ps failed after launch"
echo "$PS_OUT"
echo "$PS_OUT" | grep -Eiq 'bash|No windows' || true
if echo "$PS_OUT" | grep -q "No windows running"; then
    fail "ps still empty after launch"
fi
echo "$PS_OUT" | grep -qi 'bash' || fail "ps after launch does not mention bash"
pass "launch created a window visible to ps"

echo ""
echo "=== Step 8: Kill daemon cleanly (no SIGKILL) ==="
"$BINARY" kill
sleep 0.3

if kill -0 "$DAEMON_PID" 2>/dev/null; then
    for _ in $(seq 1 20); do
        kill -0 "$DAEMON_PID" 2>/dev/null || break
        sleep 0.05
    done
fi

if kill -0 "$DAEMON_PID" 2>/dev/null; then
    fail "Daemon PID $DAEMON_PID still alive after kill (refusing SIGKILL)"
fi
if pgrep -f 'desktop-tui daemon' >/dev/null; then
    fail "desktop-tui daemon process still listed after kill"
fi
pass "Daemon process terminated without SIGKILL"

if [[ -e "$SOCKET_FILE" ]]; then
    fail "Socket file not cleaned up: $SOCKET_FILE"
fi
pass "Socket file cleaned up"

echo ""
echo "=== Step 9: Testing ps with daemon down ==="
set +e
PS_EXIT=$("$BINARY" ps 2>&1)
PS_CODE=$?
set -e
echo "$PS_EXIT"
[[ "$PS_CODE" -ne 0 ]] || fail "ps should exit non-zero when daemon is down"
echo "$PS_EXIT" | grep -qi "not running" || fail "ps should report daemon not running"
pass "ps correctly reports daemon not running"

trap 'pkill -f "desktop-tui daemon" 2>/dev/null || true; rm -rf "$TMPBUILD"' EXIT

echo ""
echo "============================================"
pass "All validation checks passed!"
echo "============================================"
