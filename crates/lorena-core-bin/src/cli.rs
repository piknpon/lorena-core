use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "lorena-core",
    version,
    about = "Unified Rust core & lightweight daemon under Doctrina Lorena"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Commands,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    /// Ejecuta el daemon ligero en segundo plano (watchers + IPC socket)
    Daemon,
    /// Motor de paletas y tematización (ColorService)
    Colors {
        #[command(subcommand)]
        action: ColorsAction,
    },
    /// Motor de sincronización Syncthing + Rclone VFS (SyncService)
    Sync {
        #[command(subcommand)]
        action: SyncAction,
    },
    /// Motor de biblioteca de wallpapers, thumbnails SIMD y awww/swww (WallpaperService)
    Wallpaper {
        #[command(subcommand)]
        action: WallpaperAction,
    },
    /// Consultas y puente IPC para Launcher (@files / @apps)
    Launcher {
        #[command(subcommand)]
        action: LauncherAction,
    },
    /// Snapshot pasivo de información del sistema (SystemInfoService / OsdService LEDs)
    Sysinfo {
        #[command(subcommand)]
        action: SysinfoAction,
    },
    /// Motor de clima Open-Meteo + geocoding + caché (WeatherService)
    Weather {
        #[command(subcommand)]
        action: WeatherAction,
    },
    /// Motor de red NetworkManager vía D-Bus (NetworkService)
    Network {
        #[command(subcommand)]
        action: NetworkAction,
    },
}

#[derive(Subcommand)]
pub(crate) enum ColorsAction {
    Refresh,
    Apply {
        name: String,
        #[arg(long)]
        mode: Option<String>,
    },
    Generate {
        engine: String,
        #[arg(default_value = "")]
        wallpaper: String,
        #[arg(long)]
        scheme: Option<String>,
        #[arg(long)]
        contrast: Option<f64>,
        #[arg(long)]
        mode: Option<String>,
    },
    ToggleMode,
    CycleAccent,
    SetScheme {
        scheme: String,
    },
    ToggleAutoSync,
    Save {
        name: String,
    },
    Delete {
        slug: String,
    },
    ListPresets,
}

#[derive(Subcommand)]
pub(crate) enum SyncAction {
    Refresh,
    Syncthing {
        action: String,
        #[arg(default_value = "")]
        folder: String,
    },
    Rclone {
        action: String,
        #[arg(default_value = "")]
        remote: String,
    },
    SetTab {
        tab: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum WallpaperAction {
    Scan,
    Set {
        path: String,
        #[arg(long)]
        restore: bool,
    },
    Next,
    Prev,
    Random,
    Import {
        path: String,
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        apply: bool,
    },
    SetAvatar {
        path: String,
    },
    CreateCategory {
        name: String,
    },
    MoveCategory {
        path: String,
        category: String,
    },
    SetOption {
        key: String,
        value: String,
    },
    EnsureDaemon,
}

#[derive(Subcommand)]
pub(crate) enum LauncherAction {
    Query {
        mode: String,
        #[arg(default_value = "")]
        query: String,
        #[arg(long, default_value_t = 24)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        seq: u64,
    },
    RecordLaunch {
        id: String,
    },
    Reindex,
    /// Puente persistente stdin/stdout ↔ Unix socket IPC (0 forks por tecla desde QML)
    Bridge,
}

#[derive(Subcommand)]
pub(crate) enum SysinfoAction {
    /// Actualiza y publica `$XDG_RUNTIME_DIR/lorena-core/sysinfo.json`
    Refresh,
    /// Imprime el snapshot actual en JSON por stdout
    Status,
    /// Lee y publica `$XDG_RUNTIME_DIR/lorena-core/leds.json` (CapsLock/NumLock)
    Leds,
}

#[derive(Subcommand)]
pub(crate) enum WeatherAction {
    Refresh {
        #[arg(long)]
        force: bool,
    },
    ToggleUnit,
    Auto,
    SetLocation {
        name: String,
        #[arg(allow_hyphen_values = true)]
        latitude: f64,
        #[arg(allow_hyphen_values = true)]
        longitude: f64,
        #[arg(long, default_value = "")]
        detail: String,
    },
    Search {
        query: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum NetworkAction {
    Refresh,
    Scan,
    ToggleWifi,
    Connect {
        ssid: String,
    },
    Reconnect,
}
