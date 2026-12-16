# Lab — isolated test beds

## `nixos-container` (`dtui-lab`)

Primary place to smoke Desktop_TUI without fighting the host chat TTY.

See [nixos-container/README.md](nixos-container/README.md).

### Steady loop (do not rush)

1. Edit and `cargo build` on the host (or via `nix develop`).
2. `./lab/nixos-container/sync-into-container.sh`
3. `./lab/nixos-container/smoke-ipc.sh` — headless IPC regression.
4. `./lab/nixos-container/smoke-attach.sh` — real-PTY attach (type, Ctrl-D detach, kill).
5. For manual feel: `machinectl login dtui-lab` then daemon + attach as `tester`.
6. Fix one slice at a time; keep validators green (`scripts/validate-*.sh`).

Host multiplexers (tmux/Screen) are optional. Prefer the container for “does the DE work.”

## Stronger isolation (optional)

On-demand Grok machines live at `~/Documents/Grokboxes` (MicroVM / QEMU / nspawn).
Use those when a hard wall or GUI desktop is needed. Day-to-day Desktop_TUI IPC/TTY
smoke stays on `dtui-lab` above.
