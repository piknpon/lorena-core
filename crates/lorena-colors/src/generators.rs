use crate::color_math::{color_saturation, contrast_ratio, mix, norm_hex, validate_palette};
use lorena_common::{CoreError, CoreResult, LorenaPaths, Palette};
use serde_json::Value;
use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn command_exists(bin: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    for dir in env::split_paths(&path_var) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return true;
        }
    }
    false
}

fn unwrap_color_value(val: &Value, fallback: &str) -> String {
    match val {
        Value::String(s) => norm_hex(s, fallback),
        Value::Object(map) => {
            if let Some(Value::String(s)) = map.get("color") {
                return norm_hex(s, fallback);
            }
            if let Some(Value::String(s)) = map.get("hex") {
                return norm_hex(s, fallback);
            }
            fallback.to_string()
        }
        _ => fallback.to_string(),
    }
}

fn extract_matugen_color(colors_obj: Option<&Value>, key: &str, mode_name: &str, fallback: &str) -> String {
    let Some(obj) = colors_obj.and_then(Value::as_object) else {
        return fallback.to_string();
    };
    if let Some(mode_map) = obj.get(mode_name).and_then(Value::as_object)
        && let Some(val) = mode_map.get(key)
    {
        return unwrap_color_value(val, fallback);
    }
    if let Some(entry) = obj.get(key) {
        if let Some(s) = entry.as_str() {
            return norm_hex(s, fallback);
        }
        if let Some(map) = entry.as_object() {
            if let Some(v) = map.get(mode_name) {
                return unwrap_color_value(v, fallback);
            }
            if let Some(v) = map.get("default") {
                return unwrap_color_value(v, fallback);
            }
            if let Some(Value::String(s)) = map.get("color") {
                return norm_hex(s, fallback);
            }
        }
    }
    fallback.to_string()
}

pub fn build_from_matugen(data: &Value, mode_name: &str) -> Palette {
    let c = data.get("colors").or(Some(data));
    let b16 = data.get("base16");
    let is_dark = mode_name != "light";

    let bg = extract_matugen_color(c, "surface", mode_name, if is_dark { "#1a1b26" } else { "#eff1f5" });
    let fg = extract_matugen_color(c, "on_surface", mode_name, if is_dark { "#cdd6f4" } else { "#1c1b1f" });
    let accent = extract_matugen_color(c, "primary", mode_name, if is_dark { "#89b4fa" } else { "#1e66f5" });
    let accent_alt =
        extract_matugen_color(c, "tertiary", mode_name, if is_dark { "#a6e3a1" } else { "#378a24" });
    let secondary = extract_matugen_color(c, "secondary", mode_name, &mix(&accent, &fg, 0.35));
    let urgent = extract_matugen_color(c, "error", mode_name, if is_dark { "#f38ba8" } else { "#d20f39" });

    let b16_red = extract_matugen_color(b16, "base08", mode_name, &urgent);
    let b16_yellow =
        extract_matugen_color(b16, "base0a", mode_name, if is_dark { "#f9e2af" } else { "#a86810" });
    let b16_green = extract_matugen_color(b16, "base0b", mode_name, &accent_alt);
    let b16_cyan = extract_matugen_color(b16, "base0c", mode_name, &mix(&accent, &accent_alt, 0.45));
    let b16_blue = extract_matugen_color(b16, "base0d", mode_name, &accent);
    let b16_purple = extract_matugen_color(b16, "base0e", mode_name, &secondary);

    let warning = b16_yellow.clone();
    let bg_card = extract_matugen_color(c, "surface_container", mode_name, &mix(&bg, &fg, 0.05));
    let bg_surface = extract_matugen_color(c, "surface_container_high", mode_name, &mix(&bg, &fg, 0.09));
    let bg_elevated = extract_matugen_color(c, "surface_container_highest", mode_name, &mix(&bg, &fg, 0.14));
    let border = extract_matugen_color(c, "outline_variant", mode_name, &mix(&bg, &fg, 0.16));
    let border_strong = extract_matugen_color(c, "outline", mode_name, &mix(&bg, &fg, 0.28));
    let fg_subtle = extract_matugen_color(c, "on_surface_variant", mode_name, &mix(&fg, &bg, 0.24));
    let fg_muted = mix(&fg, &bg, 0.38);

    validate_palette(&Palette {
        name: "matugen".into(),
        source: "matugen".into(),
        mode: mode_name.into(),
        bg,
        bg_card: bg_card.clone(),
        bg_surface,
        bg_elevated,
        fg: fg.clone(),
        fg_subtle: fg_subtle.clone(),
        fg_muted,
        fg_on_accent: String::new(),
        accent: accent.clone(),
        accent_alt: accent_alt.clone(),
        warning: warning.clone(),
        urgent: urgent.clone(),
        border,
        border_strong: border_strong.clone(),
        ansi: vec![
            if is_dark { bg_card } else { fg.clone() },
            b16_red,
            b16_green,
            b16_yellow,
            b16_blue,
            b16_purple,
            b16_cyan.clone(),
            fg_subtle,
            border_strong,
            urgent,
            accent_alt,
            warning,
            accent,
            secondary,
            b16_cyan,
            fg,
        ],
    })
}

