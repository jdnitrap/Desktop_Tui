#!/usr/bin/env bash
# Live IPC test: SpawnGuiPlaceholder creates is_gui window; reap path compiles.
set -euo pipefail

BIN=/repo/target/debug/desktop-tui
test -x "$BIN"
"$BIN" kill >/dev/null 2>&1 || true
rm -rf "${HOME}/.local/state/desktop-tui"

"$BIN" daemon >"$HOME/dtui-gui-embed.log" 2>&1 &
sleep 1.0

# Use PID 1 (init) so /proc exists and reap will not remove it during the test
"$BIN" msg '{"SpawnGuiPlaceholder":{"title":"fake-gui","pid":1,"workspace":0}}'
sleep 0.5

"$BIN" state | python3 -c '
import json,sys
d=json.load(sys.stdin)
ws=d["workspaces"][d["active_workspace"]]["windows"]
assert ws, "expected a window"
gui=[w for w in ws if w.get("is_gui")]
assert gui, "expected is_gui window, got %r" % (ws,)
print("✓ SpawnGuiPlaceholder created is_gui window")
'

"$BIN" kill >/dev/null 2>&1 || true
sleep 0.3
echo "GUI_EMBED_OK"
