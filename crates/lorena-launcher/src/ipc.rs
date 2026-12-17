use crate::LauncherEngine;
use lorena_common::{CoreError, CoreResult, LorenaPaths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Search {
        mode: String,
        #[serde(default)]
        query: String,
        #[serde(default = "default_limit")]
        limit: usize,
        #[serde(default)]
        seq: u64,
    },
    RecordLaunch {
        id: String,
    },
    Reindex,
    Ping,
}

fn default_limit() -> usize {
    24
}

#[derive(Debug, Serialize)]
pub struct IpcResponse {
    pub seq: u64,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub async fn serve_ipc(paths: LorenaPaths, engine: Arc<LauncherEngine>) -> CoreResult<()> {
    let sock_path = paths.ipc_socket_path();
    if let Some(parent) = sock_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if sock_path.exists() {
        let _ = fs::remove_file(&sock_path);
    }

    let listener = UnixListener::bind(&sock_path)
        .map_err(|source| CoreError::IoPath { path: sock_path.clone(), source })?;
    tracing::info!("lorena-core IPC listening at {}", sock_path.display());

    loop {
        let (stream, _) = match listener.accept().await {
            Ok(pair) => pair,
            Err(err) => {
                tracing::warn!("IPC accept error: {err}");
                continue;
            }
        };
        let eng = Arc::clone(&engine);
        tokio::spawn(async move {
            let _ = handle_client(stream, eng).await;
        });
    }
}

async fn handle_client(stream: UnixStream, engine: Arc<LauncherEngine>) -> CoreResult<()> {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();

    while reader.read_line(&mut line).await? > 0 {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            let resp = match serde_json::from_str::<IpcRequest>(trimmed) {
                Ok(IpcRequest::Search { mode, query, limit, seq }) => {
                    let items_val = if mode == "apps" {
                        serde_json::to_value(engine.search_apps(&query, limit))
                    } else {
                        serde_json::to_value(engine.search_files(&query, limit))
                    };
                    match items_val {
                        Ok(v) => IpcResponse { seq, ok: true, items: Some(v), error: None },
                        Err(e) => IpcResponse { seq, ok: false, items: None, error: Some(e.to_string()) },
                    }
                }
                Ok(IpcRequest::RecordLaunch { id }) => {
                    engine.record_launch(&id);
                    IpcResponse { seq: 0, ok: true, items: None, error: None }
                }
                Ok(IpcRequest::Reindex) => {
                    let eng = Arc::clone(&engine);
                    tokio::task::spawn_blocking(move || eng.reindex_all());
                    IpcResponse { seq: 0, ok: true, items: None, error: None }
                }
                Ok(IpcRequest::Ping) => {
                    IpcResponse { seq: 0, ok: true, items: Some(serde_json::json!("pong")), error: None }
                }
                Err(err) => IpcResponse { seq: 0, ok: false, items: None, error: Some(err.to_string()) },
            };

            let mut out = serde_json::to_string(&resp)?;
            out.push('\n');
            write_half.write_all(out.as_bytes()).await?;
        }
        line.clear();
    }
    Ok(())
}

/// Envía una consulta JSON-RPC única al socket del daemon (latencia <1ms).
pub async fn send_ipc_line(paths: &LorenaPaths, request_json: &str) -> CoreResult<String> {
    let sock_path = paths.ipc_socket_path();
    let mut stream = UnixStream::connect(&sock_path)
        .await
        .map_err(|source| CoreError::IoPath { path: sock_path, source })?;
    stream.write_all(request_json.as_bytes()).await?;
    if !request_json.ends_with('\n') {
        stream.write_all(b"\n").await?;
    }
    stream.flush().await?;

    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    reader.read_line(&mut resp).await?;
    Ok(resp)
}
