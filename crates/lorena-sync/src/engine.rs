use crate::rclone::{self, RcloneRemote};
use crate::syncthing::{self, SyncthingFolder};
use crate::systemd;
use lorena_common::{CoreError, CoreResult, LorenaPaths, read_json_optional, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::env;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPrefs {
    #[serde(default = "default_cache_size")]
    pub vfs_cache_max_size: String,
    #[serde(default = "default_tab")]
    pub active_tab: String,
}

fn default_cache_size() -> String {
    "4G".into()
}
fn default_tab() -> String {
    "syncthing".into()
}

impl Default for SyncPrefs {
    fn default() -> Self {
        Self { vfs_cache_max_size: default_cache_size(), active_tab: default_tab() }
    }
}

/// Snapshot publicado en `$XDG_RUNTIME_DIR/lorena-core/sync.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncRuntimeState {
    pub syncthing_available: bool,
    pub rclone_available: bool,
    pub syncthing_running: bool,
    pub syncthing_device_id: String,
    pub syncthing_connected_devices: u32,
    pub syncthing_total_devices: u32,
    pub syncthing_folders: Vec<SyncthingFolder>,
    pub remotes: Vec<RcloneRemote>,
    pub vfs_cache_max_size: String,
    pub active_tab: String,
    pub cache_size_text: String,
    pub mounted_count: usize,
    pub is_syncing: bool,
    pub any_active: bool,
    pub bar_label: String,
    pub active_summary: String,
    pub status_message: String,
}

fn cmd_exists(bin: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|d| d.join(bin).is_file())
}

pub struct SyncEngine {
    paths: LorenaPaths,
}

