use lorena_colors::ColorEngine;
use lorena_common::{CoreResult, LorenaPaths};
use lorena_launcher::LauncherEngine;
use lorena_network::NetworkEngine;
use lorena_sync::SyncEngine;
use lorena_sysinfo::{LedMonitor, SysInfoEngine};
use lorena_wallpaper::WallpaperEngine;
use lorena_weather::WeatherEngine;
use notify::event::{AccessKind, AccessMode, EventKind, ModifyKind};
use notify::{RecursiveMode, Watcher};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

pub(crate) fn run_daemon(paths: LorenaPaths) -> CoreResult<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async move {
        tracing::info!("Starting lorena-core daemon");

        // 1. Publicar estado inicial de Colors, Sysinfo y Wallpapers
        let color_engine = ColorEngine::new(paths.clone());
        let _ = color_engine.refresh_state();

        let sysinfo_paths = paths.clone();
        tokio::spawn(async move {
            let sysinfo = SysInfoEngine::new(sysinfo_paths);
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                let _ = sysinfo.refresh_and_publish();
            }
        });

        // LEDs CapsLock/NumLock (0 forks, caché de rutas sysfs, solo escribe al cambiar)
        let leds_paths = paths.clone();
        tokio::spawn(async move {
            let mut leds = LedMonitor::new();
            let _ = leds.publish_now(&leds_paths);
            let mut interval = tokio::time::interval(Duration::from_millis(200));
            let mut ticks: u32 = 0;
            loop {
                interval.tick().await;
                ticks = ticks.wrapping_add(1);
                if ticks.is_multiple_of(150) {
                    leds.rescan_devices();
                }
                let _ = leds.publish_if_changed(&leds_paths);
            }
        });

        // NetworkManager D-Bus (0 forks, estado inicial + refresco suave cada 15s)
        let net_paths = paths.clone();
        tokio::spawn(async move {
            let net = NetworkEngine::new(net_paths);
            let mut interval = tokio::time::interval(Duration::from_secs(15));
            loop {
                interval.tick().await;
                let _ = net.refresh(false).await;
            }
        });

        // Clima Open-Meteo (caché inmediata al arrancar + refresco cada 20 min)
        let weather_paths = paths.clone();
        tokio::spawn(async move {
            let weather = WeatherEngine::new(weather_paths);
            let _ = weather.refresh(false).await;
            let mut interval = tokio::time::interval(Duration::from_secs(1200));
            interval.tick().await;
            loop {
                interval.tick().await;
                let _ = weather.refresh(true).await;
            }
        });

        let wp_paths = paths.clone();
        tokio::task::spawn_blocking(move || {
            let wp = WallpaperEngine::new(wp_paths);
            let _ = wp.scan_and_publish("");
        });

        // 2. Watcher notify sobre biblioteca de wallpapers (solo mutaciones, ignora lecturas/metadata)
        let (wp_tx, mut wp_rx) = tokio::sync::mpsc::channel::<()>(8);
        let wp_watch_dir = paths.wallpapers_dir();
        let _ = std::fs::create_dir_all(&wp_watch_dir);
        let _watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res && is_relevant_wallpaper_event(&ev.kind) {
                let _ = wp_tx.try_send(());
            }
        })
        .and_then(|mut w| {
            w.watch(&wp_watch_dir, RecursiveMode::Recursive)?;
            Ok(w)
        })
        .ok();

        let wp_paths_watch = paths.clone();
        tokio::spawn(async move {
            while wp_rx.recv().await.is_some() {
                tokio::time::sleep(Duration::from_millis(350)).await;
                while wp_rx.try_recv().is_ok() {}
                let p = wp_paths_watch.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    let wp = WallpaperEngine::new(p);
                    let _ = wp.scan_and_publish("");
                })
                .await;
            }
        });

        // 3. Sync inicial + refresco suave cada 15s solo si hay actividad
        let sync_paths = paths.clone();
        tokio::spawn(async move {
            let sync = SyncEngine::new(sync_paths);
            let mut active = sync.refresh("").await.map(|s| s.any_active).unwrap_or(false);
            let mut interval = tokio::time::interval(Duration::from_secs(15));
            loop {
                interval.tick().await;
                if active {
                    active = sync.refresh("").await.map(|s| s.any_active).unwrap_or(false);
                }
            }
        });

        // 4. Launcher index + IPC socket (<1ms)
        let launcher = Arc::new(LauncherEngine::new(paths.clone()));
        let launcher_init = Arc::clone(&launcher);
        tokio::task::spawn_blocking(move || {
            launcher_init.reindex_all();
        });

        // Re-indexación periódica suave cada 5 minutos
        let launcher_periodic = Arc::clone(&launcher);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(300));
            interval.tick().await;
            loop {
                interval.tick().await;
                let eng = Arc::clone(&launcher_periodic);
                let _ = tokio::task::spawn_blocking(move || eng.reindex_all()).await;
            }
        });

        let ipc_paths = paths.clone();
        let ipc_task = tokio::spawn(async move {
            if let Err(err) = lorena_launcher::ipc::serve_ipc(ipc_paths, launcher).await {
                tracing::error!("IPC server error: {err}");
            }
        });

        let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = async {
                if let Some(ref mut s) = sigterm {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }
        ipc_task.abort();
        let _ = std::fs::remove_file(paths.ipc_socket_path());
        tracing::info!("lorena-core daemon stopped");
        Ok(())
    })
}

