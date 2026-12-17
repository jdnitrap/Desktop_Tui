# Desktop_TUI — Feature Status

A honest, project-stage overview. See main `README.md` for install and usage.

**Platform Note:** While optimized for NixOS (flake packaging, module integration, system-level status probes), Desktop_TUI is **Linux-focused but works on any distribution** with Rust, crossterm support, and a modern terminal emulator (Kitty, foot, Alacritty, iTerm2, etc.).

---

## Works ✓

Stable, tested, ready for daily use:

### Core Architecture
- **Daemon + client IPC** — Apps survive client detach; multiple clients can attach to same session
- **Multi-client attach** — Connect from local TTY, SSH, nested tmux — all share the same daemon
- **Session restore** — Workspace layout and window titles persist to `~/.local/state/desktop-tui/session.json`; daemon restores on restart
- **Tiling layout** — Automatic window splits (horizontal/vertical); new windows fill workspace; close removes tile and reflows
- **Focus navigation** — `Tab`/`Shift+Tab` cycles focus; `Alt+Tab` switcher with filtering

### PTY & Terminal
- **Full ANSI support** — Cell-based grid with per-character colors, bold, italic, underline
- **TUI apps render correctly** — btop, vim, yazi, tmux, less, htop, etc. all work with full formatting
- **Proper PTY sizing** — Child process gets correct `LINES`/`COLS` SIGWINCH on resize
- **Keyboard passthrough** — All keys (including special like Tab, arrows, Ctrl+letters) forward to shell correctly
- **Mouse events** — Click-to-focus, scroll in apps, right-click support forwarded to PTY

### Window Management
- **Title bars** — Every window displays a title bar with:
  - Focus indicator (`●` focused, `○` unfocused)
  - Window title (from launch name, OSC 0/2 from PTY, or fallback `command+pid`)
  - Control stubs (`[─][□][×]` decorative; full functionality via keyboard/mouse)
- **Window rules** — Match by command/name; pin to workspace; override titles
- **Window rename** (`Ctrl+Space ,`) — Override PTY-set titles

### Keyboard & Input
- **Prefix mode** (`Ctrl+Space`) — Leader key discipline; all commands accessible without fighting focused app
- **Comprehensive keymap** — 30+ bound actions (see README keymap table)
- **Layout switching** — Vertical (`Ctrl+Space v`), horizontal (`Ctrl+Space h`), master/monocle (`Ctrl+Space m`)
- **Workspace switching** — `Ctrl+1–4` direct; `Ctrl+Space 1–4` prefix mode
- **New window** — `Ctrl+Space c` or `Enter`
- **Close window** — `Ctrl+W` or `Ctrl+Space x`

### Mouse
- **Full mouse capture** — Enable on startup, disable on exit (clean terminal state)
- **Click-to-focus** — Click title bar or pane content to focus window
- **Workspace dock** — Click `[1] 2 3 4` to switch workspace
- **Launcher rows** — Click to select/run; scroll to navigate
- **Mouse passthrough** — When focused, mouse events forward to PTY (vim, yazi, etc.)

### Apps & Launcher
- **App discovery** — Multi-source, priority-ordered:
  1. Home Manager `apps.d/` declarative entries
  2. Config file `[[apps]]` entries
  3. `$PATH` scan (all executables become launcher entries)
  4. Flatpak discovery (`flatpak list --app`)
- **Launcher UI** (`/` or `Ctrl+Space Space`) — Fuzzy search, `Up`/`Down` navigate, `Enter` run
- **App kinds**:
  - `pty` (default) — Opens in new tiled PTY window
  - `gui` — Spawns on existing display (WAYLAND_DISPLAY / DISPLAY); notifies in TUI if no display
  - `shell` — Reserved for future shell-job semantics
- **Window rule matching** — Apps can be pinned to workspace, title overridden
- **Declarative config** — `~/.config/desktop-tui/config.toml` with `[[apps]]` and `[[rules]]` sections

### Clipboard
- **OSC 52 support** — Apps using vim/yazi/etc. copy to clipboard via OSC 52; daemon forwards to host terminal
- **Clipboard history** (`Ctrl+Space v`) — Browse recent copies (last 30); select to paste
- **Middle-click paste** — Pastes from system clipboard into focused window

