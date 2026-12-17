use serde::{Deserialize, Serialize};

/// Paleta unificada de Familia Eamm Shell (contrato `colors-state.json` / `Theme.qml`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default = "default_mode")]
    pub mode: String,
    pub bg: String,
    pub bg_card: String,
    pub bg_surface: String,
    pub bg_elevated: String,
    pub fg: String,
    pub fg_subtle: String,
    pub fg_muted: String,
    pub fg_on_accent: String,
    pub accent: String,
    pub accent_alt: String,
    pub warning: String,
    pub urgent: String,
    pub border: String,
    pub border_strong: String,
    #[serde(default)]
    pub ansi: Vec<String>,
}

fn default_name() -> String {
    "catppuccin".to_string()
}
fn default_source() -> String {
    "preset".to_string()
}
fn default_mode() -> String {
    "dark".to_string()
}

impl Default for Palette {
    fn default() -> Self {
        Self::catppuccin_dark()
    }
}

impl Palette {
    pub fn catppuccin_dark() -> Self {
        Self {
            name: "catppuccin".into(),
            source: "preset".into(),
            mode: "dark".into(),
            bg: "#1a1b26".into(),
            bg_card: "#212333".into(),
            bg_surface: "#24283b".into(),
            bg_elevated: "#2f334d".into(),
            fg: "#cdd6f4".into(),
            fg_subtle: "#a6adc8".into(),
            fg_muted: "#7f849c".into(),
            fg_on_accent: "#161722".into(),
            accent: "#89b4fa".into(),
            accent_alt: "#a6e3a1".into(),
            warning: "#f9e2af".into(),
            urgent: "#f38ba8".into(),
            border: "#313244".into(),
            border_strong: "#45475a".into(),
            ansi: vec![
                "#45475a", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#bac2de",
                "#585b70", "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#a6adc8",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        }
    }
}

/// Estado persistente en `~/.local/state/eamm-shell/colors-state.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorsState {
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_source")]
    pub active_source: String,
    #[serde(default = "default_name")]
    pub active_name: String,
    #[serde(default = "default_engine")]
    pub dynamic_engine: String,
    #[serde(default = "default_scheme")]
    pub matugen_scheme: String,
    #[serde(default = "default_contrast")]
    pub matugen_contrast: f64,
    #[serde(default)]
    pub auto_wallpaper_sync: bool,
    #[serde(default)]
    pub active_palette: Option<Palette>,
    /// Campos informativos adicionales consumidos por QML (ignorados por apps antiguas).
    #[serde(default = "default_status")]
    pub status_message: String,
    #[serde(default)]
    pub matugen_available: bool,
    #[serde(default)]
    pub wallust_available: bool,
    #[serde(default)]
    pub generating: bool,
    #[serde(default)]
    pub saved_themes: Vec<SavedThemeEntry>,
}

fn default_engine() -> String {
    "matugen".into()
}
fn default_scheme() -> String {
    "scheme-tonal-spot".into()
}
fn default_contrast() -> f64 {
    0.25
}
fn default_status() -> String {
    "Listo".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedThemeEntry {
    pub slug: String,
    pub name: String,
    pub palette: Palette,
}

impl Default for ColorsState {
    fn default() -> Self {
        Self {
            mode: "dark".into(),
            active_source: "preset".into(),
            active_name: "catppuccin".into(),
            dynamic_engine: "matugen".into(),
            matugen_scheme: "scheme-tonal-spot".into(),
            matugen_contrast: 0.25,
            auto_wallpaper_sync: false,
            active_palette: Some(Palette::catppuccin_dark()),
            status_message: "Listo".into(),
            matugen_available: false,
            wallust_available: false,
            generating: false,
            saved_themes: Vec::new(),
        }
    }
}
