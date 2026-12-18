use crate::engine::WifiNetwork;
use std::collections::{HashMap, HashSet};
use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, Value};

const NM_DEVICE_TYPE_ETHERNET: u32 = 1;
const NM_DEVICE_TYPE_WIFI: u32 = 2;
const NM_DEVICE_STATE_ACTIVATED: u32 = 100;

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager",
    default_service = "org.freedesktop.NetworkManager",
    default_path = "/org/freedesktop/NetworkManager"
)]
trait NetworkManager {
    fn get_devices(&self) -> zbus::Result<Vec<OwnedObjectPath>>;

    #[zbus(property)]
    fn wireless_enabled(&self) -> zbus::Result<bool>;

    #[zbus(property)]
    fn set_wireless_enabled(&self, value: bool) -> zbus::Result<()>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.Device",
    default_service = "org.freedesktop.NetworkManager"
)]
trait NmDevice {
    #[zbus(property)]
    fn device_type(&self) -> zbus::Result<u32>;

    #[zbus(property)]
    fn state(&self) -> zbus::Result<u32>;

    #[zbus(property)]
    fn interface(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn active_connection(&self) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.Connection.Active",
    default_service = "org.freedesktop.NetworkManager"
)]
trait NmActiveConnection {
    #[zbus(property)]
    fn id(&self) -> zbus::Result<String>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.Device.Wireless",
    default_service = "org.freedesktop.NetworkManager"
)]
trait NmWirelessDevice {
    fn get_all_access_points(&self) -> zbus::Result<Vec<OwnedObjectPath>>;
    fn request_scan(&self, options: HashMap<String, Value<'_>>) -> zbus::Result<()>;

    #[zbus(property)]
    fn active_access_point(&self) -> zbus::Result<OwnedObjectPath>;
}

#[zbus::proxy(
    interface = "org.freedesktop.NetworkManager.AccessPoint",
    default_service = "org.freedesktop.NetworkManager"
)]
trait NmAccessPoint {
    #[zbus(property)]
    fn ssid(&self) -> zbus::Result<Vec<u8>>;

    #[zbus(property)]
    fn strength(&self) -> zbus::Result<u8>;

    #[zbus(property)]
    fn flags(&self) -> zbus::Result<u32>;

    #[zbus(property)]
    fn wpa_flags(&self) -> zbus::Result<u32>;

    #[zbus(property)]
    fn rsn_flags(&self) -> zbus::Result<u32>;
}

#[derive(Debug, Default)]
pub struct NmStatus {
    pub connected: bool,
    pub connection_type: String,
    pub connection_name: String,
    pub device_name: String,
    pub has_wifi: bool,
    pub wifi_enabled: bool,
    pub wifi_device_path: Option<OwnedObjectPath>,
}

pub async fn read_status() -> Option<NmStatus> {
    let conn = Connection::system().await.ok()?;
    let nm = NetworkManagerProxy::new(&conn).await.ok()?;

    let wifi_enabled = nm.wireless_enabled().await.unwrap_or(false);
    let devices = nm.get_devices().await.unwrap_or_default();

    let mut status = NmStatus {
        connected: false,
        connection_type: "offline".to_string(),
        connection_name: "Offline".to_string(),
        device_name: String::new(),
        has_wifi: false,
        wifi_enabled,
        wifi_device_path: None,
    };

    for dev_path in devices {
        let Ok(builder) = NmDeviceProxy::builder(&conn).path(dev_path.clone()) else {
            continue;
        };
        let Ok(dev) = builder.build().await else {
            continue;
        };

        let dev_type = dev.device_type().await.unwrap_or(0);
        if dev_type == NM_DEVICE_TYPE_WIFI {
            status.has_wifi = true;
            if status.wifi_device_path.is_none() {
                status.wifi_device_path = Some(dev_path.clone());
            }
        }

        if dev_type != NM_DEVICE_TYPE_ETHERNET && dev_type != NM_DEVICE_TYPE_WIFI {
            continue;
        }

        let state = dev.state().await.unwrap_or(0);
        if state != NM_DEVICE_STATE_ACTIVATED {
            continue;
        }

        // Priorizar Ethernet si ya está activo, si no tomar el primer dispositivo activo
        if status.connected && status.connection_type == "ethernet" {
            continue;
        }

        let iface = dev.interface().await.unwrap_or_default();
        let active_name = read_active_connection_id(&conn, dev.active_connection().await.ok()).await;
        let is_eth = dev_type == NM_DEVICE_TYPE_ETHERNET;

        status.connected = true;
        status.connection_type = if is_eth { "ethernet".to_string() } else { "wifi".to_string() };
        status.connection_name = active_name
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| if is_eth { "Wired".to_string() } else { "Wi-Fi".to_string() });
        status.device_name = iface;
    }

    Some(status)
}

