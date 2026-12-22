# Desktop TUI — TTY Desktop Shell

A full desktop environment that lives in the terminal: status bar, launcher, workspaces, and native PTY shell integration. Designed for **NixOS** but works on any Linux distribution with Rust and the required dependencies.

> **0.2.0** — See [CHANGELOG](CHANGELOG.md) for release notes.

**Features:**
- **Daemon + client architecture** — Apps keep running when you detach; attach from multiple terminals
- **Tiling window manager** — Automatic layout splits; full keyboard + mouse control
- **Window titles** — Every window displays a title bar with focus indicator and window controls
- **Mouse support** — Click to focus, dock/launcher interaction, scroll in apps
- **Multi-workspace** — Four independent workspaces with quick switching
- **Copy mode** — Vi-style scrollback browsing with search and selection
- **App launcher** — Discover and run apps from `$PATH`, Flatpak, nixpkgs, or custom declarations
- **Window rules** — Pin apps to workspaces, override titles
- **Clipboard integration** — OSC 52 clipboard sync to host terminal, clipboard history
- **Full ANSI support** — Proper terminal emulation for btop, vim, yazi, tmux, etc.
- **Themes** — Night (default) and Print modes from Ember Atelier palette; toggle at runtime

## Install

### Via Nix Flake

Add `desktop-tui` to your flake inputs:

```nix
{
  description = "My system configuration";
  
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    desktop-tui.url = "github:your-org/desktop-tui";
  };

  outputs = { self, nixpkgs, desktop-tui }:
    {
      nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          desktop-tui.nixosModules.default
          ({ config, pkgs, ... }: {
            programs.desktop-tui.enable = true;
          })
        ];
      };
    };
}
```

Then rebuild:

```bash
sudo nixos-rebuild switch --flake .#myhost
```

### Via Home Manager

If using Home Manager as a module:

```nix
imports = [ inputs.desktop-tui.homeManagerModules.default ];

programs.desktop-tui = {
  enable = true;
  daemon.enable = true;  # Optional: auto-start daemon
};
```

Then rebuild your Home Manager configuration:

```bash
home-manager switch
```

### Via Nix Profile (Standalone)

For imperative installation without system rebuild:

```bash
nix profile install github:your-org/desktop-tui
desktop-tui
```

### Without Nix

If you have Rust installed directly:

```bash
git clone https://github.com/your-org/desktop-tui
cd desktop-tui
cargo build --release
./target/release/desktop-tui
```

## Quick Start

### With Nix (Recommended)

```bash
nix develop
cargo run
```

Or directly:

```bash
nix develop -c cargo build
nix develop -c cargo run
```


### On NixOS

```bash
nix develop
cargo run
```

**SystemInfo panel** (`Ctrl+Space` then click status bar or mouse): view recent NixOS generations (↑↓ to select), copy rebuild command via OSC52 (`c` or `Enter`). The panel displays the command only — it does **not** run privileged `nixos-rebuild switch` by default (`rebuild_privileged = false`; SystemInfo **P** + y/n → `pkexec sh -c "$(rebuild cmd)"` when enabled; set `DTUI_REBUILD_DRY_RUN=1` for `pkexec true` only; the real run logs to `$XDG_STATE_HOME/desktop-tui/rebuild.log` and toasts start + exit status). To rebuild, copy the command and run it manually in a terminal with appropriate privileges.

**Daemon mode** (auto-restart with systemd): edit `programs.desktop-tui.daemon.enable = true` in your NixOS config to auto-start the daemon; then `nix develop -c cargo run` or `desktop-tui attach` to connect.

### With Rust Installed

```bash
cargo build
cargo run
```

## Architecture

Desktop_TUI uses a **daemon + thin client** architecture (tmux-like):

- **Daemon** (`desktop-tui daemon`) owns all workspaces, windows, and PTY processes. Apps continue running even if the client detaches.
- **Client** (`desktop-tui` or `desktop-tui attach`) is the UI that connects to the daemon via a Unix domain socket.
- **Detach** (`Ctrl+Space d`) disconnects the UI without stopping the daemon or apps.
- **Session restore** saves workspaces to `~/.local/state/desktop-tui/session.json` and restores them on daemon start.

### CLI

