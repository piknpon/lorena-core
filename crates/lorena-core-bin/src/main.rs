mod cli;
mod daemon;

use clap::Parser;
use cli::{
    Cli, ColorsAction, Commands, LauncherAction, NetworkAction, SyncAction, SysinfoAction,
    WallpaperAction, WeatherAction,
};
use lorena_colors::ColorEngine;
use lorena_common::{CoreResult, LorenaPaths};
use lorena_launcher::LauncherEngine;
use lorena_network::NetworkEngine;
use lorena_sync::SyncEngine;
use lorena_sysinfo::{LedMonitor, SysInfoEngine};
use lorena_wallpaper::WallpaperEngine;
use lorena_weather::WeatherEngine;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let paths = LorenaPaths::detect();

    let res = match cli.command {
        Commands::Daemon => daemon::run_daemon(paths),
        Commands::Colors { action } => run_colors(paths, action),
        Commands::Sync { action } => run_sync(paths, action),
        Commands::Wallpaper { action } => run_wallpaper(paths, action),
        Commands::Launcher { action } => run_launcher(paths, action),
        Commands::Sysinfo { action } => run_sysinfo(paths, action),
        Commands::Weather { action } => run_weather(paths, action),
        Commands::Network { action } => run_network(paths, action),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("lorena-core error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_colors(paths: LorenaPaths, action: ColorsAction) -> CoreResult<()> {
    let engine = ColorEngine::new(paths);
    match action {
        ColorsAction::Refresh => {
            engine.refresh_state()?;
        }
        ColorsAction::Apply { name, mode } => {
            engine.apply_preset(&name, mode.as_deref())?;
        }
        ColorsAction::Generate { engine: gen_engine, wallpaper, scheme, contrast, mode } => {
            let wp = if wallpaper.trim().is_empty() { None } else { Some(PathBuf::from(wallpaper)) };
            engine.generate(&gen_engine, wp.as_deref(), scheme.as_deref(), contrast, mode.as_deref())?;
        }
        ColorsAction::ToggleMode => {
            engine.toggle_mode()?;
        }
        ColorsAction::CycleAccent => {
            engine.cycle_accent()?;
        }
        ColorsAction::SetScheme { scheme } => {
            engine.set_matugen_scheme(&scheme)?;
        }
        ColorsAction::ToggleAutoSync => {
            engine.toggle_auto_wallpaper_sync()?;
        }
        ColorsAction::Save { name } => {
            engine.save_current_theme(&name)?;
        }
        ColorsAction::Delete { slug } => {
            engine.delete_saved_theme(&slug)?;
        }
        ColorsAction::ListPresets => {
            let presets = lorena_colors::presets::all_presets();
            println!("{}", serde_json::to_string_pretty(&presets)?);
        }
    }
    Ok(())
}

fn run_sync(paths: LorenaPaths, action: SyncAction) -> CoreResult<()> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    rt.block_on(async move {
        let engine = SyncEngine::new(paths);
        match action {
            SyncAction::Refresh => {
                engine.refresh("").await?;
            }
            SyncAction::Syncthing { action, folder } => {
                let fld = if folder.trim().is_empty() { None } else { Some(folder.as_str()) };
                engine.syncthing_action(&action, fld).await?;
            }
            SyncAction::Rclone { action, remote } => {
                let rem = if remote.trim().is_empty() { None } else { Some(remote.as_str()) };
                engine.rclone_action(&action, rem).await?;
            }
            SyncAction::SetTab { tab } => {
                engine.set_tab(&tab).await?;
            }
        }
        Ok(())
    })
}

fn run_wallpaper(paths: LorenaPaths, action: WallpaperAction) -> CoreResult<()> {
    let engine = WallpaperEngine::new(paths);
    match action {
        WallpaperAction::Scan => {
            engine.scan_and_publish("")?;
        }
        WallpaperAction::Set { path, restore } => {
            engine.set_wallpaper(&path, restore)?;
        }
        WallpaperAction::Next => {
            engine.step_wallpaper(1)?;
        }
        WallpaperAction::Prev => {
            engine.step_wallpaper(-1)?;
        }
        WallpaperAction::Random => {
            engine.random_wallpaper()?;
        }
        WallpaperAction::Import { path, category, apply } => {
            let target = engine.import_file(&path, category.as_deref(), apply)?;
            println!("{}", target.display());
        }
        WallpaperAction::SetAvatar { path } => {
            engine.set_avatar(&path)?;
        }
        WallpaperAction::CreateCategory { name } => {
            engine.create_category(&name)?;
        }
        WallpaperAction::MoveCategory { path, category } => {
            engine.move_to_category(&path, &category)?;
        }
        WallpaperAction::SetOption { key, value } => {
            engine.update_setting(&key, &value)?;
        }
        WallpaperAction::EnsureDaemon => {
            let _ = engine.ensure_daemon();
            engine.scan_and_publish("")?;
        }
    }
    Ok(())
}

