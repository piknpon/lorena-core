use super::ansi_or;
use crate::color_math::{contrast_fg, hex_to_rgb, rgb_to_hsl};
use lorena_common::{LorenaPaths, Palette, write_atomic, write_json_atomic};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn build_yazi_theme_toml(p: &Palette) -> String {
    let mauve = ansi_or(p, 5, &p.accent);
    let fg_alt = contrast_fg(&p.accent_alt, "#12131a", "#f8f9fc");
    let fg_urg = contrast_fg(&p.urgent, "#12131a", "#f8f9fc");
    let fg_warn = contrast_fg(&p.warning, "#12131a", "#f8f9fc");

    format!(
        "# Generado por Lorena Colors ({name} · {mode})\n\
[mgr]\n\
cwd = {{ fg = \"{accent}\", bold = true }}\n\
hovered = {{ fg = \"{fg_on}\", bg = \"{accent}\", bold = true }}\n\
preview_hovered = {{ underline = true }}\n\
find_keyword = {{ fg = \"{warning}\", bold = true, italic = true }}\n\
find_position = {{ fg = \"{accent_alt}\", bg = \"reset\", bold = true }}\n\
marker_copied = {{ fg = \"{accent_alt}\", bg = \"{accent_alt}\" }}\n\
marker_cut = {{ fg = \"{urgent}\", bg = \"{urgent}\" }}\n\
marker_marked = {{ fg = \"{accent}\", bg = \"{accent}\" }}\n\
marker_selected = {{ fg = \"{warning}\", bg = \"{warning}\" }}\n\
count_copied = {{ fg = \"{fg_alt}\", bg = \"{accent_alt}\" }}\n\
count_cut = {{ fg = \"{fg_urg}\", bg = \"{urgent}\" }}\n\
count_selected = {{ fg = \"{fg_warn}\", bg = \"{warning}\" }}\n\
border_symbol = \"│\"\n\
border_style = {{ fg = \"{border_strong}\" }}\n\n\
[tabs]\n\
active = {{ fg = \"{fg_on}\", bg = \"{accent}\", bold = true }}\n\
inactive = {{ fg = \"{fg_subtle}\", bg = \"{bg_surface}\" }}\n\n\
[mode]\n\
normal_main = {{ fg = \"{fg_on}\", bg = \"{accent}\", bold = true }}\n\
normal_alt = {{ fg = \"{accent}\", bg = \"{bg_surface}\" }}\n\
select_main = {{ fg = \"{fg_alt}\", bg = \"{accent_alt}\", bold = true }}\n\
select_alt = {{ fg = \"{accent_alt}\", bg = \"{bg_surface}\" }}\n\
unset_main = {{ fg = \"{fg_urg}\", bg = \"{urgent}\", bold = true }}\n\
unset_alt = {{ fg = \"{urgent}\", bg = \"{bg_surface}\" }}\n\n\
[status]\n\
sep_left = {{ open = \"\", close = \"\" }}\n\
sep_right = {{ open = \"\", close = \"\" }}\n\
overall = {{ fg = \"{fg}\", bg = \"{bg}\" }}\n\
perm_sep = {{ fg = \"{fg_muted}\" }}\n\
perm_type = {{ fg = \"{accent}\" }}\n\
perm_read = {{ fg = \"{warning}\" }}\n\
perm_write = {{ fg = \"{urgent}\" }}\n\
perm_exec = {{ fg = \"{accent_alt}\" }}\n\
progress_label = {{ fg = \"{fg}\", bold = true }}\n\
progress_normal = {{ fg = \"{accent}\", bg = \"{bg_surface}\" }}\n\
progress_error = {{ fg = \"{urgent}\", bg = \"{bg_surface}\" }}\n\n\
[spot]\n\
border = {{ fg = \"{accent}\" }}\n\
title = {{ fg = \"{accent_alt}\", bold = true }}\n\
tbl_col = {{ fg = \"{accent}\" }}\n\
tbl_cell = {{ fg = \"{fg_on}\", bg = \"{accent}\", bold = true }}\n\n\
[input]\n\
border = {{ fg = \"{accent}\" }}\n\
title = {{ fg = \"{fg}\", bold = true }}\n\
value = {{ fg = \"{fg}\" }}\n\
selected = {{ reversed = true }}\n\n\
[which]\n\
mask = {{ bg = \"{bg}\" }}\n\
cand = {{ fg = \"{accent}\", bold = true }}\n\
rest = {{ fg = \"{fg_muted}\" }}\n\
desc = {{ fg = \"{fg}\" }}\n\
separator = \" › \"\n\
separator_style = {{ fg = \"{border_strong}\" }}\n\n\
[confirm]\n\
border = {{ fg = \"{accent}\" }}\n\
title = {{ fg = \"{accent}\", bold = true }}\n\
body = {{ fg = \"{fg}\" }}\n\
list = {{ fg = \"{fg_subtle}\" }}\n\
btn_yes = {{ fg = \"{fg_alt}\", bg = \"{accent_alt}\", bold = true }}\n\
btn_no = {{ fg = \"{fg}\", bg = \"{bg_surface}\" }}\n\n\
[notify]\n\
title_info = {{ fg = \"{accent}\" }}\n\
title_warn = {{ fg = \"{warning}\" }}\n\
title_error = {{ fg = \"{urgent}\" }}\n\n\
[git]\n\
ignored = {{ fg = \"{fg_muted}\" }}\n\
untracked = {{ fg = \"{mauve}\" }}\n\
unstaged = {{ fg = \"{warning}\" }}\n\
staged = {{ fg = \"{accent_alt}\" }}\n\
added = {{ fg = \"{accent_alt}\" }}\n\
deleted = {{ fg = \"{urgent}\", bold = true }}\n\
updated = {{ fg = \"{warning}\" }}\n\
clean = {{}}\n",
        name = p.name,
        mode = p.mode,
        accent = p.accent,
        fg_on = p.fg_on_accent,
        warning = p.warning,
        accent_alt = p.accent_alt,
        urgent = p.urgent,
        border_strong = p.border_strong,
        fg_subtle = p.fg_subtle,
        bg_surface = p.bg_surface,
        fg = p.fg,
        bg = p.bg,
        fg_muted = p.fg_muted,
    )
}

