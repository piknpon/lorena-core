use crate::color_math::{
    adapt_palette_to_mode, contrast_fg, ensure_contrast, norm_hex, sanitize_slug, validate_palette,
};
use crate::exporters::export_all_targets;
use crate::generators::{command_exists, run_matugen, run_wallust};
use crate::presets::{PRESET_IDS, get_preset};
use lorena_common::{
    ColorsState, CoreError, CoreResult, LorenaPaths, Palette, SavedThemeEntry, read_json_optional,
    write_json_atomic,
};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub struct ColorEngine {
    paths: LorenaPaths,
}

impl ColorEngine {
    pub fn new(paths: LorenaPaths) -> Self {
        Self { paths }
    }

    pub fn load_state(&self) -> ColorsState {
        let mut st: ColorsState = read_json_optional(&self.paths.colors_state_file()).unwrap_or_default();
        st.matugen_available = command_exists("matugen");
        st.wallust_available = command_exists("wallust");
        st.saved_themes = self.scan_saved_themes();
        if st.active_palette.is_none() {
            st.active_palette = Some(Palette::catppuccin_dark());
        }
        st
    }

    fn persist_state(&self, st: &ColorsState) -> CoreResult<()> {
        write_json_atomic(&self.paths.colors_state_file(), st)?;
        let _ = write_json_atomic(&self.paths.runtime_colors_file(), st);
        Ok(())
    }

