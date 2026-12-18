#!/usr/bin/env bash
set -euo pipefail

echo "abi=$DTUI_PLUGIN_ABI socket=$DTUI_SOCKET"

# Send PluginHello if FIFO is provided
if [ -n "${DTUI_PLUGIN_HELLO_FIFO:-}" ]; then
  echo '{"PluginHello":{"abi":"plugin-abi-v0","name":"host-demo"}}' > "$DTUI_PLUGIN_HELLO_FIFO"
fi

"$DTUI_BIN" msg '{"SwitchWorkspace":2}'
"$DTUI_BIN" msg '{"Launch":{"command":"bash","args":[],"workspace":2,"title":null}}'
sleep 0.2
"$DTUI_BIN" state | python3 -c 'import json,sys; d=json.load(sys.stdin); assert d["active_workspace"]==2'

echo PLUGIN_HOST_DEMO_OK
