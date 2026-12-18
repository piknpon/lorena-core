use lorena_common::{CoreResult, LorenaPaths, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::net::{IpAddr, UdpSocket};
use std::path::Path;

/// Snapshot pasivo publicado en `$XDG_RUNTIME_DIR/lorena-core/sysinfo.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SysInfoSnapshot {
    pub user_name: String,
    pub host_name: String,
    pub user_at_host: String,
    pub os_name: String,
    pub kernel: String,
    pub shell_name: String,
    pub uptime_seconds: u64,
    pub uptime_text: String,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub mem_percent: u8,
    pub mem_text: String,
    pub ip_address: String,
}

/// Motor ligero de información de sistema (0 forks: lee `/etc/*`, `/proc/*` y ruta UDP local).
pub struct SysInfoEngine {
    paths: LorenaPaths,
}

impl SysInfoEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        Self { paths }
    }

    pub fn collect(&self) -> SysInfoSnapshot {
        let user_name = detect_user_name();
        let host_name = read_hostname();
        let user_at_host = format!("{user_name}@{host_name}");
        let os_name = read_os_name();
        let kernel = read_kernel();
        let shell_name = detect_shell_name();
        let uptime_seconds = read_uptime_seconds();
        let uptime_text = format_uptime(uptime_seconds);
        let (mem_used_mb, mem_total_mb, mem_percent) = read_memory_mb();
        let mem_text = format_memory(mem_used_mb, mem_total_mb, mem_percent);
        let ip_address = detect_local_ipv4().unwrap_or_else(|| "sin red".to_string());

        SysInfoSnapshot {
            user_name,
            host_name,
            user_at_host,
            os_name,
            kernel,
            shell_name,
            uptime_seconds,
            uptime_text,
            mem_used_mb,
            mem_total_mb,
            mem_percent,
            mem_text,
            ip_address,
        }
    }

    pub fn refresh_and_publish(&self) -> CoreResult<SysInfoSnapshot> {
        let snapshot = self.collect();
        let target = self.paths.runtime_sysinfo_file();
        write_json_atomic(&target, &snapshot)?;
        tracing::debug!(
            host = %snapshot.user_at_host,
            uptime = %snapshot.uptime_text,
            mem = %snapshot.mem_text,
            ip = %snapshot.ip_address,
            "sysinfo.json publicado"
        );
        Ok(snapshot)
    }
}

pub(crate) fn detect_user_name() -> String {
    env::var("USER")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "eamm".to_string())
}

pub(crate) fn detect_shell_name() -> String {
    env::var("SHELL")
        .ok()
        .and_then(|s| Path::new(&s).file_name().map(|f| f.to_string_lossy().into_owned()))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "sh".to_string())
}

pub(crate) fn read_hostname() -> String {
    if let Ok(raw) = fs::read_to_string("/etc/hostname") {
        let clean = raw.trim();
        if !clean.is_empty() {
            return clean.to_string();
        }
    }
    env::var("HOSTNAME")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "nixos".to_string())
}

pub(crate) fn parse_os_release(raw: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            let trimmed = rest.trim().trim_matches('"').trim_matches('\'');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("NAME=") {
            let trimmed = rest.trim().trim_matches('"').trim_matches('\'');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub(crate) fn read_os_name() -> String {
    fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|raw| parse_os_release(&raw))
        .unwrap_or_else(|| "Linux".to_string())
}

pub(crate) fn read_kernel() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

pub(crate) fn parse_meminfo(raw: &str) -> (u64, u64, u8) {
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    let mut free_kb: u64 = 0;

    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemFree:") {
            free_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
    }

    if total_kb == 0 {
        return (0, 0, 0);
    }
    let effective_avail = if avail_kb > 0 { avail_kb } else { free_kb };
    let used_kb = total_kb.saturating_sub(effective_avail);
    let used_mb = used_kb / 1024;
    let total_mb = total_kb / 1024;
    let pct = ((used_kb.saturating_mul(100)) / total_kb).min(100) as u8;
    (used_mb, total_mb, pct)
}

