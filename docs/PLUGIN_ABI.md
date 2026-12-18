# Plugin ABI v0 — External Helper Contract

**Version:** `plugin-abi-v0`  
**Status:** Stable (helpers only; v1 may add PluginHello)  
**Transport:** Newline-delimited JSON over Unix socket

## Transport

- **Socket path:** `$XDG_RUNTIME_DIR/desktop-tui/socket` (or session-named: `$XDG_RUNTIME_DIR/desktop-tui/${DTUI_SESSION}.socket`)
- **Session:** Set `DTUI_SESSION` env var to use a named session; default is `default`
- **Framing:** Each message is a JSON object followed by a newline (`\n`)
- **First response:** After connecting, daemon immediately sends `Attached\n` as a JSON-encoded string

## Message Protocol

Helpers connect once and read/write JSON lines. No multiplexing; one message in flight at a time.

### Client → Daemon: `ClientMessage`

```json
{ "Key": { "key_code": "...", "modifiers": 0, "kind": "Press" } }
{ "Launch": { "command": "bash", "args": [], "workspace": null, "title": null } }
{ "Sync": null }
{ "FocusWindow": { "workspace_idx": 0, "window_idx": 0 } }
{ "SwitchWorkspace": 1 }
{ "Paste": { "text": "..." } }
{ "Notify": { "text": "..." } }
{ "Shutdown": null }
{ "Detach": null }
```

### Daemon → Client: `DaemonMessage`

```json
{ "StateUpdate": { "workspaces": [...], "active_workspace": 0, "theme": "night", ... } }
{ "Attached": null }
{ "PsResponse": [{ "workspace_idx": 0, "window_id": "...", "title": "bash", "focused": true }] }
{ "Error": "message" }
{ "Clipboard": { "text": "..." } }
{ "Notification": { "text": "..." } }
```

## Stable Operations for Helpers

Helpers may send these messages without worrying about future v0 breakage:

| Message | Purpose | Input | Response |
|---------|---------|-------|----------|
| `Sync` | Get full state snapshot | (none) | `StateUpdate` |
| `Launch` | Spawn window | command, args, workspace, title | (none) |
| `FocusWindow` | Switch workspace + focus window | workspace_idx, window_idx | (none) |
| `CloseWindow` | Close focused window (via Key) | emulate Alt+C (see Key format) | (none) |
| `SwitchWorkspace` | Switch workspace | workspace index (0–9) | (none) |
| `Broadcast` | Toggle broadcast mode | (none) | (none) |
| `ReloadConfig` | Reload config file | (none) | (none) |
| `ApplyLayout` | Apply named layout | name, workspace (optional) | (none) |
| `ToggleFloat` | Toggle floating for window | window_id | (none) |
| `GrowSplit` / `ShrinkSplit` | Resize split ratio | (none) | (none) |
| `QueryPs` | List windows | (none) | `PsResponse` |
| `Paste` | Paste text to focused PTY | text | (none) |
| `Shutdown` | Stop daemon | (none) | (none) |
| `Detach` | Close this connection | (none) | socket closes |

## Helper Rules

1. **One connection:** Establish once, reuse for multiple operations.
2. **Drain before next:** After sending `Sync` or any operation that may produce `Clipboard`/`Notification`, read messages until you see `StateUpdate` (or relevant response), then proceed.
3. **No blocking GUI:** Helpers must not freeze the daemon; keep operations fast (< 100ms).
4. **JSON encoding:** Use standard `serde_json` or equivalent; `null` for missing/bool fields.

## Stability Guarantee

Do **not** rely on:
- Private enum variants (variants not listed in this table)
- Ratatui internals or paint details
- Undocumented struct fields
- Exact timing or ordering (beyond "Attached then messages")

Variants not in the stable operations list may move or disappear in v0 patches without warning.

## HTTP vs Plugin ABI

The optional **web server** (`desktop-tui web`, feature `web`) is **not** part of the plugin ABI contract. HTTP endpoints are for browser/agent read-only inspection only; they offer no stability guarantee and may change without notice. Helpers and automation must use the socket protocol defined above.

## Future: v1

Future versions may add:

```json
{ "PluginHello": { "name": "my-helper", "version": "1.0" } }
```

**Not implemented now.** Helpers must not send this in v0.

## CLI Wrapper (Optional)

```bash
# Connect once and get state
desktop-tui state          # prints StateUpdate JSON to stdout

# Send raw message
desktop-tui msg <json>     # already exists

# Launch window
desktop-tui launch bash    # already exists

# List windows
desktop-tui ps             # already exists
```

Helpers may use these CLI wrappers instead of raw sockets for simple operations.
