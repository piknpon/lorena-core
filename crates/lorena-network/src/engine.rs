use crate::nm;
use lorena_common::{CoreResult, LorenaPaths, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiNetwork {
    pub in_use: bool,
    pub ssid: String,
    pub signal: u8,
    pub security: String,
}

/// Snapshot pasivo publicado en `$XDG_RUNTIME_DIR/lorena-core/network.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSnapshot {
    pub connected: bool,
    pub connection_type: String,
    pub connection_name: String,
    pub device_name: String,
    pub has_wifi: bool,
    pub wifi_enabled: bool,
    pub scanning_wifi: bool,
    pub wifi_networks: Vec<WifiNetwork>,
    pub icon: String,
    pub subtitle: String,
}

pub struct NetworkEngine {
    paths: LorenaPaths,
}

impl NetworkEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        Self { paths }
    }

    pub async fn refresh(&self, include_wifi_list: bool) -> CoreResult<NetworkSnapshot> {
        let status = nm::read_status().await.unwrap_or_default();
        let wifi_networks = if include_wifi_list && status.has_wifi && status.wifi_enabled {
            if let Some(ref wp) = status.wifi_device_path {
                nm::list_wifi_networks(wp).await
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        let snap = build_snapshot(
            status.connected,
            &status.connection_type,
            &status.connection_name,
            &status.device_name,
            status.has_wifi,
            status.wifi_enabled,
            false,
            wifi_networks,
        );
        write_json_atomic(&self.paths.runtime_network_file(), &snap)?;
        tracing::debug!(
            connected = snap.connected,
            kind = %snap.connection_type,
            name = %snap.connection_name,
            "network.json publicado"
        );
        Ok(snap)
    }

    pub async fn scan_wifi(&self) -> CoreResult<NetworkSnapshot> {
        let status = nm::read_status().await.unwrap_or_default();
        if status.has_wifi && status.wifi_enabled
            && let Some(ref wp) = status.wifi_device_path
        {
            let _ = nm::request_wifi_scan(wp).await;
            tokio::time::sleep(Duration::from_millis(450)).await;
        }
        self.refresh(true).await
    }

    pub async fn toggle_wifi(&self) -> CoreResult<NetworkSnapshot> {
        let status = nm::read_status().await.unwrap_or_default();
        if !status.has_wifi {
            return self.refresh(false).await;
        }
        let target = !status.wifi_enabled;
        if !nm::set_wifi_enabled(target).await {
            let _ = Command::new("nmcli")
                .args(["radio", "wifi", if target { "on" } else { "off" }])
                .status()
                .await;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        self.refresh(target).await
    }

    pub async fn connect_wifi(&self, ssid: &str) -> CoreResult<NetworkSnapshot> {
        let clean = ssid.trim();
        if !clean.is_empty() {
            let _ = Command::new("nmcli")
                .args(["dev", "wifi", "connect", clean])
                .status()
                .await;
        }
        self.refresh(true).await
    }

    pub async fn reconnect_ethernet(&self) -> CoreResult<NetworkSnapshot> {
        let status = nm::read_status().await.unwrap_or_default();
        if !status.device_name.is_empty() {
            let _ = Command::new("nmcli")
                .args(["dev", "disconnect", &status.device_name])
                .status()
                .await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = Command::new("nmcli")
                .args(["dev", "connect", &status.device_name])
                .status()
                .await;
        }
        self.refresh(false).await
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_snapshot(
    connected: bool,
    connection_type: &str,
    connection_name: &str,
    device_name: &str,
    has_wifi: bool,
    wifi_enabled: bool,
    scanning_wifi: bool,
    wifi_networks: Vec<WifiNetwork>,
) -> NetworkSnapshot {
    let icon = if !connected {
        if has_wifi { "󰤭" } else { "󰈂" }
    } else if connection_type == "ethernet" {
        "󰈀"
    } else {
        "󰤨"
    };

    let subtitle = if !connected {
        "Offline".to_string()
    } else if connection_type == "ethernet" {
        "Wired".to_string()
    } else if !connection_name.is_empty() {
        connection_name.to_string()
    } else {
        "Wi-Fi".to_string()
    };

    NetworkSnapshot {
        connected,
        connection_type: connection_type.to_string(),
        connection_name: connection_name.to_string(),
        device_name: device_name.to_string(),
        has_wifi,
        wifi_enabled,
        scanning_wifi,
        wifi_networks,
        icon: icon.to_string(),
        subtitle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_icons_and_subtitles() {
        let eth = build_snapshot(true, "ethernet", "Wired connection 1", "enp3s0", false, false, false, vec![]);
        assert_eq!(eth.icon, "󰈀");
        assert_eq!(eth.subtitle, "Wired");

        let wifi = build_snapshot(true, "wifi", "MiRed", "wlan0", true, true, false, vec![]);
        assert_eq!(wifi.icon, "󰤨");
        assert_eq!(wifi.subtitle, "MiRed");

        let off = build_snapshot(false, "offline", "Offline", "", true, false, false, vec![]);
        assert_eq!(off.icon, "󰤭");
        assert_eq!(off.subtitle, "Offline");
    }
}
