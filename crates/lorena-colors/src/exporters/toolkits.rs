use super::ansi_or;
use crate::color_math::{contrast_fg, qt_argb, rgb_comma};
use lorena_common::{Palette, write_atomic};
use std::fs;
use std::path::Path;

pub fn build_gtk_css(p: &Palette) -> String {
    let is_dark = p.mode != "light";
    let shade = if is_dark { "rgba(0, 0, 0, 0.36)" } else { "rgba(0, 0, 0, 0.12)" };
    let success_fg = contrast_fg(&p.accent_alt, "#12131a", "#f8f9fc");
    let warning_fg = contrast_fg(&p.warning, "#12131a", "#f8f9fc");

    format!(
        "/* Generado por Lorena Colors ({name} · {mode}) */\n\
@define-color accent_color {accent};\n\
@define-color accent_bg_color {accent};\n\
@define-color accent_fg_color {fg_on_accent};\n\
@define-color destructive_color {urgent};\n\
@define-color destructive_bg_color {urgent};\n\
@define-color destructive_fg_color {fg_on_accent};\n\
@define-color success_color {accent_alt};\n\
@define-color success_bg_color {accent_alt};\n\
@define-color success_fg_color {success_fg};\n\
@define-color warning_color {warning};\n\
@define-color warning_bg_color {warning};\n\
@define-color warning_fg_color {warning_fg};\n\
@define-color error_color {urgent};\n\
@define-color error_bg_color {urgent};\n\
@define-color error_fg_color {fg_on_accent};\n\
@define-color window_bg_color {bg};\n\
@define-color window_fg_color {fg};\n\
@define-color view_bg_color {bg_card};\n\
@define-color view_fg_color {fg};\n\
@define-color headerbar_bg_color {bg_card};\n\
@define-color headerbar_fg_color {fg};\n\
@define-color headerbar_border_color {border};\n\
@define-color headerbar_backdrop_color {bg};\n\
@define-color headerbar_shade_color {shade};\n\
@define-color card_bg_color {bg_card};\n\
@define-color card_fg_color {fg};\n\
@define-color card_shade_color {shade};\n\
@define-color dialog_bg_color {bg_card};\n\
@define-color dialog_fg_color {fg};\n\
@define-color popover_bg_color {bg_surface};\n\
@define-color popover_fg_color {fg};\n\
@define-color sidebar_bg_color {bg_card};\n\
@define-color sidebar_fg_color {fg};\n\
@define-color sidebar_backdrop_color {bg};\n\
@define-color secondary_sidebar_bg_color {bg_surface};\n\
@define-color secondary_sidebar_fg_color {fg};\n\
@define-color shade_color {shade};\n\
@define-color scrollbar_outline_color {border_strong};\n\
@define-color theme_bg_color {bg};\n\
@define-color theme_fg_color {fg};\n\
@define-color theme_base_color {bg_card};\n\
@define-color theme_text_color {fg};\n\
@define-color theme_selected_bg_color {accent};\n\
@define-color theme_selected_fg_color {fg_on_accent};\n\
@define-color theme_unfocused_bg_color {bg};\n\
@define-color theme_unfocused_fg_color {fg_subtle};\n\
@define-color theme_unfocused_base_color {bg_card};\n\
@define-color theme_unfocused_text_color {fg_subtle};\n\
@define-color insensitive_bg_color {bg};\n\
@define-color insensitive_fg_color {fg_muted};\n\
@define-color insensitive_base_color {bg_card};\n\
@define-color borders {border};\n\
@define-color unfocused_borders {border};\n",
        name = p.name,
        mode = p.mode,
        accent = p.accent,
        fg_on_accent = p.fg_on_accent,
        urgent = p.urgent,
        accent_alt = p.accent_alt,
        warning = p.warning,
        bg = p.bg,
        fg = p.fg,
        bg_card = p.bg_card,
        bg_surface = p.bg_surface,
        border = p.border,
        border_strong = p.border_strong,
        fg_subtle = p.fg_subtle,
        fg_muted = p.fg_muted,
    )
}

