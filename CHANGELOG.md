# CHANGELOG

## [Unreleased]

- Sixel place-at-window (`sixel-pane-test` / client emit)

- Candy2 dock icons + wallpaper path — config `dock_icons` (default false) + `wallpaper_path` (optional); stubs for icon launcher integration + future image display; lab test `candy2-ok.sh`

- DRM embed toehold — `desktop-tui drm-embed-probe` lists render nodes, opens read-only, reports `embed_status=not_implemented`; docs "Embed roadmap" (GBM/EGL → framebuffer → TTY); lab test `drm-embed-ok.sh`

- Privileged rebuild switch — `rebuild_privileged = true` + y confirm now runs `pkexec sh -c <rebuild_cmd>` (nh/nixos-rebuild); `DTUI_REBUILD_DRY_RUN=1` for lab dry-run; lab test `rebuild-switch-ok.sh`

- WASM plugin toehold — `desktop-tui plugin-load-wasm <file.wasm>` loads and calls `dtui_plugin_hello` export (wasmtime, feature `wasm-plugins`); returns `plugin-abi-v0:wasm-hello`; lab test `plugin-wasm-ok.sh`

- Remote stream compact format — `/ws/grid?format=compact` returns `{"w":id,"c":cols,"r":rows,"t":"<text>"}` payloads; `?hz=5` query param (default 200ms, 50ms floor); lab test `remote-stream-ok.sh`

- Kitty graphics pane placement — `desktop-tui kitty-pane-test` emits Kitty APC with cell coordinates (C=col, R=row); `window_content_origin()` helper for title+content positioning; lab test `kitty-pane-ok.sh`

- Config `wallpaper` = none|dim|ember — workspace background fill (candy toehold)

- `drm-probe` — read-only DRM/KMS availability spike (`docs/DRM.md`); embed still deferred

- Opt-in `rebuild_privileged` + SystemInfo **P** with y/n then `pkexec true` (default off)

- `plugin-load` — dlopen cdylib `dtui_plugin_hello` (plugin-abi-v0)

## [0.2.0] - 2026-12-19

**UX polish & NixOS surface** — SystemInfo generations panel, rebuild command copy, improved docs, layout depth & scratch session, overview/runner modes.

### Added

**Session & UX**
- Overview switcher polish — accent `>` selection, empty filter state, `x`/`d` kill from Alt+Tab
- Scratch session persist — `Ctrl+Space s` toggle floating scratch pane now restores across daemon restart
- Session discovery — `desktop-tui ls` / `list-sessions` command to view named sessions before attach
- Focus mode — `Ctrl+Space z` hides dock and hints, maximizes focused pane for distraction-free editing
- Graphics blit toehold — Kitty graphics APC sequence generation (`desktop-tui blit-test`); Sixel blit deferred
- Runner — `Ctrl+Space ;` actions: calc, NixOS generations, copy rebuild command
- Remote attach web UI — skeleton with Attach mode, grid display, text input (full binary stream deferred)
- Layout `[[panes]]` — declarative pane spawn on `layout apply` (cap 6)
- Copy mode polish — `Y` to yank entire line; search query now displays match count in footer
- NixOS documentation — rebuild panel overview, daemon/attach, limitations (no privileged switch)
- SystemInfo panel rebuild — selectable NixOS generations (↑↓), copy rebuild command via OSC52 (c/Enter)

**Web API & Auth**
- `/api/grid` endpoint with optional `?window_id=` parameter for window-specific grid snapshots
- `/ws/grid` WebSocket push stream for live grid updates
- Optional Bearer token auth and `?token=` query parameter support; web-inject credential passing

**Plugin System**
- PluginHello FIFO handshake on `plugin-run` (ABI check; `--no-hello` to skip)

**GUI & Floating Windows**
- grim screenshot preview for GUI app windows
- Float edge resize — drag window borders to adjust floating pane size
- Multi-divider tile drag — drag multiple split edges simultaneously
- Session GUI/float restore — GUI app placeholders and float state restored on daemon restart



