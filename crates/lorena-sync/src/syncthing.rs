use lorena_common::{CoreError, CoreResult, LorenaPaths};
use quick_xml::Reader;
use quick_xml::events::Event;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SyncthingConfig {
    pub api_key: String,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncthingFolder {
    pub id: String,
    pub label: String,
    pub path: String,
    pub paused: bool,
    pub state: String,
    pub need_items: u64,
}

#[derive(Debug, Clone, Default)]
pub struct SyncthingSnapshot {
    pub device_id: String,
    pub connected_devices: u32,
    pub total_devices: u32,
    pub folders: Vec<SyncthingFolder>,
}

pub fn find_config_xml(paths: &LorenaPaths) -> Option<PathBuf> {
    let candidates = [
        paths.state_home.join("syncthing/config.xml"),
        paths.config_home.join("syncthing/config.xml"),
        paths.data_home.join("syncthing/config.xml"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

pub fn parse_config_xml(xml_path: &Path) -> CoreResult<SyncthingConfig> {
    let raw = fs::read_to_string(xml_path)
        .map_err(|source| CoreError::IoPath { path: xml_path.to_path_buf(), source })?;
    parse_config_xml_str(&raw)
}

pub fn parse_config_xml_str(raw: &str) -> CoreResult<SyncthingConfig> {
    let mut reader = Reader::from_str(raw);
    reader.config_mut().trim_text(true);

    let mut in_gui = false;
    let mut in_apikey = false;
    let mut in_address = false;
    let mut tls = false;
    let mut api_key = String::new();
    let mut address = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name();
                if name.as_ref() == b"gui" {
                    in_gui = true;
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"tls"
                            && let Ok(v) = attr.unescape_value()
                            && v.eq_ignore_ascii_case("true")
                        {
                            tls = true;
                        }
                    }
                } else if in_gui && name.as_ref() == b"apikey" {
                    in_apikey = true;
                } else if in_gui && name.as_ref() == b"address" {
                    in_address = true;
                }
            }
            Ok(Event::End(e)) => {
                let name = e.name();
                if name.as_ref() == b"gui" {
                    in_gui = false;
                } else if name.as_ref() == b"apikey" {
                    in_apikey = false;
                } else if name.as_ref() == b"address" {
                    in_address = false;
                }
            }
            Ok(Event::Text(e)) => {
                if let Ok(txt) = e.unescape() {
                    if in_apikey && api_key.is_empty() {
                        api_key = txt.trim().to_string();
                    } else if in_address && address.is_empty() {
                        address = txt.trim().to_string();
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(CoreError::Other(format!("Invalid Syncthing config.xml: {err}")));
            }
            _ => {}
        }
    }

    if api_key.is_empty() {
        return Err(CoreError::NotFound("Syncthing <apikey> not found in config.xml".into()));
    }
    if address.is_empty() {
        address = "127.0.0.1:8384".into();
    }
    let scheme = if tls { "https" } else { "http" };
    let base_url = if address.starts_with("http://") || address.starts_with("https://") {
        address
    } else {
        format!("{scheme}://{address}")
    };

    Ok(SyncthingConfig { api_key, base_url })
}

fn build_client() -> CoreResult<Client> {
    Client::builder()
        .timeout(Duration::from_secs(2))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| CoreError::Other(format!("HTTP client error: {e}")))
}

pub async fn query_snapshot(cfg: &SyncthingConfig) -> CoreResult<SyncthingSnapshot> {
    let client = build_client()?;
    let mut snap = SyncthingSnapshot::default();

    // 1. /rest/system/status
    if let Ok(resp) = client
        .get(format!("{}/rest/system/status", cfg.base_url))
        .header("X-API-Key", &cfg.api_key)
        .send()
        .await
        && let Ok(val) = resp.json::<Value>().await
        && let Some(id) = val.get("myID").and_then(Value::as_str)
    {
        snap.device_id = id.to_string();
    }

    // 2. /rest/system/connections
    if let Ok(resp) = client
        .get(format!("{}/rest/system/connections", cfg.base_url))
        .header("X-API-Key", &cfg.api_key)
        .send()
        .await
        && let Ok(val) = resp.json::<Value>().await
        && let Some(conns) = val.get("connections").and_then(Value::as_object)
    {
        snap.total_devices = conns.len() as u32;
        snap.connected_devices =
            conns.values().filter(|v| v.get("connected").and_then(Value::as_bool).unwrap_or(false)).count()
                as u32;
    }

    // 3. /rest/config/folders
    let folders_val = match client
        .get(format!("{}/rest/config/folders", cfg.base_url))
        .header("X-API-Key", &cfg.api_key)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(),
        _ => None,
    };

    let arr = folders_val
        .as_ref()
        .and_then(|v| v.as_array().or_else(|| v.get("folders").and_then(Value::as_array)));

    if let Some(items) = arr {
        for f in items {
            let id = f.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let raw_label = f.get("label").and_then(Value::as_str).unwrap_or("");
            let label = if raw_label.is_empty() { id.clone() } else { raw_label.to_string() };
            let path = f.get("path").and_then(Value::as_str).unwrap_or("").to_string();
            let paused = f.get("paused").and_then(Value::as_bool).unwrap_or(false);

            let (state, need_items) = if paused {
                ("paused".to_string(), 0)
            } else {
                query_folder_db_status(&client, cfg, &id).await
            };

            snap.folders.push(SyncthingFolder { id, label, path, paused, state, need_items });
        }
    }

    Ok(snap)
}

