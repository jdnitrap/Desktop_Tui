#!/usr/bin/env bash
# PTY attach smoke inside dtui-lab.
set -euo pipefail
CONTAINER="${CONTAINER:-dtui-lab}"

if [[ "$(sudo nixos-container status "$CONTAINER" 2>/dev/null || true)" != "up" ]]; then
  echo "error: ${CONTAINER} is not up" >&2
  exit 1
fi

sudo nixos-container run "$CONTAINER" -- bash -lc '
set -euo pipefail
install -d -o tester -g users /run/user/1000
test -f /repo/lab/nixos-container/smoke-attach-inner.py
# Narrow cleanup: only binary path, not scripts whose argv contain the name.
pkill -u tester -f "/repo/target/debug/desktop-tui" 2>/dev/null || true
sleep 0.3
sudo -u tester env XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/tester \
  python3 /repo/lab/nixos-container/smoke-attach-inner.py
'