fn run_launcher(paths: LorenaPaths, action: LauncherAction) -> CoreResult<()> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    rt.block_on(async move {
        match action {
            LauncherAction::Query { mode, query, limit, seq } => {
                let req = serde_json::json!({
                    "cmd": "search",
                    "mode": mode,
                    "query": query,
                    "limit": limit,
                    "seq": seq,
                })
                .to_string();
                match lorena_launcher::ipc::send_ipc_line(&paths, &req).await {
                    Ok(resp) => print!("{resp}"),
                    Err(_) => {
                        let eng = LauncherEngine::new(paths);
                        eng.reindex_all();
                        let items = if mode == "apps" {
                            serde_json::to_value(eng.search_apps(&query, limit))?
                        } else {
                            serde_json::to_value(eng.search_files(&query, limit))?
                        };
                        let resp = serde_json::json!({ "seq": seq, "ok": true, "items": items });
                        println!("{resp}");
                    }
                }
            }
            LauncherAction::RecordLaunch { id } => {
                let req = serde_json::json!({ "cmd": "record_launch", "id": id }).to_string();
                if lorena_launcher::ipc::send_ipc_line(&paths, &req).await.is_err() {
                    let eng = LauncherEngine::new(paths);
                    eng.record_launch(&id);
                }
            }
            LauncherAction::Reindex => {
                let req = serde_json::json!({ "cmd": "reindex" }).to_string();
                let _ = lorena_launcher::ipc::send_ipc_line(&paths, &req).await;
            }
            LauncherAction::Bridge => {
                daemon::run_ipc_bridge(paths).await?;
            }
        }
        Ok(())
    })
}

fn run_sysinfo(paths: LorenaPaths, action: SysinfoAction) -> CoreResult<()> {
    match action {
        SysinfoAction::Refresh => {
            let engine = SysInfoEngine::new(paths);
            engine.refresh_and_publish()?;
        }
        SysinfoAction::Status => {
            let engine = SysInfoEngine::new(paths);
            let snap = engine.refresh_and_publish()?;
            println!("{}", serde_json::to_string_pretty(&snap)?);
        }
        SysinfoAction::Leds => {
            let mut leds = LedMonitor::new();
            leds.publish_now(&paths)?;
        }
    }
    Ok(())
}

fn run_weather(paths: LorenaPaths, action: WeatherAction) -> CoreResult<()> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    rt.block_on(async move {
        let engine = WeatherEngine::new(paths);
        match action {
            WeatherAction::Refresh { force } => {
                engine.refresh(force).await?;
            }
            WeatherAction::ToggleUnit => {
                engine.toggle_unit().await?;
            }
            WeatherAction::Auto => {
                engine.use_auto_location().await?;
            }
            WeatherAction::SetLocation { name, latitude, longitude, detail } => {
                engine.select_manual_location(&name, &detail, latitude, longitude).await?;
            }
            WeatherAction::Search { query } => {
                let res = engine.search_locations(&query).await;
                println!("{}", serde_json::to_string(&res)?);
            }
        }
        Ok(())
    })
}

fn run_network(paths: LorenaPaths, action: NetworkAction) -> CoreResult<()> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    rt.block_on(async move {
        let engine = NetworkEngine::new(paths);
        match action {
            NetworkAction::Refresh => {
                engine.refresh(false).await?;
            }
            NetworkAction::Scan => {
                engine.scan_wifi().await?;
            }
            NetworkAction::ToggleWifi => {
                engine.toggle_wifi().await?;
            }
            NetworkAction::Connect { ssid } => {
                engine.connect_wifi(&ssid).await?;
            }
            NetworkAction::Reconnect => {
                engine.reconnect_ethernet().await?;
            }
        }
        Ok(())
    })
}
