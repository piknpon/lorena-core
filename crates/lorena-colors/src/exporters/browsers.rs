use crate::color_math::hex_to_rgb;
use lorena_common::{LorenaPaths, Palette, write_atomic};
use serde_json::json;
use std::fs;
use std::path::Path;

pub fn build_firefox_css(p: &Palette) -> String {
    format!(
        "/* Generado por Lorena Colors ({name} · {mode}) */\n\
:root {{\n\
  --eamm-bg: {bg};\n\
  --eamm-card: {bg_card};\n\
  --eamm-surface: {bg_surface};\n\
  --eamm-fg: {fg};\n\
  --eamm-accent: {accent};\n\
  --eamm-border: {border};\n\
  --lwt-accent-color: {bg} !important;\n\
  --toolbar-bgcolor: {bg_card} !important;\n\
  --toolbar-color: {fg} !important;\n\
  --urlbar-box-bgcolor: {bg_surface} !important;\n\
  --tab-selected-bgcolor: {bg_surface} !important;\n\
  --focus-outline-color: {accent} !important;\n\
}}\n\
#navigator-toolbox {{ background-color: var(--eamm-bg) !important; border-bottom: 1px solid var(--eamm-border) !important; }}\n\
#nav-bar {{ background-color: var(--eamm-card) !important; color: var(--eamm-fg) !important; }}\n\
#urlbar-background {{ background-color: var(--eamm-surface) !important; border-color: var(--eamm-border) !important; }}\n\
.tab-background[selected=\"true\"] {{ background: var(--eamm-surface) !important; border-bottom: 2px solid var(--eamm-accent) !important; }}\n",
        name = p.name,
        mode = p.mode,
        bg = p.bg,
        bg_card = p.bg_card,
        bg_surface = p.bg_surface,
        fg = p.fg,
        accent = p.accent,
        border = p.border,
    )
}

pub fn build_chromium_manifest(p: &Palette) -> String {
    let val = json!({
        "manifest_version": 3,
        "version": "1.0",
        "name": format!("Lorena Colors ({})", p.name),
        "description": "Tema dinámico generado por Lorena Core",
        "theme": {
            "colors": {
                "frame": hex_to_rgb(&p.bg),
                "frame_inactive": hex_to_rgb(&p.bg_card),
                "toolbar": hex_to_rgb(&p.bg_card),
                "tab_text": hex_to_rgb(&p.fg),
                "tab_background_text": hex_to_rgb(&p.fg_subtle),
                "bookmark_text": hex_to_rgb(&p.fg),
                "ntp_background": hex_to_rgb(&p.bg),
                "ntp_text": hex_to_rgb(&p.fg),
                "omnibox_background": hex_to_rgb(&p.bg_surface),
                "omnibox_text": hex_to_rgb(&p.fg),
                "button_background": hex_to_rgb(&p.bg_surface),
                "toolbar_button_icon": hex_to_rgb(&p.accent),
            }
        }
    });
    serde_json::to_string_pretty(&val).unwrap_or_default()
}

pub(crate) fn sync_firefox(paths: &LorenaPaths, colors_dir: &Path) {
    let ff_dir = paths.home.join(".mozilla/firefox");
    let Ok(entries) = fs::read_dir(&ff_dir) else {
        return;
    };
    let import_line = format!("@import url(\"file://{}/firefox.css\");", colors_dir.display());
    for entry in entries.flatten() {
        let prof = entry.path();
        if !prof.join("prefs.js").is_file() {
            continue;
        }
        let chrome_css = prof.join("chrome/userChrome.css");
        let existing_css = fs::read_to_string(&chrome_css).unwrap_or_default();
        if !existing_css.contains("eamm-shell/colors/firefox.css") {
            let updated = if existing_css.is_empty() {
                format!("{import_line}\n")
            } else {
                format!("{import_line}\n{existing_css}")
            };
            let _ = write_atomic(&chrome_css, updated.as_bytes());
        }

        let user_js = prof.join("user.js");
        let existing_js = fs::read_to_string(&user_js).unwrap_or_default();
        if !existing_js.contains("toolkit.legacyUserProfileCustomizations.stylesheets") {
            let updated = format!(
                "{existing_js}user_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", true);\n"
            );
            let _ = write_atomic(&user_js, updated.as_bytes());
        }
    }
}