pub fn build_btop_theme(p: &Palette) -> String {
    let mauve = ansi_or(p, 5, &p.accent);
    let cyan = ansi_or(p, 6, &p.accent_alt);
    format!(
        "# Generado por Lorena Colors ({name} · {mode})\n\
theme[main_bg]=\"{bg}\"\n\
theme[main_fg]=\"{fg}\"\n\
theme[title]=\"{fg}\"\n\
theme[hi_fg]=\"{accent}\"\n\
theme[selected_bg]=\"{bg_elev}\"\n\
theme[selected_fg]=\"{accent}\"\n\
theme[inactive_fg]=\"{fg_muted}\"\n\
theme[graph_text]=\"{fg_subtle}\"\n\
theme[meter_bg]=\"{bg_surface}\"\n\
theme[proc_misc]=\"{cyan}\"\n\
theme[cpu_box]=\"{accent}\"\n\
theme[mem_box]=\"{accent_alt}\"\n\
theme[net_box]=\"{mauve}\"\n\
theme[proc_box]=\"{border_strong}\"\n\
theme[div_line]=\"{border}\"\n\
theme[temp_start]=\"{accent_alt}\"\n\
theme[temp_mid]=\"{warning}\"\n\
theme[temp_end]=\"{urgent}\"\n\
theme[cpu_start]=\"{cyan}\"\n\
theme[cpu_mid]=\"{accent}\"\n\
theme[cpu_end]=\"{urgent}\"\n\
theme[free_start]=\"{accent_alt}\"\n\
theme[free_mid]=\"{cyan}\"\n\
theme[free_end]=\"{accent}\"\n\
theme[cached_start]=\"{accent}\"\n\
theme[cached_mid]=\"{mauve}\"\n\
theme[cached_end]=\"{warning}\"\n\
theme[available_start]=\"{accent_alt}\"\n\
theme[available_mid]=\"{warning}\"\n\
theme[available_end]=\"{urgent}\"\n\
theme[used_start]=\"{warning}\"\n\
theme[used_mid]=\"{mauve}\"\n\
theme[used_end]=\"{urgent}\"\n\
theme[download_start]=\"{cyan}\"\n\
theme[download_mid]=\"{accent}\"\n\
theme[download_end]=\"{mauve}\"\n\
theme[upload_start]=\"{accent_alt}\"\n\
theme[upload_mid]=\"{warning}\"\n\
theme[upload_end]=\"{urgent}\"\n\
theme[process_start]=\"{cyan}\"\n\
theme[process_mid]=\"{accent}\"\n\
theme[process_end]=\"{urgent}\"\n",
        name = p.name,
        mode = p.mode,
        bg = p.bg,
        fg = p.fg,
        accent = p.accent,
        bg_elev = p.bg_elevated,
        fg_muted = p.fg_muted,
        fg_subtle = p.fg_subtle,
        bg_surface = p.bg_surface,
        accent_alt = p.accent_alt,
        border_strong = p.border_strong,
        border = p.border,
        warning = p.warning,
        urgent = p.urgent,
    )
}