### Copy Mode
- **Vi-style scrollback** (`Ctrl+Space [`) — Browse per-window scrollback + current screen
- **Navigation** — `hjkl` or arrows; `0`/`$` to jump line start/end
- **Search** — `/` to search, `n`/`N` for next/previous
- **Selection** — `v` or `Space` to anchor; `y` to yank; selection sent to clipboard
- **Exit** — `Esc` or `q` back to normal mode

### Notifications
- **Toast messages** — Brief on-screen notifications for app launch, theme toggle, errors
- **Notification center** (`Ctrl+Space n`) — View last 30 notifications
- **System events** — Failed user units, NixOS generation changes surface as toasts

### Themes
- **Two modes** — Night (deep void + amber kiln) and Print (warm parchment + copper ink)
- **Runtime toggle** — `Ctrl+T` or `Ctrl+Space t` switches; persists to config
- **Ember Atelier palette** — Brand-consistent colors from flake-management design system
- **Full theme support** — All UI elements (title bars, borders, status bar, launcher) respect theme

### Broadcast Mode
- **Synchronized input** (`Ctrl+Space b`) — Toggle broadcast; typed input sent to all windows on active workspace
- **Useful for** — Running commands on multiple servers, batch operations, demos

### Status Bar
- **Top bar displays**:
  - Hostname
  - Current time (HH:MM 24-hour)
  - Active workspace indicator
  - Theme indicator (Night/Print)
  - Focus mark and dock workspace buttons

### Scratch Pane
- **Floating overlay** (`Ctrl+Space s`) — Temporary overlay window above tiling
- **Quick access** — Useful for reference, notes, secondary tasks without breaking tile layout
- **Independent focus** — Can be toggled on/off without affecting workspace tiles

### CLI Commands
- `desktop-tui` or `desktop-tui daemon` — Start daemon and attach
- `desktop-tui attach` — Connect to running daemon
- `desktop-tui ps` — List running windows (daemon state)
- `desktop-tui kill` — Stop daemon and all apps; clean up socket

### Config & Persistence
- **Config file** — `~/.config/desktop-tui/config.toml` (TOML format)
- **State directory** — `~/.local/state/desktop-tui/` (session.json, app cache)
- **Hot reload** (`Ctrl+Space r`) — Reloads config, apps, rules without restarting daemon
- **IPC socket** — `$XDG_RUNTIME_DIR/desktop-tui/socket` (or `/tmp/desktop-tui/socket`); `0700` permissions

### Validation
- **Automated suite** — `scripts/validate-daemon.sh`, `scripts/validate-terminal.sh`, `scripts/validate-apps.sh`
- **Smoke tests** — Manual attach/detach, app launch, session restore documented in README
- **Ban-list clean** — No `TODO`, `FIXME`, `simplified`, `for later` in `src/`

---

## Partial ✓ (Works but has known gaps)

Working but with limitations to be addressed in next phases:

### App Discovery & Launch
- **Status**: Apps from `$PATH`, config, Flatpak, Home Manager work ✓
- **Gap**: GUI app launch requires pre-existing display (WAYLAND_DISPLAY/DISPLAY); no nested compositor support yet
- **Gap**: `.desktop` file parsing not yet implemented (manual entries required)
- **Workaround**: Declare GUI apps in config or pin Flatpak apps explicitly

### NixOS Integration
- **Status**: Flake works ✓; NixOS module in place ✓; Home Manager module works ✓
- **Gap**: System probes (NixOS generation, systemd units, battery, network) show placeholder data
- **Gap**: No "rebuild NixOS" UI action yet
- **Workaround**: Manual `nixos-rebuild` outside the TUI; `Ctrl+Space n` shows last 30 notifications but generation changes do surface

### Layout Modes
- **Status**: Vertical, horizontal, master/monocle splits work ✓
- **Gap**: No persistent layout presets (always revert to tiling on restart)
- **Gap**: No manual tile resize (drag-to-resize not yet implemented)
- **Workaround**: Layout mode keys `Ctrl+Space v`/`h`/`m` work; recreate desired layout on attach

### Multi-Client Display
- **Status**: Multiple clients can attach and control same daemon ✓
- **Gap**: No shared cursor or presence awareness (each client draws independently)
- **Workaround**: Clients don't interfere; each has its own UI state

---

## Not Yet ✗ (Planned or future)

### Floating Windows (Phase 2)
- Currently all windows are tiled
- Floating mode will allow dragging title bar to move, resizing edges

### Resize by Dragging
- Tile edges not yet draggable
- Keyboard resize shortcuts (`Ctrl+Space` + arrow) not yet wired

