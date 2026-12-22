#![cfg(feature = "web")]

use anyhow::Result;
use axum::{
    response::IntoResponse,
    routing::get,
    Router,
    http::{StatusCode, HeaderMap, Request},
    Json,
    extract::{ws::{WebSocket, WebSocketUpgrade}, Query, State},
    middleware::{self, Next},
    body::Body,
};
use serde_json::json;
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use futures_util::{sink::SinkExt, stream::StreamExt};
use crate::ipc;
use crate::daemon;

#[derive(Deserialize)]
pub struct GridQuery {
    window_id: Option<String>,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    hz: Option<u32>,
}

fn percent_decode_token(encoded: &str) -> String {
    let mut result = String::new();
    let mut chars = encoded.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            } else {
                result.push('%');
                result.push_str(&hex);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    result
}

fn check_auth(required_token: &Option<String>, headers: &HeaderMap, query_token: Option<String>) -> bool {
    if required_token.is_none() || required_token.as_ref().unwrap().is_empty() {
        return true;
    }

    let required = required_token.as_ref().unwrap();

    if let Some(query_tok) = query_token {
        if query_tok == *required {
            return true;
        }
    }

    if let Some(auth_header) = headers.get("Authorization") {
        if let Ok(auth_str) = auth_header.to_str() {
            if auth_str.starts_with("Bearer ") {
                let provided_token = &auth_str[7..];
                return provided_token == required;
            }
        }
    }
    false
}

async fn auth_middleware(
    State(token): State<Arc<Option<String>>>,
    req: Request<Body>,
    next: Next,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    let path = req.uri().path();
    let headers = req.headers().clone();

    let query_token = req.uri().query().and_then(|q| {
        for param in q.split('&') {
            if let Some((key, value)) = param.split_once('=') {
                if key == "token" || key == "access_token" {
                    let decoded = percent_decode_token(value);
                    return Some(decoded);
                }
            }
        }
        None
    });

    if path == "/health" || path == "/" {
        return Ok(next.run(req).await);
    }

    if !check_auth(&token, &headers, query_token) {
        return Err((StatusCode::UNAUTHORIZED, Json(json!({"error": "unauthorized"}))));
    }

    Ok(next.run(req).await)
}