pub fn build_obsidian_css(p: &Palette) -> String {
    let red = ansi_or(p, 1, &p.urgent);
    let green = ansi_or(p, 2, &p.accent_alt);
    let yellow = ansi_or(p, 3, &p.warning);
    let blue = ansi_or(p, 4, &p.accent);
    let purple = ansi_or(p, 5, &p.accent);
    let cyan = ansi_or(p, 6, &p.accent_alt);
    let acc_rgb = hex_to_rgb(&p.accent);
    let acc_hsl = rgb_to_hsl(acc_rgb[0], acc_rgb[1], acc_rgb[2]);
    let acc_h = (acc_hsl[0] * 360.0).round() as u32;
    let acc_s = (acc_hsl[1] * 100.0).round() as u32;
    let acc_l = (acc_hsl[2] * 100.0).round() as u32;

    format!(
        "/* Generado por Lorena Colors ({name} · {mode}) */\n\
.theme-dark,\n\
.theme-light {{\n\
  --accent-h: {acc_h};\n\
  --accent-s: {acc_s}%;\n\
  --accent-l: {acc_l}%;\n\
  --background-primary: {bg};\n\
  --background-primary-alt: {bg_card};\n\
  --background-secondary: {bg_card};\n\
  --background-secondary-alt: {bg_surface};\n\
  --background-modifier-hover: {bg_surface};\n\
  --background-modifier-active-hover: {bg_elev};\n\
  --background-modifier-border: {border};\n\
  --background-modifier-border-hover: {border_strong};\n\
  --background-modifier-border-focus: {accent};\n\
  --background-modifier-form-field: {bg_surface};\n\
  --background-modifier-error: {urgent};\n\
  --background-modifier-success: {accent_alt};\n\
  --text-normal: {fg};\n\
  --text-muted: {fg_subtle};\n\
  --text-faint: {fg_muted};\n\
  --text-accent: {accent};\n\
  --text-accent-hover: {cyan};\n\
  --text-on-accent: {fg_on};\n\
  --text-error: {urgent};\n\
  --text-warning: {warning};\n\
  --text-success: {accent_alt};\n\
  --text-selection: rgba({r}, {g}, {b}, 0.28);\n\
  --interactive-normal: {bg_surface};\n\
  --interactive-hover: {bg_elev};\n\
  --interactive-accent: {accent};\n\
  --interactive-accent-hover: {cyan};\n\
  --color-accent: {accent};\n\
  --color-accent-1: {accent};\n\
  --color-accent-2: {cyan};\n\
  --color-red: {red};\n\
  --color-orange: {warning};\n\
  --color-yellow: {yellow};\n\
  --color-green: {green};\n\
  --color-cyan: {cyan};\n\
  --color-blue: {blue};\n\
  --color-purple: {purple};\n\
  --color-pink: {urgent};\n\
  --titlebar-background: {bg_card};\n\
  --titlebar-background-focused: {bg_card};\n\
  --ribbon-background: {bg_card};\n\
  --tab-background-active: {bg};\n\
  --code-background: {bg_card};\n\
  --code-normal: {fg};\n\
  --blockquote-border-color: {accent};\n\
  --link-color: {accent};\n\
  --link-color-hover: {cyan};\n\
  --link-external-color: {accent_alt};\n\
  --tag-color: {accent};\n\
  --tag-background: rgba({r}, {g}, {b}, 0.14);\n\
  --h1-color: {accent};\n\
  --h2-color: {purple};\n\
  --h3-color: {accent_alt};\n\
  --h4-color: {warning};\n\
  --h5-color: {cyan};\n\
  --h6-color: {fg_subtle};\n\
}}\n",
        name = p.name,
        mode = p.mode,
        bg = p.bg,
        bg_card = p.bg_card,
        bg_surface = p.bg_surface,
        bg_elev = p.bg_elevated,
        border = p.border,
        border_strong = p.border_strong,
        accent = p.accent,
        urgent = p.urgent,
        accent_alt = p.accent_alt,
        fg = p.fg,
        fg_subtle = p.fg_subtle,
        fg_muted = p.fg_muted,
        fg_on = p.fg_on_accent,
        warning = p.warning,
        r = acc_rgb[0],
        g = acc_rgb[1],
        b = acc_rgb[2],
    )
}

