# lorena-core

Motor y daemon ligero en **Rust** bajo la **Doctrina Lorena** (*"rápido, inteligente y de bajo consumo"*). Evolución modular de `eamm-core` con lints estrictos de workspace, cero `unsafe` y `lib.rs` delgados.

## Arquitectura (Workspace Rust)

| Crate | Responsabilidad |
| --- | --- |
| `lorena-common` | Escritura atómica (`tmp` + `fsync` + `rename`), rutas XDG (`LorenaPaths`), contrato `Palette`/`ColorsState`, detección Multi-WM y errores tipados (`thiserror`). |
| `lorena-colors` | Presets WCAG Dark/Light, generadores (`matugen`/`wallust`), exportación atómica paralela de targets, OSC a `/dev/pts/*` y recarga en vivo. |
| `lorena-sync` | Cliente HTTP/XML para Syncthing (`reqwest` + `quick-xml`), control D-Bus de `systemd --user` (`zbus`) y montajes Rclone VFS vía `/proc/self/mountinfo`. |
| `lorena-wallpaper` | Escaneo incremental + watcher `notify`, miniaturas SIMD (`fast_image_resize`), copia CoW Btrfs (`reflink-copy`) e integración con `lorena-colors`. |
| `lorena-launcher` | Indexador de archivos (`ignore`) y `.desktop` con fuzzy matching (`nucleo-matcher`) + frecency sobre socket UNIX (`<1ms`). |
| `lorena-core-bin` | Binario CLI y daemon unificado `lorena-core`. |

## Uso rápido

```bash
# Daemon unificado (systemd --user)
lorena-core daemon

# Colores
lorena-core colors apply catppuccin --mode dark
lorena-core colors generate matugen /ruta/al/wallpaper.png
lorena-core colors toggle-mode
lorena-core colors cycle-accent

# Sync
lorena-core sync refresh
lorena-core sync syncthing toggle
lorena-core sync rclone mount gdrive

# Wallpapers
lorena-core wallpaper scan
lorena-core wallpaper set /ruta/al/wallpaper.png
lorena-core wallpaper next
lorena-core wallpaper import /ruta/imagen.jpg --apply

# Launcher (IPC <1ms)
lorena-core launcher query files "lorena nix" --limit 24
lorena-core launcher query apps "foot"
lorena-core launcher bridge
```

## Desarrollo y Verificación

```bash
nix develop
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --check
```

## NixOS / Home Manager

```nix
# En flake.nix
inputs.lorena-core.url = "github:piknpon/lorena-core";

# En Home Manager
imports = [ lorena-core.homeManagerModules.default ];
programs.lorena-core = {
  enable = true;
  daemon.enable = true;
};
```