## [0.1.0] - 2026-12-17

**Desktop_TUI MVP Release** — Full TTY desktop shell for NixOS with daemon/client architecture, tiling windows, launcher, and system integration.

### Added

**Core Architecture**
- Daemon + client IPC — Apps continue running when you detach; multiple clients can attach to the same session
- Session restore — Workspace layout and window titles persist to `~/.local/state/desktop-tui/session.json`; daemon restores on restart
- Multi-client attach — Connect from local TTY, SSH, nested tmux — all share the same daemon
- CLI commands: `daemon`, `attach`, `ps`, `kill` for session management

**Window Management**
- Tiling layout engine — Automatic window splits (vertical/horizontal); new windows fill workspace; close removes tile and reflows
- Window titles — Every window displays a title bar with focus indicator, title text, and control stubs
- Window rules — Match by command/name; pin apps to workspaces; override titles
- Window rename — `Ctrl+Space ,` to override PTY-set titles
- Focus navigation — `Tab`/`Shift+Tab` cycles focus; `Alt+Tab` switcher with filtering

**Terminal & PTY**
- Full ANSI support — Cell-based grid with per-character colors, bold, italic, underline
- TUI apps render correctly — btop, vim, yazi, tmux, less, htop all work with full formatting
- Proper PTY sizing — Child processes get correct `LINES`/`COLS` and SIGWINCH on resize
- Keyboard passthrough — All keys (including special like Tab, arrows, Ctrl+letters) forward to shell correctly
- Mouse events — Click-to-focus, scroll in apps, right-click support forwarded to PTY

**Input & Control**
- Prefix mode (`Ctrl+Space`) — Leader key discipline; 30+ bound actions accessible without fighting focused app
- Comprehensive keymap — Window management, workspace switching, layout control, launcher, copy mode, session control
- Layout switching — Vertical, horizontal, master/monocle splits
- Broadcast mode — Synchronized input to all windows on active workspace
- Full mouse capture — Enable on startup, disable on exit; click-to-focus, workspace dock clicking, launcher interaction

**Apps & Launcher**
- App discovery — Multi-source, priority-ordered:
  1. Home Manager `apps.d/` declarative entries
  2. Config file `[[apps]]` entries
  3. `$PATH` scan (all executables)
  4. Flatpak discovery
- Launcher UI (`/` or `Ctrl+Space Space`) — Fuzzy search, navigate, run with preview
- App kinds: `pty` (new tiled window), `gui` (spawn on display), `shell` (reserved for future)
- Declarative config — `~/.config/desktop-tui/config.toml` with `[[apps]]` and `[[rules]]` sections

**Copy Mode & Clipboard**
- Vi-style scrollback (`Ctrl+Space [`) — Browse per-window scrollback + current screen
- Navigation — `hjkl` or arrows; `0`/`$` for line start/end
- Search — `/` to search forward, `n`/`N` for next/previous match
- Selection — `v` or `Space` to anchor, `y` to yank to clipboard
- OSC 52 support — Apps using vim/yazi copy via OSC 52; daemon forwards to host terminal
- Clipboard history (`Ctrl+Space v`) — Browse recent copies; select to paste
- Middle-click paste — Pastes from system clipboard into focused window

**Themes & Visual**
- Two modes — Night (deep void + amber kiln, default) and Print (warm parchment + copper ink)
- Runtime toggle — `Ctrl+T` or `Ctrl+Space t` switches; persists to config
- Ember Atelier palette — Brand-consistent colors from flake-management design system
- Full theme support — All UI elements (title bars, borders, status bar, launcher) respect theme

**Notifications & Status**
- Toast messages — Brief on-screen notifications for app launch, theme toggle, errors
- Notification center (`Ctrl+Space n`) — View last 30 notifications
- System events — Failed user units and NixOS generation changes surface as toasts
- Status bar — Shows hostname, current time, active workspace, theme indicator, dock workspace buttons