pub fn build_from_wallust(data: &Value, mode_name: &str) -> Palette {
    let is_dark = mode_name != "light";
    let bg = data
        .get("background")
        .and_then(Value::as_str)
        .map(|s| norm_hex(s, if is_dark { "#1a1b26" } else { "#eff1f5" }))
        .unwrap_or_else(|| if is_dark { "#1a1b26" } else { "#eff1f5" }.into());
    let fg = data
        .get("foreground")
        .and_then(Value::as_str)
        .map(|s| norm_hex(s, if is_dark { "#cdd6f4" } else { "#2e3440" }))
        .unwrap_or_else(|| if is_dark { "#cdd6f4" } else { "#2e3440" }.into());

    let mut ansi = Vec::with_capacity(16);
    for i in 0..16 {
        let key = format!("color{i}");
        let fb = if i < 8 { &bg } else { &fg };
        let col =
            data.get(&key).and_then(Value::as_str).map(|s| norm_hex(s, fb)).unwrap_or_else(|| fb.clone());
        ansi.push(col);
    }

    let pick_best = |indices: &[usize], fallback: &str| -> String {
        let mut best = fallback.to_string();
        let mut best_score = -1.0_f64;
        for &idx in indices {
            if let Some(c) = ansi.get(idx) {
                if c == &bg || c == &fg {
                    continue;
                }
                let sat = color_saturation(c);
                let cr = contrast_ratio(c, &bg);
                let score = sat * 2.5 + cr.min(8.0) * 0.35;
                if score > best_score {
                    best_score = score;
                    best = c.clone();
                }
            }
        }
        best
    };

    let accent = pick_best(&[4, 12, 6, 14, 5], if is_dark { "#89b4fa" } else { "#1e66f5" });
    let accent_alt = pick_best(&[2, 10, 6, 14], if is_dark { "#a6e3a1" } else { "#378a24" });
    let warning = pick_best(&[3, 11, 1], if is_dark { "#f9e2af" } else { "#a86810" });
    let urgent = pick_best(&[1, 9, 5], if is_dark { "#f38ba8" } else { "#c8233c" });

    let step_target = if is_dark { "#ffffff" } else { "#000000" };
    validate_palette(&Palette {
        name: "wallust".into(),
        source: "wallust".into(),
        mode: mode_name.into(),
        bg: bg.clone(),
        bg_card: mix(&bg, step_target, if is_dark { 0.045 } else { 0.035 }),
        bg_surface: mix(&bg, step_target, if is_dark { 0.09 } else { 0.075 }),
        bg_elevated: mix(&bg, step_target, if is_dark { 0.145 } else { 0.125 }),
        fg: fg.clone(),
        fg_subtle: mix(&fg, &bg, 0.22),
        fg_muted: mix(&fg, &bg, 0.38),
        fg_on_accent: String::new(),
        accent,
        accent_alt,
        warning,
        urgent,
        border: mix(&bg, &fg, 0.16),
        border_strong: mix(&bg, &fg, 0.28),
        ansi,
    })
}

pub fn run_matugen(image_path: &Path, mode: &str, scheme: &str, contrast: f64) -> CoreResult<Palette> {
    if !image_path.is_file() {
        return Err(CoreError::NotFound(format!("Wallpaper not found: {}", image_path.display())));
    }
    let output = Command::new("matugen")
        .arg("image")
        .arg(image_path)
        .args([
            "--dry-run",
            "--json",
            "hex",
            "--mode",
            mode,
            "--type",
            scheme,
            "--contrast",
            &contrast.to_string(),
        ])
        .output()
        .map_err(|e| CoreError::Command { cmd: "matugen".into(), detail: e.to_string() })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CoreError::Command { cmd: "matugen".into(), detail: stderr.trim().to_string() });
    }

    let parsed: Value = serde_json::from_slice(&output.stdout)?;
    Ok(build_from_matugen(&parsed, mode))
}

pub fn run_wallust(paths: &LorenaPaths, image_path: &Path, mode: &str) -> CoreResult<Palette> {
    if !image_path.is_file() {
        return Err(CoreError::NotFound(format!("Wallpaper not found: {}", image_path.display())));
    }
    let pal_arg = if mode == "light" { "light16" } else { "dark16" };
    let output = Command::new("wallust")
        .args(["run", "-s", "-q", "-k", "-c", "lchmixed", "-p", pal_arg])
        .arg(image_path)
        .output()
        .map_err(|e| CoreError::Command { cmd: "wallust".into(), detail: e.to_string() })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CoreError::Command { cmd: "wallust".into(), detail: stderr.trim().to_string() });
    }

    let wallust_json = paths.colors_dir().join("wallust.json");
    let raw = fs::read_to_string(&wallust_json)
        .map_err(|source| CoreError::IoPath { path: wallust_json, source })?;
    let parsed: Value = serde_json::from_str(&raw)?;
    Ok(build_from_wallust(&parsed, mode))
}
