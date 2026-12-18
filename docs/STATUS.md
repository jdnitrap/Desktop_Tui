# Desktop_TUI — Feature Status

Honest project-stage overview as of tip **`974ea42`** / **v0.1.0**.  
See `README.md` for install and usage, `docs/LAYOUTS.md` for layout files, `CHANGELOG.md` for the 0.1 notes.

**Platform:** Linux TTY desktop shell **aimed at NixOS** (flake, NixOS/HM modules, generation probes). Core daemon/PTY/tiling runs on generic Linux; NixOS-only surfaces are empty or n/a elsewhere.

---

## Works ✓

### Core
- Daemon + thin client over Unix socket; apps survive detach
- Multi-client attach (`MULTICLIENT_OK`)
- Named sessions (`--session` / `DTUI_SESSION`)
- Session restore: windows (title, command, cwd, `title_locked`, `is_floating`), global tile layout string
- CLI: `daemon`, `attach`, `ps`, `kill`, `launch`, `msg`, `reload`, `broadcast`, `scratch`, `layout apply`, `dump-grid`, `state`
- Plugin ABI v0: stable JSON/socket contract for helpers; example workspace-switch helper

### Terminal / PTY
- alacritty_terminal VT; locked `scripts/validate-terminal.sh`
- OSC 52 clipboard forward + history; middle-click paste
- Copy mode with scrollback + incremental search (`SCROLLBACK_OK`, `COPY_SEARCH_OK`)

### Window management
- Tiling: single / vsplit / hsplit / monocle / master; cycle via Alt+m / prefix `l`
- Auto layout: 0–1 single, 2 vsplit, 3+ hsplit; **monocle/master preserved** across spawn/close/float
- Title bars; rename + `title_locked` (`RENAME_OK`, `RESTORE_TITLE_OK`)
- Window rules `[[rules]]` → workspace + title on launch (`RULES_OK`)
- Scratch pane (`SCRATCH_OK`)
- Float toggle (prefix `f` / `ToggleFloat`); float overlay paint; float-aware mouse hit-test + resize (`FLOAT_OK`, `FLOAT_HIT_OK`)
- Broadcast input (`BROADCAST_OK`); overview / Alt+Tab

### Layout files
- `~/.config/desktop-tui/layouts/<name>.toml` with `layout = …`
- Aliases: `vertical`→vsplit, `horizontal`→hsplit
- Apply via prefix `L` or `desktop-tui layout apply <name>` (`LAYOUT_FILE_OK`)
- Layout is **global** on the daemon (not per-workspace storage yet)

### Apps / launcher
- Merge: `apps.d` → config `[[apps]]` → PATH → Flatpak → **XDG `.desktop`** (Exec argv + field-code strip)
- Kinds: `pty` | `gui` (needs `DISPLAY`/`WAYLAND_DISPLAY`) | `shell` (same path as pty for now)

### Chrome / system
- Ember Atelier Night/Print; hot-reload theme/apps (`RELOAD_OK`)
- Tray chips: battery, net, volume, bluetooth (rfkill)
- SystemInfo: hostname, load, mem, NixOS generations list; copy rebuild command (OSC 52; no root)
- Toasts + notification center; failed user units + generation-change toasts (`SYSTEMD_NOTIFY_OK`)
- Config hints strip (`hints` / `hints_position` in config.toml)
- Flake: package, `nixosModules`, `homeManagerModules` (optional user daemon service)

### Labs (selected)
`SMOKE_IPC_OK`, `LAYOUT_FILE_OK`, `FLOAT_OK`, `FLOAT_HIT_OK`, `RESTORE_TITLE_OK`, `RESTORE_CWD_OK`, `RULES_OK`, plus earlier feature markers — see `docs/LAB_RESULTS.md`.

---

## Partial ✓

| Area | Works | Gap |
|------|--------|-----|
| Float | Toggle + hit-test + overlay + session persist | No drag-move / edge-resize |
| Layout files | Apply global enum | No real per-workspace layout map; no `default_layout` in config; CLI `--workspace` not implemented |
| Hints | Config + prefix help | Hint row can disagree with daemon mouse / PTY `content_size` math |
| gpm | Feature `gpm` reads `/dev/gpmdata` repeater events | Needs `gpm -R` running; default build unaffected |
| Graphics | Detection + halfblock/ASCII `preview_graphics` via `scan-graphics` | No real pixel decode / in-grid blit |
| GUI apps | Reuse `DISPLAY`/`WAYLAND_DISPLAY`; else **cage** nested (`gui-backend` / `gui-launch --dry-run`) | No TUI framebuffer embed; labwc/weston detect-only |
| NixOS rebuild | Copy command string | No privileged rebuild/switch from the TUI |
| Session restore | Layout + titles + cwd + float flag | Fresh processes (no full env/PTY resurrection) |
| Web | `desktop-tui web` read-only state (feature `web`) | No remote input / keyboard / PTY attach |
| Tile size | Equal splits / master ratio | No keyboard or drag split-ratio adjust |

---

## Not yet ✗

- Nested Wayland/X for GUI-in-TTY
- Kitty / Sixel **in-grid rendering** (detection + toast + `scan-graphics` CLI done; see Partial)
- Desktop icons / wallpaper widgets
- Drag-to-resize tile edges
- Shared multi-client cursor/presence

---

## Post-0.1 queue (this wave)

1. Persist `is_floating` in session + layout-doc honesty (if any leftover)
2. Align hints chrome height with client Resize + daemon mouse
3. Real gpm event read path (feature-gated; degrade if no socket)
4. Keyboard tile resize (prefix + arrows adjust split ratio)

Deferred hard: nested compositor, images, plugins.

---

## Build

```bash
nix develop
# scrub Sync Obsidian rpath if needed — see README
cargo test --bin desktop-tui
cargo build --bin desktop-tui
# optional: cargo build --features gpm
./lab/nixos-container/sync-into-container.sh
./lab/nixos-container/smoke-ipc.sh
```