pub async fn serve(port: u16, token: Option<String>) -> Result<()> {
    let token_state = Arc::new(token);

    let app = Router::new()
        .route("/health", get(health_handler))
        .route("/api/state", get(state_handler))
        .route("/api/grid", get(grid_handler))
        .route("/ws", get(ws_handler))
        .route("/ws/grid", get(ws_grid_handler))
        .route("/", get(index_handler))
        .layer(middleware::from_fn_with_state(
            token_state.clone(),
            auth_middleware,
        ))
        .with_state(token_state);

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

async fn grid_handler(Query(params): Query<GridQuery>) -> impl IntoResponse {
    if params.format.as_deref() == Some("rgba") {
        let id = params.window_id.as_deref().filter(|s| !s.is_empty());
        return match get_daemon_rgba(id).await {
            Ok(v) => (StatusCode::OK, Json(v)).into_response(),
            Err(e) if id.is_some() && e.to_string() == "window not found" => {
                (StatusCode::NOT_FOUND, Json(json!({"error": "window not found"}))).into_response()
            }
            Err(_) => {
                (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": "daemon not running"})))
                    .into_response()
            }
        };
    }
    match params.window_id {
        Some(window_id) => match get_daemon_grid_by_id(&window_id).await {
            Ok(grid_json) => (StatusCode::OK, Json(grid_json)).into_response(),
            Err(_) => {
                (StatusCode::NOT_FOUND, Json(json!({"error": "window not found"})))
                    .into_response()
            }
        },
        None => match get_daemon_grid().await {
            Ok(grid_json) => (StatusCode::OK, Json(grid_json)).into_response(),
            Err(_) => {
                (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": "daemon not running"})))
                    .into_response()
            }
        }
    }
}

async fn ws_handler(ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(handle_ws_connection)
}

async fn ws_grid_handler(Query(params): Query<GridQuery>, ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws_grid_connection(socket, params))
}

async fn handle_ws_connection(socket: WebSocket) {
    let (mut sender, mut receiver) = socket.split();

    // Connect to daemon once per WS session
    let socket_path = match daemon::socket_path() {
        Ok(path) => path,
        Err(_) => {
            let _ = sender.send(axum::extract::ws::Message::Text(
                json!({"error": "daemon not running"}).to_string()
            )).await;
            return;
        }
    };

    if !socket_path.exists() {
        let _ = sender.send(axum::extract::ws::Message::Text(
            json!({"error": "daemon not running"}).to_string()
        )).await;
        return;
    }

    let daemon_socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            let _ = sender.send(axum::extract::ws::Message::Text(
                json!({"error": "failed to connect to daemon"}).to_string()
            )).await;
            return;
        }
    };

    let (reader, writer) = daemon_socket.into_split();
    let mut daemon_reader = BufReader::new(reader);
    let mut daemon_writer = writer;

    // Drain initial "Attached" message
    let mut line = String::new();
    if daemon_reader.read_line(&mut line).await.is_err() {
        let _ = sender.send(axum::extract::ws::Message::Text(
            json!({"error": "daemon connection failed"}).to_string()
        )).await;
        return;
    }

    // Handle incoming WebSocket messages
    while let Some(msg_result) = receiver.next().await {
        match msg_result {
            Ok(axum::extract::ws::Message::Text(text)) => {
                // Parse client message
                match serde_json::from_str::<ipc::ClientMessage>(&text) {
                    Ok(client_msg) => {
                        // Send to daemon
                        let mut json = match serde_json::to_string(&client_msg) {
                            Ok(j) => j,
                            Err(_) => {
                                let _ = sender.send(axum::extract::ws::Message::Text(
                                    json!({"error": "failed to serialize message"}).to_string()
                                )).await;
                                continue;
                            }
                        };
                        json.push('\n');

                        if daemon_writer.write_all(json.as_bytes()).await.is_err() {
                            let _ = sender.send(axum::extract::ws::Message::Text(
                                json!({"error": "daemon communication failed"}).to_string()
                            )).await;
                            break;
                        }
                        if daemon_writer.flush().await.is_err() {
                            let _ = sender.send(axum::extract::ws::Message::Text(
                                json!({"error": "daemon communication failed"}).to_string()
                            )).await;
                            break;
                        }

                        // Read daemon response (drain Clipboard/Notification until primary)
                        let mut response_line = String::new();
                        let mut found_response = false;
                        for _ in 0..32 {
                            response_line.clear();
                            if daemon_reader.read_line(&mut response_line).await.is_err() {
                                let _ = sender.send(axum::extract::ws::Message::Text(
                                    json!({"error": "daemon read failed"}).to_string()
                                )).await;
                                break;
                            }

                            match serde_json::from_str::<ipc::DaemonMessage>(&response_line) {
                                Ok(ipc::DaemonMessage::Clipboard { .. })
                                | Ok(ipc::DaemonMessage::Notification { .. })
                                | Ok(ipc::DaemonMessage::NotifyAck) => {
                                    continue;
                                }
                                Ok(_) => {
                                    // Send primary response back to client
                                    let _ = sender.send(axum::extract::ws::Message::Text(
                                        response_line.trim().to_string()
                                    )).await;
                                    found_response = true;
                                    break;
                                }
                                Err(_) => {
                                    let _ = sender.send(axum::extract::ws::Message::Text(
                                        response_line.trim().to_string()
                                    )).await;
                                    found_response = true;
                                    break;
                                }
                            }
                        }

                        if !found_response {
                            let _ = sender.send(axum::extract::ws::Message::Text(
                                json!({"error": "no response from daemon"}).to_string()
                            )).await;
                        }
                    }
                    Err(_) => {
                        let _ = sender.send(axum::extract::ws::Message::Text(
                            json!({"error": "invalid message format"}).to_string()
                        )).await;
                    }
                }
            }
            Ok(axum::extract::ws::Message::Close(_)) => {
                break;
            }
            _ => {}
        }
    }
}

const GRID_PUSH_INTERVAL_MS: u64 = 200;