pub(crate) fn read_memory_mb() -> (u64, u64, u8) {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .map(|raw| parse_meminfo(&raw))
        .unwrap_or((0, 0, 0))
}

pub(crate) fn format_memory(used_mb: u64, total_mb: u64, pct: u8) -> String {
    if total_mb == 0 {
        return "--".to_string();
    }
    if total_mb >= 1024 {
        let used_gib = used_mb as f64 / 1024.0;
        let total_gib = total_mb as f64 / 1024.0;
        format!("{used_gib:.1} / {total_gib:.1} GiB ({pct}%)")
    } else {
        format!("{used_mb} / {total_mb} MiB ({pct}%)")
    }
}

pub(crate) fn parse_uptime_seconds(raw: &str) -> u64 {
    raw.split_whitespace()
        .next()
        .and_then(|tok| tok.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.floor() as u64)
        .unwrap_or(0)
}

pub(crate) fn read_uptime_seconds() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .map(|raw| parse_uptime_seconds(&raw))
        .unwrap_or(0)
}

pub(crate) fn format_uptime(total_sec: u64) -> String {
    let days = total_sec / 86_400;
    let hours = (total_sec % 86_400) / 3_600;
    let mins = (total_sec % 3_600) / 60;

    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

/// Consulta la IPv4 local de salida mediante la tabla de rutas del kernel sin enviar paquetes por red.
pub(crate) fn detect_local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_unspecified() && !v4.is_loopback() => Some(v4.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_uptime_format() {
        assert_eq!(parse_uptime_seconds("12345.67 98765.43\n"), 12_345);
        assert_eq!(parse_uptime_seconds("0.99 0.00"), 0);
        assert_eq!(parse_uptime_seconds("invalid"), 0);
        assert_eq!(parse_uptime_seconds("-5.0 1.0"), 0);
        assert_eq!(parse_uptime_seconds(""), 0);
    }

    #[test]
    fn formats_uptime_like_shell_service() {
        assert_eq!(format_uptime(0), "0m");
        assert_eq!(format_uptime(59), "0m");
        assert_eq!(format_uptime(60), "1m");
        assert_eq!(format_uptime(3_600), "1h 0m");
        assert_eq!(format_uptime(3_660), "1h 1m");
        assert_eq!(format_uptime(86_400), "1d 0h 0m");
        assert_eq!(format_uptime(90_061), "1d 1h 1m");
    }

    #[test]
    fn parses_os_release_and_meminfo() {
        let os = "NAME=NixOS\nPRETTY_NAME=\"NixOS 25.05 (Warbler)\"\n";
        assert_eq!(parse_os_release(os).as_deref(), Some("NixOS 25.05 (Warbler)"));

        let mem = "MemTotal:       16777216 kB\nMemFree:         2097152 kB\nMemAvailable:   12582912 kB\n";
        let (used, total, pct) = parse_meminfo(mem);
        assert_eq!(total, 16_384);
        assert_eq!(used, 4_096);
        assert_eq!(pct, 25);
        assert_eq!(format_memory(used, total, pct), "4.0 / 16.0 GiB (25%)");
    }

    #[test]
    fn publishes_atomic_snapshot_to_runtime_dir() {
        let tmp = env::temp_dir().join(format!("lorena-sysinfo-test-{}", std::process::id()));
        let paths = LorenaPaths {
            home: tmp.clone(),
            config_home: tmp.clone(),
            state_home: tmp.clone(),
            data_home: tmp.clone(),
            cache_home: tmp.clone(),
            runtime_dir: tmp.clone(),
        };
        let engine = SysInfoEngine::new(paths.clone());
        let snap = engine.refresh_and_publish();
        assert!(snap.is_ok());

        let file_path = paths.runtime_sysinfo_file();
        assert!(file_path.exists());
        let raw = fs::read_to_string(&file_path).ok().unwrap_or_default();
        assert!(raw.contains("\"uptimeText\""));
        assert!(raw.contains("\"osName\""));
        assert!(raw.contains("\"kernel\""));
        assert!(raw.contains("\"memText\""));

        let _ = fs::remove_dir_all(&tmp);
    }
}
