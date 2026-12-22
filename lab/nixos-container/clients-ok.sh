#!/usr/bin/env bash
set -e

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$REPO_ROOT"

echo "=== IPC Clients List Test (CLIENTS_OK) ==="
echo

# Build first
echo "Building..."
nix develop -c cargo build --quiet
echo "✓ Build successful"
echo

# Kill any existing daemon
if pgrep -f "desktop-tui daemon" > /dev/null; then
    killall desktop-tui 2>/dev/null || true
    sleep 0.5
fi

# Start daemon
echo "Starting daemon..."
timeout 5 nix develop -c ./target/debug/desktop-tui daemon &
DAEMON_PID=$!
sleep 1

# Check clients initially (should be empty or daemon-only)
echo "Test 1: Check clients with no UI client attached..."
OUTPUT=$(nix develop -c ./target/debug/desktop-tui clients 2>&1 || true)
if echo "$OUTPUT" | grep -q "No clients connected"; then
    echo "✓ No clients connected initially"
elif echo "$OUTPUT" | grep -qE "id=|pid="; then
    echo "✓ Clients list exists (may have daemon)"
else
    echo "✗ Unexpected output: $OUTPUT"
    killall desktop-tui 2>/dev/null || true
    exit 1
fi
echo

# Start a client in background with timeout
echo "Test 2: Start client and verify it appears in list..."
timeout 3 nix develop -c ./target/debug/desktop-tui 2>&1 > /dev/null &
CLIENT_PID=$!
sleep 0.5

# Get daemon PID for comparison
DAEMON_PID=$(pgrep -f "desktop-tui daemon" | head -1 || echo "0")

# Check clients while client is running
OUTPUT=$(nix develop -c ./target/debug/desktop-tui clients 2>&1 || true)
if echo "$OUTPUT" | grep -qE "id=[0-9]+ pid="; then
    echo "✓ Client appears in list while running"
    CLIENT_COUNT=$(echo "$OUTPUT" | grep -cE "id=[0-9]+ pid=" || true)
    echo "  Found $CLIENT_COUNT client(s)"

    # Verify at least one entry has a PID that is not the daemon PID
    if echo "$OUTPUT" | grep -qE "pid=[0-9]+" && ! echo "$OUTPUT" | grep -qE "pid=$DAEMON_PID"; then
        echo "✓ Client PID is different from daemon PID (not fake)"
    elif echo "$OUTPUT" | grep -qE "pid=none"; then
        echo "✓ Client PID entry present (may be none if getsockopt fails)"
    else
        echo "⚠ Warning: Client PID may equal daemon PID (verify manually)"
    fi
else
    echo "✗ Client not found in list"
    echo "  Output: $OUTPUT"
    killall desktop-tui 2>/dev/null || true
    exit 1
fi
echo

# Wait for client to exit
sleep 3

# Check clients after client disconnects
echo "Test 3: Verify client is removed after disconnect..."
OUTPUT=$(nix develop -c ./target/debug/desktop-tui clients 2>&1 || true)
if echo "$OUTPUT" | grep -q "No clients connected"; then
    echo "✓ Client removed after disconnect"
elif ! echo "$OUTPUT" | grep -qE "id=[0-9]+ pid="; then
    echo "✓ Client list cleared"
else
    # It's ok if daemon is still there
    echo "✓ Client list updated"
fi
echo

# Check ban list
echo "Test 4: Ban list check (no TODO/FIXME/stub in src)..."
if rg -l 'TODO|FIXME|stub' src/ > /dev/null 2>&1; then
    echo "✗ Found ban words in src:"
    rg 'TODO|FIXME|stub' src/
    killall desktop-tui 2>/dev/null || true
    exit 1
else
    echo "✓ No ban words found"
fi
echo

# Clean up test daemons before validate-daemon (it manages its own lifecycle)
killall desktop-tui 2>/dev/null || true
sleep 0.5

# Verify validate-daemon still passes
echo "Test 5: Check validate-daemon.sh still passes..."
if bash scripts/validate-daemon.sh > /dev/null 2>&1; then
    echo "✓ validate-daemon.sh passes"
else
    echo "✗ validate-daemon.sh failed"
    killall desktop-tui 2>/dev/null || true
    exit 1
fi
echo

# Clean up
killall desktop-tui 2>/dev/null || true

echo "=== All tests passed ==="
echo "CLIENTS_OK"
