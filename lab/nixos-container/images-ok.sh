#!/usr/bin/env bash
# Graphics protocol detection test: runs scan-graphics tests in container.
set -euo pipefail

CONTAINER="${CONTAINER:-dtui-lab}"

if [[ "$(sudo nixos-container status "$CONTAINER" 2>/dev/null || true)" != "up" ]]; then
  echo "error: ${CONTAINER} is not up — start it or run sync-into-container.sh first" >&2
  exit 1
fi

sudo nixos-container run "$CONTAINER" -- bash -lc '
set -euo pipefail
test -x /repo/lab/nixos-container/images-ok-inner.sh
chmod +x /repo/lab/nixos-container/images-ok-inner.sh
/repo/lab/nixos-container/images-ok-inner.sh
'