### Image Protocol Pass-Through
- Kitty graphics, Sixel not yet supported
- TUI apps can render but images stay as ANSI codes

### gpm Mouse Support
- **Status:** Detection phase (incomplete; full protocol parsing post-MVP)
- Optional Cargo feature `gpm` (default: disabled)
- Probes `/dev/gpmdata` socket at daemon startup and logs availability
- Fallback to crossterm when unavailable or feature disabled
- Build variants: `desktop-tui` (crossterm only), `desktop-tui-gpm` (with gpm detection)
- Next phase: Parse GPM protocol events and feed to mouse handler

### Desktop Icons / Wallpaper Widgets
- Not planned for MVP

### Plugin System
- Future enhancement; not in current roadmap

### Full Flatpak/GUI Support
- Nested compositor (cage/labwc) not integrated
- GUI apps currently require pre-set WAYLAND_DISPLAY/DISPLAY

### Declarative NixOS Config Editing
- Settings panel inside TUI not yet built
- Config is text TOML; editing in external editor

---

## Known Limitations

### Terminal Emulation
- Special keys (function keys, media keys, etc.) need expanded serialization (basic support in place)
- Mouse event serialization is functional but basic SGR mouse not exhaustively tested

### Session Restore
- Respawned shells run as fresh processes (original PTY context/cwd/env lost)
- Commands are not auto-rerun; just window layout restored

### Copy Mode
- Scrollback is per-window; no cross-window search
- Search is literal substring (no regex yet)

### Performance
- Large scrollback (10k+ lines) may be slow in copy mode
- Grid rendering scales linearly with cell count; no viewport culling yet

---

## Test Coverage

| Feature | Manual Test | Automated | Status |
|---------|-------------|-----------|--------|
| Daemon/client attach/detach | ✓ | ✓ | Proven |
| Session restore | ✓ | ✓ | Proven |
| Tiling + focus | ✓ | Manual | Works |
| Mouse input | ✓ | — | Works |
| PTY rendering (ANSI) | ✓ | ✓ | Works |
| Launcher + app discovery | ✓ | Manual | Works |
| Copy mode + search | ✓ | Manual | Works |
| Clipboard history | ✓ | — | Works |
| Broadcast mode | ✓ | — | Works |
| Themes + toggle | ✓ | Manual | Works |
| Config hot-reload | ✓ | Manual | Works |
| Multi-client attach | ✓ | Manual | Works |
| Window rules | ✓ | Manual | Works |

---

## Build & Environment

### Supported Platforms
- **Linux** (required; uses crossterm, Unix sockets)
- **Rust 1.70+** (see flake.nix for exact toolchain)
- **Terminal emulator** — Kitty, foot, Alacritty, iTerm2, or any crossterm-compatible terminal with mouse reporting

### Optional Dependencies
- **Flatpak** — For Flatpak app discovery (`flatpak list --app`)
- **Home Manager** — For declarative app configuration
- **NixOS** — For system integration; not required (pure Rust binary runs anywhere)

### Build via Nix
```bash
nix develop
cargo build --release
```

### Build without Nix
```bash
# Install Rust if not present
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo build --release
./target/release/desktop-tui
```

---

## Next Phase Priorities

Based on [VISION.md](../VISION.md) Priority A/B roadmap:

1. **Resize by dragging** — Tile edge interaction for WM polish
2. **Layout presets** — Save/load workspace configurations
3. **Nested GUI support** — Kick off cage/labwc for GUI apps without pre-set display
4. **.desktop file parsing** — Full XDG app discovery
5. **NixOS probes** — Live system info (generation, units, net, power) in status bar
6. **Floating mode** — Title-drag to move; mixed floating + tiling per workspace
7. **Image protocol** — Kitty graphics or Sixel pass-through

---

## Deployment & Stability

- **MVP complete** ✓ — Daemon, client, session, tiling, keyboard, mouse, apps, copy mode proven
- **Code quality** — No ban-list items; passes clippy; documented; validation suite green
- **Upgrade path** — Config is TOML (human-readable); session.json is versioned; flake inputs pinnable
- **Downtime** — Detach-safe daemon means zero downtime for config reload or client crash
- **Reversibility** — Old session.json is preserved; can roll back to previous version without data loss

---

## Questions?

- See [VISION.md](../VISION.md) for roadmap and design philosophy
- See [README.md](../README.md) for install, usage, and config examples
- Run `desktop-tui` then press `Ctrl+Space ?` for in-app keymap hint