    pub fn scan_saved_themes(&self) -> Vec<SavedThemeEntry> {
        let dir = self.paths.themes_dir();
        let Ok(entries) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut list = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(slug) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else {
                continue;
            };
            if let Some(pal) = read_json_optional::<Palette>(&path) {
                let name = if pal.name.trim().is_empty() { slug.clone() } else { pal.name.clone() };
                list.push(SavedThemeEntry { slug, name, palette: pal });
            }
        }
        list.sort_by_key(|a| a.name.to_lowercase());
        list
    }

    pub fn refresh_state(&self) -> CoreResult<ColorsState> {
        let st = self.load_state();
        self.persist_state(&st)?;
        Ok(st)
    }

    fn current_wallpaper_from_home_state(&self) -> Option<PathBuf> {
        let val: Value = read_json_optional(&self.paths.home_state_file())?;
        val.get("currentWallpaper").and_then(Value::as_str).filter(|s| !s.is_empty()).map(PathBuf::from)
    }

    fn apply_palette_internal(
        &self,
        mut st: ColorsState,
        raw: Palette,
        status: String,
    ) -> CoreResult<ColorsState> {
        let mut pal = if raw.source == "preset" { raw } else { validate_palette(&raw) };
        pal.mode = if pal.mode == "light" { "light" } else { "dark" }.into();

        st.mode = pal.mode.clone();
        st.active_source = if pal.source.is_empty() { "preset".into() } else { pal.source.clone() };
        st.active_name = if pal.name.is_empty() { "custom".into() } else { pal.name.clone() };
        st.status_message = status;
        st.generating = false;
        st.active_palette = Some(pal.clone());

        self.persist_state(&st)?;
        export_all_targets(&self.paths, &pal)?;
        Ok(st)
    }

    pub fn apply_preset(&self, preset_id: &str, forced_mode: Option<&str>) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        let mode = forced_mode.unwrap_or(&st.mode).to_string();

        if let Some(pair) = get_preset(preset_id) {
            let pal = if mode == "light" { pair.light } else { pair.dark };
            let status = format!("{} · {}", pair.label, mode);
            return self.apply_palette_internal(st, pal, status);
        }

        // Fallback: buscar como tema guardado por slug
        let slug = sanitize_slug(preset_id);
        if let Some(saved) = st.saved_themes.iter().find(|t| t.slug == slug).cloned() {
            let status = format!("{} · {}", saved.name, saved.palette.mode);
            st.saved_themes = self.scan_saved_themes();
            return self.apply_palette_internal(st, saved.palette, status);
        }

        Err(CoreError::NotFound(format!(
            "Unknown preset or saved theme: {preset_id} (available presets: {})",
            PRESET_IDS.join(", ")
        )))
    }

    pub fn generate(
        &self,
        engine: &str,
        wallpaper: Option<&Path>,
        scheme: Option<&str>,
        contrast: Option<f64>,
        forced_mode: Option<&str>,
    ) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        let mode = forced_mode.unwrap_or(&st.mode).to_string();
        if let Some(sc) = scheme {
            st.matugen_scheme = sc.to_string();
        }
        if let Some(c) = contrast {
            st.matugen_contrast = c;
        }

        let wp_path = wallpaper
            .map(PathBuf::from)
            .or_else(|| self.current_wallpaper_from_home_state())
            .ok_or_else(|| CoreError::InvalidInput("Aplica un wallpaper primero".into()))?;

        st.dynamic_engine = engine.to_string();
        st.generating = true;
        st.status_message = format!("Generando con {engine} ({mode})...");
        let _ = self.persist_state(&st);

        let pal = match engine {
            "wallust" => {
                if !st.wallust_available {
                    st.generating = false;
                    st.status_message = "Falta wallust (nixos-rebuild)".into();
                    let _ = self.persist_state(&st);
                    return Err(CoreError::NotFound("wallust not in PATH".into()));
                }
                run_wallust(&self.paths, &wp_path, &mode)?
            }
            _ => {
                if !st.matugen_available {
                    st.generating = false;
                    st.status_message = "Falta matugen (nixos-rebuild)".into();
                    let _ = self.persist_state(&st);
                    return Err(CoreError::NotFound("matugen not in PATH".into()));
                }
                run_matugen(&wp_path, &mode, &st.matugen_scheme, st.matugen_contrast)?
            }
        };

        let label = if engine == "wallust" { "Wallust" } else { "Matugen" };
        let status = format!("{label} · {mode}");
        self.apply_palette_internal(st, pal, status)
    }

    pub fn toggle_mode(&self) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        let next_mode = if st.mode == "dark" { "light" } else { "dark" };
        st.mode = next_mode.into();

        if st.active_source == "preset" && get_preset(&st.active_name).is_some() {
            let name = st.active_name.clone();
            return self.apply_preset(&name, Some(next_mode));
        }
        if st.active_source == "matugen" && self.current_wallpaper_from_home_state().is_some() {
            return self.generate("matugen", None, None, None, Some(next_mode));
        }
        if st.active_source == "wallust" && self.current_wallpaper_from_home_state().is_some() {
            return self.generate("wallust", None, None, None, Some(next_mode));
        }
        if st.active_source == "saved"
            && let Some(cur) = st.active_palette.clone()
        {
            let slug = sanitize_slug(&st.active_name);
            let base = slug.strip_suffix("-dark").or_else(|| slug.strip_suffix("-light")).unwrap_or(&slug);
            let pair_slug = format!("{base}-{next_mode}");
            if let Some(pair) = st.saved_themes.iter().find(|t| t.slug == pair_slug).cloned() {
                let status = format!("{} · {}", pair.name, pair.palette.mode);
                return self.apply_palette_internal(st, pair.palette, status);
            }
            let adapted = adapt_palette_to_mode(&cur, next_mode);
            let status = format!("{} · {}", adapted.name, next_mode);
            return self.apply_palette_internal(st, adapted, status);
        }

        self.apply_preset("catppuccin", Some(next_mode))
    }

    pub fn cycle_accent(&self) -> CoreResult<ColorsState> {
        let st = self.load_state();
        let Some(mut pal) = st.active_palette.clone() else {
            return Err(CoreError::NotFound("No active palette".into()));
        };
        let candidates: Vec<String> = [4usize, 2, 3, 1, 5, 6]
            .iter()
            .filter_map(|&i| pal.ansi.get(i).cloned())
            .filter(|c| !c.is_empty())
            .collect();
        if candidates.is_empty() {
            return Ok(st);
        }
        let cur = norm_hex(&pal.accent, "");
        let idx = candidates.iter().position(|c| c == &cur).unwrap_or(0);
        let next_raw = &candidates[(idx + 1) % candidates.len()];
        let next_accent = ensure_contrast(next_raw, &pal.bg, 4.5, &pal.mode);
        pal.accent = next_accent.clone();
        pal.fg_on_accent = contrast_fg(&next_accent, "#12131a", "#f8f9fc");
        let status = format!("Acento {next_accent}");
        self.apply_palette_internal(st, pal, status)
    }

    pub fn set_matugen_scheme(&self, scheme_id: &str) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        st.matugen_scheme = scheme_id.to_string();
        self.persist_state(&st)?;
        if st.active_source == "matugen" && self.current_wallpaper_from_home_state().is_some() {
            return self.generate("matugen", None, Some(scheme_id), None, None);
        }
        Ok(st)
    }

    pub fn toggle_auto_wallpaper_sync(&self) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        st.auto_wallpaper_sync = !st.auto_wallpaper_sync;
        self.persist_state(&st)?;
        Ok(st)
    }

    pub fn save_current_theme(&self, raw_name: &str) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        let slug = sanitize_slug(raw_name);
        if slug.is_empty() {
            return Err(CoreError::InvalidInput("Nombre de tema inválido".into()));
        }
        let mut pal =
            st.active_palette.clone().ok_or_else(|| CoreError::NotFound("No active palette".into()))?;
        pal.name = raw_name.trim().to_string();
        pal.source = "saved".into();

        let target = self.paths.themes_dir().join(format!("{slug}.json"));
        write_json_atomic(&target, &pal)?;

        st.saved_themes = self.scan_saved_themes();
        st.status_message = format!("Guardado: {}", pal.name);
        self.persist_state(&st)?;
        Ok(st)
    }

    pub fn delete_saved_theme(&self, slug_raw: &str) -> CoreResult<ColorsState> {
        let mut st = self.load_state();
        let slug = sanitize_slug(slug_raw);
        if slug.is_empty() {
            return Ok(st);
        }
        let target = self.paths.themes_dir().join(format!("{slug}.json"));
        let _ = fs::remove_file(target);
        st.saved_themes = self.scan_saved_themes();
        self.persist_state(&st)?;
        Ok(st)
    }

    /// Hook llamado por `eamm-wallpaper` cuando cambia el fondo y `autoWallpaperSync` está activo.
    pub fn on_wallpaper_changed(&self, wallpaper: &Path) -> CoreResult<()> {
        let st = self.load_state();
        if !st.auto_wallpaper_sync {
            return Ok(());
        }
        let engine = if st.dynamic_engine == "wallust" && st.wallust_available {
            "wallust"
        } else if st.matugen_available {
            "matugen"
        } else {
            return Ok(());
        };
        let _ = self.generate(engine, Some(wallpaper), None, None, None)?;
        Ok(())
    }
}