async fn query_folder_db_status(client: &Client, cfg: &SyncthingConfig, folder_id: &str) -> (String, u64) {
    let Ok(resp) = client
        .get(format!("{}/rest/db/status", cfg.base_url))
        .header("X-API-Key", &cfg.api_key)
        .query(&[("folder", folder_id)])
        .send()
        .await
    else {
        return ("idle".into(), 0);
    };
    let Ok(val) = resp.json::<Value>().await else {
        return ("idle".into(), 0);
    };
    let state = val.get("state").and_then(Value::as_str).unwrap_or("idle").to_string();
    let need = val.get("needTotalItems").and_then(Value::as_u64).unwrap_or(0);
    (state, need)
}

pub async fn rescan(cfg: &SyncthingConfig, folder_id: Option<&str>) -> CoreResult<()> {
    let client = build_client()?;
    let mut req = client.post(format!("{}/rest/db/scan", cfg.base_url)).header("X-API-Key", &cfg.api_key);
    if let Some(fid) = folder_id.filter(|s| !s.is_empty()) {
        req = req.query(&[("folder", fid)]);
    }
    let resp = req.send().await.map_err(|e| CoreError::Other(format!("Syncthing rescan error: {e}")))?;
    if !resp.status().is_success() {
        return Err(CoreError::Other(format!("Syncthing rescan HTTP {}", resp.status())));
    }
    Ok(())
}

pub async fn set_folder_paused(cfg: &SyncthingConfig, folder_id: &str, paused: bool) -> CoreResult<()> {
    let client = build_client()?;
    let resp = client
        .patch(format!("{}/rest/config/folders/{folder_id}", cfg.base_url))
        .header("X-API-Key", &cfg.api_key)
        .json(&serde_json::json!({ "paused": paused }))
        .send()
        .await
        .map_err(|e| CoreError::Other(format!("Syncthing pause toggle error: {e}")))?;
    if !resp.status().is_success() {
        return Err(CoreError::Other(format!("Syncthing pause toggle HTTP {}", resp.status())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_syncthing_xml() -> CoreResult<()> {
        let sample = r#"
        <configuration version="37">
            <gui enabled="true" tls="true">
                <address>127.0.0.1:8384</address>
                <apikey>SECRET123</apikey>
            </gui>
        </configuration>
        "#;
        let cfg = parse_config_xml_str(sample)?;
        assert_eq!(cfg.api_key, "SECRET123");
        assert_eq!(cfg.base_url, "https://127.0.0.1:8384");
        Ok(())
    }
}
