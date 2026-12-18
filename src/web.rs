#![cfg(feature = "web")]

use anyhow::Result;
use axum::{
    response::IntoResponse,
    routing::get,
    Router,
    http::StatusCode,
    Json,
};
use serde_json::json;
use std::net::SocketAddr;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use crate::ipc;
use crate::daemon;

pub async fn serve(port: u16) -> Result<()> {
    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/api/state", get(state_handler))
        .route("/", get(index_handler));

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    
    println!("http://127.0.0.1:{}/", port);
    
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health_handler() -> impl IntoResponse {
    (StatusCode::OK, "ok")
}

async fn state_handler() -> impl IntoResponse {
    match get_daemon_state().await {
        Ok(state) => (StatusCode::OK, Json(state)).into_response(),
        Err(_) => {
            (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": "daemon not running"})))
                .into_response()
        }
    }
}

async fn index_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        [("content-type", "text/html; charset=utf-8")],
        include_str!("../web/index.html"),
    )
}

async fn get_daemon_state() -> Result<ipc::DaemonState> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        anyhow::bail!("daemon not running");
    }

    let socket = UnixStream::connect(&socket_path).await?;
    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    let mut line = String::new();
    reader.read_line(&mut line).await?; // Attached

    let msg = ipc::ClientMessage::Sync;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    // Drain Clipboard/Notification until StateUpdate (plugin-abi helper rule).
    for _ in 0..16 {
        line.clear();
        reader.read_line(&mut line).await?;
        match serde_json::from_str::<ipc::DaemonMessage>(&line) {
            Ok(ipc::DaemonMessage::StateUpdate(state)) => {
                return Ok(state);
            }
            Ok(ipc::DaemonMessage::Clipboard { .. })
            | Ok(ipc::DaemonMessage::Notification { .. })
            | Ok(ipc::DaemonMessage::NotifyAck) => {
                continue;
            }
            _ => {
                anyhow::bail!("unexpected daemon message");
            }
        }
    }

    anyhow::bail!("no StateUpdate received");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_router_creation() {
        let _app: Router = Router::new()
            .route("/health", get(health_handler));
    }
}