```bash
# Start daemon and attach client (default behavior)
desktop-tui

# Explicitly attach to running daemon
desktop-tui attach

# Start daemon explicitly (runs forever accepting clients)
desktop-tui daemon

# Kill daemon and all running apps
desktop-tui kill

# List running windows (daemon state)
desktop-tui ps

# List all known sessions with their status (up/down)
desktop-tui ls

# Detect graphics protocols in a data stream (Kitty APC, Sixel DCS)
printf '\x1b_Ga=T;data\x1b\\' | desktop-tui scan-graphics
# Output: kitty, sixel, or none
```

### Named Sessions

Desktop_TUI supports multiple independent daemon instances (named sessions). Each session has its own workspace, windows, and state file. Use `--session NAME` or the `DTUI_SESSION` environment variable to select a session:

```bash
# Start or attach the default session
desktop-tui daemon
desktop-tui attach

# Start or attach a named session (e.g., "work")
desktop-tui --session work daemon
desktop-tui --session work attach

# Or use environment variable
DTUI_SESSION=work desktop-tui

# List all sessions (default and named) with their status
desktop-tui ls
# Output: NAME    STATUS
#         default up
#         work    down
```

Session data is stored separately: socket in `$XDG_RUNTIME_DIR/desktop-tui/session-<name>/socket` and state in `$XDG_STATE_HOME/desktop-tui/sessions/<name>/`. Each session runs independently and can be killed without affecting others.

### IPC Socket

- Location: `$XDG_RUNTIME_DIR/desktop-tui/socket` (or `/tmp/desktop-tui/socket`)
- Permissions: `0700` (only owner can connect)
- Messages: JSON-serialized events, one per line

### Plugin Host (subprocess interface)

Extend desktop-tui with external helpers (bash, Python, etc.) via subprocess plugins:

```bash
# Run a plugin script with stable plugin env
desktop-tui plugin-run ./my-helper.sh

# Run with timeout (kills plugin after N seconds)
desktop-tui plugin-run --timeout 30 ./slow-helper.sh
```

Inside a plugin subprocess, these environment variables are available:

- `DTUI_BIN` — Path to desktop-tui binary (can call `$DTUI_BIN state`, `$DTUI_BIN msg`, etc.)
- `DTUI_SOCKET` — Daemon socket path
- `DTUI_SESSION` — Current session name
- `DTUI_PLUGIN_ABI` — API version (`plugin-abi-v0`)

Plugins inherit stdin/stdout/stderr and can interact with the terminal, call system commands, or use the daemon IPC via `$DTUI_BIN`.

For details, see `docs/PLUGIN_ABI.md` and `examples/dtui-plugin-host-demo.sh`.

### Web Server (read-only state)

The daemon can expose a simple HTTP server for state inspection and remote control via WebSocket (compile with `--features web`):

```bash
# Build with web feature
cargo build --features web

# Start web server on default port 7700
desktop-tui web

# Or specify a custom port
desktop-tui web --port 8080

# Optional Bearer token (CLI > DTUI_WEB_TOKEN env > config.toml web_token)
desktop-tui web --port 8080 --token SECRET
```

When a token is set, `/api/*`, `/ws`, and `/ws/grid` require `Authorization: Bearer SECRET` or `?token=SECRET` (for WebSocket clients). `/health` and `/` stay open. With no token, behavior is unchanged (open on 127.0.0.1).

**Endpoints:**
- `GET /health` — `200 ok` (always available)
- `GET /api/state` — JSON daemon state (workspaces, windows, active_workspace, theme, layout)
- `GET /api/grid` — JSON snapshot of focused window's PTY grid (read-only text content, cols, rows); optional `?window_id=UUID` for a specific window (404 if missing)
- `GET /ws` — WebSocket endpoint for remote control (send ClientMessage JSON, receive DaemonMessage responses)
- `GET /ws/grid` — WebSocket push of PTY grid snapshots (~500ms); optional `?window_id=UUID` (same JSON as `/api/grid`)
- `GET /` — HTML page with state display, grid snapshot (optional Live WS grid), token field, and remote launch form

**Remote Control via WebSocket:**

