# Lab — isolated test beds

## `nixos-container` (`dtui-lab`)

Primary place to smoke Desktop_TUI without fighting the host chat TTY.

See [nixos-container/README.md](nixos-container/README.md).

### Steady loop (do not rush)

1. Edit and `cargo build` on the host (or via `nix develop`).
2. `./lab/nixos-container/sync-into-container.sh`
3. `./lab/nixos-container/smoke-ipc.sh` — headless IPC regression.
4. For attach feel: `machinectl login dtui-lab` then run daemon + attach as `tester`.
5. Fix one slice at a time; keep validators green (`scripts/validate-*.sh`).

Host multiplexers (tmux/Screen) are optional. Prefer the container for “does the DE work.”