impl SyncEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        Self { paths }
    }

    pub fn load_prefs(&self) -> SyncPrefs {
        read_json_optional(&self.paths.sync_state_file()).unwrap_or_default()
    }

    pub fn save_prefs(&self, prefs: &SyncPrefs) -> CoreResult<()> {
        write_json_atomic(&self.paths.sync_state_file(), prefs)
    }

    pub async fn refresh(&self, status_message: &str) -> CoreResult<SyncRuntimeState> {
        let prefs = self.load_prefs();
        let syncthing_available = cmd_exists("syncthing");
        let rclone_available = cmd_exists("rclone");

        let syncthing_running =
            if syncthing_available { systemd::is_unit_active("syncthing.service").await } else { false };

        let mut snap = syncthing::SyncthingSnapshot::default();
        if syncthing_running
            && let Some(xml) = syncthing::find_config_xml(&self.paths)
            && let Ok(cfg) = syncthing::parse_config_xml(&xml)
            && let Ok(s) = syncthing::query_snapshot(&cfg).await
        {
            snap = s;
        }

        let remotes = if rclone_available { rclone::list_remotes(&self.paths).await } else { Vec::new() };

        let cache_dir = self.paths.rclone_cache_dir();
        let cache_bytes = tokio::task::spawn_blocking(move || rclone::dir_size_bytes(&cache_dir))
            .await
            .unwrap_or(0);
        let cache_size_text = rclone::format_bytes(cache_bytes);

        let mounted_count = remotes.iter().filter(|r| r.mounted).count();
        let is_syncing =
            syncthing_running && snap.folders.iter().any(|f| f.state == "syncing" || f.state == "scanning");
        let any_active = syncthing_running || mounted_count > 0;

        let bar_label = if is_syncing {
            "󰓦 sync".into()
        } else if syncthing_running && mounted_count > 0 {
            format!("󰓦 {mounted_count}")
        } else if mounted_count > 0 {
            format!("󰅟 {mounted_count}")
        } else if syncthing_running {
            "󰓦".into()
        } else {
            String::new()
        };

        let mut parts = Vec::new();
        if syncthing_running {
            parts.push(if is_syncing { "ST Sync" } else { "ST On" }.to_string());
        }
        if mounted_count > 0 {
            parts.push(format!("{mounted_count} {}", if mounted_count == 1 { "nube" } else { "nubes" }));
        }
        let active_summary = if parts.is_empty() { "Manual · Off".into() } else { parts.join(" · ") };

        let state = SyncRuntimeState {
            syncthing_available,
            rclone_available,
            syncthing_running,
            syncthing_device_id: snap.device_id,
            syncthing_connected_devices: snap.connected_devices,
            syncthing_total_devices: snap.total_devices,
            syncthing_folders: snap.folders,
            remotes,
            vfs_cache_max_size: prefs.vfs_cache_max_size,
            active_tab: prefs.active_tab,
            cache_size_text,
            mounted_count,
            is_syncing,
            any_active,
            bar_label,
            active_summary,
            status_message: status_message.to_string(),
        };

        write_json_atomic(&self.paths.runtime_sync_file(), &state)?;
        Ok(state)
    }

    pub async fn syncthing_action(&self, action: &str, folder: Option<&str>) -> CoreResult<SyncRuntimeState> {
        match action {
            "start" => {
                systemd::start_unit("syncthing.service").await?;
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                self.refresh("Syncthing iniciado").await
            }
            "stop" => {
                systemd::stop_unit("syncthing.service").await?;
                self.refresh("Syncthing detenido").await
            }
            "restart" => {
                systemd::restart_unit("syncthing.service").await?;
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                self.refresh("Syncthing reiniciado").await
            }
            "toggle" => {
                if systemd::is_unit_active("syncthing.service").await {
                    systemd::stop_unit("syncthing.service").await?;
                    self.refresh("Syncthing detenido").await
                } else {
                    systemd::start_unit("syncthing.service").await?;
                    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                    self.refresh("Syncthing iniciado").await
                }
            }
            "rescan" => {
                let xml = syncthing::find_config_xml(&self.paths)
                    .ok_or_else(|| CoreError::NotFound("Syncthing config.xml not found".into()))?;
                let cfg = syncthing::parse_config_xml(&xml)?;
                syncthing::rescan(&cfg, folder).await?;
                self.refresh("Re-escaneo solicitado").await
            }
            "pause" | "resume" => {
                let fid = folder
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("folder id requerido".into()))?;
                let xml = syncthing::find_config_xml(&self.paths)
                    .ok_or_else(|| CoreError::NotFound("Syncthing config.xml not found".into()))?;
                let cfg = syncthing::parse_config_xml(&xml)?;
                syncthing::set_folder_paused(&cfg, fid, action == "pause").await?;
                let msg = if action == "pause" {
                    format!("Carpeta {fid} pausada")
                } else {
                    format!("Carpeta {fid} reanudada")
                };
                self.refresh(&msg).await
            }
            _ => self.refresh("").await,
        }
    }

    pub async fn rclone_action(&self, action: &str, remote: Option<&str>) -> CoreResult<SyncRuntimeState> {
        let mut prefs = self.load_prefs();
        match action {
            "mount" => {
                let rem = remote
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("remote requerido".into()))?;
                let res = rclone::mount_remote(&self.paths, rem, &prefs.vfs_cache_max_size).await?;
                let msg = match res.as_str() {
                    "MOUNTED" => "✓ Nube montada con caché VFS",
                    "ALREADY" => "Nube ya montada",
                    _ => "No respondió el montaje (revisa rclone config)",
                };
                self.refresh(msg).await
            }
            "unmount" => {
                let rem = remote
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("remote requerido".into()))?;
                rclone::unmount_remote(&self.paths, rem).await?;
                self.refresh("").await
            }
            "unmount-all" => {
                rclone::unmount_all(&self.paths).await?;
                self.refresh("").await
            }
            "clear-cache" => {
                let cur = self.refresh("").await?;
                if cur.mounted_count > 0 {
                    return self.refresh("Desmonta las nubes antes de limpiar la caché").await;
                }
                rclone::clear_cache(&self.paths)?;
                self.refresh("✓ Caché VFS limpiada").await
            }
            "cycle-cache-size" => {
                let sizes = ["2G", "4G", "8G", "16G"];
                let idx = sizes.iter().position(|&s| s == prefs.vfs_cache_max_size).unwrap_or(1);
                prefs.vfs_cache_max_size = sizes[(idx + 1) % sizes.len()].to_string();
                self.save_prefs(&prefs)?;
                let msg = format!("Tope caché VFS: {} (aplica al próximo montaje)", prefs.vfs_cache_max_size);
                self.refresh(&msg).await
            }
            _ => self.refresh("").await,
        }
    }

    pub async fn set_tab(&self, tab: &str) -> CoreResult<SyncRuntimeState> {
        let mut prefs = self.load_prefs();
        if tab == "syncthing" || tab == "rclone" {
            prefs.active_tab = tab.to_string();
            self.save_prefs(&prefs)?;
        }
        self.refresh("").await
    }
}