The `/ws` endpoint accepts WebSocket connections and allows sending control messages to the daemon. Supported operations include:
- `SwitchWorkspace(usize)` — Switch to a workspace
- `Launch` — Launch a new application
- `Sync` — Request current daemon state
- And many more (see `ipc.rs` for full ClientMessage variants)

Use `web-inject` CLI tool to send messages to a running web server:

```bash
# Switch to workspace 1
desktop-tui web-inject --port 7700 --json '{"SwitchWorkspace":1}'

# With auth (appends ?token= on the WS upgrade URL)
desktop-tui web-inject --port 7700 --token SECRET --json '{"SwitchWorkspace":1}'

# Launch bash in workspace 1
desktop-tui web-inject --port 7700 --json '{"Launch":{"command":"bash","args":[],"workspace":1,"title":null}}'
```

**Notes:**
- Web server binds to `127.0.0.1` (localhost only)
- Requires running daemon on the same host
- No streaming PTY framebuffer / full remote attach UI (read-only grid + WebSocket control only)


## Quickstart

1. **Start the daemon:**
   ```bash
   nix develop -c cargo run
   # or just: cargo run
   ```

2. **Create windows:** Press `Ctrl+Space` then `c` to open a new shell

3. **Navigate:** Use `Tab`/`Shift+Tab` to cycle between windows in the workspace

4. **Attach from another terminal:**
   ```bash
   desktop-tui attach
   ```
   Your session continues in the background even if you detach (`Ctrl+Space d`)

5. **Manage windows:**
   - Close focused window: `Ctrl+Space x` or `Ctrl+W`
   - Switch workspace: `Ctrl+1`, `Ctrl+2`, `Ctrl+3`, `Ctrl+4`
   - Launch apps: `/` or `Ctrl+Space` then `Space`

6. **Copy mode:** `Ctrl+Space [` to enter copy mode (vi motions `hjkl`, search with `/`, yank with `y`)

## Hints & Help

Desktop_TUI includes an always-on context help system (hints) that shows available commands for the current mode.

### How Hints Work

- **Automatic display:** When you enter **Prefix Mode** (`Ctrl+Space` or `/`), the hints overlay automatically displays all available prefix mode commands
- **Keep hints visible:** Press `?` while in Prefix Mode to keep the help overlay displayed
- **Quick reference:** The hints include all keybindings available from the current mode
- **Configuration:** Hints can be toggled on/off and positioned via config (see Configuration section below)

### Hints in Prefix Mode

When you press `Ctrl+Space` or `/`, a cheatsheet overlay appears showing:
- Window management commands (`c` new shell, `x` close, etc.)
- Workspace navigation (`1-4`)
- Layout controls (`v`/`h`/`m`)
- System actions (`t` theme, `r` reload, etc.)
- And more — just press `?` to see it again

## Focus Mode

**Focus mode** (`Ctrl+Space z`) hides the dock and hints, expanding the focused window to fill the available screen space. The status bar remains visible for system information and mode indicators.

- **Maximize content:** Hides workspace indicators (dock) and keybinding hints
- **Full pane view:** Only the focused window is displayed; other tiles are off-screen
- **Scratch support:** If scratch is focused, it fills the workspace in focus mode
- **Toggle anytime:** Press `Ctrl+Space z` again to return to tiled view with dock and hints

Focus mode differs from **Monocle layout** (`Ctrl+Space m`): Monocle is a tiling arrangement where multiple windows exist but only one displays; in focus mode, the UI chrome is hidden and the focused window uses the freed screen space.

## Keymap Reference