pub(crate) async fn run_ipc_bridge(paths: LorenaPaths) -> CoreResult<()> {
    let sock_path = paths.ipc_socket_path();
    let mut stdin = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut line = String::new();

    // Mantiene conexión persistente al socket; reconecta si el daemon se reinicia.
    let mut conn: Option<(BufReader<tokio::net::unix::OwnedReadHalf>, tokio::net::unix::OwnedWriteHalf)> =
        None;

    while stdin.read_line(&mut line).await? > 0 {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            if conn.is_none()
                && let Ok(stream) = UnixStream::connect(&sock_path).await
            {
                let (r, w) = stream.into_split();
                conn = Some((BufReader::new(r), w));
            }

            let mut replied = false;
            if let Some((ref mut r, ref mut w)) = conn {
                let payload = format!("{trimmed}\n");
                if w.write_all(payload.as_bytes()).await.is_ok() && w.flush().await.is_ok() {
                    let mut resp = String::new();
                    if r.read_line(&mut resp).await.unwrap_or(0) > 0 {
                        let _ = stdout.write_all(resp.as_bytes()).await;
                        let _ = stdout.flush().await;
                        replied = true;
                    }
                }
            }

            if !replied {
                conn = None;
                let err = "{\"seq\":0,\"ok\":false,\"error\":\"daemon_offline\"}\n";
                let _ = stdout.write_all(err.as_bytes()).await;
                let _ = stdout.flush().await;
            }
        }
        line.clear();
    }
    Ok(())
}

/// Filtra eventos de `notify` para ignorar lecturas (`Open`/`Read`/`Close(Read)`) y cambios de metadata (`atime`),
/// evitando que la vista previa del panel dispare re-escaneos y reescrituras en bucle de `wallpapers.json`.
fn is_relevant_wallpaper_event(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Name(_) | ModifyKind::Any)
            | EventKind::Access(AccessKind::Close(AccessMode::Write))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, DataChange, MetadataKind, RemoveKind, RenameMode};

    #[test]
    fn ignores_read_and_metadata_events() {
        assert!(!is_relevant_wallpaper_event(&EventKind::Access(AccessKind::Open(AccessMode::Read))));
        assert!(!is_relevant_wallpaper_event(&EventKind::Access(AccessKind::Read)));
        assert!(!is_relevant_wallpaper_event(&EventKind::Access(AccessKind::Close(AccessMode::Read))));
        assert!(!is_relevant_wallpaper_event(&EventKind::Modify(ModifyKind::Metadata(
            MetadataKind::AccessTime,
        ))));
        assert!(!is_relevant_wallpaper_event(&EventKind::Other));
    }

    #[test]
    fn accepts_mutation_events() {
        assert!(is_relevant_wallpaper_event(&EventKind::Create(CreateKind::File)));
        assert!(is_relevant_wallpaper_event(&EventKind::Remove(RemoveKind::File)));
        assert!(is_relevant_wallpaper_event(&EventKind::Modify(ModifyKind::Data(DataChange::Content))));
        assert!(is_relevant_wallpaper_event(&EventKind::Modify(ModifyKind::Name(RenameMode::Both))));
        assert!(is_relevant_wallpaper_event(&EventKind::Access(AccessKind::Close(AccessMode::Write))));
    }
}
