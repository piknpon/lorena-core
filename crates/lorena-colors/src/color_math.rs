use lorena_common::Palette;

pub fn norm_hex(c: &str, fallback: &str) -> String {
    let s = c.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return format!("#{}", hex.to_ascii_lowercase());
        }
        if hex.len() == 8 && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return format!("#{}", hex[..6].to_ascii_lowercase());
        }
    } else if s.len() == 6 && s.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return format!("#{}", s.to_ascii_lowercase());
    }
    fallback.to_string()
}

pub fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let norm = norm_hex(hex, "#1a1b26");
    let h = norm.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(26);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(27);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(38);
    [r, g, b]
}

pub fn rgb_to_hex(r: f64, g: f64, b: f64) -> String {
    let clamp = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", clamp(r), clamp(g), clamp(b))
}

pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> [f64; 3] {
    let rn = r as f64 / 255.0;
    let gn = g as f64 / 255.0;
    let bn = b as f64 / 255.0;
    let max = rn.max(gn).max(bn);
    let min = rn.min(gn).min(bn);
    let l = (max + min) / 2.0;

    if (max - min).abs() < f64::EPSILON {
        return [0.0, 0.0, l];
    }

    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };

    let h = if (max - rn).abs() < f64::EPSILON {
        ((gn - bn) / d + if gn < bn { 6.0 } else { 0.0 }) / 6.0
    } else if (max - gn).abs() < f64::EPSILON {
        ((bn - rn) / d + 2.0) / 6.0
    } else {
        ((rn - gn) / d + 4.0) / 6.0
    };

    [h, s, l]
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    if s <= 0.0 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return [v, v, v];
    }

    fn hue2rgb(p: f64, q: f64, mut t: f64) -> f64 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 0.5 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        }
        p
    }

    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let to_u8 = |v: f64| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    [to_u8(hue2rgb(p, q, h + 1.0 / 3.0)), to_u8(hue2rgb(p, q, h)), to_u8(hue2rgb(p, q, h - 1.0 / 3.0))]
}

pub fn mix(hex_a: &str, hex_b: &str, t: f64) -> String {
    let a = hex_to_rgb(hex_a);
    let b = hex_to_rgb(hex_b);
    rgb_to_hex(
        a[0] as f64 + (b[0] as f64 - a[0] as f64) * t,
        a[1] as f64 + (b[1] as f64 - a[1] as f64) * t,
        a[2] as f64 + (b[2] as f64 - a[2] as f64) * t,
    )
}