| **Action** | **Normal Mode** | **Prefix Mode** (`Ctrl+Space`) | **Notes** |
|---|---|---|---|
| **Window Management** | | | |
| New shell | | `c` or `Enter` | Opens shell in current workspace |
| Close focused window | `Ctrl+W` | `x` | Removes tile and reflows |
| Focus next window | `Tab` | — | Cycles through workspace |
| Focus previous window | `Shift+Tab` | — | Cycles through workspace |
| **Workspaces** | | | |
| Switch to workspace 1–4 | `Ctrl+1–4` | `1–4` | Each workspace has independent windows |
| **Launcher & Apps** | | | |
| Open launcher (search) | `/` | `/` or `Space` | Fuzzy-match apps, `$PATH` binaries, Flatpak |
| — | | | Type to filter, `Up`/`Down` to navigate, `Enter` to run |
| **Layout Modes** | | | |
| Toggle vertical split | | `v` | Current tile splits vertically |
| Toggle horizontal split | | `h` | Current tile splits horizontally |
| Monocle/Master layout | | `m` | One tile full, others hidden in layout |
| **Display Modes** | | | |
| Toggle focus mode | | `z` | Hide dock/hints, expand focused window |
| **Session & Daemon** | | | |
| Detach (keep daemon running) | `Ctrl+D` | `d` | Daemon continues; reattach with `desktop-tui attach` |
| Quit (with confirmation) | `Ctrl+C` | — | Shuts down daemon and all apps |
| **Clipboard & History** | | | |
| Paste from clipboard history | | `v` | Browse recent copies (vim-style `j`/`k`) |
| **Copy Mode** | | | |
| Enter copy mode | | `[` | Per-window scrollback + search |
| — Copy Mode Bindings | | | |
| Move cursor | `hjkl` or arrows | — | Vi-style navigation in scrollback |
| Jump to line start/end | `0` / `$` | — | Column navigation |
| Start selection | `v` or `Space` | — | Toggle visual selection anchor |
| Yank (copy) selection | `y` | — | Sends to system clipboard (OSC 52) |
| Search forward | `/` | — | Search in scrollback, then `n`/`N` to find next/prev |
| Find next match | `n` | — | Repeat last search forward |
| Find previous match | `N` | — | Repeat last search backward |
| Exit copy mode | `Esc` or `q` | — | Return to normal mode |
| **Window Decoration** | | | |
| Window switcher (Alt+Tab) | `Alt+Tab` | — | List windows across workspaces; type to filter |
| Rename focused window | | `,` | Edit window title (overrides PTY title) |
| **System & Config** | | | |
| Theme toggle (Night/Print) | `Ctrl+T` | `t` | Persist to `~/.config/desktop-tui/config.toml` |
| Reload config | | `r` | Hot-reload apps, rules, theme from TOML |
| Runner | | `;` | Calc, NixOS generations, copy rebuild command |
| Toggle broadcast mode | | `b` | Send typed input to all windows on workspace |
| Scratch pane | | `s` | Floating overlay window (over tiling) |
| **Status & Notifications** | | | |
| Notification center | | `n` | View recent notifications (last 30) |
| System info | | — | Show NixOS generation, load, memory |
| Help / Cheatsheet | | `?` | Keep hints visible in prefix mode |

## Configuration

### Config File Location

Desktop_TUI configuration is stored in TOML format at:
```
~/.config/desktop-tui/config.toml
```

### Display & Hints

Configure the hints overlay behavior in your config:

```toml
# ~/.config/desktop-tui/config.toml

# Enable or disable the hints overlay (default: true)
hints = true

# Position hints at the bottom or top of the screen (default: "bottom")
# Options: "bottom" or "top"
hints_position = "bottom"

# Theme: "night" or "print" (default: "night")
theme = "night"
```

**Hints default to enabled** for new users. When enabled:
- Hints automatically display when entering Prefix Mode (`Ctrl+Space` or `/`)
- Pressing `?` in Prefix Mode keeps the hints overlay visible
- Setting `hints = false` hides the hints overlay permanently (users can still access documentation via README)

## Apps & Launcher

### App Discovery
Desktop_TUI automatically discovers apps from multiple sources in this order:

1. **Home Manager/apps.d** — Declarative apps from `~/.config/desktop-tui/apps.d/` (highest priority)
2. **Config apps** — Apps in `~/.config/desktop-tui/config.toml` `[[apps]]` section
3. **`$PATH` executables** — All binaries in your PATH are listed as `pty` apps (default launch mode)
4. **Flatpak apps** — Run `flatpak list --app` to discover installed Flatpak apps (listed as `gui` kind)

#### Declarative Apps

Add apps to your `~/.config/desktop-tui/config.toml`:

```toml
# ~/.config/desktop-tui/config.toml
theme = "night"
hints = true
hints_position = "bottom"

[[apps]]
name = "btop"
command = "btop"
kind = "pty"

[[apps]]
name = "Firefox"
command = "firefox"
kind = "gui"

[[apps]]
name = "Editor"
command = "helix"
kind = "pty"
```

