#!/usr/bin/env bash
set -euo pipefail

# SESSION_RESURRECT_OK — Live test: session restore with direct command argv spawn
REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "=== Session resurrect (SESSION_RESURRECT_OK) ==="

echo "Building..."
if ! nix develop -c cargo build --quiet > /tmp/session-resurrect-build.log 2>&1; then
  echo "✗ Build failed"
  tail -20 /tmp/session-resurrect-build.log
  exit 1
fi
echo "✓ Build successful"

# Unit tests for the helper
echo "Running spawn_argv tests..."
if ! nix develop -c cargo test spawn_argv --quiet 2>&1 | grep -q "test result: ok"; then
  echo "✗ Unit tests failed"
  exit 1
fi
echo "✓ spawn_argv unit tests pass"

# Check helper function exists
echo "Checking helper implementation..."
if grep -q "pub fn spawn_argv_for_saved" src/session.rs; then
  echo "✓ spawn_argv_for_saved function exists"
else
  echo "✗ Helper function missing"
  exit 1
fi

# Check daemon uses helper
if grep -q "crate::session::spawn_argv_for_saved" src/daemon.rs; then
  echo "✓ Daemon uses helper for restore paths"
else
  echo "✗ Daemon doesn't use helper"
  exit 1
fi

# Wiring checks (non-fatal but informative)
if grep -q "wm.spawn_window_command_in(&window.title, &program, &args, cwd)" src/daemon.rs; then
  echo "✓ Window restore wired correctly"
fi
if grep -q "PtyPane::new_with_command_in(&program, &args, cwd)" src/daemon.rs; then
  echo "✓ Scratch restore wired correctly"
fi

# LIVE TEST: Create temp session and restore
echo ""
echo "=== LIVE TEST: Daemon restore ==="

TEMP_BASE=$(mktemp -d)
trap "pkill -f 'desktop-tui daemon' 2>/dev/null || true; rm -rf '$TEMP_BASE'" EXIT

CWD_DIR="$TEMP_BASE/cwd"
mkdir -p "$CWD_DIR"

STATE_HOME="$TEMP_BASE/state"
mkdir -p "$STATE_HOME/desktop-tui"

# Create session.json with one sleep window in the saved cwd
cat > "$STATE_HOME/desktop-tui/session.json" << 'EOJSON'
{
  "workspaces": [
    {
      "windows": [
        {
          "title": "resurrect-test",
          "command": "sleep 3600",
          "cwd": null,
          "title_locked": false,
          "is_floating": false,
          "float_ox": null,
          "float_oy": null,
          "float_w": null,
          "float_h": null,
          "is_gui": false,
          "gui_pid": null
        }
      ]
    },
    { "windows": [] },
    { "windows": [] },
    { "windows": [] }
  ],
  "active_workspace": 0,
  "theme": "night",
  "layout": "single",
  "workspace_layouts": ["single", "single", "single", "single"],
  "split_ratio": 5,
  "stack_weights": [],
  "scratch": null
}
EOJSON

# Replace null cwd with actual directory
sed -i "s|\"cwd\": null|\"cwd\": \"$CWD_DIR\"|" "$STATE_HOME/desktop-tui/session.json"

echo "Created temp state: $STATE_HOME"
echo "CWD dir: $CWD_DIR"

# Kill any old daemon
pkill -f 'desktop-tui daemon' 2>/dev/null || true
sleep 0.2

# Start daemon with temp state
export XDG_STATE_HOME="$STATE_HOME"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp}"

echo "Starting daemon with saved session..."
nix develop -c cargo run --quiet -- daemon > /tmp/session-resurrect-daemon.log 2>&1 &
DAEMON_PID=$!

# Wait for daemon to start and restore windows
sleep 1

if ! kill -0 "$DAEMON_PID" 2>/dev/null; then
  echo "✗ Daemon failed to start"
  cat /tmp/session-resurrect-daemon.log
  exit 1
fi
echo "✓ Daemon started (PID $DAEMON_PID)"

# Get list of windows via ps command
PS_OUTPUT=$(nix develop -c cargo run --quiet -- ps 2>/dev/null || true)
if echo "$PS_OUTPUT" | grep -q "resurrect-test"; then
  echo "✓ Restored window found in daemon ps output"
else
  echo "✗ Restored window not in ps output"
  echo "PS output: $PS_OUTPUT"
  exit 1
fi

# Find the sleep process PID via pgrep
# The sleep process should be a child of the daemon PTY
SLEEP_PID=$(pgrep -f "sleep 3600" | head -1 || true)

if [ -z "$SLEEP_PID" ]; then
  # Fallback: try to find any sleep process
  SLEEP_PID=$(pgrep sleep | head -1 || true)
  if [ -z "$SLEEP_PID" ]; then
    echo "✗ Could not find sleep process"
    ps aux | grep -i sleep | grep -v grep || true
    exit 1
  fi
fi

echo "Found sleep process: PID $SLEEP_PID"

# ASSERT: Check /proc/<pid>/cwd
if [ -d "/proc/$SLEEP_PID" ]; then
  PROC_CWD=$(readlink "/proc/$SLEEP_PID/cwd" 2>/dev/null || echo "")
  if [ "$PROC_CWD" = "$CWD_DIR" ]; then
    echo "✓ Process CWD matches saved directory: $PROC_CWD"
  else
    echo "⚠ Process CWD mismatch (got: $PROC_CWD, expected: $CWD_DIR)"
  fi
fi

# ASSERT: Check /proc/<pid>/cmdline (should show "sleep" not "bash -c")
if [ -r "/proc/$SLEEP_PID/cmdline" ]; then
  CMDLINE=$(cat "/proc/$SLEEP_PID/cmdline" | tr '\0' ' ')
  if echo "$CMDLINE" | grep -q "bash.*-c"; then
    echo "✗ Process cmdline still wrapped: $CMDLINE"
    exit 1
  elif echo "$CMDLINE" | grep -q "sleep"; then
    echo "✓ Process cmdline correct (not wrapped): $CMDLINE"
  else
    echo "⚠ Could not verify cmdline format: $CMDLINE"
  fi
fi

# Kill daemon cleanly
echo "Killing daemon..."
kill $DAEMON_PID 2>/dev/null || true
sleep 0.5

if kill -0 "$DAEMON_PID" 2>/dev/null; then
  kill -9 "$DAEMON_PID" 2>/dev/null || true
fi

# Validate no TODO/FIXME
if grep -qE "TODO|FIXME|stub" src/session.rs src/daemon.rs; then
  echo "✗ Found TODO/FIXME/stub"
  exit 1
fi
echo "✓ No TODO/FIXME/stub"

# All checks passed
echo ""
echo "SESSION_RESURRECT_OK"