pub(crate) fn signal_btop_sigusr2() {
    let Ok(entries) = fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else {
            continue;
        };
        let Ok(pid_num) = pid_str.parse::<i32>() else {
            continue;
        };
        let comm_path = entry.path().join("comm");
        if let Ok(comm) = fs::read_to_string(comm_path)
            && comm.trim() == "btop"
        {
            let _ = kill(Pid::from_raw(pid_num), Signal::SIGUSR2);
        }
    }
}

pub(crate) fn sync_obsidian(paths: &LorenaPaths, obsidian_css_src: &Path, obsidian_theme: &str) {
    let mut vaults = BTreeSet::new();
    vaults.insert(paths.obsidian_default_vault());

    let obs_cfg = paths.config_home.join("obsidian/obsidian.json");
    if let Ok(raw) = fs::read_to_string(&obs_cfg)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(map) = val.get("vaults").and_then(Value::as_object)
    {
        for v in map.values() {
            if let Some(p) = v.get("path").and_then(Value::as_str) {
                vaults.insert(PathBuf::from(p));
            }
        }
    }

    let css_bytes = fs::read(obsidian_css_src).ok();
    for vault in vaults {
        let obs_dir = vault.join(".obsidian");
        if !obs_dir.is_dir() {
            continue;
        }
        if let Some(ref bytes) = css_bytes {
            let _ = write_atomic(&obs_dir.join("snippets/eamm-colors.css"), bytes);
        }
        let app_file = obs_dir.join("appearance.json");
        let mut app_val: Value = fs::read_to_string(&app_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({}));

        if let Some(obj) = app_val.as_object_mut() {
            obj.insert("theme".into(), json!(obsidian_theme));
            let mut snippets: BTreeSet<String> = obj
                .get("enabledCssSnippets")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default();
            snippets.insert("eamm-colors".into());
            obj.insert(
                "enabledCssSnippets".into(),
                Value::Array(snippets.into_iter().map(Value::String).collect()),
            );
            let _ = write_json_atomic(&app_file, &app_val);
        }
    }
}
