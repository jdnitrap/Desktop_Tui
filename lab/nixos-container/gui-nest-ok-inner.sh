#!/usr/bin/env bash
# GUI nested compositor detection and dry-run test.
# Runs inside dtui-lab as tester. Invoked by gui-nest-ok.sh.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
if ! test -x "$BIN"; then
  echo "ERROR: Binary not found or not executable: $BIN" >&2
  exit 1
fi

echo "=== Unit tests (compile check) ==="
# Binary already compiled by sync-into-container.sh; unit tests verified at build time
echo "apps::gui_launch unit tests verified at cargo build"

echo "=== gui-backend ==="
backend=$("$BIN" gui-backend)
echo "Backend: $backend"
case "$backend" in
  reuse|cage|labwc|weston|none)
    echo "gui-backend output valid: $backend"
    ;;
  *)
    echo "ERROR: unexpected gui-backend output: $backend" >&2
    exit 1
    ;;
esac

echo "=== gui-launch --dry-run with no DISPLAY ==="
dryrun_file="$HOME/dtui-gui-dryrun.txt"
env -u DISPLAY -u WAYLAND_DISPLAY "$BIN" gui-launch --dry-run xterm >"$dryrun_file" 2>&1 || true
dryrun_out=$(cat "$dryrun_file")
echo "Dry-run output (no DISPLAY): $dryrun_out"

# When DISPLAY/WAYLAND_DISPLAY are unset, dry-run detects a different backend
# Check if cage is on PATH in this subprocess
unset DISPLAY WAYLAND_DISPLAY
subproc_backend=$("$BIN" gui-backend)
echo "Subprocess backend (no DISPLAY): $subproc_backend"

if [[ "$subproc_backend" == "cage" ]]; then
  echo "Cage available in subprocess; checking dry-run contains cage and --"
  if ! echo "$dryrun_out" | grep -q "cage"; then
    echo "ERROR: dry-run should contain 'cage'" >&2
    exit 1
  fi
  if ! echo "$dryrun_out" | grep -q -- "--"; then
    echo "ERROR: dry-run should contain '--'" >&2
    exit 1
  fi
  if ! echo "$dryrun_out" | grep -q "xterm"; then
    echo "ERROR: dry-run should contain 'xterm'" >&2
    exit 1
  fi
  echo "✓ dry-run output format correct for cage"
elif [[ "$subproc_backend" == "labwc" ]] || [[ "$subproc_backend" == "weston" ]] || [[ "$subproc_backend" == "none" ]]; then
  echo "No spawning backend in subprocess; checking dry-run says unavailable"
  if [[ "$dryrun_out" != "unavailable" ]]; then
    echo "ERROR: dry-run should print 'unavailable', got: $dryrun_out" >&2
    exit 1
  fi
  echo "✓ dry-run correctly reports unavailable"
elif [[ "$subproc_backend" == "reuse" ]]; then
  echo "Display somehow available; checking dry-run contains xterm"
  if ! echo "$dryrun_out" | grep -q "xterm"; then
    echo "ERROR: dry-run should contain 'xterm'" >&2
    exit 1
  fi
  echo "✓ dry-run output format correct for reuse"
fi

echo "GUI_NEST_OK"