async fn read_active_connection_id(conn: &Connection, path: Option<OwnedObjectPath>) -> Option<String> {
    let p = path?;
    if p.as_str() == "/" {
        return None;
    }
    let active = NmActiveConnectionProxy::builder(conn).path(p).ok()?.build().await.ok()?;
    active.id().await.ok()
}

pub async fn request_wifi_scan(wifi_path: &OwnedObjectPath) -> bool {
    let Ok(conn) = Connection::system().await else {
        return false;
    };
    let Ok(builder) = NmWirelessDeviceProxy::builder(&conn).path(wifi_path.clone()) else {
        return false;
    };
    let Ok(wifi) = builder.build().await else {
        return false;
    };
    wifi.request_scan(HashMap::new()).await.is_ok()
}

pub async fn list_wifi_networks(wifi_path: &OwnedObjectPath) -> Vec<WifiNetwork> {
    let Ok(conn) = Connection::system().await else {
        return Vec::new();
    };
    let Ok(builder) = NmWirelessDeviceProxy::builder(&conn).path(wifi_path.clone()) else {
        return Vec::new();
    };
    let Ok(wifi) = builder.build().await else {
        return Vec::new();
    };

    let active_ap = wifi.active_access_point().await.ok();
    let active_ap_str = active_ap.as_ref().map(|p| p.as_str()).unwrap_or("");
    let aps = wifi.get_all_access_points().await.unwrap_or_default();

    let mut raw_nets = Vec::new();
    for ap_path in aps {
        let in_use = !active_ap_str.is_empty() && active_ap_str != "/" && ap_path.as_str() == active_ap_str;
        let Ok(ap_builder) = NmAccessPointProxy::builder(&conn).path(ap_path) else {
            continue;
        };
        let Ok(ap) = ap_builder.build().await else {
            continue;
        };

        let ssid_bytes = ap.ssid().await.unwrap_or_default();
        let ssid = String::from_utf8_lossy(&ssid_bytes).trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let signal = ap.strength().await.unwrap_or(0);
        let flags = ap.flags().await.unwrap_or(0);
        let wpa = ap.wpa_flags().await.unwrap_or(0);
        let rsn = ap.rsn_flags().await.unwrap_or(0);
        let security = if rsn > 0 {
            "WPA2/3".to_string()
        } else if wpa > 0 {
            "WPA".to_string()
        } else if (flags & 0x1) != 0 {
            "WEP".to_string()
        } else {
            String::new()
        };

        raw_nets.push(WifiNetwork { in_use, ssid, signal, security });
    }

    dedupe_and_sort_wifi(raw_nets, 6)
}

pub async fn set_wifi_enabled(enabled: bool) -> bool {
    let Ok(conn) = Connection::system().await else {
        return false;
    };
    let Ok(nm) = NetworkManagerProxy::new(&conn).await else {
        return false;
    };
    nm.set_wireless_enabled(enabled).await.is_ok()
}

pub(crate) fn dedupe_and_sort_wifi(mut nets: Vec<WifiNetwork>, limit: usize) -> Vec<WifiNetwork> {
    nets.sort_by(|a, b| b.in_use.cmp(&a.in_use).then_with(|| b.signal.cmp(&a.signal)));
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for net in nets {
        if net.ssid.is_empty() || !seen.insert(net.ssid.clone()) {
            continue;
        }
        out.push(net);
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_and_prioritizes_active_wifi_then_signal() {
        let nets = vec![
            WifiNetwork { in_use: false, ssid: "Cafe".into(), signal: 40, security: "WPA2".into() },
            WifiNetwork { in_use: false, ssid: "Home".into(), signal: 60, security: "WPA2".into() },
            WifiNetwork { in_use: true, ssid: "Home".into(), signal: 55, security: "WPA2".into() },
            WifiNetwork { in_use: false, ssid: "Office".into(), signal: 90, security: "WPA2".into() },
        ];
        let res = dedupe_and_sort_wifi(nets, 6);
        assert_eq!(res.len(), 3);
        assert_eq!(res[0].ssid, "Home");
        assert!(res[0].in_use);
        assert_eq!(res[1].ssid, "Office");
        assert_eq!(res[2].ssid, "Cafe");
    }
}
