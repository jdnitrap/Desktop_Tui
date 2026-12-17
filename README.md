# Desktop TUI — TTY Desktop Shell for NixOS

A full desktop environment that lives in the terminal: status bar, launcher, workspaces, and native PTY shell integration.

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
```

### IPC Socket

- Location: `$XDG_RUNTIME_DIR/desktop-tui/socket` (or `/tmp/desktop-tui/socket`)
- Permissions: `0700` (only owner can connect)
- Messages: JSON-serialized events, one per line

## Usage

### Core Keys
- `Alt+Tab` — Window switcher (quick navigation)
- `Ctrl+Space` — Enter prefix mode
- `Ctrl+D` — Detach from daemon
- `Ctrl+C` — Quit (with confirmation)

### Prefix Mode (Ctrl+Space)
After pressing `Ctrl+Space`, type:
- `c` — New shell window
- `x` — Close focused window
- `1–4` — Switch to workspace 1–4
- `/` or `Space` — Open launcher
- `Esc` or `q` — Exit prefix mode
- Shows on-screen hint with all available commands

### Window Management (Direct Keys)
- `Tab` — Focus next window
- `Shift+Tab` — Focus previous window
- `Ctrl+W` — Close focused window
- `Ctrl+1–4` — Switch workspace
- `/` — Open launcher (discover and launch apps)

### Launcher
- `/` — Open launcher (fuzzy search available apps)
- Type to filter available commands and apps
- `Up/Down` arrows or mouse scroll — Navigate
- `Enter` — Run selected command (opens in new window)
- `Esc` — Close launcher

#### App Discovery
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
- `gui` — Spawns on an existing Wayland/X11 display when `WAYLAND_DISPLAY`/`DISPLAY` is set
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

### Workspaces
- Each workspace has its own set of windows
- Click workspace indicators in dock: `[1] 2 3 4` to switch
- Use `Ctrl+Space` then `1–4` to switch programmatically

### Shell
- When a window is focused, all keys are sent to the shell
- Type commands normally
- Use standard terminal shortcuts (Ctrl-C, Ctrl-Z, etc.)

### Visual Indicators
- `●` = focused window (accent color border)
- `○` = unfocused window  
- `[─][□][×]` = title bar window control stubs (decorative)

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

These are planned for phase 2 as the core daemon/client and session architecture is now proven to work end-to-end.

## Notes

- Status bar shows hostname and current time
- Launcher indexes all executables in `$PATH` with fuzzy matching
- PTY shell runs your `$SHELL` (or bash if not set)
- Terminal state is restored on exit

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
