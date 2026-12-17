self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.programs.lorena-core;
in
{
  options.programs.lorena-core = {
    enable = lib.mkEnableOption "Lorena Core (motor y daemon Rust unificado bajo Doctrina Lorena)";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.lorena-core;
      description = "Paquete lorena-core a instalar.";
    };

    daemon.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Ejecutar lorena-core daemon como servicio systemd de usuario (excluido en KDE Plasma).";
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [
      cfg.package
    ];

    systemd.user.services.lorena-core = lib.mkIf cfg.daemon.enable {
      Unit = {
        Description = "Lorena Core — Unified Rust Daemon (colors, wallpaper, launcher, sync)";
        PartOf = [ "graphical-session.target" ];
        After = [ "graphical-session.target" ];
        ConditionEnvironment = "!KDE_FULL_SESSION";
      };

      Service = {
        ExecStart = "${lib.getExe cfg.package} daemon";
        Restart = "on-failure";
        RestartSec = 2;
      };

      Install = {
        WantedBy = [ "graphical-session.target" ];
      };
    };
  };
}
