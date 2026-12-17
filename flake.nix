{
  description = "lorena-core — Unified Rust engine & lightweight daemon under Doctrina Lorena (colors, wallpaper, launcher, sync)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          lorena-core = pkgs.callPackage ./nix/package.nix { };
        in
        {
          default = lorena-core;
          inherit lorena-core;
        }
      );

      overlays.default = final: _prev: {
        lorena-core = final.callPackage ./nix/package.nix { };
      };

      homeManagerModules.default = import ./nix/hm-module.nix self;

      devShells = forAllSystems (
        pkgs:
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              cargo
              rustc
              rustfmt
              clippy
              rust-analyzer
              pkg-config
              gcc
            ];
          };
        }
      );
    };
}
