use lorena_common::{CoreError, CoreResult};
use zbus::Connection;
use zbus::zvariant::OwnedObjectPath;

#[zbus::proxy(
    interface = "org.freedesktop.systemd1.Manager",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1"
)]
trait SystemdManager {
    fn get_unit(&self, name: &str) -> zbus::Result<OwnedObjectPath>;
    fn start_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;
    fn stop_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;
    fn restart_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;
    fn reset_failed_unit(&self, name: &str) -> zbus::Result<()>;
}

#[zbus::proxy(interface = "org.freedesktop.systemd1.Unit", default_service = "org.freedesktop.systemd1")]
trait SystemdUnit {
    #[zbus(property)]
    fn active_state(&self) -> zbus::Result<String>;
}

async fn connect() -> CoreResult<Connection> {
    Connection::session().await.map_err(|e| CoreError::Other(format!("D-Bus session connect failed: {e}")))
}

pub async fn is_unit_active(unit: &str) -> bool {
    let Ok(conn) = connect().await else {
        return false;
    };
    let Ok(mgr) = SystemdManagerProxy::new(&conn).await else {
        return false;
    };
    let Ok(unit_path) = mgr.get_unit(unit).await else {
        return false;
    };
    let Ok(builder) = SystemdUnitProxy::builder(&conn).path(unit_path) else {
        return false;
    };
    let Ok(unit_proxy) = builder.build().await else {
        return false;
    };
    matches!(unit_proxy.active_state().await.as_deref(), Ok("active"))
}

pub async fn start_unit(unit: &str) -> CoreResult<()> {
    let conn = connect().await?;
    let mgr = SystemdManagerProxy::new(&conn)
        .await
        .map_err(|e| CoreError::Other(format!("systemd proxy error: {e}")))?;
    mgr.start_unit(unit, "replace")
        .await
        .map_err(|e| CoreError::Other(format!("StartUnit({unit}) failed: {e}")))?;
    Ok(())
}

pub async fn stop_unit(unit: &str) -> CoreResult<()> {
    let conn = connect().await?;
    let mgr = SystemdManagerProxy::new(&conn)
        .await
        .map_err(|e| CoreError::Other(format!("systemd proxy error: {e}")))?;
    let _ = mgr.stop_unit(unit, "replace").await;
    Ok(())
}

pub async fn restart_unit(unit: &str) -> CoreResult<()> {
    let conn = connect().await?;
    let mgr = SystemdManagerProxy::new(&conn)
        .await
        .map_err(|e| CoreError::Other(format!("systemd proxy error: {e}")))?;
    mgr.restart_unit(unit, "replace")
        .await
        .map_err(|e| CoreError::Other(format!("RestartUnit({unit}) failed: {e}")))?;
    Ok(())
}

pub async fn reset_failed_unit(unit: &str) {
    if let Ok(conn) = connect().await
        && let Ok(mgr) = SystemdManagerProxy::new(&conn).await
    {
        let _ = mgr.reset_failed_unit(unit).await;
    }
}