async fn handle_ws_grid_connection(socket: WebSocket, query: GridQuery) {
    let (mut sender, mut _receiver) = socket.split();
    let window_id = query.window_id.clone();
    let format = query.format.clone().unwrap_or_else(|| "lines".to_string());
    let hz = query.hz.unwrap_or(5);
    let interval_ms = (1000 / hz as u64).max(50);

    if let Some(ref id) = window_id {
        if !id.is_empty() {
            let state = match get_daemon_state().await {
                Ok(s) => s,
                Err(_) => {
                    let _ = sender.send(axum::extract::ws::Message::Text(
                        json!({"error": "daemon not running"}).to_string()
                    )).await;
                    return;
                }
            };

            let found = state.workspaces.iter().any(|ws| {
                ws.windows.iter().any(|w| w.id == *id)
            });

            if !found {
                let _ = sender.send(axum::extract::ws::Message::Text(
                    json!({"error": "window not found"}).to_string()
                )).await;
                return;
            }
        }
    }

    let mut interval = tokio::time::interval(
        std::time::Duration::from_millis(interval_ms)
    );

    loop {
        interval.tick().await;

        if format == "rgba" {
            let id = window_id.as_deref().filter(|s| !s.is_empty());
            let msg = match get_daemon_rgba(id).await {
                Ok(v) => v.to_string(),
                Err(e) => {
                    let err = if e.to_string() == "window not found" {
                        "window not found"
                    } else {
                        "daemon not running"
                    };
                    let _ = sender.send(axum::extract::ws::Message::Text(
                        json!({"error": err}).to_string()
                    )).await;
                    break;
                }
            };
            if sender.send(axum::extract::ws::Message::Text(msg)).await.is_err() {
                break;
            }
            continue;
        }

        let grid_json = match window_id {
            Some(ref id) if !id.is_empty() => {
                match get_daemon_grid_by_id(id).await {
                    Ok(g) => g,
                    Err(_) => {
                        let _ = sender.send(axum::extract::ws::Message::Text(
                            json!({"error": "window not found"}).to_string()
                        )).await;
                        break;
                    }
                }
            }
            _ => {
                match get_daemon_grid().await {
                    Ok(g) => g,
                    Err(_) => {
                        let _ = sender.send(axum::extract::ws::Message::Text(
                            json!({"error": "daemon not running"}).to_string()
                        )).await;
                        break;
                    }
                }
            }
        };

        let msg = if format == "compact" {
            compact_grid_json(&grid_json)
        } else {
            grid_json.to_string()
        };

        if sender.send(axum::extract::ws::Message::Text(msg)).await.is_err() {
            break;
        }
    }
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

async fn get_daemon_grid() -> Result<serde_json::Value> {
    let state = get_daemon_state().await?;

    let active_ws_idx = state.active_workspace;
    if active_ws_idx >= state.workspaces.len() {
        return Ok(json!({
            "window_id": "",
            "title": "",
            "cols": 80,
            "rows": 24,
            "lines": []
        }));
    }

    let workspace = &state.workspaces[active_ws_idx];
    let focused_window = workspace
        .windows
        .iter()
        .find(|w| w.focused)
        .or_else(|| workspace.windows.first());

    if let Some(window) = focused_window {
        let (cols, rows, lines) = if let Some(grid) = &window.grid {
            let lines: Vec<String> = grid
                .rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| cell.c)
                        .collect::<String>()
                        .trim_end()
                        .to_string()
                })
                .collect();
            (grid.width as u32, grid.height as u32, lines)
        } else if let Some(buffer) = &window.screen_buffer {
            let lines: Vec<String> = buffer
                .lines()
                .map(|l| l.to_string())
                .collect();
            (80u32, (lines.len() as u32).max(24), lines)
        } else {
            (80u32, 24u32, vec![])
        };

        Ok(json!({
            "window_id": window.id,
            "title": window.title,
            "cols": cols,
            "rows": rows,
            "lines": lines
        }))
    } else {
        Ok(json!({
            "window_id": "",
            "title": "",
            "cols": 80,
            "rows": 24,
            "lines": []
        }))
    }
}

async fn get_daemon_grid_by_id(target_window_id: &str) -> Result<serde_json::Value> {
    let state = get_daemon_state().await?;

    for workspace in &state.workspaces {
        if let Some(window) = workspace.windows.iter().find(|w| w.id == target_window_id) {
            let (cols, rows, lines) = if let Some(grid) = &window.grid {
                let lines: Vec<String> = grid
                    .rows
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|cell| cell.c)
                            .collect::<String>()
                            .trim_end()
                            .to_string()
                    })
                    .collect();
                (grid.width as u32, grid.height as u32, lines)
            } else if let Some(buffer) = &window.screen_buffer {
                let lines: Vec<String> = buffer
                    .lines()
                    .map(|l| l.to_string())
                    .collect();
                (80u32, (lines.len() as u32).max(24), lines)
            } else {
                (80u32, 24u32, vec![])
            };

            return Ok(json!({
                "window_id": window.id,
                "title": window.title,
                "cols": cols,
                "rows": rows,
                "lines": lines
            }));
        }
    }

    anyhow::bail!("window not found");
}

/// Night theme bg (`#0a0a0a`) used for windows without a cell grid.
const RGBA_FALLBACK_BG: u32 = 0x0a0a0a;

