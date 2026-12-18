use std::env;
use std::path::PathBuf;

/// Rutas XDG estandarizadas de Familia Eamm Shell.
#[derive(Debug, Clone)]
pub struct LorenaPaths {
    pub home: PathBuf,
    pub config_home: PathBuf,
    pub state_home: PathBuf,
    pub data_home: PathBuf,
    pub cache_home: PathBuf,
    pub runtime_dir: PathBuf,
}

impl LorenaPaths {
    pub fn detect() -> Self {
        let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));

        let config_home = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));

        let state_home = env::var_os("XDG_STATE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/state"));

        let data_home = env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));

        let cache_home = env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"));

        let runtime_dir = env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);

        Self { home, config_home, state_home, data_home, cache_home, runtime_dir }
    }

    pub fn shell_state_dir(&self) -> PathBuf {
        self.state_home.join("eamm-shell")
    }

    pub fn colors_dir(&self) -> PathBuf {
        self.shell_state_dir().join("colors")
    }

    pub fn colors_state_file(&self) -> PathBuf {
        self.shell_state_dir().join("colors-state.json")
    }

    pub fn home_state_file(&self) -> PathBuf {
        self.shell_state_dir().join("home-state.json")
    }

    pub fn sync_state_file(&self) -> PathBuf {
        self.shell_state_dir().join("sync-state.json")
    }

    pub fn weather_state_file(&self) -> PathBuf {
        self.shell_state_dir().join("weather-state.json")
    }

    pub fn shell_data_dir(&self) -> PathBuf {
        self.data_home.join("eamm-shell")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.shell_data_dir().join("themes")
    }

    pub fn wallpapers_dir(&self) -> PathBuf {
        self.shell_data_dir().join("wallpapers")
    }

    pub fn wp_thumbs_dir(&self) -> PathBuf {
        self.cache_home.join("eamm-shell/wp-thumbs")
    }

    pub fn rclone_cache_dir(&self) -> PathBuf {
        self.cache_home.join("eamm-rclone")
    }

    pub fn cloud_mount_root(&self) -> PathBuf {
        env::var_os("LORENA_CLOUD_ROOT")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.home.join("Cloud"))
    }

    pub fn obsidian_default_vault(&self) -> PathBuf {
        env::var_os("LORENA_OBSIDIAN_VAULT")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.home.join("Documents/Obsidian/Eamm Notes"))
    }

    pub fn runtime_core_dir(&self) -> PathBuf {
        self.runtime_dir.join("lorena-core")
    }

    pub fn runtime_colors_file(&self) -> PathBuf {
        self.runtime_core_dir().join("colors.json")
    }

    pub fn runtime_wallpapers_file(&self) -> PathBuf {
        self.runtime_core_dir().join("wallpapers.json")
    }

    pub fn runtime_sync_file(&self) -> PathBuf {
        self.runtime_core_dir().join("sync.json")
    }

    pub fn runtime_sysinfo_file(&self) -> PathBuf {
        self.runtime_core_dir().join("sysinfo.json")
    }

    pub fn runtime_leds_file(&self) -> PathBuf {
        self.runtime_core_dir().join("leds.json")
    }

    pub fn runtime_weather_file(&self) -> PathBuf {
        self.runtime_core_dir().join("weather.json")
    }

    pub fn runtime_network_file(&self) -> PathBuf {
        self.runtime_core_dir().join("network.json")
    }

    pub fn ipc_socket_path(&self) -> PathBuf {
        self.runtime_core_dir().join("ipc.sock")
    }

    pub fn launcher_frecency_file(&self) -> PathBuf {
        self.shell_state_dir().join("launcher-frecency.json")
    }
}