**Workspaces**
- Multi-workspace — Four independent workspaces with quick switching
- Workspace switching — `Ctrl+1–4` direct; `Ctrl+Space 1–4` prefix mode; click dock buttons
- Workspace persistence — Layout and windows restored on daemon restart

**Floating Windows**
- Scratch pane (`Ctrl+Space s`) — Floating overlay window above tiling
- Quick access — Useful for reference, notes, secondary tasks without breaking tile layout
- Independent focus — Toggle on/off without affecting workspace tiles

**Configuration & Persistence**
- Config file — `~/.config/desktop-tui/config.toml` (TOML format)
- State directory — `~/.local/state/desktop-tui/session.json`
- Hot reload — `Ctrl+Space r` reloads config, apps, rules without restarting daemon
- IPC socket — `$XDG_RUNTIME_DIR/desktop-tui/socket` with `0700` permissions

**Hints & Help**
- Context-aware hints — Automatic display when entering Prefix Mode
- Help overlay — Press `?` in Prefix Mode to keep hints visible
- Configurable — Toggle hints on/off via `config.toml`; position at top or bottom

**System Integration (NixOS)**
- Flake packaging — `nix build`, `nix develop -c cargo run`
- NixOS module — System-level integration with `programs.desktop-tui` options
- Home Manager module — User-level integration with declarative app configuration
- GPM mouse detection — Optional Cargo feature `gpm` for GPM support (detection phase; full parsing in phase 2)
- Build variants: `desktop-tui` (crossterm only), `desktop-tui-gpm` (with gpm detection)

**Validation & Testing**
- Automated validation suite:
  - `scripts/validate-daemon.sh` — Daemon lifecycle and IPC
  - `scripts/validate-terminal.sh` — ANSI rendering and grid output
  - `scripts/validate-apps.sh` — App discovery and launch
- Ban-list enforcement — No `TODO`, `FIXME`, `simplified`, `for later` in `src/`
- Smoke tests — Documented attach/detach, app launch, session restore tests

### Changed

**UI for Hints & Floating Windows**
- Hints overlay redesigned for clarity and positioning flexibility
- Floating window control improved with better title bar interaction
- Launcher UI refined for fuzzy search performance and visual clarity

### Fixed

- Terminal grid rendering ensures all ANSI sequences properly preserved
- Session restore correctly respawns shells with proper PTY context
- Mouse event serialization handles click-to-focus reliably across workspaces
- IPC socket cleanup on daemon shutdown prevents stale socket issues
- Config hot-reload preserves active workspace and focused window state

### Known Limitations

See `docs/STATUS.md` for the complete feature matrix. Key limitations:

**Terminal Emulation**
- Special keys (function keys, media keys) need expanded serialization (basic support in place)
- Mouse event serialization is functional but basic SGR mouse not exhaustively tested

**Session Restore**
- Respawned shells run as fresh processes (original PTY context/cwd/env lost)
- Commands are not auto-rerun; just window layout restored

**Copy Mode**
- Scrollback is per-window; no cross-window search
- Search is literal substring (no regex yet)

**App Discovery**
- `.desktop` file parsing not yet implemented (manual entries required)
- GUI app launch requires pre-existing display (WAYLAND_DISPLAY/DISPLAY); no nested compositor support yet

**NixOS Integration**
- System probes (NixOS generation, systemd units, battery, network) show placeholder data
- No "rebuild NixOS" UI action yet (manual `nixos-rebuild` outside the TUI)

**Layout Modes**
- No persistent layout presets (always revert to tiling on restart)
- No manual tile resize (drag-to-resize not yet implemented)

**Performance**
- Large scrollback (10k+ lines) may be slow in copy mode
- Grid rendering scales linearly with cell count; no viewport culling yet

---

**Installation:** See `README.md` for install via Nix flake, Home Manager, Nix profile, or standalone Rust build.

**Usage:** Run `nix develop -c cargo run` or `cargo run`, then press `Ctrl+Space ?` for in-app keymap hints.
