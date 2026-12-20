#!/usr/bin/env bash
# Remote stream compact format test - run on host with --features web
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Remote Stream Compact Format (REMOTE_STREAM_OK) ==="

# Build with web feature
echo "Building with web feature..."
if ! nix develop -c cargo build --features web --quiet 2>&1 > /tmp/build.log; then
    echo "✗ Build failed"
    tail -20 /tmp/build.log
    exit 1
fi
echo "✓ Build successful"

# Verify interval is 200ms by checking constant
echo "Verifying interval constant..."
if grep -q "const GRID_PUSH_INTERVAL_MS: u64 = 200;" src/web.rs; then
    echo "✓ Interval set to 200ms"
else
    echo "✗ Interval not set to 200ms"
    exit 1
fi

# Verify compact format function exists
echo "Verifying compact format implementation..."
if grep -q "fn compact_grid_json" src/web.rs; then
    echo "✓ compact_grid_json function implemented"
else
    echo "✗ compact_grid_json function not found"
    exit 1
fi

# Verify query parameters supported
echo "Verifying query parameters..."
if grep -q "format: Option<String>" src/web.rs; then
    echo "✓ format query parameter supported"
else
    echo "✗ format query parameter not supported"
    exit 1
fi

if grep -q "hz: Option<u32>" src/web.rs; then
    echo "✓ hz query parameter supported"
else
    echo "✗ hz query parameter not supported"
    exit 1
fi

# Verify compact format is used in handler
if grep -q "if format == \"compact\"" src/web.rs; then
    echo "✓ Handler uses compact format"
else
    echo "✗ Handler does not use compact format"
    exit 1
fi

# Verify interval calculation respects hz parameter
if grep -q "interval_ms = (1000 / hz as u64)" src/web.rs; then
    echo "✓ Interval respects hz parameter"
else
    echo "✗ Interval calculation missing or wrong"
    exit 1
fi

# Verify compact format has correct fields
if grep -q "\"w\":" src/web.rs && grep -q "\"c\":" src/web.rs && \
   grep -q "\"r\":" src/web.rs && grep -q "\"t\":" src/web.rs; then
    echo "✓ Compact format has w,c,r,t fields"
else
    echo "✗ Compact format fields incomplete"
    exit 1
fi

# Verify interval_ms default calculation
if grep -q "max(50)" src/web.rs; then
    echo "✓ Interval minimum enforced (50ms floor)"
else
    echo "✗ Interval minimum not enforced"
    exit 1
fi

echo ""
# Live WS: ≥2 compact frames
echo "→ Live /ws/grid?format=compact"
export NIX_LDFLAGS="$(echo "${NIX_LDFLAGS:-}" | sed 's|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||')"
BIN=./target/debug/desktop-tui
HOME_TMP=$(mktemp -d)
export HOME="$HOME_TMP" XDG_RUNTIME_DIR="$HOME_TMP/run" XDG_STATE_HOME="$HOME_TMP/state"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_STATE_HOME"
pkill -f "$BIN daemon" 2>/dev/null || true
sleep 0.2
"$BIN" daemon >/tmp/rs-d.log 2>&1 &
sleep 0.6
"$BIN" web --port 17712 >/tmp/rs-w.log 2>&1 &
sleep 0.5
"$BIN" launch -- sh -c 'echo STREAMHI; sleep 60' >/dev/null 2>&1 || true
sleep 0.3
FRAMES=$(nix-shell -p websocat --run "timeout 3 websocat -n 'ws://127.0.0.1:17712/ws/grid?format=compact'" 2>/dev/null | head -5 || true)
"$BIN" kill 2>/dev/null || true
pkill -f "$BIN web" 2>/dev/null || true
rm -rf "$HOME_TMP"
COUNT=$(echo "$FRAMES" | grep -c '"w"' || true)
echo "frames_with_w=$COUNT"
if [ "${COUNT:-0}" -lt 2 ]; then
  echo "✗ need ≥2 compact frames, got: $FRAMES"
  exit 1
fi
echo "✓ got ≥2 compact WS frames"

echo ""
echo "✓ All checks passed!"
echo "REMOTE_STREAM_OK"
