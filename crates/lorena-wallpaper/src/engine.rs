use crate::thumbs;
use lorena_colors::ColorEngine;
use lorena_common::{
    CoreError, CoreResult, LorenaPaths, read_json_optional, write_atomic, write_json_atomic,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif", "jxl", "tiff", "tif"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeState {
    #[serde(default)]
    pub current_wallpaper: String,
    #[serde(default)]
    pub avatar_path: String,
    #[serde(default = "default_active_cat")]
    pub active_category: String,
    #[serde(default = "default_sort")]
    pub sort_mode: String,
    #[serde(default = "default_transition")]
    pub transition_type: String,
    #[serde(default = "default_duration")]
    pub transition_duration: f64,
    #[serde(default = "default_fps")]
    pub transition_fps: u32,
    #[serde(default = "default_angle")]
    pub transition_angle: u32,
    #[serde(default = "default_step")]
    pub transition_step: u32,
    #[serde(default = "default_resize")]
    pub resize_mode: String,
}

fn default_active_cat() -> String {
    "todas".into()
}
fn default_sort() -> String {
    "recent".into()
}
fn default_transition() -> String {
    "wipe".into()
}
fn default_duration() -> f64 {
    0.7
}
fn default_fps() -> u32 {
    60
}
fn default_angle() -> u32 {
    30
}
fn default_step() -> u32 {
    90
}
fn default_resize() -> String {
    "crop".into()
}

impl Default for HomeState {
    fn default() -> Self {
        Self {
            current_wallpaper: String::new(),
            avatar_path: String::new(),
            active_category: default_active_cat(),
            sort_mode: default_sort(),
            transition_type: default_transition(),
            transition_duration: default_duration(),
            transition_fps: default_fps(),
            transition_angle: default_angle(),
            transition_step: default_step(),
            resize_mode: default_resize(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperItem {
    pub path: String,
    pub file_url: String,
    pub thumb_url: String,
    pub name: String,
    pub category: String,
    pub mtime: u64,
}

/// Snapshot publicado en `$XDG_RUNTIME_DIR/lorena-core/wallpapers.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperCatalogState {
    pub engine_bin: String,
    pub daemon_bin: String,
    pub engine_available: bool,
    pub daemon_ready: bool,
    pub status_message: String,
    pub categories: Vec<String>,
    pub wallpapers: Vec<WallpaperItem>,
    pub state: HomeState,
}

fn find_in_path(bin: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|d| d.join(bin).is_file())
}

pub fn detect_engine() -> (&'static str, &'static str) {
    if find_in_path("awww") {
        ("awww", "awww-daemon")
    } else if find_in_path("swww") {
        ("swww", "swww-daemon")
    } else {
        ("", "")
    }
}

pub fn sanitize_category(name: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_whitespace() {
            if !prev_dash && !out.is_empty() {
                out.push('-');
                prev_dash = true;
            }
        } else if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            prev_dash = ch == '-';
        }
    }
    out.trim_matches('-').to_string()
}

fn to_local_path(p: &str) -> String {
    p.strip_prefix("file://").unwrap_or(p).to_string()
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn sort_wallpapers(wallpapers: &mut [WallpaperItem], sort_mode: &str) {
    match sort_mode {
        "az" => wallpapers.sort_by(|a, b| {
            a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name))
        }),
        "za" => wallpapers.sort_by(|a, b| {
            b.name.to_lowercase().cmp(&a.name.to_lowercase()).then_with(|| b.name.cmp(&a.name))
        }),
        _ => wallpapers.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.name.cmp(&b.name))),
    }
}

pub struct WallpaperEngine {
    paths: LorenaPaths,
}

