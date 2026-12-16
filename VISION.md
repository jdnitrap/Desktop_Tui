# Desktop_TUI — NixOS TTY desktop shell

A full desktop environment that lives in the terminal: status bar, launcher,
workspaces, system panels, and notifications. Target: NixOS, bare TTY or
tmux, no graphical compositor required for daily driving.

## Product

- **Shell**, not a multiplexer wrapper: owns layout, focus, and chrome.
- **Rust + ratatui** for the UI.
- **Mouse is a hard requirement** (see [Mouse](#mouse)): first-class alongside
  the keyboard for focus, chrome, launcher, and window chrome.
- **Window titles are a hard requirement** (see [Window titles](#window-titles)):
  every managed window has a title bar with name, focus mark, and controls.
- **Tiling is the default layout** (see [Tiling and layout](#tiling-and-layout)):
  MVP is a tiling WM over PTY windows; floating is a later mode.
- **Any install path can become a launcher entry** (see
  [Apps, installs, and launch kinds](#apps-installs-and-launch-kinds)):
  Flatpak, nixpkgs, curl/AppImage/cargo bins, `.desktop` files — open what
  you installed, however you installed it.
- **Nix flake** for reproducible build and a NixOS module that can set the
  shell as a login session / getty autostart option later.
- Closest prior art: [desktop-tui](https://github.com/Julien-cpsn/desktop-tui)
  (experimental floating windows). We want a stronger “desktop” metaphor plus
  NixOS-native system surfaces.

## MVP (vertical slice)

1. Boot into a full-screen shell on a tty.
2. **Top status bar**: clock, hostname, load/memory, NixOS generation hint
   (read-only for now).
3. **Bottom or overlay launcher** (`Super`/`Alt-Space` equivalent: `/` or
   `Ctrl-Space`): fuzzy-run `$PATH` binaries and configured shortcuts.
4. **Workspace area**: tiling layout of child PTY windows; each window has a
   title bar (see below). At least one shell window on first boot.
5. **Mouse (required)**: enable reporting; click-to-focus panes / title bars;
   click launcher rows and dock workspace buttons; scroll in launcher /
   focused chrome. Keyboard remains fully sufficient.
6. **Quit / lock stubs**: clean restore of terminal state on exit (disable
   mouse reporting on teardown).

## Window titles

Hard requirement. Every managed window draws a one-row **title bar** above
its PTY content (Ember Atelier chrome: raised bg, border, accent when focused).

### Title bar contents

| Element | Behavior |
|---------|----------|
| Focus mark | `●` focused (accent), `○` unfocused (faint) |
| Title text | Primary label + optional context (see sources) |
| Controls | `[─][□][×]` stubs → minimize / maximize-or-zoom / close as implemented |

### Title text sources (priority order)

1. **Launch name** from launcher / shortcut / spawn API (`shell`, `helix`, …).
2. **OSC 0 / OSC 2** window title set by the child PTY (cwd, open file, etc.).
3. **Fallback**: command basename + pid.

Update the title bar live when OSC titles change. Truncate with ellipsis when
the bar is narrow; full title available via a later inspect / tooltip key.

Clicking the title bar focuses the window (see Mouse). Dragging the title is
reserved for floating windows once that mode exists.

## Tiling and layout

Default window management mode is **tiling** (i3/sway-like metaphor in the
TTY), not a stack of fullscreen apps.

### MVP tiling

- Split the workspace into tiles that fill the area under the top bar and
  above the dock.
- New windows open into the tiling tree (horizontal / vertical splits).
- Focus moves with keyboard (`hjkl` / arrows / vim-style binds TBD) and with
  mouse click on pane or title bar.
- Focused tile gets an accent outline / accent title mark.
- Close removes the tile and reflows neighbors.

### After MVP

- Resize via drag on tile edges and keyboard grow/shrink.
- Multiple named workspaces (dock `[1][2][3]…`).
- Optional **floating** mode for individual windows (title-drag to move).
- Layout presets (main-side, even splits, tabbed-in-tile) as config / keys.

Non-goal for MVP: full i3/sway feature parity (see Non-goals).

## Mouse

Hard requirement for the full DE. Implement with `crossterm` mouse capture
fed through the same event loop as keys.

### Required behaviors

| Input | Action |
|-------|--------|
| Click pane / title bar | Focus that window |
| Click dock workspace | Switch workspace |
| Click dock / task entry | Focus or raise app |
| Click launcher row | Select / run |
| Scroll over launcher | Move selection |
| Scroll over focused PTY | Forward to child when appropriate, else local scrollback |
| Click notification toast | Dismiss or open detail |
| Drag tile edge (soon after MVP) | Resize |
| Drag title (if floating) | Move |

### Rules

- Enable mouse on start; **always** disable and restore terminal on exit /
  panic paths.
- Keyboard is never demoted: every mouse action has a key equivalent.
- When a child PTY is focused, decide per-mode whether chrome eats the click
  (title/border/dock) or the event is forwarded into the PTY as mouse
  sequences.
- Document host needs: terminal must report mouse (Kitty, foot, Alacritty,
  etc.). Under tmux/zellij, mouse must be enabled in the multiplexer or
  events will not arrive.
- Optional config: `mouse = true` (default) in
  `~/.config/desktop-tui/config.toml`.

## Non-goals (for MVP)

- Wayland/X embedding (term.everything-style) — later optional.
- Full window manager feature parity with i3/sway.
- Declarative NixOS config editing inside the TUI (later panel).
- Bare Linux VT mouse without a supporting terminal/multiplexer stack.

## Theme — Ember Atelier (from flake-management)

Match the **Ember Atelier** palette used by
`/home/John/Sync Obsidian/github-projects/flake-management` (`web/src/app.css`).
Copper-on-ink atelier look, monospace chrome, `◇` mark. **Not** the older
Olympus/Nix-blue Cellwork tokens in `design/ascii/`.

### Modes (runtime toggle)

| Mode | Id | Feel |
|------|-----|------|
| **Night** (default) | `night` | Deep void black + gold-amber kiln accent |
| **Print** | `print` | Warm parchment + copper ink (daylight) |

Toggle at runtime (e.g. `t` or a Settings panel entry). Persist the choice in
`~/.config/desktop-tui/config.toml` as `theme = "night" | "print"`.

### Night tokens (ratatui `Color::Rgb`)

| Token | Hex | Role |
|-------|-----|------|
| bg-deep | `#050505` | outermost void |
| bg | `#0a0a0a` | workspace |
| bg-raised | `#121212` | panels / bar |
| bg-hover | `#1a1612` | hover |
| bg-active | `#241c14` | selection |
| border / line | `#3a3028` / `#4a4034` | frames |
| line-strong | `#c9a06a` | strong rules |
| fg | `#e8e0d4` | body text |
| fg-strong | `#fff8f0` | titles |
| fg-muted | `#b8a898` | secondary |
| fg-faint | `#7a6e62` | hints |
| accent | `#e8a85a` | focus, `◇`, kiln |
| accent-strong | `#f5c878` | accent hover |
| accent-fill | `#d4893a` | filled chips |
| on-accent | `#0a0a0a` | text on accent |
| green / yellow / red | `#8fbf7a` / `#f0c870` / `#e8786a` | ok / warn / err |

### Print tokens

| Token | Hex |
|-------|-----|
| bg / bg-raised | `#f6efe3` / `#fbf6ee` |
| fg / fg-strong | `#2a221c` / `#140e0a` |
| fg-muted / faint | `#5a4a3c` / `#7a6a58` |
| accent / accent-strong | `#b85c38` / `#8f4028` |
| on-accent | `#fff8f0` |
| border / line-strong | `#c9b8a0` / `#6e5644` |
| green / yellow / red | `#3d6b38` / `#8a6200` / `#a83228` |

Source of truth for any missing token: flake-management `web/src/app.css`.

## Apps, installs, and launch kinds

Real life: you install Firefox or LibreOffice from **Flatpak**, pull a TUI from
**nixpkgs**, drop a binary with **curl**, build something with **cargo**, or
click something that came from a **`.desktop` file**. Desktop_TUI must treat
all of those as first-class “apps I can open,” not only things on a curated
list.

### Mental model

1. **Install** however you want (flatpak, nix, curl, …) — the DE does not own
   every package manager on day one.
2. **Discover or register** the result as a launcher entry (auto-scan + manual
   `[[apps]]` + Home Manager).
3. **Launch** according to **kind**:
   - `pty` — runs in a managed terminal window (TUI/CLI).
   - `gui` — needs a graphical display path (existing Wayland/X, nested
     compositor, or later GUI-in-TTY embed).
   - `shell` — open a shell with a command pre-seeded / help printed (CLI
     tools that exit immediately).

### User stories (must work eventually)

| You say… | What happens |
|----------|----------------|
| “Open Firefox from Flatpak” | Entry `flatpak run org.mozilla.firefox`, `kind = "gui"` → display path |
| “Open LibreOffice from Flatpak” | `flatpak run org.libreoffice.LibreOffice`, `kind = "gui"` |
| “Install something from nixpkgs and open it” | Install via `nix profile` / HM / `nix-shell` / system rebuild; launcher finds the bin on `$PATH` or a generated entry; TUI → `pty`, GUI → `gui` |
| “I curl-installed a binary into `~/.local/bin`” | `$PATH` scan or pin `command = "~/.local/bin/foo"`; open as `pty` or `gui` |
| “I cargo-installed a TUI” | Same as PATH pin; open as `pty` |
| “I downloaded an AppImage” | Register `command = "/path/App.AppImage"` (optionally wrap); usually `gui` |
| “There’s a `.desktop` file” | Parse `Exec=` + `Terminal=`; `Terminal=true` → `pty`, else → `gui` |

### Launch kinds

| `kind` | Behavior |
|--------|----------|
| **`pty`** (default for TUIs) | New tiled window; full terminal emulator; title from launch name / OSC |
| **`gui`** | Resolve a **display backend** (below); do not pretend a GTK app fits in a PTY |
| **`shell`** | New shell window; optional banner/`--help`; for CLI tools tagged as such |

### Display backends for `gui` (priority order)

1. **Reuse** — if `WAYLAND_DISPLAY` / `DISPLAY` is already set (hybrid setup),
   spawn the GUI app into that session and keep the TUI DE focused.
2. **Nested compositor** — on demand start a minimal compositor session
   (e.g. cage / labwc / gamescope — exact pick later) and run the app there;
   notify in the TUI (“Firefox opened on nested display”).
3. **Embed (later)** — optional term.everything-style Wayland→terminal cells.
4. **Fail clearly** — if none available, toast + runner message:
   “No graphical display for GUI apps” with how to enable backend 1 or 2.

MVP may implement only **discover + `pty` launch** and stub `gui` with that
clear error; backends 1–2 are required before calling GUI Flatpak support
“done.”

### Install sources (discovery)

| Source | How we learn about apps | Typical kind |
|--------|-------------------------|--------------|
| **Flatpak** | `flatpak list --app`; entries become `flatpak run <id>` | mostly `gui`; some CLI |
| **nixpkgs / NixOS / HM** | `$PATH`, `xdg` desktop files under nix store profiles, optional `nix search` in Runner | `pty` or `gui` by desktop metadata |
| **PATH scan** | Executables in `$PATH` (incl. `~/.local/bin` after curl/cargo) | heuristic + override |
| **`.desktop` files** | XDG application dirs | `Terminal=` → kind |
| **AppImage / raw binary** | Manual `[[apps]]` or folder watch under `~/Applications` | usually `gui` |
| **curl \| sh installs** | Whatever landed on PATH or a known prefix; user can **Pin to launcher** from a file picker | either |
| **Custom `[[apps]]`** | Explicit TOML / Home Manager — always wins over heuristics | as declared |

### Example launcher entries

```toml
[[apps]]
name = "Firefox"
source = "flatpak"
command = "flatpak"
args = ["run", "org.mozilla.firefox"]
kind = "gui"

[[apps]]
name = "LibreOffice"
source = "flatpak"
command = "flatpak"
args = ["run", "org.libreoffice.LibreOffice"]
kind = "gui"

[[apps]]
name = "Helix"
source = "nix"
command = "hx"
kind = "pty"

[[apps]]
name = "My curl tool"
source = "local"
command = "/home/USER/.local/bin/mytool"
kind = "pty"

[[apps]]
name = "Some AppImage"
source = "appimage"
command = "/home/USER/Applications/Thing.AppImage"
kind = "gui"
```

### Install from inside the DE (Runner / panels)

The DE should help you **get** software, then **open** it:

| Action | UX sketch |
|--------|-----------|
| Install Flatpak | Runner/Store: search Flathub → `flatpak install` → auto-add launcher entry → Open |
| Install nixpkgs | Runner: `nix search` / package pick → prefer declarative HM/NixOS note; also support `nix profile install` for imperative → refresh PATH catalogue → Open |
| Pin local binary | File picker → “Add to launcher” → choose `pty`/`gui` → optional icon/name |
| Open anyway | Runner “Run: …” free command → pick kind if ambiguous |

NixOS preference: encourage **declarative** installs (flake/HM) in the UI copy,
while still allowing imperative Flatpak/nix profile/curl so the desk stays
useful the same day.

### Non-goals (for this section, early on)

- Replacing Flatpak, Nix, or curl as package managers.
- Guaranteeing every random GUI binary works headless with no display backend.
- A full Flatpak/Nix “app store” UI before basic launch + discover work.

## Steal list (prior art → our upgrades)

Ideas to **borrow and improve**, not code to fork. Visual identity stays
Ember Atelier. Product moat stays **NixOS-native** (module, generations,
rebuild panels, Home Manager).

Sources: [tuiui](https://github.com/jaylfc/tuiui),
[tuidesk](https://github.com/portvex/tuidesk),
[desktop-tui](https://github.com/Julien-cpsn/desktop-tui),
[tmux](https://github.com/tmux/tmux),
[Zellij](https://zellij.dev/), plus later optional
[term.everything](https://github.com/mmulet/term.everything).

### Priority A — steal hard (credibility jump)

| Idea | From | Our improvement |
|------|------|-----------------|
| Daemon + thin client (detach/reattach; apps survive UI reload) | tuiui, tuidesk, **tmux** | Same model; expose as NixOS user service + optional getty session |
| Faithful per-window terminal (`alacritty_terminal` or equal) | tuiui, tuidesk | Correct btop/vim/yazi; do not hand-roll VT forever |
| Prefix / leader keymap (`Ctrl+Space` then key) | tuiui, tuidesk, **tmux** | Configurable prefix; Ember-styled in-app cheat sheet |
| Mouse passthrough into apps; chrome eats title/border/dock | tuiui | Required with our hard mouse requirement |
| Session save/restore (windows, cwd, geometry, desktops) | tuidesk, **Zellij** resurrection, tmux-resurrect | Built-in (not a plugin); optional restore of running commands |
| Layout modes per workspace (tile / master-stack / monocle / grid / float) | tuidesk | Tiling default; float later; Nix/HM-declarable layouts |
| OSC 52 clipboard to host (+ middle-click paste) | tuidesk, tuiui | Plus clipboard history panel (Klipper-like) |
| Status tray with host popovers (vol / net / bt / battery) | tuiui | Wire to NixOS/sysfs/NetworkManager; show **generation** chip |
| Bell → dock attention + notification center | tuiui | Also surface `nixos-rebuild` / systemd unit events |
| CLI / IPC control plane (`msg`, launch, tile, theme) | tuidesk, tuiui, **tmux** control mode | First-class for scripts, agents, and flakes |
| Declarative app shortcuts + path pickers as args | desktop-tui | `[[apps]]` in TOML **and** Home Manager options |

### Priority B — polish that compounds

| Idea | From | Our improvement |
|------|------|-----------------|
| Alt+Tab switcher + overview (Mission Control) | tuidesk | Accent focus rings; filter by title |
| Kickoff menu + Runner (calc, windows, man, actions) | tuidesk | Runner also: generations, units, `nix` queries |
| In-app settings, live preview, preserve TOML comments | tuidesk | Night/Print live toggle here |
| Window rules by command/title | tuidesk | HM-friendly `[[rules]]` |
| On-screen key hints / modes | **Zellij** | Discoverability without leaving Ember chrome |
| Named sessions + session picker | **tmux**, **Zellij** | `desktop-tui ls/attach -S work` |
| Declarative project layouts (file → panes/apps) | **Zellij** KDL, tmuxinator | TOML or Nix-native layout modules |
| Floating + pinned “scratch” panes | **Zellij**, tmux 3.7+ | Overlay monitors without breaking tile tree |
| Copy-mode (vi motions, search scrollback) | **tmux**, tuidesk | Per-window history search |
| Synchronized input to multiple panes | **tmux** `synchronize-panes` | Optional “broadcast” for fleet/ops |
| Multiple clients on one session | **tmux** | Attach from local TTY and SSH at once |
| Hot-reload config | tuidesk, Zellij | `desktop-tui reload` without killing apps |
| Curated installed-app catalogue | tuiui, tuidesk | Filter by `$PATH` + nix profile / system path |
| gpm mouse on bare Linux VT | tuiui | Needed for true TTY login sessions |
| Simple/focus view (one app, keep bar/dock) | tuiui | Focus mode without leaving the DE |

### Priority C — later / optional

| Idea | From | Notes |
|------|------|--------|
| Image protocol pass-through (Kitty/Sixel) | tuiui, tuidesk | After WM core |
| Desktop icons / wallpaper widgets | tuiui, tuidesk | Candy |
| Plugin system (WASM or Lua) | Zellij, tuidesk | After stable IPC API |
| Web client | Zellij | Nice-to-have remote view |
| GUI-in-TTY compositor embed | term.everything | Post–pure-TUI DE |
| Full app-store installer | tuiui | Nix already installs software |
| Multi-machine session switcher | tuiui | After local DE is excellent |

### Steal from tmux (multiplexer bedrock)

tmux is not a DE, but it owns session reliability. Take:

1. **Server owns state; client is disposable** — detach ≠ kill.
2. **Sessions → windows → panes** hierarchy — map to our
   **sessions → workspaces → tiled windows**.
3. **Prefix key discipline** — never fight the focused app’s bindings.
4. **Scriptability** — `list-sessions`, `send-keys`, hooks, control mode →
   our `desktop-tui msg` / JSON IPC.
5. **Multi-client attach** — same desktop on two terminals.
6. **Copy-mode + scrollback** — first-class reading history.
7. **Synchronize panes** — optional broadcast input.
8. **Layout apply/reapply** — even if we outgrow tmux’s layout language.

Improve on tmux: real window titles/chrome, dock, launcher, notifications,
mouse-as-DE, NixOS system surfaces — tmux has none of that as product.

### Steal from Zellij (modern workspace UX)

1. **On-screen key hints** — mode-aware cheat strip (Ember faint/accent).
2. **Built-in session resurrection** — layout (+ optional commands) after
   crash/reboot without a third-party plugin.
3. **Declarative layouts as files** — project desks one command away;
   prefer TOML/Nix over inventing KDL unless we embed Zellij.
4. **Floating / stacked / pinned panes** — scratch terminals over tiles.
5. **Session manager UI** — pick/rename/kill sessions visually.
6. **Plugins as UI panes** — long-term: status widgets as loadable modules
   (our bar pieces could start in-process, grow to plugins).
7. **Friendly defaults** — usable before a 200-line config.

Improve on Zellij: desktop metaphor (title bars, dock, tray popovers,
overview), NixOS integration, Ember Atelier theming, system notifications.

### Build order (steal-driven roadmap)

1. **alacritty_terminal + daemon/client + session restore**
2. **Prefix keymap + mouse passthrough + OSC 52**
3. **Workspaces + layout modes + Alt+Tab / overview**
4. **Tray popovers + notifications + CLI `msg`**
5. **NixOS module + generations/rebuild panels + Home Manager options**
6. **App catalogue**: PATH + Flatpak + `.desktop` discovery; `pty` launch solid;
   `gui` via reuse-display then nested compositor; Pin local/curl binaries
7. **Zellij-style hints, floating/pinned scratch, layout files**
8. **Polish**: gpm, images, plugins, optional GUI-in-TTY embed

## Stack

- `ratatui` + `crossterm`
- PTY: start simple; target **`alacritty_terminal`** (or equal) for fidelity
- Session: daemon + client IPC (tmux-like)
- Config: TOML under `~/.config/desktop-tui/` (+ future Home Manager module)
- Packaging: `flake.nix` with `devShell`, package, and later NixOS module

## Repo layout (target)

```
flake.nix
Cargo.toml
src/
  main.rs
  app.rs          # event loop / mode
  theme.rs        # Night / Print Ember Atelier palettes + toggle
  ui/             # bar, launcher, workspace chrome
  wm/             # layout, focus, windows
  pty/            # child terminals
  sys/            # status probes (NixOS-aware)
  config.rs
VISION.md
CLAUDE.md
README.md
```
