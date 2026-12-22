# Desktop_TUI — Feature Status

Honest overview as of tip **`22b4532`** (0.2.0 docs cut).  
See `README.md`, `docs/LAYOUTS.md`, `docs/PLUGIN_ABI.md`, `CHANGELOG.md`.

**Platform:** Linux TTY desktop shell **aimed at NixOS** (flake, NixOS/HM modules, generation probes). Core daemon/PTY/tiling runs on generic Linux.

---

## Works ✓

### Core
- Daemon + thin client over Unix socket; apps survive detach
- Multi-client attach; named sessions (`--session` / `DTUI_SESSION`); **`ls` / `list-sessions`**
- Session restore: windows (title, command, cwd, `title_locked`, `is_floating`/`is_gui`), **scratch**, global/`split_ratio`
- CLI: `daemon`, `attach`, `ps`, `kill`, `ls`, `launch`, `msg` (Notify **or** raw `ClientMessage` JSON), `state`, `reload`, `broadcast`, `scratch`, `layout apply`, `dump-grid`, `gui-backend`, `gui-launch --dry-run`, `scan-graphics`, `plugin-run`
- Feature `web`: `web`, `web-inject` (optional axum)

### Terminal / PTY
- alacritty_terminal VT; locked `scripts/validate-terminal.sh`
- OSC 52 clipboard; copy mode + search (**`Y` line yank**, match count); scrollback
- Kitty/Sixel **detection** + ASCII halfblock `preview_graphics` / `scan-graphics`; Sixel/Kitty place-at-window; PNG wallpaper decode → Kitty place (`wallpaper-png`)

### Window management
- Tiling: single / vsplit / hsplit / monocle / master; cycle; **split_ratio** grow/shrink (prefix `<>` / Alt+Left/Right)
- Auto layout for single/vsplit/hsplit; monocle/master preserved
- Title bars; rename + `title_locked`; `[[rules]]`; scratch; broadcast; overview (**`>` select, x/d kill**); **focus mode** (`Ctrl+Space z`)
- Float toggle + hit-test + resize + session persist
- Layout files under `~/.config/desktop-tui/layouts/` (**`[[panes]]` slots**, aliases vertical/horizontal)

### Apps / GUI / plugins
- Discovery: apps.d, config, PATH, Flatpak, XDG `.desktop`
- GUI: reuse display or **cage**; `SpawnGuiPlaceholder` (`is_gui` / `gui_pid`, reap)
- Plugin host-v0: `plugin-run` (+ PluginHello) + **`plugin-load`** (.so) + `docs/PLUGIN_ABI.md` + examples

### Chrome / system / web
- Ember Night/Print; hints strip; tray chips; SystemInfo; systemd/generation toasts; **Runner** (`Ctrl+Space ;`)
- Web (feature): `/health`, `/api/state`, HTML, **`/ws`** control, **`/api/grid`** (+ `?window_id=`), **`/ws/grid`** push, optional **Bearer / `?token=`** auth (no full remote PTY attach)

### Labs (selected)
`SMOKE_IPC_OK`, `LAYOUT_FILE_OK`, `FLOAT_*`, `RESTORE_*`, `RULES_OK`, `GUI_NEST_OK`, `IMAGES_OK`, `PLUGIN_OK`, `PLUGIN_HOST_OK`, `PLUGIN_HELLO_OK`, `WEB_OK`, `WEB_INPUT_OK`, `WEB_GRID_OK`, `WEB_GRID2_OK`, `WEB_GRID_WS_OK`, `WEB_AUTH_OK`, `GRAPHICS_DRAW_OK`, `GUI_EMBED_OK`, `GRIM_OK`, `FLOAT_RESIZE_OK`, `MULTI_EDGE_OK`, `SESSION_GUI_OK`, `SCRATCH_SESSION_OK`, `SESSION_LS_OK`, `FOCUS_MODE_OK`, `CHANGELOG_STATUS_OK`, `OVERVIEW_OK`, `RUNNER_OK`, `GRAPHICS_BLIT_OK`, `REMOTE_ATTACH_OK`, `PLUGIN_DYN_OK`, `REBUILD_PRIV_OK`, `DRM_SPIKE_OK`, `CANDY_OK`, `KITTY_PANE_OK`, `REMOTE_STREAM_OK`, `PLUGIN_WASM_OK`, `REBUILD_SWITCH_OK`, `DRM_EMBED_OK`, `CANDY2_OK`, `SIXEL_PANE_OK`, `PNG_WALL_OK`, `WALL_SIXEL_OK`, `DOCK_PNG_OK`, `PTY_GFX_OK`, `GBM_PROBE_OK`, `DESKTOP_ICONS_OK`, `SESSION_RESURRECT_OK`, `WEB_RGBA_OK`, `REBUILD_RUN_OK`, `GBM_SURFACE_OK`, `WASM_CALL_OK`, `CLIENTS_OK`, `FLOAT_CORNER_OK`, `WASM_HOST_OK`, `REBUILD_PANEL_OK`, `RELEASE_02_OK`, `NIXOS_DOCS_OK`, `LAYOUT_DEPTH_OK`, `COPY_POLISH_OK`, …

---

## Partial ✓

| Area | Works | Gap |
|------|--------|-----|
| Layout | Per-workspace layouts + optional `default_layout` + `split_ratio` | Drag edges/float done in WM; see Float/tiles |
| Float / tiles | Toggle, hit-test, keyboard ratio, **float drag** + **tile-edge drag** + **float edge resize** + **multi-divider** | Float corner both-axis resize proven (mins 20×5) |
| Graphics | Detect + halfblock + Kitty/Sixel place + PNG wallpaper place | Full in-pane compositor / GBM-EGL |
| GUI | cage/labwc + grim; **`drm-probe`** spike | Full DRM/KMS embed still deferred; GBM/EGL probe + BO create toehold (`gbm-probe`) |
| Web | State + WS + grid + **compact `/ws/grid?format=compact`** (~200ms) | Cell-grid RGBA stream (`format=rgba`); full GUI framebuffer still deferred |
| gpm | `--features gpm` `/dev/gpmdata` | Needs `gpm -R` |
| Session | Titles/cwd/float/`is_gui`/scratch/layout/ratio; restore spawns saved argv+cwd | PID reattach still deferred |
| NixOS rebuild | Generations panel (↑↓ select), copy rebuild command via OSC52; opt-in `P` + explicit `y` confirm runs the copied command via `pkexec sh -c` (log in state dir); `DTUI_REBUILD_DRY_RUN=1` spawns only `pkexec true` | Never auto-runs; confirm `y` always required |

---

## Not yet ✗

- Full GUI-in-TTY framebuffer embed
- Full Kitty/Sixel pixel rendering in ratatui
- Full WASM sandbox still deferred (hello + add + host import shipped)
- Wallpaper widgets (desktop icons grid shipped)
- Shared multi-client cursor/presence

---

## Stretch — Polish & depth (Yacking) — **complete**

1. ~~Per-workspace layouts + `default_layout`~~ (done)
2. ~~Float drag-move **and** tile-edge drag resize~~ (done)
3. ~~Web read-only grid/PTY snapshot~~ (done)
4. ~~labwc nested spawn~~ (done)

---

## Build

```bash
nix develop
# scrub Sync Obsidian rpath if needed — see README
cargo test --bin desktop-tui
cargo build --bin desktop-tui
# optional: --features gpm | --features web
./lab/nixos-container/sync-into-container.sh
./lab/nixos-container/smoke-ipc.sh
```
