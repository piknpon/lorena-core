use lorena_common::{CoreResult, LorenaPaths, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Estado pasivo de LEDs bloqueadores publicado en `$XDG_RUNTIME_DIR/lorena-core/leds.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedSnapshot {
    pub caps_lock: bool,
    pub num_lock: bool,
}

/// Lector ligero de `/sys/class/leds/*::{capslock,numlock}/brightness` con caché de rutas (0 forks).
pub struct LedMonitor {
    leds_root: PathBuf,
    caps_paths: Vec<PathBuf>,
    num_paths: Vec<PathBuf>,
    last_published: Option<LedSnapshot>,
}

impl LedMonitor {
    pub fn new() -> Self {
        Self::with_root(PathBuf::from("/sys/class/leds"))
    }

    pub fn with_root(leds_root: PathBuf) -> Self {
        let mut monitor = Self {
            leds_root,
            caps_paths: Vec::new(),
            num_paths: Vec::new(),
            last_published: None,
        };
        monitor.rescan_devices();
        monitor
    }

    /// Re-escanea `/sys/class/leds` para detectar teclados recién conectados.
    pub fn rescan_devices(&mut self) {
        let (caps, num) = discover_led_paths(&self.leds_root);
        self.caps_paths = caps;
        self.num_paths = num;
    }

    pub fn read_snapshot(&self) -> LedSnapshot {
        LedSnapshot {
            caps_lock: any_led_on(&self.caps_paths),
            num_lock: any_led_on(&self.num_paths),
        }
    }

    /// Publica `leds.json` únicamente si el estado cambió respecto al último publicado.
    pub fn publish_if_changed(&mut self, paths: &LorenaPaths) -> CoreResult<bool> {
        let current = self.read_snapshot();
        if self.last_published == Some(current) {
            return Ok(false);
        }
        write_json_atomic(&paths.runtime_leds_file(), &current)?;
        self.last_published = Some(current);
        tracing::debug!(
            caps_lock = current.caps_lock,
            num_lock = current.num_lock,
            "leds.json actualizado"
        );
        Ok(true)
    }

    /// Publica el snapshot actual de forma incondicional.
    pub fn publish_now(&mut self, paths: &LorenaPaths) -> CoreResult<LedSnapshot> {
        let current = self.read_snapshot();
        write_json_atomic(&paths.runtime_leds_file(), &current)?;
        self.last_published = Some(current);
        Ok(current)
    }
}

impl Default for LedMonitor {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn discover_led_paths(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut caps = Vec::new();
    let mut num = Vec::new();

    let Ok(entries) = fs::read_dir(root) else {
        return (caps, num);
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.ends_with("::capslock") {
            let p = entry.path().join("brightness");
            if p.exists() {
                caps.push(p);
            }
        } else if name_str.ends_with("::numlock") {
            let p = entry.path().join("brightness");
            if p.exists() {
                num.push(p);
            }
        }
    }

    caps.sort();
    num.sort();
    (caps, num)
}

fn any_led_on(paths: &[PathBuf]) -> bool {
    for path in paths {
        if let Ok(raw) = fs::read_to_string(path)
            && raw.trim() != "0"
            && !raw.trim().is_empty()
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn reads_and_publishes_only_on_change() {
        let tmp = env::temp_dir().join(format!("lorena-leds-test-{}", std::process::id()));
        let leds_dir = tmp.join("leds");
        let caps_dir = leds_dir.join("input0::capslock");
        let num_dir = leds_dir.join("input0::numlock");
        let _ = fs::create_dir_all(&caps_dir);
        let _ = fs::create_dir_all(&num_dir);
        let _ = fs::write(caps_dir.join("brightness"), "0\n");
        let _ = fs::write(num_dir.join("brightness"), "1\n");

        let paths = LorenaPaths {
            home: tmp.clone(),
            config_home: tmp.clone(),
            state_home: tmp.clone(),
            data_home: tmp.clone(),
            cache_home: tmp.clone(),
            runtime_dir: tmp.clone(),
        };

        let mut monitor = LedMonitor::with_root(leds_dir);
        let first = monitor.read_snapshot();
        assert!(!first.caps_lock);
        assert!(first.num_lock);

        assert!(matches!(monitor.publish_if_changed(&paths), Ok(true)));
        assert!(matches!(monitor.publish_if_changed(&paths), Ok(false)));

        let _ = fs::write(caps_dir.join("brightness"), "1\n");
        assert!(matches!(monitor.publish_if_changed(&paths), Ok(true)));

        let raw = fs::read_to_string(paths.runtime_leds_file()).ok().unwrap_or_default();
        assert!(raw.contains("\"capsLock\": true"));
        assert!(raw.contains("\"numLock\": true"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