/// Pack a cell grid into row-major RGBA8: each cell → one pixel = cell **background** RGB, A=255.
/// Cells missing from a short row (or rows missing from the grid) use `RGBA_FALLBACK_BG`.
fn pack_cells_rgba(rows: &[Vec<crate::terminal::Cell>], cols: usize, height: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(cols * height * 4);
    for y in 0..height {
        for x in 0..cols {
            let bg = rows
                .get(y)
                .and_then(|r| r.get(x))
                .map(|c| c.style.background)
                .unwrap_or(RGBA_FALLBACK_BG);
            out.extend_from_slice(&[(bg >> 16) as u8, (bg >> 8) as u8, bg as u8, 255]);
        }
    }
    out
}

fn rgba_frame_json(window: &ipc::WindowSnapshot) -> serde_json::Value {
    use base64::Engine;
    let (cols, rows, bytes) = match &window.grid {
        Some(grid) => (grid.width, grid.height, pack_cells_rgba(&grid.rows, grid.width, grid.height)),
        None => (80usize, 24usize, pack_cells_rgba(&[], 80, 24)),
    };
    json!({
        "window_id": window.id,
        "cols": cols,
        "rows": rows,
        "format": "rgba",
        "rgba_b64": base64::engine::general_purpose::STANDARD.encode(&bytes),
    })
}

/// RGBA frame for `window_id`, or the focused window of the active workspace when `None`.
async fn get_daemon_rgba(window_id: Option<&str>) -> Result<serde_json::Value> {
    let state = get_daemon_state().await?;
    let window = match window_id {
        Some(id) => state
            .workspaces
            .iter()
            .flat_map(|ws| ws.windows.iter())
            .find(|w| w.id == id),
        None => state.workspaces.get(state.active_workspace).and_then(|ws| {
            ws.windows.iter().find(|w| w.focused).or_else(|| ws.windows.first())
        }),
    };
    match window {
        Some(w) => Ok(rgba_frame_json(w)),
        None if window_id.is_some() => anyhow::bail!("window not found"),
        None => {
            use base64::Engine;
            Ok(json!({
                "window_id": "",
                "cols": 80,
                "rows": 24,
                "format": "rgba",
                "rgba_b64": base64::engine::general_purpose::STANDARD.encode(pack_cells_rgba(&[], 80, 24)),
            }))
        }
    }
}

fn compact_grid_json(grid: &serde_json::Value) -> String {
    let window_id = grid.get("window_id").and_then(|v| v.as_str()).unwrap_or("");
    let cols = grid.get("cols").and_then(|v| v.as_u64()).unwrap_or(80) as u16;
    let rows = grid.get("rows").and_then(|v| v.as_u64()).unwrap_or(24) as u16;
    
    let lines = grid.get("lines")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    
    serde_json::json!({
        "w": window_id,
        "c": cols,
        "r": rows,
        "t": lines
    }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_router_creation() {
        let _app: Router = Router::new()
            .route("/health", get(health_handler))
            .route("/api/grid", get(grid_handler))
            .route("/ws", get(ws_handler));
    }

    #[test]
    fn test_grid_query_parsing() {
        let query_no_param: GridQuery = serde_json::from_str("{}").unwrap();
        assert_eq!(query_no_param.window_id, None);

        let query_with_param: GridQuery = serde_json::from_str(r#"{"window_id":"abc123"}"#).unwrap();
        assert_eq!(query_with_param.window_id, Some("abc123".to_string()));
    }

    #[test]
    fn test_pack_cells_rgba_shape_and_bg_rule() {
        use crate::terminal::{Cell, CellStyle};
        let mk = |bg: u32| Cell { c: 'x', style: CellStyle { background: bg, ..CellStyle::default() } };
        // 3x2 grid, second row short by one cell → fallback bg.
        let rows = vec![
            vec![mk(0x112233), mk(0x445566), mk(0x778899)],
            vec![mk(0xaabbcc), mk(0xddeeff)],
        ];
        let bytes = pack_cells_rgba(&rows, 3, 2);
        assert_eq!(bytes.len(), 3 * 2 * 4);
        assert_eq!(&bytes[0..4], &[0x11, 0x22, 0x33, 255]);
        assert_eq!(&bytes[8..12], &[0x77, 0x88, 0x99, 255]);
        assert_eq!(&bytes[12..16], &[0xaa, 0xbb, 0xcc, 255]);
        assert_eq!(&bytes[20..24], &[0x0a, 0x0a, 0x0a, 255]);
        assert_eq!(pack_cells_rgba(&[], 4, 3).len(), 48);
    }

    #[test]
    fn test_grid_query_with_empty_window_id() {
        let query: GridQuery = serde_json::from_str(r#"{"window_id":""}"#).unwrap();
        assert_eq!(query.window_id, Some("".to_string()));
    }
}
