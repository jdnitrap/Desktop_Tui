#!/usr/bin/env bash
# Multi-client attach test smoke inside dtui-lab.
set -euo pipefail

CONTAINER="${CONTAINER:-dtui-lab}"

if [[ "$(sudo nixos-container status "$CONTAINER" 2>/dev/null || true)" != "up" ]]; then
  echo "error: ${CONTAINER} is not up — start it or run sync-into-container.sh first" >&2
  exit 1
fi

sudo nixos-container run "$CONTAINER" -- bash -lc '
set -euo pipefail
install -d -o tester -g users /run/user/1000
test -x /repo/lab/nixos-container/multiclient-ok-inner.sh
chmod +x /repo/lab/nixos-container/multiclient-ok-inner.sh
sudo -u tester env XDG_RUNTIME_DIR=/run/user/1000 HOME=/home/tester \
  BIN=/repo/target/debug/desktop-tui \
  /repo/lab/nixos-container/multiclient-ok-inner.sh
'
