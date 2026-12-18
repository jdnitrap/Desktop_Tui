#!/usr/bin/env bash
# Labwc nested GUI spawn test harness.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

CONTAINER="${CONTAINER:-dtui-lab}"

echo "=== Host: Unit tests ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo test --bin desktop-tui labwc_command_line'

echo "✓ Host unit tests passed"

echo "=== Syncing binary to container ==="
./lab/nixos-container/sync-into-container.sh

if [[ "$(sudo nixos-container status "$CONTAINER" 2>/dev/null || true)" != "up" ]]; then
  echo "error: ${CONTAINER} is not up — start it or run sync-into-container.sh first" >&2
  exit 1
fi

echo "=== Container: validation ==="
sudo nixos-container run "$CONTAINER" -- bash /repo/lab/nixos-container/nest2-ok-inner-wrapper.sh
