use crate::systemd;
use lorena_common::{CoreError, CoreResult, LorenaPaths};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RcloneRemote {
    pub name: String,
    pub r#type: String,
    pub mount_point: String,
    pub mounted: bool,
    pub unit_name: String,
}

pub fn safe_unit_name(remote_name: &str) -> String {
    let safe: String = remote_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    format!("eamm-rclone-{safe}")
}

/// Lee `/proc/self/mountinfo` (0 forks a `mountpoint`).
pub fn active_mount_points() -> HashSet<PathBuf> {
    let mut set = HashSet::new();
    let Ok(raw) = fs::read_to_string("/proc/self/mountinfo") else {
        return set;
    };
    for line in raw.lines() {
        // Campo 5 (índice 4) es el mount point, con espacios escapados como \040
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let Some(mp) = parts.get(4) {
            let unescaped = mp.replace("\\040", " ").replace("\\011", "\t");
            set.insert(PathBuf::from(unescaped));
        }
    }
    set
}

pub fn is_mounted(path: &Path) -> bool {
    let mounts = active_mount_points();
    if mounts.contains(path) {
        return true;
    }
    if let Ok(canon) = fs::canonicalize(path) {
        return mounts.contains(&canon);
    }
    false
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.is_dir() {
            total = total.saturating_add(dir_size_bytes(&entry.path()));
        }
    }
    total
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0B".into();
    }
    const UNITS: [&str; 5] = ["B", "K", "M", "G", "T"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes}B")
    } else if val >= 10.0 {
        format!("{val:.0}{}", UNITS[idx])
    } else {
        format!("{val:.1}{}", UNITS[idx])
    }
}

pub async fn list_remotes(paths: &LorenaPaths) -> Vec<RcloneRemote> {
    let Ok(output) = Command::new("rclone").args(["listremotes", "--long"]).output().await else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }

    let mounts = active_mount_points();
    let cloud_root = paths.cloud_mount_root();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut list = Vec::new();

    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let Some(raw_name) = parts.next() else {
            continue;
        };
        let clean = raw_name.trim_end_matches(':');
        if clean.is_empty() {
            continue;
        }
        let rtype = parts.next().unwrap_or("remote").to_string();
        let mp = cloud_root.join(clean);
        let mounted = mounts.contains(&mp);
        list.push(RcloneRemote {
            name: clean.to_string(),
            r#type: rtype,
            mount_point: mp.to_string_lossy().to_string(),
            mounted,
            unit_name: safe_unit_name(clean),
        });
    }

    list
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

pub async fn mount_remote(
    paths: &LorenaPaths,
    remote_name: &str,
    vfs_cache_max_size: &str,
) -> CoreResult<String> {
    let rclone_bin =
        find_in_path("rclone").ok_or_else(|| CoreError::NotFound("rclone not found in PATH".into()))?;
    let unit = safe_unit_name(remote_name);
    let unit_svc = format!("{unit}.service");
    let mp = paths.cloud_mount_root().join(remote_name);
    let cache = paths.rclone_cache_dir();

    fs::create_dir_all(&mp)?;
    fs::create_dir_all(&cache)?;

    if is_mounted(&mp) {
        return Ok("ALREADY".into());
    }

    systemd::reset_failed_unit(&unit_svc).await;
    let _ = systemd::stop_unit(&unit_svc).await;

    let user = env::var("USER").unwrap_or_else(|_| "eamm".into());
    let home = paths.home.to_string_lossy();
    let cur_path = env::var("PATH").unwrap_or_default();
    let path_env = format!(
        "Environment=PATH=/run/wrappers/bin:/run/current-system/sw/bin:{home}/.nix-profile/bin:/etc/profiles/per-user/{user}/bin:{cur_path}"
    );
    let remote_arg = format!("{remote_name}:");

    let status = Command::new("systemd-run")
        .args([
            "--user",
            &format!("--unit={unit}"),
            &format!("--description=Eamm Rclone Mount ({remote_name})"),
            &format!("--property={path_env}"),
        ])
        .arg(&rclone_bin)
        .args([
            "mount",
            &remote_arg,
            &mp.to_string_lossy(),
            "--vfs-cache-mode",
            "full",
            "--vfs-cache-max-size",
            vfs_cache_max_size,
            "--vfs-cache-max-age",
            "24h",
            "--vfs-read-chunk-size",
            "16M",
            "--vfs-read-chunk-size-limit",
            "128M",
            "--vfs-write-back",
            "5s",
            "--buffer-size",
            "32M",
            "--dir-cache-time",
            "30m",
            "--poll-interval",
            "1m",
            "--cache-dir",
            &cache.to_string_lossy(),
            "--allow-non-empty",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(|e| CoreError::Command { cmd: "systemd-run".into(), detail: e.to_string() })?;

    if !status.success() {
        return Err(CoreError::Command {
            cmd: "systemd-run".into(),
            detail: format!("exit status {status}"),
        });
    }

    for _ in 0..12 {
        if is_mounted(&mp) {
            return Ok("MOUNTED".into());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    Ok("TIMEOUT".into())
}

pub async fn unmount_remote(paths: &LorenaPaths, remote_name: &str) -> CoreResult<()> {
    let unit_svc = format!("{}.service", safe_unit_name(remote_name));
    let mp = paths.cloud_mount_root().join(remote_name);

    let ok = Command::new("fusermount3")
        .arg("-u")
        .arg(&mp)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);

    if !ok {
        let _ = Command::new("fusermount3")
            .arg("-uz")
            .arg(&mp)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await;
    }

    let _ = systemd::stop_unit(&unit_svc).await;
    systemd::reset_failed_unit(&unit_svc).await;
    Ok(())
}

pub async fn unmount_all(paths: &LorenaPaths) -> CoreResult<()> {
    let cloud = paths.cloud_mount_root();
    if let Ok(entries) = fs::read_dir(&cloud) {
        for entry in entries.flatten() {
            if entry.path().is_dir()
                && let Some(name) = entry.file_name().to_str()
            {
                let _ = unmount_remote(paths, name).await;
            }
        }
    }
    Ok(())
}

pub fn clear_cache(paths: &LorenaPaths) -> CoreResult<()> {
    let cache = paths.rclone_cache_dir();
    if let Ok(entries) = fs::read_dir(&cache) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let _ = fs::remove_dir_all(&p);
            } else {
                let _ = fs::remove_file(&p);
            }
        }
    }
    Ok(())
}