impl WallpaperEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        Self { paths }
    }

    pub fn load_home_state(&self) -> HomeState {
        read_json_optional(&self.paths.home_state_file()).unwrap_or_default()
    }

    pub fn save_home_state(&self, st: &HomeState) -> CoreResult<()> {
        write_json_atomic(&self.paths.home_state_file(), st)
    }

    pub fn query_daemon(&self, engine_bin: &str) -> bool {
        if engine_bin.is_empty() {
            return false;
        }
        Command::new(engine_bin)
            .arg("query")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    pub fn ensure_daemon(&self) -> bool {
        let (engine, daemon) = detect_engine();
        if engine.is_empty() {
            return false;
        }
        if self.query_daemon(engine) {
            return true;
        }
        let _ = Command::new(daemon).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();

        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(200));
            if self.query_daemon(engine) {
                return true;
            }
        }
        false
    }

    fn collect_catalog(&self, status_msg: &str) -> WallpaperCatalogState {
        let lib_dir = self.paths.wallpapers_dir();
        let _ = fs::create_dir_all(lib_dir.join("general"));

        let mut categories = BTreeSet::new();
        categories.insert("general".to_string());
        let mut raw_files: Vec<(PathBuf, String, String, u64, u64)> = Vec::new();

        for entry in WalkDir::new(&lib_dir).min_depth(1).max_depth(3).into_iter().flatten() {
            let path = entry.path();
            if entry.depth() == 1 && path.is_dir() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str())
                    && !name.starts_with('.')
                {
                    categories.insert(name.to_string());
                }
                continue;
            }
            if !path.is_file() || !is_supported_image(path) {
                continue;
            }
            let rel = path.strip_prefix(&lib_dir).unwrap_or(path);
            let cat = rel
                .components()
                .next()
                .and_then(|c| c.as_os_str().to_str())
                .filter(|_| rel.components().count() > 1)
                .unwrap_or("general")
                .to_string();
            categories.insert(cat.clone());

            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("wallpaper").to_string();
            let meta = entry.metadata().ok();
            let mtime = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let size = meta.map(|m| m.len()).unwrap_or(0);

            raw_files.push((path.to_path_buf(), name, cat, mtime, size));
        }

        let paths_ref = &self.paths;
        let mut wallpapers: Vec<WallpaperItem> = raw_files
            .into_par_iter()
            .map(|(path, name, category, mtime, size)| {
                let thumb = thumbs::ensure_thumbnail(paths_ref, &path, mtime, size);
                let path_str = path.to_string_lossy().to_string();
                let file_url = format!("file://{path_str}");
                let thumb_url = thumb
                    .map(|t| format!("file://{}", t.to_string_lossy()))
                    .unwrap_or_else(|| file_url.clone());
                WallpaperItem { path: path_str, file_url, thumb_url, name, category, mtime }
            })
            .collect();

        let (engine_bin, daemon_bin) = detect_engine();
        let daemon_ready = self.query_daemon(engine_bin);
        let state = self.load_home_state();
        sort_wallpapers(&mut wallpapers, &state.sort_mode);

        WallpaperCatalogState {
            engine_bin: engine_bin.to_string(),
            daemon_bin: daemon_bin.to_string(),
            engine_available: !engine_bin.is_empty(),
            daemon_ready,
            status_message: if status_msg.is_empty() {
                format!("{} fondos", wallpapers.len())
            } else {
                status_msg.to_string()
            },
            categories: categories.into_iter().collect(),
            wallpapers,
            state,
        }
    }

    pub fn scan_and_publish(&self, status_msg: &str) -> CoreResult<WallpaperCatalogState> {
        let catalog = self.collect_catalog(status_msg);
        let runtime_file = self.paths.runtime_wallpapers_file();
        let mut json = serde_json::to_string_pretty(&catalog)?;
        json.push('\n');
        let unchanged = fs::read_to_string(&runtime_file).ok().as_deref() == Some(json.as_str());
        if !unchanged {
            write_atomic(&runtime_file, json.as_bytes())?;
        }
        Ok(catalog)
    }

    pub fn set_wallpaper(&self, raw_path: &str, is_restore: bool) -> CoreResult<WallpaperCatalogState> {
        let clean = to_local_path(raw_path);
        let wp_path = PathBuf::from(&clean);
        if !wp_path.is_file() {
            return Err(CoreError::NotFound(format!("Wallpaper not found: {}", wp_path.display())));
        }

        let mut st = self.load_home_state();
        st.current_wallpaper = clean.clone();
        self.save_home_state(&st)?;

        let (engine_bin, _) = detect_engine();
        let status = if engine_bin.is_empty() {
            "Guardado (falta swww/awww)".to_string()
        } else if !self.ensure_daemon() {
            format!("Daemon {engine_bin} no respondió")
        } else {
            let t_type = if is_restore { "fade" } else { &st.transition_type };
            let t_dur = if is_restore { 0.35 } else { st.transition_duration };
            let mut cmd = Command::new(engine_bin);
            cmd.arg("img").arg(&wp_path).args([
                "--transition-type",
                t_type,
                "--transition-duration",
                &t_dur.to_string(),
                "--transition-fps",
                &st.transition_fps.to_string(),
                "--transition-step",
                &st.transition_step.to_string(),
                "--resize",
                &st.resize_mode,
                "--fill-color",
                "1a1b26",
            ]);
            if t_type == "wipe" || t_type == "wave" {
                cmd.args(["--transition-angle", &st.transition_angle.to_string()]);
            }
            let ok = cmd
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok { format!("{engine_bin} · {t_type}") } else { format!("Error aplicando con {engine_bin}") }
        };

        // Integración directa en Rust con eamm-colors si autoWallpaperSync está activo
        let color_engine = ColorEngine::new(self.paths.clone());
        let _ = color_engine.on_wallpaper_changed(&wp_path);

        self.scan_and_publish(&status)
    }

    pub fn step_wallpaper(&self, delta: isize) -> CoreResult<WallpaperCatalogState> {
        let cat = self.collect_catalog("");
        let pool: Vec<&WallpaperItem> = if cat.state.active_category == "todas" {
            cat.wallpapers.iter().collect()
        } else {
            let filtered: Vec<&WallpaperItem> =
                cat.wallpapers.iter().filter(|w| w.category == cat.state.active_category).collect();
            if filtered.is_empty() { cat.wallpapers.iter().collect() } else { filtered }
        };

        if pool.is_empty() {
            return self.scan_and_publish("");
        }

        let cur_idx = pool.iter().position(|w| w.path == cat.state.current_wallpaper);
        let len = pool.len() as isize;
        let next_idx = match cur_idx {
            Some(i) => (i as isize + delta).rem_euclid(len) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    pool.len() - 1
                }
            }
        };
        let target = pool[next_idx].path.clone();
        self.set_wallpaper(&target, false)
    }

    pub fn random_wallpaper(&self) -> CoreResult<WallpaperCatalogState> {
        let cat = self.collect_catalog("");
        let pool: Vec<&WallpaperItem> = if cat.state.active_category == "todas" {
            cat.wallpapers.iter().collect()
        } else {
            let filtered: Vec<&WallpaperItem> =
                cat.wallpapers.iter().filter(|w| w.category == cat.state.active_category).collect();
            if filtered.is_empty() { cat.wallpapers.iter().collect() } else { filtered }
        };
        if pool.is_empty() {
            return self.scan_and_publish("");
        }
        if pool.len() == 1 {
            return self.set_wallpaper(&pool[0].path, false);
        }
        let seed =
            SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(1);
        let mut pick = seed % pool.len();
        if pool[pick].path == cat.state.current_wallpaper {
            pick = (pick + 1) % pool.len();
        }
        let target = pool[pick].path.clone();
        self.set_wallpaper(&target, false)
    }

    pub fn import_file(&self, src_raw: &str, category_opt: Option<&str>, apply: bool) -> CoreResult<PathBuf> {
        let src = PathBuf::from(to_local_path(src_raw));
        if !src.is_file() {
            return Err(CoreError::NotFound(format!("Source image not found: {}", src.display())));
        }

        let st = self.load_home_state();
        let cat = category_opt
            .map(sanitize_category)
            .filter(|c| !c.is_empty() && c != "todas")
            .unwrap_or_else(|| {
                if st.active_category != "todas" && !st.active_category.is_empty() {
                    st.active_category.clone()
                } else {
                    "general".into()
                }
            });

        let dest_dir = self.paths.wallpapers_dir().join(&cat);
        fs::create_dir_all(&dest_dir)?;

        let file_name = src
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidInput("Invalid filename".into()))?;
        let mut target = dest_dir.join(file_name);

        let same_file = fs::canonicalize(&src)
            .ok()
            .zip(fs::canonicalize(&target).ok())
            .map(|(a, b)| a == b)
            .unwrap_or(false);

        if target.exists() && !same_file {
            let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("wp");
            let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png");
            let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            target = dest_dir.join(format!("{stem}_{ts}.{ext}"));
        }

        if !same_file {
            // Copia CoW nativa (ioctl FICLONE en Btrfs) con fallback a copia estándar
            reflink_copy::reflink_or_copy(&src, &target)
                .map_err(|source| CoreError::IoPath { path: target.clone(), source })?;
        }

        if apply {
            let _ = self.set_wallpaper(&target.to_string_lossy(), false)?;
        } else {
            let _ = self.scan_and_publish("Importado a biblioteca")?;
        }
        Ok(target)
    }

    pub fn set_avatar(&self, raw_path: &str) -> CoreResult<WallpaperCatalogState> {
        let mut st = self.load_home_state();
        st.avatar_path = to_local_path(raw_path);
        self.save_home_state(&st)?;
        self.scan_and_publish("Avatar actualizado")
    }

    pub fn create_category(&self, raw_name: &str) -> CoreResult<WallpaperCatalogState> {
        let safe = sanitize_category(raw_name);
        if safe.is_empty() || safe == "todas" {
            return Err(CoreError::InvalidInput("Categoría inválida".into()));
        }
        fs::create_dir_all(self.paths.wallpapers_dir().join(&safe))?;
        let mut st = self.load_home_state();
        st.active_category = safe;
        self.save_home_state(&st)?;
        self.scan_and_publish("Categoría creada")
    }

    pub fn move_to_category(&self, raw_path: &str, target_cat: &str) -> CoreResult<WallpaperCatalogState> {
        let src = PathBuf::from(to_local_path(raw_path));
        let safe_cat = sanitize_category(target_cat);
        if !src.is_file() || safe_cat.is_empty() {
            return Err(CoreError::InvalidInput("Origen o categoría inválidos".into()));
        }
        let dest_dir = self.paths.wallpapers_dir().join(&safe_cat);
        fs::create_dir_all(&dest_dir)?;
        let base = src
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidInput("Invalid filename".into()))?;
        let mut target = dest_dir.join(base);
        if target.exists() && target != src {
            let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("wp");
            let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png");
            let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            target = dest_dir.join(format!("{stem}_{ts}.{ext}"));
        }
        if target != src {
            fs::rename(&src, &target)?;
        }
        let mut st = self.load_home_state();
        if st.current_wallpaper == src.to_string_lossy() {
            st.current_wallpaper = target.to_string_lossy().to_string();
            self.save_home_state(&st)?;
        }
        self.scan_and_publish("Movido de categoría")
    }

    pub fn update_setting(&self, key: &str, value: &str) -> CoreResult<WallpaperCatalogState> {
        let mut st = self.load_home_state();
        let mut reapply = false;
        match key {
            "category" => st.active_category = if value.is_empty() { "todas".into() } else { value.into() },
            "sort" => st.sort_mode = value.into(),
            "transition" => st.transition_type = value.into(),
            "duration" => {
                if let Ok(v) = value.parse::<f64>() {
                    st.transition_duration = v;
                }
            }
            "resize" => {
                st.resize_mode = value.into();
                reapply = true;
            }
            _ => {}
        }
        self.save_home_state(&st)?;
        if reapply && !st.current_wallpaper.is_empty() {
            let wp = st.current_wallpaper.clone();
            return self.set_wallpaper(&wp, false);
        }
        self.scan_and_publish("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_category_normalizes_spaces_and_symbols() {
        assert_eq!(sanitize_category("  Anime & Sci-Fi!  "), "anime-sci-fi");
        assert_eq!(sanitize_category("Dark_Minimal  2026"), "dark_minimal-2026");
        assert_eq!(sanitize_category("///---"), "");
    }

    #[test]
    fn is_supported_image_matches_expected_extensions() {
        assert!(is_supported_image(Path::new("wall.png")));
        assert!(is_supported_image(Path::new("PHOTO.JPEG")));
        assert!(is_supported_image(Path::new("art.jxl")));
        assert!(!is_supported_image(Path::new("notes.md")));
        assert!(!is_supported_image(Path::new("Makefile")));
    }

    #[test]
    fn sort_wallpapers_respects_mode() {
        let mk = |name: &str, mtime: u64| WallpaperItem {
            path: format!("/tmp/{name}"),
            file_url: format!("file:///tmp/{name}"),
            thumb_url: format!("file:///tmp/{name}"),
            name: name.into(),
            category: "general".into(),
            mtime,
        };
        let mut items = vec![mk("b.png", 10), mk("A.png", 30), mk("c.png", 20)];

        sort_wallpapers(&mut items, "az");
        assert_eq!(items.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), vec!["A.png", "b.png", "c.png"]);

        sort_wallpapers(&mut items, "za");
        assert_eq!(items.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), vec!["c.png", "b.png", "A.png"]);

        sort_wallpapers(&mut items, "recent");
        assert_eq!(items.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), vec!["A.png", "c.png", "b.png"]);
    }
}
