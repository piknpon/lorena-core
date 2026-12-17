use crate::error::{CoreError, CoreResult};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Escribe bytes de forma atómica (tmp en el mismo FS + fsync + rename).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> CoreResult<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CoreError::IoPath { path: parent.to_path_buf(), source })?;

    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{}.{seq}", std::process::id(), nanos));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CoreError::IoPath { path: tmp_path, source });
    }

    fs::rename(&tmp_path, path).map_err(|source| {
        let _ = fs::remove_file(&tmp_path);
        CoreError::IoPath { path: path.to_path_buf(), source }
    })?;

    Ok(())
}

/// Serializa a JSON legible y escribe atómicamente con salto de línea final.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> CoreResult<()> {
    let mut json = serde_json::to_string_pretty(value)?;
    json.push('\n');
    write_atomic(path, json.as_bytes())
}

/// Lee un archivo JSON si existe; si no existe o falla el parseo, retorna `None`.
pub fn read_json_optional<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    if raw.trim().is_empty() {
        return None;
    }
    serde_json::from_str(&raw).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Serialize, Deserialize, PartialEq)]
    struct Sample {
        key: String,
        val: u32,
    }

    #[test]
    fn roundtrip_json_atomic() {
        let dir = std::env::temp_dir().join(format!("eamm-common-test-{}", std::process::id()));
        let file = dir.join("sample.json");
        let data = Sample { key: "ok".into(), val: 42 };
        assert!(write_json_atomic(&file, &data).is_ok());
        let read: Option<Sample> = read_json_optional(&file);
        assert_eq!(read, Some(data));
        let _ = fs::remove_dir_all(&dir);
    }
}
