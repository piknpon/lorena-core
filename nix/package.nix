{
  lib,
  rustPlatform,
  pkg-config,
}:

rustPlatform.buildRustPackage {
  pname = "lorena-core";
  version = "0.1.0";

  src = lib.cleanSourceWith {
    src = ../.;
    filter =
      path: _type:
      let
        base = baseNameOf path;
      in
      !(lib.elem base [
        "target"
        "build"
        "result"
        ".git"
        ".direnv"
      ]);
  };

  cargoLock = {
    lockFile = ../Cargo.lock;
  };

  nativeBuildInputs = [
    pkg-config
  ];

  meta = with lib; {
    description = "Unified Rust core & lightweight daemon under Doctrina Lorena (colors, wallpaper, launcher, sync)";
    license = with licenses; [
      mit
      asl20
    ];
    platforms = platforms.linux;
    mainProgram = "lorena-core";
  };
}
