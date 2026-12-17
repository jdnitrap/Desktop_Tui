#!/usr/bin/env bash
# Sync host Desktop_TUI build into nixos-container dtui-lab.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
HOST_REPO="${HOST_REPO:-$ROOT_DIR}"
CONTAINER="${CONTAINER:-dtui-lab}"
DEST_ROOT="/var/lib/nixos-containers/${CONTAINER}"
DEST="${DEST_ROOT}/opt/Desktop_Tui"

if [[ ! -d "$DEST_ROOT" ]]; then
  echo "error: container root missing: $DEST_ROOT" >&2
  echo "create with: sudo nixos-container create ${CONTAINER} --config-file lab/nixos-container/configuration.nix" >&2
  exit 1
fi

if [[ ! -x "$HOST_REPO/target/debug/desktop-tui" ]]; then
  echo "error: missing $HOST_REPO/target/debug/desktop-tui — run cargo build first" >&2
  exit 1
fi

status="$(sudo nixos-container status "$CONTAINER" 2>/dev/null || true)"
if [[ "$status" != "up" ]]; then
  echo "starting ${CONTAINER}..."
  sudo nixos-container start "$CONTAINER"
  sleep 2
fi

sudo mkdir -p "$DEST/target/debug" "$DEST/scripts" "$DEST/src" "$DEST/lab/nixos-container" "$DEST/examples" "$DEST/docs"
sudo rsync -a "$HOST_REPO/target/debug/desktop-tui" "$DEST/target/debug/"
sudo rsync -a "$HOST_REPO/scripts/" "$DEST/scripts/"
sudo rsync -a "$HOST_REPO/src/" "$DEST/src/"
sudo rsync -a \
  "$HOST_REPO/Cargo.toml" \
  "$HOST_REPO/Cargo.lock" \
  "$HOST_REPO/flake.nix" \
  "$HOST_REPO/flake.lock" \
  "$HOST_REPO/README.md" \
  "$DEST/"
sudo rsync -a "$HOST_REPO/lab/nixos-container/" "$DEST/lab/nixos-container/"
if [[ -d "$HOST_REPO/examples" ]]; then
  sudo rsync -a "$HOST_REPO/examples/" "$DEST/examples/"
fi
if [[ -d "$HOST_REPO/docs" ]]; then
  sudo rsync -a "$HOST_REPO/docs/" "$DEST/docs/"
fi

sudo nixos-container run "$CONTAINER" -- bash -lc '
  mkdir -p /opt/Desktop_Tui
  ln -sfn /opt/Desktop_Tui /repo
  ln -sfn /opt/Desktop_Tui /home/tester/Desktop_Tui
  chown -h tester:users /home/tester/Desktop_Tui 2>/dev/null || true
  install -d -o tester -g users /run/user/1000
  test -x /repo/target/debug/desktop-tui
'

echo "synced host → ${CONTAINER}:/opt/Desktop_Tui (/repo)"
