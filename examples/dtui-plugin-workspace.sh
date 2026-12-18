#!/usr/bin/env bash
# Example plugin-abi-v0 helper: switch to workspace N (default 1) and launch bash there.
# Usage: dtui-plugin-workspace.sh [workspace_number]
set -euo pipefail

BIN="${DTUI_BIN:-desktop-tui}"
WS="${1:-1}"

if ! [[ "$WS" =~ ^[0-9]+$ ]]; then
  echo "Error: workspace must be a non-negative integer" >&2
  exit 1
fi

if ! "$BIN" ps &>/dev/null; then
  echo "Error: daemon not running" >&2
  exit 1
fi

# Send PluginHello if FIFO is provided
if [ -n "${DTUI_PLUGIN_HELLO_FIFO:-}" ]; then
  echo '{"PluginHello":{"abi":"plugin-abi-v0","name":"workspace"}}' > "$DTUI_PLUGIN_HELLO_FIFO"
fi

# Raw ClientMessage JSON via msg (Notify fallback if not JSON)
"$BIN" msg "{\"SwitchWorkspace\":${WS}}"

# Launch into that workspace (Launch.workspace is 0-based index)
"$BIN" msg "{\"Launch\":{\"command\":\"bash\",\"args\":[],\"workspace\":${WS},\"title\":null}}"

state_out=$("$BIN" state)
active_ws=$(echo "$state_out" | python3 -c 'import json,sys; print(json.load(sys.stdin)["active_workspace"])')
if [[ "$active_ws" != "$WS" ]]; then
  echo "Error: expected active_workspace=$WS, got $active_ws" >&2
  exit 1
fi

echo "✓ Switched to workspace $active_ws, bash launched"
