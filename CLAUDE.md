# Claude instructions — Desktop_TUI

You are implementing a **full TTY desktop shell for NixOS** in this empty
repo. Read `VISION.md` first.

## Constraints

- Language: **Rust**, UI: **ratatui** + **crossterm**.
- Provide a **Nix flake** (`devShell` + package). Host may not have
  rustc/cargo on PATH; use `nix develop` or write the flake so `nix build`
  works.
- Prefer small, compiling increments. Keep the main loop readable.
- Do not ask the user for confirmation on routine file/shell work; this
  session is intended to run unrestricted.
- Leave unrelated files alone. This repo starts empty aside from vision docs.
- **Quality bar:** No `TODO` / `FIXME` / “simplified” / “for later” for
  anything in the current slice. `cargo build` alone is not done. Add or run
  scripts that validate behavior (daemon ps/kill/IPC). Untested = unfinished.
- **`scripts/validate-terminal.sh` is LOCKED.** It is a live daemon →
  launch ANSI → `dump-grid` → kill test. Do **not** replace its assertions
  with source `grep`s. If it fails, fix Rust/IPC/parser — not the script’s
  pass criteria. Keep `scripts/validate-daemon.sh` green too.
- **Theme:** Ember Atelier from flake-management (`web/src/app.css`). Support
  **Night** (default) and **Print** with a runtime toggle (e.g. key `t`) and
  persist in config. See the Theme section in `VISION.md` for hex tokens.
  Brand mark: `◇`.
- **Mouse:** Hard requirement. See the Mouse section in `VISION.md`. Enable
  crossterm mouse capture; click-to-focus, launcher/dock clicks, scroll;
  restore terminal (mouse off) on exit.
- **Window titles:** Hard requirement. Every window has a title bar (focus
  mark, title text, control stubs). Prefer launch name, then OSC 0/2 from
  the PTY, then command+pid. See Window titles in `VISION.md`.
- **Tiling:** Default layout is tiling splits that fill the workspace; floating
  is post-MVP. See Tiling and layout in `VISION.md`.
- **Prior art:** Follow the Steal list in `VISION.md` (tuiui, tuidesk,
  desktop-tui, tmux, Zellij). Borrow behavior, do not fork their code or
  themes. Prefer the Priority A build order when choosing next features.
- **Apps:** See Apps, installs, and launch kinds in `VISION.md`. Support
  Flatpak / nixpkgs / PATH (curl, cargo) / AppImage / `.desktop` as sources;
  launch kinds `pty` | `gui` | `shell`. GUI needs a display backend — never
  fake a GTK app inside a raw PTY.

## First task

Scaffold and get a runnable MVP:

1. `Cargo.toml` + module skeleton from `VISION.md`.
2. `flake.nix` with rustc/cargo/clippy/rust-analyzer in the dev shell.
3. App that draws a status bar + empty workspace + launcher overlay toggled
   by `/` or `Ctrl-Space`.
4. At least one child PTY terminal pane (shell) that accepts keyboard input
   when focused.
5. `README.md` with `nix develop` / `cargo run` instructions.
6. Prove it builds (`nix develop -c cargo build` or equivalent).

After the MVP compiles, improve tiling/focus and NixOS status probes.
