#!/usr/bin/env bash
# Nested GUI scaffold test harness.
set -euo pipefail

CONTAINER="${CONTAINER:-dtui-lab}"

if [[ "$(sudo nixos-container status "$CONTAINER" 2>/dev/null || true)" != "up" ]]; then
  echo "error: ${CONTAINER} is not up — start it or run sync-into-container.sh first" >&2
  exit 1
fi

sudo nixos-container run "$CONTAINER" -- bash /repo/lab/nixos-container/gui-nest-ok-inner-wrapper.sh