Declarative apps appear first in the launcher (`/` or `Ctrl+Space`). The `kind` field controls how the app is launched:
- `pty` — Runs inside a new PTY window (default for terminals/CLI tools)
- `gui` — Spawns on an existing Wayland/X11 display when `WAYLAND_DISPLAY`/`DISPLAY` is set; otherwise tries nested **cage** or **labwc** (`labwc -s 'exec <app>'`). Inspect with `desktop-tui gui-backend` / `gui-launch --dry-run`. weston is detected but not auto-spawned. Does not embed the GUI inside a PTY.
- `shell` — Same launch path as `pty` today (reserved for future shell-job semantics)

If Home Manager is used, set `programs.desktop-tui.apps` to generate `~/.config/desktop-tui/apps.d/hm-apps.toml` (merged first).

#### Window Rules

Window rules apply placement and titling logic when apps are launched. Rules match on command or app name and can assign apps to specific workspaces or override their window titles.

Add rules to `~/.config/desktop-tui/config.toml`:

```toml
# ~/. config/desktop-tui/config.toml

[[rules]]
command = "btop"
workspace = 2
title = "Monitor"

[[rules]]
name = "Firefox"
workspace = 1
```

A rule matches if:
- Its `command` field (substring) matches the launch command, **and/or**
- Its `name` field (substring) matches the app name

If a rule matches:
- **workspace** (0–3) — app opens on that workspace instead of the active one
- **title** — app window gets this title (locked against OSC 0/2 changes from the PTY)

The first matching rule is applied. Rules with both `command` and `name` require both to match.

## Workspaces

Each workspace has its own independent set of tiled windows. Switch between workspaces using:
- `Ctrl+1`, `Ctrl+2`, `Ctrl+3`, `Ctrl+4` — Direct switch
- `Ctrl+Space 1–4` — Via prefix mode
- Click workspace indicators in dock (`[1] 2 3 4`) — With mouse

## Layouts

Desktop TUI supports declarative layout presets that define how windows tile within a workspace. Layouts let you save your preferred configurations (master/detail, vertical, horizontal, monocle) and apply them with a keybinding or CLI command.

### Quick Reference

- **Master** (`Ctrl+Space L` → `master`) — One large pane + secondary panes stacked (default for mixed tasks)
- **Vertical** — Panes split top-to-bottom
- **Horizontal** — Panes split left-to-right
- **Monocle** (`Ctrl+Space m`) — Single pane fullscreen (focus mode)

Apply layouts via:
```bash
# CLI
desktop-tui layout apply master

# Keybinding (at runtime)
Ctrl+Space L, then type layout name
```

For complete documentation including custom presets, see `docs/LAYOUTS.md` and example layouts in `docs/example-layouts/`.

## Shell & PTY Forwarding

When a window is focused, all keyboard input is sent directly to the shell. Use standard terminal shortcuts:
- `Ctrl+C` — Interrupt (sent to child process)
- `Ctrl+Z` — Suspend job
- `Ctrl+D` — Send EOF (exit shell)

The shell receives a proper PTY with ANSI/xterm support, enabling full-featured TUI apps (vim, btop, yazi, etc.) to render correctly with colors and formatting.

## Visual Indicators

- `●` = **focused window** (accent color highlight on title bar)
- `○` = **unfocused window** (muted indicator)
- `[─][□][×]` = **title bar control stubs** (decorative; full functionality via keyboard/mouse)

## Architecture

- `main.rs` — Terminal setup and event loop entry
- `app.rs` — App state and event handling
- `ui/mod.rs` — Status bar, workspace, launcher, and dialogs
- `pty.rs` — Child PTY shell management

## Terminal Rendering

Desktop_TUI uses a **structured grid-based terminal buffer** (not hand-rolled ANSI stripping) to properly render terminal applications.

### How It Works

Each PTY window maintains a `TerminalGrid`:
- **Cell grid** with per-character foreground/background colors, bold, italic, underline flags
- **AnsiParser** processes incoming PTY data byte-by-byte, building the grid state
- **Grid serialization** sends the grid structure (not stripped text) to the client via IPC
- **Full ANSI support** preserves all formatting, allowing btop/vim/yazi/tmux to render correctly

