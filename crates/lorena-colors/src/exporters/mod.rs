pub mod apps;
pub mod browsers;
pub mod terminals;
pub mod toolkits;
pub mod wm;

pub use apps::{build_btop_theme, build_obsidian_css, build_yazi_theme_toml};
pub use browsers::{build_chromium_manifest, build_firefox_css};
pub use terminals::{build_foot_ini, build_oh_my_posh_json, build_osc_payload, build_zsh_colors};
pub use toolkits::{build_gtk_css, build_kdeglobals, build_qtct_conf, build_qtct_scheme};
pub use wm::{build_hyprland_lua, build_niri_kdl, build_sway_colors};

use crate::generators::command_exists;
use lorena_common::{CoreResult, LorenaPaths, Palette, write_atomic};
use rayon::prelude::*;
use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub(crate) fn ansi_or<'a>(p: &'a Palette, idx: usize, fallback: &'a str) -> &'a str {
    p.ansi.get(idx).map(String::as_str).unwrap_or(fallback)
}

pub(crate) fn run_quiet(bin: &str, args: &[&str]) {
    let _ = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Exporta los 16 archivos atómicamente en paralelo y ejecuta hooks post-aplicación.
pub fn export_all_targets(paths: &LorenaPaths, p: &Palette) -> CoreResult<()> {
    let dir = paths.colors_dir();
    fs::create_dir_all(dir.join("chromium-theme"))?;

    let files: Vec<(PathBuf, String)> = vec![
        (dir.join("gtk.css"), build_gtk_css(p)),
        (dir.join("foot.ini"), build_foot_ini(p)),
        (dir.join("yazi-theme.toml"), build_yazi_theme_toml(p)),
        (dir.join("btop.theme"), build_btop_theme(p)),
        (dir.join("obsidian.css"), build_obsidian_css(p)),
        (dir.join("qtct.conf"), build_qtct_scheme(p)),
        (dir.join("qt6ct.conf"), build_qtct_conf(p, &dir)),
        (dir.join("qt5ct.conf"), build_qtct_conf(p, &dir)),
        (dir.join("kdeglobals"), build_kdeglobals(p)),
        (dir.join("hyprland.lua"), build_hyprland_lua(p)),
        (dir.join("niri.kdl"), build_niri_kdl(p)),
        (dir.join("sway"), build_sway_colors(p)),
        (dir.join("firefox.css"), build_firefox_css(p)),
        (dir.join("chromium-theme/manifest.json"), build_chromium_manifest(p)),
        (dir.join("zsh.zsh"), build_zsh_colors(p)),
        (dir.join("oh-my-posh.json"), build_oh_my_posh_json(p, paths)),
    ];

    files.par_iter().try_for_each(|(path, content)| write_atomic(path, content.as_bytes()))?;

    let is_light = p.mode == "light";
    let portal_scheme = if is_light { "prefer-light" } else { "prefer-dark" };
    let gtk_theme = if is_light { "adw-gtk3" } else { "adw-gtk3-dark" };
    let icon_theme = if is_light { "breeze" } else { "breeze-dark" };
    let gtk_dark = if is_light { "false" } else { "true" };
    let obs_theme = if is_light { "moonstone" } else { "obsidian" };

    // 1. gsettings / XDG Desktop Portal
    if command_exists("gsettings") {
        run_quiet("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", portal_scheme]);
        run_quiet("gsettings", &["set", "org.gnome.desktop.interface", "gtk-theme", gtk_theme]);
        run_quiet("gsettings", &["set", "org.gnome.desktop.interface", "icon-theme", icon_theme]);
    }

    // 2. ~/.config/gtk-{3,4}.0/settings.ini
    for sub in ["gtk-3.0/settings.ini", "gtk-4.0/settings.ini"] {
        let ini = paths.config_home.join(sub);
        toolkits::update_ini_key(&ini, "gtk-application-prefer-dark-theme", gtk_dark);
        toolkits::update_ini_key(&ini, "gtk-theme-name", gtk_theme);
        toolkits::update_ini_key(&ini, "gtk-icon-theme-name", icon_theme);
    }

    // 3. kdeglobals fuera de Plasma
    if env::var_os("KDE_FULL_SESSION").is_none() {
        let kde_target = paths.config_home.join("kdeglobals");
        let is_symlink =
            fs::symlink_metadata(&kde_target).map(|m| m.file_type().is_symlink()).unwrap_or(false);
        if !is_symlink && let Ok(bytes) = fs::read(dir.join("kdeglobals")) {
            let _ = write_atomic(&kde_target, &bytes);
        }
    }

    // 4. OSC directo a /dev/pts/[0-9]*
    let osc = build_osc_payload(p);
    terminals::send_osc_to_terminals(&osc);

    // 5. btop symlink + SIGUSR2 vía /proc
    let btop_themes = paths.config_home.join("btop/themes");
    let _ = fs::create_dir_all(&btop_themes);
    let btop_link = btop_themes.join("eamm.theme");
    if !btop_link.exists() {
        let _ = symlink(dir.join("btop.theme"), &btop_link);
    }
    let btop_conf = paths.config_home.join("btop/btop.conf");
    if btop_conf.is_file()
        && !fs::symlink_metadata(&btop_conf).map(|m| m.file_type().is_symlink()).unwrap_or(false)
        && let Ok(raw) = fs::read_to_string(&btop_conf)
        && raw.contains("color_theme = \"Default\"")
    {
        let replaced = raw.replace("color_theme = \"Default\"", "color_theme = \"eamm\"");
        let _ = write_atomic(&btop_conf, replaced.as_bytes());
    }
    apps::signal_btop_sigusr2();

    // 6. Obsidian vaults
    apps::sync_obsidian(paths, &dir.join("obsidian.css"), obs_theme);

    // 7. Live WM reload
    wm::reload_wm_live(p);

    // 8. Firefox profiles
    browsers::sync_firefox(paths, &dir);

    // 9. Sincronización opcional con eamm-greeter
    if command_exists("eamm-greeter") {
        let _ = Command::new("eamm-greeter")
            .arg("sync")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    Ok(())
}
