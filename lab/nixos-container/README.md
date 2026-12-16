# dtui-lab — NixOS container

Imperative container for Desktop_TUI IPC and TTY smoke.

## Quick status

```bash
sudo nixos-container status dtui-lab
sudo nixos-container start dtui-lab
sudo nixos-container stop dtui-lab
```

## Create (once)

```bash
sudo nixos-container create dtui-lab \
  --config-file lab/nixos-container/configuration.nix
sudo nixos-container start dtui-lab
./lab/nixos-container/sync-into-container.sh
```

## After every host rebuild

```bash
# with NIX_LDFLAGS space fix if needed on this host:
nix develop -c cargo build
./lab/nixos-container/sync-into-container.sh
./lab/nixos-container/smoke-ipc.sh
./lab/nixos-container/smoke-attach.sh
```

## Interactive attach

Automated PTY attach smoke: `./lab/nixos-container/smoke-attach.sh`.

Manual console:

```bash
machinectl login dtui-lab
# logged in as tester (autologin on console getty)
export XDG_RUNTIME_DIR=/run/user/1000
/repo/target/debug/desktop-tui daemon &
/repo/target/debug/desktop-tui attach
```

Or: `sudo nixos-container root-login dtui-lab`

## Credentials

- User: `tester` / `tester` (wheel, passwordless sudo)
- Root: `root` / `root`

## Layout inside the container

| Path | Role |
|------|------|
| `/opt/Desktop_Tui` | Synced tree from host |
| `/repo` | Symlink → `/opt/Desktop_Tui` |
| `~/Desktop_Tui` | Same for `tester` |

Host paths with spaces do not bind-mount reliably here; sync-copy is intentional.
