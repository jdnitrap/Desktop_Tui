# Plugin ABI (plugin-abi-v0)

External helpers (plugins) can be launched as subprocesses via `desktop-tui plugin-run`. This document describes the stable interface.

## Launching a Plugin

```bash
desktop-tui plugin-run [--timeout SECS] [--no-hello] [--] <command> [args...]
```

The plugin subprocess receives these environment variables:

- `DTUI_BIN` — Absolute path to the desktop-tui binary
- `DTUI_SOCKET` — Path to the daemon socket (Unix domain socket)
- `DTUI_SESSION` — Current session name (or empty string)
- `DTUI_PLUGIN_ABI` — API version string (`"plugin-abi-v0"`)
- `DTUI_PLUGIN_HELLO_FIFO` — (Optional, if `--no-hello` not set) Path to a FIFO for the PluginHello handshake

## PluginHello Handshake

By default, `plugin-run` establishes a handshake with the plugin to verify ABI compatibility before the plugin performs work:

1. Host creates a FIFO and passes its path via `DTUI_PLUGIN_HELLO_FIFO`.
2. Plugin **must** write a JSON message as its first action (before other output/commands):
   ```json
   {"PluginHello":{"abi":"plugin-abi-v0","name":"<helper-name>"}}
   ```
3. Host reads the FIFO with a 2-second timeout. If valid, continues. If timeout, invalid JSON, or wrong ABI, the host exits with code **71** and kills the plugin.
4. Host cleans up the FIFO regardless of outcome.

To skip the handshake (e.g., for legacy helpers), use `--no-hello`:

```bash
desktop-tui plugin-run --no-hello -- <command> [args...]
```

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

---

# Dynamic Plugin Loading (plugin-abi-v0 cdylib)

Plugins can also be loaded as shared libraries (`.so` files) at runtime.

## C API

Exported symbol (Rust `extern "C"`):

```c
const char *dtui_plugin_hello(void)
```

**Returns:** a pointer to a static UTF-8 string in the format:
```
plugin-abi-v0:<name>
```

Example: `plugin-abi-v0:hello`

## Loading

CLI: `desktop-tui plugin-load <path.so>`

- Loads the `.so` file using `libloading`
- Calls `dtui_plugin_hello()`
- Verifies returned string starts with `plugin-abi-v0:`
- Prints the entire returned string
- Exits 0 on success, non-zero on failure (missing symbol, bad path, invalid ABI)

## Example

Build a cdylib that exports this symbol. See `examples/dtui_plugin_hello/`.

## Dynamic WASM (`--features wasm-plugins`)

`desktop-tui plugin-load-wasm <file.wasm>` loads a module exporting:

- `memory`
- `dtui_plugin_hello() -> i32` pointer into memory
- `dtui_plugin_hello_len() -> i32`

Host reads UTF-8 and prints it (expect `plugin-abi-v0:…` prefix).
