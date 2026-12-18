#!/usr/bin/env bash
# Host-side smoke test for GUI embed functionality.
set -euo pipefail

cd "$(dirname "${0}")/../.."

BIN="./target/debug/desktop-tui"

echo "=== Building ==="
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build --bin desktop-tui' 

echo "=== Running tests ==="
bash lab/nixos-container/gui-embed-ok-inner.sh "$BIN"