### Previous Implementation (Removed)

The original code hand-rolled a buffer that stripped most ANSI escape sequences:
- Kept only ASCII 32-127 + newline/carriage-return
- Lost all colors, bold, italic, underline
- TUI apps like btop/vim/yazi rendered as plain text

### Current Implementation

- `src/terminal.rs` — `TerminalGrid`, `Cell`, `CellStyle`, `AnsiParser`
- `src/pty.rs` — Integrates AnsiParser with PTY data stream
- `src/ipc.rs` — `WindowSnapshot.grid: Option<TerminalGrid>` for transmission
- `src/daemon.rs` — Snapshots include the grid for client rendering

### Testing Terminal Fidelity

```bash
# Validate terminal grid integration
bash scripts/validate-terminal.sh
```

The grid is now ready for client-side rendering with **ratatui** color/style support.
- `sys.rs` — System probes and binary discovery

## Building

```bash
# Development build
cargo build

# Release build (optimized)
cargo build --release

# With Nix
nix build
```

## NixOS Integration

### Using the Flake

Add `desktop-tui` to your NixOS configuration:

```nix
{
  inputs = {
    desktop-tui.url = "github:your-org/desktop-tui";
  };

  outputs = { self, nixpkgs, desktop-tui }:
    {
      nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          desktop-tui.nixosModules.default
          ({ config, pkgs, ... }: {
            programs.desktop-tui.enable = true;
          })
        ];
      };
    };
}
```

### Module Options

