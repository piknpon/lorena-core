use super::run_quiet;
use crate::color_math::strip_hash;
use crate::generators::command_exists;
use lorena_common::{CompositorKind, Palette};

pub fn build_hyprland_lua(p: &Palette) -> String {
    format!(
        "-- Generado por Lorena Colors ({} · {})\n\
hl.config({{\n\
    general = {{\n\
        [\"col.active_border\"]   = \"rgb({})\",\n\
        [\"col.inactive_border\"] = \"rgb({})\",\n\
    }},\n\
}})\n",
        p.name,
        p.mode,
        strip_hash(&p.accent),
        strip_hash(&p.border),
    )
}

pub fn build_niri_kdl(p: &Palette) -> String {
    format!(
        "// Generado por Lorena Colors ({} · {})\n\
layout {{\n\
    focus-ring {{\n\
        active-color \"{}\"\n\
        inactive-color \"{}\"\n\
    }}\n\
    border {{\n\
        active-color \"{}\"\n\
        inactive-color \"{}\"\n\
        urgent-color \"{}\"\n\
    }}\n\
}}\n",
        p.name, p.mode, p.accent, p.border, p.accent, p.border, p.urgent
    )
}

pub fn build_sway_colors(p: &Palette) -> String {
    format!(
        "# Generado por Lorena Colors ({} · {})\n\
client.focused          {} {} {} {} {}\n\
client.focused_inactive {} {} {} {} {}\n\
client.unfocused        {} {} {} {} {}\n\
client.urgent           {} {} {} {} {}\n",
        p.name,
        p.mode,
        p.accent,
        p.bg_card,
        p.fg,
        p.accent_alt,
        p.accent,
        p.border,
        p.bg,
        p.fg_subtle,
        p.border,
        p.border,
        p.border,
        p.bg,
        p.fg_muted,
        p.border,
        p.border,
        p.urgent,
        p.bg_card,
        p.fg,
        p.urgent,
        p.urgent,
    )
}

pub(crate) fn reload_wm_live(p: &Palette) {
    match CompositorKind::detect() {
        CompositorKind::Hyprland if command_exists("hyprctl") => {
            let active = format!("rgb({})", strip_hash(&p.accent));
            let inactive = format!("rgb({})", strip_hash(&p.border));
            run_quiet("hyprctl", &["keyword", "general:col.active_border", &active]);
            run_quiet("hyprctl", &["keyword", "general:col.inactive_border", &inactive]);
        }
        CompositorKind::Sway if command_exists("swaymsg") => {
            let focused =
                format!("client.focused {} {} {} {} {}", p.accent, p.bg_card, p.fg, p.accent_alt, p.accent);
            let f_inactive = format!(
                "client.focused_inactive {} {} {} {} {}",
                p.border, p.bg, p.fg_subtle, p.border, p.border
            );
            let unfocused =
                format!("client.unfocused {} {} {} {} {}", p.border, p.bg, p.fg_muted, p.border, p.border);
            let urgent =
                format!("client.urgent {} {} {} {} {}", p.urgent, p.bg_card, p.fg, p.urgent, p.urgent);
            run_quiet("swaymsg", &[&focused]);
            run_quiet("swaymsg", &[&f_inactive]);
            run_quiet("swaymsg", &[&unfocused]);
            run_quiet("swaymsg", &[&urgent]);
        }
        _ => {}
    }
}
