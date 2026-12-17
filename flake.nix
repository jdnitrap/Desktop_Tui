{
  description = "Desktop TUI - TTY desktop shell for NixOS";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    let
      desktopTuiModule = { config, lib, pkgs, ... }:
        let
          cfg = config.programs.desktop-tui;
        in
        {
          options.programs.desktop-tui = {
            enable = lib.mkEnableOption "Desktop TUI - TTY desktop shell";

            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${pkgs.system}.default;
              description = "The desktop-tui package to use";
            };

            daemon = {
              enable = lib.mkEnableOption "Run desktop-tui daemon as a systemd user service";
            };
          };

          config = lib.mkMerge [
            (lib.mkIf cfg.enable {
              environment.systemPackages = [ cfg.package ];
            })
            (lib.mkIf (cfg.enable && cfg.daemon.enable) {
              systemd.user.services.desktop-tui-daemon = {
                description = "Desktop TUI daemon";
                wantedBy = [ "default.target" ];
                serviceConfig = {
                  ExecStart = "${cfg.package}/bin/desktop-tui daemon";
                  Restart = "on-failure";
                  RestartSec = "2";
                };
              };
            })
          ];
        };

      desktopTuiHomeModule = { config, lib, pkgs, ... }:
        let
          cfg = config.programs.desktop-tui;
          appsToToml = apps:
            lib.concatMapStrings (app: ''
              [[apps]]
              name = "${app.name}"
              command = "${app.command}"
              ${lib.optionalString (app.args != []) "args = [${lib.concatMapStrings (arg: "\"${arg}\", ") app.args}]"}
              kind = "${app.kind}"

            '') apps;
        in
        {
          options.programs.desktop-tui = {
            enable = lib.mkEnableOption "Desktop TUI - TTY desktop shell";

            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${pkgs.system}.default;
              description = "The desktop-tui package to use";
            };

            daemon = {
              enable = lib.mkEnableOption "Run desktop-tui daemon as a systemd user service";
            };

            apps = lib.mkOption {
              type = lib.types.listOf (lib.types.submodule {
                options = {
                  name = lib.mkOption { type = lib.types.str; };
                  command = lib.mkOption { type = lib.types.str; };
                  args = lib.mkOption { type = lib.types.listOf lib.types.str; default = []; };
                  kind = lib.mkOption {
                    type = lib.types.enum [ "pty" "gui" "shell" ];
                    default = "pty";
                  };
                };
              });
              default = [];
              description = "Declarative apps merged into the Desktop TUI launcher";
            };
          };

          config = lib.mkMerge [
            (lib.mkIf cfg.enable {
              home.packages = [ cfg.package ];
            })
            (lib.mkIf (cfg.enable && cfg.apps != []) {
              xdg.configFile."desktop-tui/apps.d/hm-apps.toml".text = appsToToml cfg.apps;
            })
            (lib.mkIf (cfg.enable && cfg.daemon.enable) {
              systemd.user.services.desktop-tui-daemon = {
                Unit = {
                  Description = "Desktop TUI daemon";
                };
                Service = {
                  ExecStart = "${cfg.package}/bin/desktop-tui daemon";
                  Restart = "on-failure";
                  RestartSec = "2";
                };
                Install = {
                  WantedBy = [ "default.target" ];
                };
              };
            })
          ];
        };
    in
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
        };
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            rustc
            cargo
            rust-analyzer
            rustfmt
            clippy
            pkg-config
            openssl
          ];
          RUST_BACKTRACE = "1";
          shellHook = ''
            export NIX_LDFLAGS=""
          '';
        };

        packages.default = pkgs.rustPlatform.buildRustPackage rec {
          pname = "desktop-tui";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = with pkgs; [
            pkg-config
          ];

          buildInputs = with pkgs; [
            openssl
          ];

          meta = {
            description = "Full TTY desktop shell for NixOS with tiling windows, launcher, and system integration";
            homepage = "https://github.com/nixos/desktop-tui";
            license = pkgs.lib.licenses.mit;
            maintainers = [ ];
            platforms = pkgs.lib.platforms.linux;
          };
        };

        packages.desktop-tui = self.packages.${system}.default;

        packages.desktop-tui-gpm = pkgs.rustPlatform.buildRustPackage rec {
          pname = "desktop-tui-gpm";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = with pkgs; [
            pkg-config
          ];

          buildInputs = with pkgs; [
            openssl
          ];

          cargoBuildFlags = [ "--features" "gpm" ];

          meta = {
            description = "Full TTY desktop shell for NixOS with tiling windows, launcher, system integration, and optional GPM mouse support";
            homepage = "https://github.com/nixos/desktop-tui";
            license = pkgs.lib.licenses.mit;
            maintainers = [ ];
            platforms = pkgs.lib.platforms.linux;
          };
        };
      }
    ) // {
      nixosModules.default = desktopTuiModule;
      nixosModules.desktop-tui = desktopTuiModule;
      homeManagerModules.default = desktopTuiHomeModule;
      homeManagerModules.desktop-tui = desktopTuiHomeModule;
    };
}