pub fn relative_luminance(hex: &str) -> f64 {
    let rgb = hex_to_rgb(hex);
    let lin = rgb.map(|v| {
        let c = v as f64 / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]
}

pub fn contrast_ratio(hex_a: &str, hex_b: &str) -> f64 {
    let l1 = relative_luminance(hex_a);
    let l2 = relative_luminance(hex_b);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn contrast_fg(hex_bg: &str, dark_cand: &str, light_cand: &str) -> String {
    let dark = norm_hex(dark_cand, "#14151c");
    let light = norm_hex(light_cand, "#f7f8fc");
    if contrast_ratio(&dark, hex_bg) >= contrast_ratio(&light, hex_bg) { dark } else { light }
}

pub fn ensure_contrast(hex_fg: &str, hex_bg: &str, min_ratio: f64, mode_name: &str) -> String {
    let fallback = if mode_name == "light" { "#2e3440" } else { "#e5e9f0" };
    let cur = norm_hex(hex_fg, fallback);
    if contrast_ratio(&cur, hex_bg) >= min_ratio {
        return cur;
    }

    let rgb = hex_to_rgb(&cur);
    let hsl = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
    let bg_lum = relative_luminance(hex_bg);
    let go_lighter = if mode_name == "dark" { bg_lum < 0.5 } else { bg_lum < 0.18 };

    let mut lo = if go_lighter { hsl[2] } else { 0.04 };
    let mut hi = if go_lighter { 0.96 } else { hsl[2] };
    let mut best = cur;

    for _ in 0..14 {
        let mid = (lo + hi) / 2.0;
        let out_rgb = hsl_to_rgb(hsl[0], hsl[1], mid);
        let cand = rgb_to_hex(out_rgb[0] as f64, out_rgb[1] as f64, out_rgb[2] as f64);
        if contrast_ratio(&cand, hex_bg) >= min_ratio {
            best = cand;
            if go_lighter {
                hi = mid;
            } else {
                lo = mid;
            }
        } else if go_lighter {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    if contrast_ratio(&best, hex_bg) >= min_ratio {
        return best;
    }

    let target = if go_lighter { "#f7f8fc" } else { "#14151c" };
    for step in 2..=10 {
        let t = step as f64 * 0.1;
        let cand = mix(&best, target, t);
        if contrast_ratio(&cand, hex_bg) >= min_ratio {
            return cand;
        }
    }
    target.to_string()
}

pub fn color_saturation(hex: &str) -> f64 {
    let rgb = hex_to_rgb(hex);
    rgb_to_hsl(rgb[0], rgb[1], rgb[2])[1]
}

pub fn strip_hash(hex: &str) -> String {
    norm_hex(hex, "#1a1b26").trim_start_matches('#').to_string()
}

pub fn rgb_comma(hex: &str) -> String {
    let [r, g, b] = hex_to_rgb(hex);
    format!("{r},{g},{b}")
}

pub fn qt_argb(hex: &str, alpha_hex: &str) -> String {
    format!("#{alpha_hex}{}", strip_hash(hex))
}

pub fn sanitize_slug(name: &str) -> String {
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

pub fn validate_palette(raw: &Palette) -> Palette {
    let mut p = raw.clone();
    let is_dark = p.mode != "light";
    p.mode = if is_dark { "dark" } else { "light" }.to_string();

    let mut bg = norm_hex(&p.bg, if is_dark { "#1a1b26" } else { "#eff1f5" });
    let bg_lum = relative_luminance(&bg);
    if is_dark && bg_lum > 0.22 {
        let rgb = hex_to_rgb(&bg);
        let hsl = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
        let fixed = hsl_to_rgb(hsl[0], hsl[1].min(0.30), 0.11);
        bg = rgb_to_hex(fixed[0] as f64, fixed[1] as f64, fixed[2] as f64);
    } else if !is_dark && bg_lum < 0.62 {
        let rgb = hex_to_rgb(&bg);
        let hsl = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
        let fixed = hsl_to_rgb(hsl[0], hsl[1].min(0.25), 0.94);
        bg = rgb_to_hex(fixed[0] as f64, fixed[1] as f64, fixed[2] as f64);
    }
    p.bg = bg.clone();

    let step_target = if is_dark { "#ffffff" } else { "#000000" };
    let fb_card = mix(&bg, step_target, if is_dark { 0.04 } else { 0.035 });
    let fb_surface = mix(&bg, step_target, if is_dark { 0.08 } else { 0.075 });
    let fb_elev = mix(&bg, step_target, if is_dark { 0.13 } else { 0.12 });
    p.bg_card = norm_hex(&p.bg_card, &fb_card);
    p.bg_surface = norm_hex(&p.bg_surface, &fb_surface);
    p.bg_elevated = norm_hex(&p.bg_elevated, &fb_elev);

    let fg_fb = if is_dark { "#e5e9f0" } else { "#2e3440" };
    p.fg = ensure_contrast(&norm_hex(&p.fg, fg_fb), &bg, 7.0, &p.mode);
    p.fg = ensure_contrast(&p.fg, &p.bg_card, 6.5, &p.mode);

    let fg_sub_fb = mix(&p.fg, &bg, 0.24);
    p.fg_subtle = ensure_contrast(&norm_hex(&p.fg_subtle, &fg_sub_fb), &bg, 4.6, &p.mode);
    p.fg_subtle = ensure_contrast(&p.fg_subtle, &p.bg_card, 4.3, &p.mode);

    let fg_mut_fb = mix(&p.fg, &bg, 0.40);
    p.fg_muted = ensure_contrast(&norm_hex(&p.fg_muted, &fg_mut_fb), &bg, 3.2, &p.mode);
    p.fg_muted = ensure_contrast(&p.fg_muted, &p.bg_card, 3.0, &p.mode);

    p.accent =
        ensure_contrast(&norm_hex(&p.accent, if is_dark { "#89b4fa" } else { "#1e66f5" }), &bg, 4.5, &p.mode);
    p.accent = ensure_contrast(&p.accent, &p.bg_card, 4.2, &p.mode);

    p.accent_alt = ensure_contrast(
        &norm_hex(&p.accent_alt, if is_dark { "#a6e3a1" } else { "#378a24" }),
        &bg,
        4.5,
        &p.mode,
    );
    p.accent_alt = ensure_contrast(&p.accent_alt, &p.bg_card, 4.2, &p.mode);

    p.warning = ensure_contrast(
        &norm_hex(&p.warning, if is_dark { "#f9e2af" } else { "#a86810" }),
        &bg,
        4.5,
        &p.mode,
    );
    p.warning = ensure_contrast(&p.warning, &p.bg_card, 4.2, &p.mode);

    p.urgent =
        ensure_contrast(&norm_hex(&p.urgent, if is_dark { "#f38ba8" } else { "#c8233c" }), &bg, 4.5, &p.mode);
    p.urgent = ensure_contrast(&p.urgent, &p.bg_card, 4.2, &p.mode);

    let border_fb = mix(&bg, &p.fg, 0.16);
    let mut border = norm_hex(&p.border, &border_fb);
    if contrast_ratio(&border, &bg) < 1.22 {
        border = mix(&bg, &p.fg, if is_dark { 0.16 } else { 0.18 });
    }
    let border_strong_fb = mix(&bg, &p.fg, 0.28);
    let mut border_strong = norm_hex(&p.border_strong, &border_strong_fb);
    if contrast_ratio(&border_strong, &bg) < 1.50 {
        border_strong = mix(&bg, &p.fg, if is_dark { 0.28 } else { 0.30 });
    }
    p.border = border;
    p.border_strong = border_strong;

    p.fg_on_accent =
        contrast_fg(&p.accent, if is_dark { &bg } else { &p.fg }, if is_dark { &p.fg } else { &bg });
    if contrast_ratio(&p.fg_on_accent, &p.accent) < 4.5 {
        p.fg_on_accent = contrast_fg(&p.accent, "#12131a", "#f8f9fc");
    }

    let mix_acc_urg = mix(&p.accent, &p.urgent, 0.5);
    let mix_acc_alt = mix(&p.accent, &p.accent_alt, 0.5);
    let fallback_ansi = [
        p.bg_surface.clone(),
        p.urgent.clone(),
        p.accent_alt.clone(),
        p.warning.clone(),
        p.accent.clone(),
        mix_acc_urg.clone(),
        mix_acc_alt.clone(),
        p.fg_subtle.clone(),
        p.border_strong.clone(),
        p.urgent.clone(),
        p.accent_alt.clone(),
        p.warning.clone(),
        p.accent.clone(),
        mix_acc_urg,
        mix_acc_alt,
        p.fg.clone(),
    ];

    let mut safe_ansi = Vec::with_capacity(16);
    for (i, fb) in fallback_ansi.iter().enumerate() {
        let src = p.ansi.get(i).map(String::as_str).unwrap_or("");
        let mut col = norm_hex(src, fb);
        if (1..=6).contains(&i) {
            col = ensure_contrast(&col, &bg, 4.0, &p.mode);
        } else if i == 7 {
            col = ensure_contrast(&col, &bg, 4.5, &p.mode);
        } else if (9..=14).contains(&i) {
            col = ensure_contrast(&col, &bg, 4.3, &p.mode);
        } else if i == 15 {
            col = ensure_contrast(&col, &bg, 7.0, &p.mode);
        }
        safe_ansi.push(col);
    }
    p.ansi = safe_ansi;
    p
}

pub fn adapt_palette_to_mode(pal: &Palette, target_mode: &str) -> Palette {
    let is_dark = target_mode != "light";
    let base_rgb = hex_to_rgb(&pal.accent);
    let accent_hsl = rgb_to_hsl(base_rgb[0], base_rgb[1], base_rgb[2]);

    let bg_rgb = hsl_to_rgb(accent_hsl[0], accent_hsl[1].min(0.16), if is_dark { 0.10 } else { 0.95 });
    let bg = rgb_to_hex(bg_rgb[0] as f64, bg_rgb[1] as f64, bg_rgb[2] as f64);

    let fg_rgb = hsl_to_rgb(accent_hsl[0], accent_hsl[1].min(0.14), if is_dark { 0.88 } else { 0.22 });
    let fg = rgb_to_hex(fg_rgb[0] as f64, fg_rgb[1] as f64, fg_rgb[2] as f64);

    let step_target = if is_dark { "#ffffff" } else { "#000000" };
    validate_palette(&Palette {
        name: pal.name.clone(),
        source: if pal.source.is_empty() { "saved".into() } else { pal.source.clone() },
        mode: if is_dark { "dark" } else { "light" }.into(),
        bg: bg.clone(),
        bg_card: mix(&bg, step_target, if is_dark { 0.045 } else { 0.035 }),
        bg_surface: mix(&bg, step_target, if is_dark { 0.085 } else { 0.075 }),
        bg_elevated: mix(&bg, step_target, if is_dark { 0.14 } else { 0.125 }),
        fg: fg.clone(),
        fg_subtle: mix(&fg, &bg, 0.22),
        fg_muted: mix(&fg, &bg, 0.38),
        fg_on_accent: String::new(),
        accent: pal.accent.clone(),
        accent_alt: pal.accent_alt.clone(),
        warning: pal.warning.clone(),
        urgent: pal.urgent.clone(),
        border: mix(&bg, &fg, 0.16),
        border_strong: mix(&bg, &fg, 0.28),
        ansi: pal.ansi.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_wcag_black_white() {
        let ratio = contrast_ratio("#000000", "#ffffff");
        assert!((ratio - 21.0).abs() < 0.05);
    }

    #[test]
    fn ensure_contrast_fixes_unreadable_fg() {
        let fixed = ensure_contrast("#202124", "#1a1b26", 7.0, "dark");
        assert!(contrast_ratio(&fixed, "#1a1b26") >= 7.0);
    }

    #[test]
    fn slug_sanitization() {
        assert_eq!(sanitize_slug("  My Cool Theme! 2 "), "my-cool-theme-2");
    }
}
