# Plugin ABI (plugin-abi-v0)

External helpers (plugins) can be launched as subprocesses via `desktop-tui plugin-run`. This document describes the stable interface.

## Launching a Plugin

```bash
desktop-tui plugin-run [--timeout SECS] [--] <command> [args...]
```

The plugin subprocess receives these environment variables:

- `DTUI_BIN` — Absolute path to the desktop-tui binary
- `DTUI_SOCKET` — Path to the daemon socket (Unix domain socket)
- `DTUI_SESSION` — Current session name (or empty string)
- `DTUI_PLUGIN_ABI` — API version string (`"plugin-abi-v0"`)

## Plugin Capabilities

A plugin can call the `$DTUI_BIN` binary to interact with the daemon:

```bash
# Request daemon state
"$DTUI_BIN" state

# Send a control message
"$DTUI_BIN" msg '{"SwitchWorkspace":1}'
"$DTUI_BIN" msg '{"Launch":{"command":"bash","args":[],"workspace":1,"title":null}}'

# Get process list
"$DTUI_BIN" ps
```

stdin/stdout/stderr are inherited from the plugin subprocess, so plugins can:
- Read from terminal input
- Write output to the terminal
- Display interactive UI
- Call other commands

## Exit Status

The plugin process's exit code is returned to the caller. Optional `--timeout SECS` will forcibly kill the plugin after the specified seconds (exit code 124).

## Example

See `examples/dtui-plugin-host-demo.sh` for a minimal plugin that demonstrates the interface.
