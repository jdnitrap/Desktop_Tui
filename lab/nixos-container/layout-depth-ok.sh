#!/usr/bin/env bash
# Layout depth — unit tests + live apply with [[panes]]
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_DIR"

echo "Building desktop-tui..."
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo build -q --bin desktop-tui'

echo "Running layout unit tests..."
nix develop -c bash -c 'export NIX_LDFLAGS="$(echo "$NIX_LDFLAGS" | sed "s|-rpath /home/John/Sync Obsidian/github-projects/Desktop_Tui/outputs/out/lib||")"; cargo test -q layouts:: -- --test-threads=4'

test -f docs/example-layouts/dev.toml
grep -q '\[\[panes\]\]' docs/LAYOUTS.md

HOME_TMP=$(mktemp -d)
export HOME="$HOME_TMP"
export XDG_RUNTIME_DIR="$HOME_TMP/run"
export XDG_STATE_HOME="$HOME_TMP/state"
mkdir -p "$HOME/.config/desktop-tui/layouts" "$XDG_RUNTIME_DIR" "$XDG_STATE_HOME"

cat > "$HOME/.config/desktop-tui/layouts/depth-test.toml" <<'TOML'
layout = "vsplit"

[[panes]]
command = "bash"
title = "pane-a"

[[panes]]
command = "bash"
title = "pane-b"
TOML

cat > "$HOME/.config/desktop-tui/layouts/plain.toml" <<'TOML'
layout = "hsplit"
TOML

BIN="$REPO_DIR/target/debug/desktop-tui"
pkill -f "$BIN daemon" 2>/dev/null || true
sleep 0.2

"$BIN" daemon >/tmp/dtui-layout-depth-d.log 2>&1 &
DP=$!
sleep 0.8

"$BIN" layout apply depth-test
sleep 0.6

WIN_COUNT=$("$BIN" state | python3 -c "import json,sys; d=json.load(sys.stdin); ws=d['workspaces'][d['active_workspace']]; print(len(ws['windows']))")
LAYOUT=$("$BIN" state | python3 -c "import json,sys; d=json.load(sys.stdin); print(d['workspace_layouts'][d['active_workspace']])")
echo "windows=$WIN_COUNT layout=$LAYOUT"
if [ "$WIN_COUNT" -lt 2 ]; then
  echo "✗ expected >=2 windows, got $WIN_COUNT"
  cat /tmp/dtui-layout-depth-d.log | tail -40
  "$BIN" kill 2>/dev/null || true
  kill $DP 2>/dev/null || true
  exit 1
fi
if [ "$LAYOUT" != "vsplit" ]; then
  echo "✗ expected vsplit, got $LAYOUT"
  "$BIN" kill 2>/dev/null || true
  kill $DP 2>/dev/null || true
  exit 1
fi
echo "✓ depth-test: >=2 windows, vsplit"

"$BIN" layout apply plain
sleep 0.3
LAYOUT2=$("$BIN" state | python3 -c "import json,sys; d=json.load(sys.stdin); print(d['workspace_layouts'][d['active_workspace']])")
if [ "$LAYOUT2" != "hsplit" ]; then
  echo "✗ plain apply expected hsplit, got $LAYOUT2"
  "$BIN" kill 2>/dev/null || true
  exit 1
fi
echo "✓ plain layout still applies"

"$BIN" kill 2>/dev/null || true
kill $DP 2>/dev/null || true
wait $DP 2>/dev/null || true
rm -rf "$HOME_TMP"

echo "LAYOUT_DEPTH_OK"