pub fn build_qtct_scheme(p: &Palette) -> String {
    let mauve = ansi_or(p, 5, &p.accent);
    let shadow = if p.mode == "dark" { "#050608" } else { &p.border_strong };

    let fmt =
        |cols: &[&str]| -> String { cols.iter().map(|c| qt_argb(c, "ff")).collect::<Vec<_>>().join(", ") };

    let active = fmt(&[
        &p.fg,
        &p.bg_surface,
        &p.bg_elevated,
        &p.bg_surface,
        &p.border_strong,
        &p.border,
        &p.fg,
        &p.fg_on_accent,
        &p.fg,
        &p.bg_card,
        &p.bg,
        shadow,
        &p.accent,
        &p.fg_on_accent,
        &p.accent,
        mauve,
        &p.bg_surface,
        &p.bg,
        &p.bg_elevated,
        &p.fg,
        &p.fg_muted,
        &p.accent,
    ]);
    let disabled = fmt(&[
        &p.fg_muted,
        &p.bg_card,
        &p.bg_surface,
        &p.bg_card,
        &p.border,
        &p.border,
        &p.fg_muted,
        &p.fg_muted,
        &p.fg_muted,
        &p.bg,
        &p.bg,
        shadow,
        &p.bg_elevated,
        &p.fg_muted,
        &p.fg_muted,
        &p.fg_muted,
        &p.bg_card,
        &p.bg,
        &p.bg_surface,
        &p.fg_muted,
        &p.fg_muted,
        &p.fg_muted,
    ]);
    let inactive = fmt(&[
        &p.fg,
        &p.bg_surface,
        &p.bg_elevated,
        &p.bg_surface,
        &p.border_strong,
        &p.border,
        &p.fg,
        &p.fg_on_accent,
        &p.fg,
        &p.bg_card,
        &p.bg,
        shadow,
        &p.bg_elevated,
        &p.fg,
        &p.accent,
        mauve,
        &p.bg_surface,
        &p.bg,
        &p.bg_elevated,
        &p.fg,
        &p.fg_muted,
        &p.accent,
    ]);

    format!(
        "# Generado por Lorena Colors ({} · {})\n\
[ColorScheme]\n\
active_colors={active}\n\
disabled_colors={disabled}\n\
inactive_colors={inactive}\n",
        p.name, p.mode
    )
}

pub fn build_qtct_conf(p: &Palette, colors_dir: &Path) -> String {
    let icon_theme = if p.mode == "light" { "breeze" } else { "breeze-dark" };
    format!(
        "# Generado por Lorena Colors ({} · {})\n\
[Appearance]\n\
color_scheme_path={}/qtct.conf\n\
custom_palette=true\n\
icon_theme={icon_theme}\n\
standard_dialogs=default\n\
style=Fusion\n\n\
[Fonts]\n\
fixed=\"JetBrainsMono Nerd Font,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"\n\
general=\"Noto Sans,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"\n",
        p.name,
        p.mode,
        colors_dir.display()
    )
}

pub fn build_kdeglobals(p: &Palette) -> String {
    let mauve = ansi_or(p, 5, &p.accent);
    let bg = rgb_comma(&p.bg);
    let bg_card = rgb_comma(&p.bg_card);
    let bg_surf = rgb_comma(&p.bg_surface);
    let bg_elev = rgb_comma(&p.bg_elevated);
    let fg = rgb_comma(&p.fg);
    let fg_sub = rgb_comma(&p.fg_subtle);
    let fg_mut = rgb_comma(&p.fg_muted);
    let fg_on = rgb_comma(&p.fg_on_accent);
    let acc = rgb_comma(&p.accent);
    let pos = rgb_comma(&p.accent_alt);
    let neu = rgb_comma(&p.warning);
    let neg = rgb_comma(&p.urgent);
    let vis = rgb_comma(mauve);

    let sec = |name: &str, bg_norm: &str, bg_alt: &str, fg_norm: &str| -> String {
        format!(
            "[{name}]\n\
BackgroundAlternate={bg_alt}\n\
BackgroundNormal={bg_norm}\n\
DecorationFocus={acc}\n\
DecorationHover={acc}\n\
ForegroundActive={acc}\n\
ForegroundInactive={fg_mut}\n\
ForegroundLink={acc}\n\
ForegroundNegative={neg}\n\
ForegroundNeutral={neu}\n\
ForegroundNormal={fg_norm}\n\
ForegroundPositive={pos}\n\
ForegroundVisited={vis}\n\n"
        )
    };

    let icon_theme = if p.mode == "light" { "breeze" } else { "breeze-dark" };

    format!(
        "{}{}{}{}{}{}{}{}[General]\nColorScheme=EammColors-{}-{}\n\n\
[Icons]\nTheme={icon_theme}\n\n\
[KDE]\ncontrast=4\n\n\
[WM]\n\
activeBackground={bg_card}\n\
activeBlend={bg_card}\n\
activeForeground={fg}\n\
inactiveBackground={bg}\n\
inactiveBlend={bg}\n\
inactiveForeground={fg_mut}\n",
        sec("Colors:Button", &bg_surf, &bg_elev, &fg),
        sec("Colors:Complementary", &bg_card, &bg, &fg),
        sec("Colors:Header", &bg_card, &bg_surf, &fg),
        sec("Colors:Header][Inactive", &bg, &bg_card, &fg_sub),
        sec("Colors:Selection", &acc, &bg_elev, &fg_on),
        sec("Colors:Tooltip", &bg_elev, &bg_surf, &fg),
        sec("Colors:View", &bg_card, &bg_surf, &fg),
        sec("Colors:Window", &bg, &bg_card, &fg),
        p.name,
        p.mode
    )
}

pub(crate) fn update_ini_key(file: &Path, key: &str, value: &str) {
    if fs::symlink_metadata(file).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        return;
    }
    let existing = fs::read_to_string(file).unwrap_or_else(|_| "[Settings]\n".into());
    let prefix = format!("{key}=");
    let mut found = false;
    let mut lines: Vec<String> = existing
        .lines()
        .map(|line| {
            if line.starts_with(&prefix) {
                found = true;
                format!("{key}={value}")
            } else {
                line.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(format!("{key}={value}"));
    }
    let out = format!("{}\n", lines.join("\n"));
    let _ = write_atomic(file, out.as_bytes());
}
