#!/usr/bin/env bash
# Labwc nested GUI spawn test — inside dtui-lab container.
# Unit tests run on host; this validates gui-backend and dry-run code path.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
if ! test -x "$BIN"; then
  echo "ERROR: Binary not found or not executable: $BIN" >&2
  exit 1
fi

echo "=== gui-backend ==="
backend=$("$BIN" gui-backend)
echo "Backend: $backend"
case "$backend" in
  reuse|cage|labwc|weston|none)
    echo "✓ gui-backend output valid: $backend"
    ;;
  *)
    echo "ERROR: unexpected gui-backend output: $backend" >&2
    exit 1
    ;;
esac

echo "=== gui-launch --dry-run with no DISPLAY ==="
dryrun_file="$HOME/dtui-labwc-dryrun.txt"
env -u DISPLAY -u WAYLAND_DISPLAY "$BIN" gui-launch --dry-run xterm >"$dryrun_file" 2>&1 || true
dryrun_out=$(cat "$dryrun_file")
echo "Dry-run output (no DISPLAY): $dryrun_out"

# Determine what backend is available in subprocess with no DISPLAY
unset DISPLAY WAYLAND_DISPLAY
subproc_backend=$("$BIN" gui-backend)
echo "Subprocess backend (no DISPLAY): $subproc_backend"

if [[ "$subproc_backend" == "cage" ]]; then
  echo "Cage available; dry-run should contain cage"
  if ! echo "$dryrun_out" | grep -q "cage"; then
    echo "ERROR: dry-run should contain 'cage'" >&2
    exit 1
  fi
  echo "✓ dry-run correct for cage backend"
elif [[ "$subproc_backend" == "labwc" ]]; then
  echo "Labwc available; dry-run should contain labwc and -s"
  if ! echo "$dryrun_out" | grep -q "labwc"; then
    echo "ERROR: dry-run should contain 'labwc', got: $dryrun_out" >&2
    exit 1
  fi
  if ! echo "$dryrun_out" | grep -q -- "-s"; then
    echo "ERROR: dry-run should contain '-s', got: $dryrun_out" >&2
    exit 1
  fi
  if ! echo "$dryrun_out" | grep -q "exec"; then
    echo "ERROR: dry-run should contain 'exec', got: $dryrun_out" >&2
    exit 1
  fi
  echo "✓ dry-run correct for labwc backend"
elif [[ "$subproc_backend" == "weston" ]] || [[ "$subproc_backend" == "none" ]]; then
  echo "No spawning backend in subprocess; dry-run should say unavailable"
  if [[ "$dryrun_out" != "unavailable" ]]; then
    echo "ERROR: dry-run should print 'unavailable', got: $dryrun_out" >&2
    exit 1
  fi
  echo "✓ dry-run correctly reports unavailable"
elif [[ "$subproc_backend" == "reuse" ]]; then
  echo "Display somehow still available; checking dry-run output"
  if ! echo "$dryrun_out" | grep -q "xterm"; then
    echo "ERROR: dry-run should contain 'xterm', got: $dryrun_out" >&2
    exit 1
  fi
  echo "✓ dry-run correct for reuse backend"
fi

echo "NEST2_OK"
