use super::ansi_or;
use crate::color_math::strip_hash;
use lorena_common::{LorenaPaths, Palette};
use serde_json::json;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

pub fn build_foot_ini(p: &Palette) -> String {
    let mut body = format!(
        "alpha=0.88\n\
background={}\n\
foreground={}\n\
cursor={} {}\n\
selection-foreground={}\n\
selection-background={}\n\
urls={}\n",
        strip_hash(&p.bg),
        strip_hash(&p.fg),
        strip_hash(&p.fg_on_accent),
        strip_hash(&p.accent),
        strip_hash(&p.fg_on_accent),
        strip_hash(&p.accent),
        strip_hash(&p.accent),
    );
    for i in 0..8 {
        if let Some(c) = p.ansi.get(i) {
            body.push_str(&format!("regular{i}={}\n", strip_hash(c)));
        }
    }
    for j in 0..8 {
        if let Some(c) = p.ansi.get(j + 8) {
            body.push_str(&format!("bright{j}={}\n", strip_hash(c)));
        }
    }
    format!(
        "# Generado por Lorena Colors ({} · {})\n\
[main]\n\
initial-color-theme={}\n\n\
[colors-dark]\n{body}\n\
[colors-light]\n{body}",
        p.name, p.mode, p.mode
    )
}

pub fn build_zsh_colors(p: &Palette) -> String {
    let mauve = ansi_or(p, 5, &p.accent);
    let sky = ansi_or(p, 6, &p.accent);
    format!(
        "# Generado por Lorena Colors ({name} · {mode})\n\
export EAMM_COLOR_MODE=\"{mode}\"\n\
export EAMM_COLOR_NAME=\"{name}\"\n\
export EAMM_COLOR_BG=\"{bg}\"\n\
export EAMM_COLOR_FG=\"{fg}\"\n\
export EAMM_COLOR_ACCENT=\"{accent}\"\n\
export EAMM_COLOR_ACCENT_ALT=\"{accent_alt}\"\n\
export EAMM_COLOR_WARNING=\"{warning}\"\n\
export EAMM_COLOR_URGENT=\"{urgent}\"\n\
export EAMM_COLOR_MUTED=\"{fg_muted}\"\n\
export EAMM_COLOR_BORDER=\"{border_strong}\"\n\n\
# zsh-autosuggestions\n\
ZSH_AUTOSUGGEST_HIGHLIGHT_STYLE=\"fg={fg_muted}\"\n\n\
# zsh-syntax-highlighting\n\
typeset -gA ZSH_HIGHLIGHT_STYLES\n\
ZSH_HIGHLIGHT_STYLES[default]=\"fg={fg}\"\n\
ZSH_HIGHLIGHT_STYLES[command]=\"fg={accent_alt}\"\n\
ZSH_HIGHLIGHT_STYLES[builtin]=\"fg={accent_alt}\"\n\
ZSH_HIGHLIGHT_STYLES[alias]=\"fg={accent_alt}\"\n\
ZSH_HIGHLIGHT_STYLES[arg0]=\"fg={accent_alt}\"\n\
ZSH_HIGHLIGHT_STYLES[function]=\"fg={accent}\"\n\
ZSH_HIGHLIGHT_STYLES[precommand]=\"fg={accent},underline\"\n\
ZSH_HIGHLIGHT_STYLES[unknown-token]=\"fg={urgent},bold\"\n\
ZSH_HIGHLIGHT_STYLES[reserved-word]=\"fg={mauve}\"\n\
ZSH_HIGHLIGHT_STYLES[path]=\"fg={fg},underline\"\n\
ZSH_HIGHLIGHT_STYLES[globbing]=\"fg={sky}\"\n\
ZSH_HIGHLIGHT_STYLES[single-quoted-argument]=\"fg={warning}\"\n\
ZSH_HIGHLIGHT_STYLES[double-quoted-argument]=\"fg={warning}\"\n\
ZSH_HIGHLIGHT_STYLES[dollar-quoted-argument]=\"fg={warning}\"\n\
ZSH_HIGHLIGHT_STYLES[single-hyphen-option]=\"fg={fg_subtle}\"\n\
ZSH_HIGHLIGHT_STYLES[double-hyphen-option]=\"fg={fg_subtle}\"\n\
ZSH_HIGHLIGHT_STYLES[comment]=\"fg={fg_muted}\"\n\
ZSH_HIGHLIGHT_STYLES[redirection]=\"fg={accent}\"\n\n\
# Menú de autocompletado TUI\n\
zstyle ':completion:*:descriptions' format '%F{{{accent}}}── %d ──%f'\n\
zstyle ':completion:*:warnings' format '%F{{{urgent}}}── sin coincidencias ──%f'\n\
zstyle ':completion:*:messages' format '%F{{{accent_alt}}}── %d ──%f'\n",
        name = p.name,
        mode = p.mode,
        bg = p.bg,
        fg = p.fg,
        accent = p.accent,
        accent_alt = p.accent_alt,
        warning = p.warning,
        urgent = p.urgent,
        fg_muted = p.fg_muted,
        fg_subtle = p.fg_subtle,
        border_strong = p.border_strong,
    )
}

pub fn build_oh_my_posh_json(p: &Palette, paths: &LorenaPaths) -> String {
    let mauve = ansi_or(p, 5, &p.accent);
    let sky = ansi_or(p, 6, &p.accent);
    let extends = paths.config_home.join("oh-my-posh/eamm-base.json");
    let val = json!({
        "$schema": "https://raw.githubusercontent.com/JanDeDobbeleer/oh-my-posh/main/themes/schema.json",
        "extends": extends.to_string_lossy(),
        "palette": {
            "bg": p.bg,
            "surface": p.bg_surface,
            "border": p.border_strong,
            "muted": p.fg_muted,
            "subtext": p.fg_subtle,
            "fg": p.fg,
            "blue": p.accent,
            "green": p.accent_alt,
            "yellow": p.warning,
            "red": p.urgent,
            "mauve": mauve,
            "sky": sky,
        }
    });
    let mut s = serde_json::to_string_pretty(&val).unwrap_or_default();
    s.push('\n');
    s
}

pub fn build_osc_payload(p: &Palette) -> String {
    let mut seq = format!(
        "\x1b]10;{}\x07\x1b]11;{}\x07\x1b]12;{}\x07\x1b]17;{}\x07\x1b]19;{}\x07",
        p.fg, p.bg, p.accent, p.accent, p.fg_on_accent
    );
    for (i, c) in p.ansi.iter().take(16).enumerate() {
        seq.push_str(&format!("\x1b]4;{i};{c}\x07"));
    }
    seq
}

pub(crate) fn send_osc_to_terminals(osc: &str) {
    let Ok(entries) = fs::read_dir("/dev/pts") else {
        return;
    };
    let bytes = osc.as_bytes();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // O_NONBLOCK evita bloquear jamás sobre una pty sin lector activo.
        if let Ok(mut f) = OpenOptions::new().write(true).custom_flags(0o4000).open(entry.path()) {
            let _ = f.write_all(bytes);
        }
    }
}