- `programs.desktop-tui.enable` — Enable Desktop TUI (adds package to `environment.systemPackages`)
- `programs.desktop-tui.package` — Override which package to use (defaults to flake's package)
- `programs.desktop-tui.daemon.enable` — Run Desktop TUI daemon as a systemd user service (defaults to `false`)

### NixOS Module

To enable Desktop TUI with an auto-starting daemon:

```nix
programs.desktop-tui = {
  enable = true;
  daemon.enable = true;
};
```

The daemon runs as a systemd user service (`systemd.user.services.desktop-tui-daemon`), restarts on failure with a 2-second delay, and joins the user's default systemd target.

## Home Manager Integration

Desktop TUI can also be installed and configured via Home Manager. The module provides the same options as the NixOS module but installs to the user's profile and systemd user services.

### Using the Home Manager Module

Add `desktop-tui` to your Home Manager flake inputs and import the module:

```nix
# in your home-manager configuration
imports = [ inputs.desktop-tui.homeManagerModules.default ];

programs.desktop-tui = {
  enable = true;
  daemon.enable = true;
};
```

### Home Manager Module Options

- `programs.desktop-tui.enable` — Enable Desktop TUI (adds package to `home.packages`)
- `programs.desktop-tui.package` — Override which package to use (defaults to flake's package)
- `programs.desktop-tui.daemon.enable` — Run Desktop TUI daemon as a systemd user service (defaults to `false`)

The module installs Desktop TUI into your user profile and optionally manages the daemon as a systemd user service.

### Manual Installation

```bash
# Build and install with Nix
nix profile install github:your-org/desktop-tui

# Or use from flake directly
nix run github:your-org/desktop-tui
```

## Mouse Support

Desktop_TUI has full mouse support. Requires a terminal that supports mouse reporting (Kitty, foot, Alacritty, etc.).

### Mouse Actions
- **Click pane or title bar** — Focus window
- **Right-click title bar** (on `×` region) — Close window
- **Click workspace indicator** in dock (`[1]`, `2`, `3`, `4`) — Switch workspace
- **Click launcher item** — Run selected command
- **Scroll in launcher** — Navigate items
- **Click/drag/scroll in pane body** — Forward mouse events to running app (vim, yazi, etc.)

Mouse is automatically enabled on startup and disabled on exit. If running nested in tmux/zellij, ensure mouse is enabled in the multiplexer: `set -g mouse on`.

### GPM Repeater Support (Linux Console)

On bare Linux consoles without graphical mouse support, Desktop_TUI can read mouse events from GPM (General Purpose Mouse) repeater:

```bash
# Build with GPM support
cargo build --features gpm

# Start GPM repeater in another terminal
gpm -R  # Creates /dev/gpmdata repeater FIFO

# Launch Desktop_TUI
./target/debug/desktop-tui
```

If the FIFO is not present, the feature gracefully degrades and Desktop_TUI continues without mouse input. The default build (without `--features gpm`) is unaffected.

## Clipboard (OSC 52)

When you copy text inside a PTY app (vim, etc.) that uses OSC 52 to set the clipboard:

1. Desktop_TUI parses the OSC 52 sequence from the app
2. Decodes the base64-encoded clipboard data
3. Forwards the OSC 52 sequence to the host terminal
4. Host terminal pastes to your system clipboard

**Requirement:** Your host terminal must support OSC 52. Most modern terminals do (Kitty, foot, Alacritty, iTerm2, etc.).

### Testing OSC 52

Inside the shell window, copy text with vim or another app:
```bash
# Start vim in the shell
vim
# Edit a file, press 'y' to yank/copy
# Press Escape, then exit vim
# Try pasting outside Desktop_TUI with Ctrl+V or Cmd+V
```

The copied text should appear in your system clipboard even though Desktop_TUI ran in a TTY.

If clipboard forwarding doesn't work:
- Verify your host terminal supports OSC 52 (test: `printf '\e]52;c;??\e\\'` should update clipboard)
- Check that Desktop_TUI is not running nested in tmux without OSC 52 enabled there (`set -g set-clipboard on`)

## Daemon & Session Restore

Desktop_TUI persists your workspace layout and can restore it after restart.

### Testing Detach/Attach

1. **Start the app normally:**
   ```bash
   cargo run
   ```
   Or with Nix:
   ```bash
   nix develop -c cargo run
   ```

2. **Create some windows:** Press `Ctrl+Space c` a few times to open multiple shells. Try moving between them with `Tab`.

3. **Detach without stopping the app:** Press `Ctrl+Space d` (note: requires daemon/client architecture — in this phase it closes the client but daemon should keep running in background)

4. **Reconnect:** Run `cargo run` again or `nix develop -c cargo run`
   - Your windows should reappear
   - Window titles and workspace layout are restored

5. **Kill the daemon:** Run `cargo run kill` to stop everything

### Testing Session Restore After Crash

1. **Start the app and create windows:** `cargo run`, then `Ctrl+Space c` a few times

2. **Force-quit without detaching:** `Ctrl+C` in the terminal where you ran `cargo run`

3. **Restart:** `cargo run`
   - Daemon should detect the crash and restore from saved session
   - Windows should reappear (as new shell instances)

4. **Check saved session:** `cat ~/.local/state/desktop-tui/session.json`

## Known Limitations (Phase 1)

- Special keys (arrows, function keys) need full serialization (currently simplified to character keys)
- Mouse events pass basic button info (full SGR mouse not yet serialized)
- Session restore respawns shells as new processes (original PTY context lost)
- Multi-client attach not yet implemented (one client at a time)
- Graphics protocols (Kitty APC, Sixel DCS) are detected in PTY streams. When found, a small ASCII/half-block preview is generated and shown in notifications. No GPU-side rendering or full image display. `scan-graphics` CLI tool shows detected graphics with ASCII preview. Full pixel rendering is planned for a future phase.
- GUI application launches (from launcher with gui kind) are tracked as placeholder windows with no PTY framebuffer. Process lifecycle is monitored; dead GUI processes are cleaned up. No framebuffer embedding yet.

These are planned for phase 2 as the core daemon/client and session architecture is now proven to work end-to-end.

## Notes

- Status bar shows hostname and current time
- Launcher indexes all executables in `$PATH` with fuzzy matching
- PTY shell runs your `$SHELL` (or bash if not set)
- Terminal state is restored on exit

## Release Notes

**Version 0.1.0** — See [`CHANGELOG.md`](./CHANGELOG.md) for the complete 0.1.0 release notes, including features, changes, fixes, and known limitations.

## Validation & Smoke Tests

### Automated Validation

Run the full validation suite:

```bash
bash scripts/validate-daemon.sh      # Daemon lifecycle and IPC
bash scripts/validate-terminal.sh    # ANSI rendering and grid output
bash scripts/validate-apps.sh        # App discovery and launch
```

**validate-daemon.sh** checks:
1. Ban-list items (TODO, FIXME, etc.) in src/
2. Builds the binary with `cargo build`
3. Starts the daemon
4. Tests `ps` command output
5. Tests daemon IPC and window launch
6. Tests graceful shutdown with `kill`
7. Verifies socket cleanup

**validate-terminal.sh** (LOCKED live test) checks:
1. Daemon starts cleanly
2. Launch ANSI script with markers (red text, bold text)
3. `dump-grid` serializes cells with correct foreground/background colors
4. Daemon stops cleanly

**validate-apps.sh** (LIVE app discovery) checks:
1. App discovery from `$PATH` works
2. Launcher discovers `bash` or `sh`
3. `launch bash` creates a new window
4. `ps` shows the running bash window
5. Daemon cleans up on kill

Expected output:
```
PASS: No ban list items found
PASS: Build completed
PASS: Binary ready
PASS: Daemon started (PID ...)
PASS: ps command works
PASS: Daemon IPC responsive
PASS: Socket file cleaned up
PASS: ps correctly reports daemon not running

============================================
PASS: All validation checks passed!
============================================
```

### Manual Smoke Tests

If headless testing is not applicable, here are manual tests with a real TTY:

#### Test 1: attach → new shell → detach → attach → same windows

```bash
# Terminal 1: start the daemon
nix develop -c cargo run

# See: status bar, empty workspace, launcher (hit Escape to close)

# Create a few windows
# Press Ctrl+Space c to open new shell windows (or directly Ctrl+N)
# Press Tab to cycle between them, verify each has a prompt

# Detach: Ctrl+Space d (or force with Ctrl+C if daemon/client not separated yet)

# Reconnect: in same terminal, run again
nix develop -c cargo run

# See: same windows restored with same titles
# Type commands in them to verify they're alive
# Verify ps shows the windows
```

#### Test 2: ps output example

```bash
nix develop -c cargo run daemon &  # Start in background

# In another terminal:
cargo run ps

# Expected output:
# Workspace | Title                            | Focused
# -----------|----------------------------------|--------
#     0     | bash                             | ✓
#     0     | vim file.txt                     | 
#     1     | bash                             | 
```

#### Test 3: kill cleanup

```bash
nix develop -c cargo run kill

# Expected: daemon process gone, socket file removed
# Verify: `pgrep -f 'desktop-tui daemon'` returns nothing
# Verify: `ls $XDG_RUNTIME_DIR/desktop-tui/socket` shows "No such file"
```

#### Test 4: mouse click into vim/yazi after attach

```bash
# In a window: start vim or yazi
vim

# Try mouse clicks in the vim window (should work, moving cursor)
# Try keyboard input (should work)

# Close vim normally (`:q`, or `:100,200y` to test scrolling/selection)
```

### Ban List Verification

Before shipping, verify the ban list is clean:

```bash
rg -n 'TODO|FIXME|simplified|for later|Phase 2|could be|stub' src/
```

Expected: **no matches**

### Build & Test Command Summary

For a quick full test cycle:

```bash
# 1. Build
nix develop -c cargo build

# 2. Run validation
bash scripts/validate-daemon.sh

# 3. If validation passes, all checks are confirmed:
#    - Code builds with no errors
#    - Daemon starts and responds to IPC
#    - Window list (ps) works
#    - Kill/cleanup works
#    - No ban-list items found
```

## Plugin ABI v0 — External Helpers

Desktop TUI exposes a stable **plugin-abi-v0** contract for external helper scripts and tools. No plugin loader, no dynamic linking — just a JSON message protocol over a Unix socket.

**Documentation:** See [`docs/PLUGIN_ABI.md`](docs/PLUGIN_ABI.md) for the full specification.

**Example helper:** [`examples/dtui-plugin-workspace.sh`](examples/dtui-plugin-workspace.sh)  
Demonstrates switching workspaces and launching apps using the plugin ABI.

**CLI shortcuts** (no raw socket needed):
- `desktop-tui state` — Get full daemon state as JSON
- `desktop-tui msg <json>` — Send raw message
- `desktop-tui launch <cmd>` — Spawn window
- `desktop-tui ps` — List windows

Helpers are for automation, scripting, and third-party integrations — extend Desktop TUI without modifying its code.
