{ config, pkgs, lib, ... }:
{
  boot.isContainer = true;
  networking.hostName = "dtui-lab";
  networking.useDHCP = false;
  networking.firewall.enable = false;
  time.timeZone = "America/New_York";

  environment.systemPackages = with pkgs; [
    bashInteractive
    coreutils
    util-linux
    screen
    tmux
    git
    ripgrep
    jq
    python3
    rustc
    cargo
    rustfmt
    clippy
    pkg-config
    openssl
    gcc
    tree
    less
    which
    procps
    psmisc
    file
  ];

  users.mutableUsers = true;
  users.users.tester = {
    isNormalUser = true;
    home = "/home/tester";
    description = "Desktop_TUI test user";
    extraGroups = [ "wheel" ];
    initialPassword = "tester";
  };
  users.users.root.initialPassword = "root";
  security.sudo.wheelNeedsPassword = false;
  services.getty.autologinUser = "tester";

  # /opt/Desktop_Tui is filled by sync-into-container.sh on the host.
  systemd.tmpfiles.rules = [
    "d /opt/Desktop_Tui 0755 root root -"
    "d /run/user/1000 0700 tester users -"
    "L+ /repo - - - - /opt/Desktop_Tui"
    "L+ /home/tester/Desktop_Tui - - - - /opt/Desktop_Tui"
  ];

  environment.etc."dtui-lab-README".text = ''
    Desktop_TUI lab (dtui-lab)
    User: tester / tester
    Tree: /opt/Desktop_Tui  (also /repo)
    Sync from host: lab/nixos-container/sync-into-container.sh
    Smoke:          lab/nixos-container/smoke-ipc.sh
  '';

  system.stateVersion = "24.11";
}
