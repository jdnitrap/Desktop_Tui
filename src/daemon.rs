use crate::ipc::{ClientMessage, DaemonMessage, DaemonState, PsEntry, WindowSnapshot, WorkspaceSnapshot};
use crate::session::{load_session, save_session, SavedSession, SavedWindow, SavedWorkspace};
use crate::theme::ThemeMode;
use crate::wm::WindowManager;
use anyhow::Result;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;
use std::time::Duration;

pub struct Daemon {
    wm: Arc<Mutex<WindowManager>>,
    theme: Arc<Mutex<ThemeMode>>,
    listener: UnixListener,
}

impl Daemon {
    pub async fn new() -> Result<Self> {
        let socket_path = socket_path()?;

        // Clean up old socket
        let _ = fs::remove_file(&socket_path);

        let listener = UnixListener::bind(&socket_path)?;
        fs::set_permissions(&socket_path, fs::Permissions::from_mode(0o700))?;

        let session = load_session()?;
        let theme = match session.theme.as_str() {
            "print" => ThemeMode::Print,
            _ => ThemeMode::Night,
        };

        let mut wm = WindowManager::new();
        let mut had_saved_windows = false;

        // Restore windows from saved session only if any exist
        for (ws_idx, workspace) in session.workspaces.iter().enumerate() {
            if !workspace.windows.is_empty() {
                had_saved_windows = true;
                wm.switch_workspace(ws_idx);
                for window in &workspace.windows {
                    let cmd = if window.command.is_empty() {
                        std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
                    } else {
                        window.command.clone()
                    };
                    // Saved command is a single cmdline string; run via shell -c for restore.
                    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
                    let args = vec!["-c".to_string(), cmd.clone()];
                    let _ = wm
                        .spawn_window_command(&window.title, &shell, &args)
                        .await;
                }
            }
        }
        wm.switch_workspace(session.active_workspace);

        // Clear saved session after successful restore to avoid duplicates on next start
        if had_saved_windows {
            let empty_session = SavedSession {
                workspaces: vec![SavedWorkspace { windows: vec![] }; 4],
                active_workspace: 0,
                theme: session.theme,
            };
            let _ = save_session(&empty_session);
        }

        Ok(Daemon {
            wm: Arc::new(Mutex::new(wm)),
            theme: Arc::new(Mutex::new(theme)),
            listener,
        })
    }

    pub async fn run(&self) -> Result<()> {
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);

        // Spawn periodic save task
        let wm = self.wm.clone();
        let theme = self.theme.clone();
        let mut save_shutdown = shutdown_tx.subscribe();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(30)) => {
                        let _ = save_daemon_state(&wm, &theme).await;
                    }
                    _ = save_shutdown.changed() => {
                        if *save_shutdown.borrow() {
                            break;
                        }
                    }
                }
            }
        });

        // Accept client connections until Shutdown
        loop {
            tokio::select! {
                accept = self.listener.accept() => {
                    match accept {
                        Ok((socket, _)) => {
                            let wm = self.wm.clone();
                            let theme = self.theme.clone();
                            let shutdown_tx = shutdown_tx.clone();
                            tokio::spawn(async move {
                                let _ = handle_client(socket, wm, theme, shutdown_tx).await;
                            });
                        }
                        Err(e) => {
                            eprintln!("Accept error: {}", e);
                            break;
                        }
                    }
                }
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
            }
        }

        let _ = save_daemon_state(&self.wm, &self.theme).await;
        {
            let mut wm = self.wm.lock().await;
            wm.clear_all_windows();
        }
        if let Ok(path) = socket_path() {
            let _ = fs::remove_file(path);
        }
        // spawn_blocking PTY readers can keep the process alive after run()
        // returns; exit explicitly so `desktop-tui kill` is reliable.
        std::process::exit(0);
    }
}

async fn handle_client(
    socket: UnixStream,
    wm: Arc<Mutex<WindowManager>>,
    theme: Arc<Mutex<ThemeMode>>,
    shutdown_tx: tokio::sync::watch::Sender<bool>,
) -> Result<()> {
    let (reader, writer) = socket.into_split();
    let mut reader = BufReader::new(reader);
    let mut writer = writer;

    // Greeting is Attached only. Pushing a full StateUpdate (with grids) here
    // blocked CLI tools like `ps`/`launch` on a multi-MB write. UI clients send
    // Sync after Attached to receive state.
    let msg = serde_json::to_string(&DaemonMessage::Attached)?;
    writer.write_all(msg.as_bytes()).await?;
    writer.write_all(b"\n").await?;
    writer.flush().await?;

    // Handle client messages
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line).await? {
            0 => break,
            _ => {
                if let Ok(msg) = serde_json::from_str::<ClientMessage>(&line) {
                    match msg {
                        ClientMessage::Sync => {
                            let state = make_daemon_state(&wm, &theme).await;
                            let msg = serde_json::to_string(&DaemonMessage::StateUpdate(state))?;
                            writer.write_all(msg.as_bytes()).await?;
                            writer.write_all(b"\n").await?;
                            writer.flush().await?;
                            continue;
                        }
                        ClientMessage::Detach => break,
                        ClientMessage::Shutdown => {
                            let _ = save_daemon_state(&wm, &theme).await;
                            let _ = shutdown_tx.send(true);
                            let msg = serde_json::to_string(&DaemonMessage::Error(
                                "shutting down".to_string(),
                            ))?;
                            writer.write_all(msg.as_bytes()).await?;
                            writer.write_all(b"\n").await?;
                            writer.flush().await?;
                            break;
                        }
                        ClientMessage::Launch { command, args } => {
                            let title = if args.is_empty() {
                                command.clone()
                            } else {
                                format!("{} {}", command, args.join(" "))
                            };
                            let spawn_result = {
                                let mut wm_guard = wm.lock().await;
                                wm_guard
                                    .spawn_window_command(&title, &command, &args)
                                    .await
                            };
                            if let Err(e) = spawn_result {
                                let msg = serde_json::to_string(&DaemonMessage::Error(e.to_string()))?;
                                writer.write_all(msg.as_bytes()).await?;
                                writer.write_all(b"\n").await?;
                                writer.flush().await?;
                                continue;
                            }
                            let entries = make_ps_response(&wm).await;
                            let msg = serde_json::to_string(&DaemonMessage::PsResponse(entries))?;
                            writer.write_all(msg.as_bytes()).await?;
                            writer.write_all(b"\n").await?;
                            writer.flush().await?;
                            continue;
                        }
                        ClientMessage::Key(ser_key) => {
                            use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

                            let code = match ser_key.key_code.as_str() {
                                "Null" => KeyCode::Null,
                                "Esc" => KeyCode::Esc,
                                "Backspace" => KeyCode::Backspace,
                                "Enter" => KeyCode::Enter,
                                "Left" => KeyCode::Left,
                                "Right" => KeyCode::Right,
                                "Up" => KeyCode::Up,
                                "Down" => KeyCode::Down,
                                "Home" => KeyCode::Home,
                                "End" => KeyCode::End,
                                "PageUp" => KeyCode::PageUp,
                                "PageDown" => KeyCode::PageDown,
                                "Tab" => KeyCode::Tab,
                                "Delete" => KeyCode::Delete,
                                "Insert" => KeyCode::Insert,
                                s if s.starts_with("F") => {
                                    if let Ok(n) = s[1..].parse::<u8>() {
                                        KeyCode::F(n)
                                    } else {
                                        KeyCode::Null
                                    }
                                }
                                s if s.len() == 1 => KeyCode::Char(s.chars().next().unwrap()),
                                _ => KeyCode::Null,
                            };

                            let modifiers = KeyModifiers::from_bits_truncate(ser_key.modifiers);

                            let mut should_send_to_pty = true;
                            let mut wm_guard = wm.lock().await;

                            match code {
                                KeyCode::Tab => {
                                    if modifiers.contains(KeyModifiers::SHIFT) {
                                        wm_guard.focus_prev();
                                        should_send_to_pty = false;
                                    } else if !modifiers.contains(KeyModifiers::ALT | KeyModifiers::CONTROL) {
                                        wm_guard.focus_next();
                                        should_send_to_pty = false;
                                    }
                                }
                                KeyCode::Char('w') if modifiers.contains(KeyModifiers::CONTROL) => {
                                    wm_guard.close_focused();
                                    should_send_to_pty = false;
                                }
                                KeyCode::Char(c @ '1'..='4') if modifiers.contains(KeyModifiers::CONTROL) => {
                                    let ws_idx = (c as usize) - ('1' as usize);
                                    wm_guard.switch_workspace(ws_idx);
                                    should_send_to_pty = false;
                                }
                                KeyCode::Char('m') if modifiers.contains(KeyModifiers::ALT) => {
                                    wm_guard.cycle_layout();
                                    should_send_to_pty = false;
                                }
                                KeyCode::Char('t') if modifiers.is_empty() => {
                                    let mut theme_guard = theme.lock().await;
                                    *theme_guard = match *theme_guard {
                                        ThemeMode::Night => ThemeMode::Print,
                                        ThemeMode::Print => ThemeMode::Night,
                                    };
                                    drop(theme_guard);
                                    let _ = save_daemon_state(&wm, &theme).await;
                                    should_send_to_pty = false;
                                }
                                _ => {}
                            }

                            drop(wm_guard);

                            if should_send_to_pty {
                                let key = KeyEvent::new(code, modifiers);
                                if let Some(window) = wm.lock().await.get_focused_window() {
                                    let _ = window.pty_pane.send_key(key).await;
                                }
                            }
                        }
                        ClientMessage::Mouse(mouse) => {
                            let mut wm_guard = wm.lock().await;
                            let windows = &wm_guard.workspaces[wm_guard.active_workspace];
                            
                            let (x, y, w, h) = if !windows.is_empty() {
                                let total_width = 80u16;
                                let total_height = 24u16;
                                let pane_width = total_width / windows.len() as u16;
                                let pane_idx = (mouse.column / pane_width).min(windows.len() as u16 - 1) as usize;
                                let x_start = (pane_idx as u16) * pane_width;
                                (x_start, 1, pane_width, total_height - 2)
                            } else {
                                (0, 0, 0, 0)
                            };
                            
                            if mouse.column >= x && mouse.column < x + w && mouse.row >= y && mouse.row < y + h {
                                let local_x = mouse.column - x;
                                let _local_y = mouse.row - y;
                                
                                let pane_width = w / windows.len().max(1) as u16;
                                let pane_idx = (local_x / pane_width).min(windows.len().saturating_sub(1) as u16) as usize;
                                
                                if pane_idx < windows.len() {
                                    wm_guard.focus_window(pane_idx);
                                }
                            }
                        }
                        ClientMessage::QueryPs => {
                            let entries = make_ps_response(&wm).await;
                            let msg = serde_json::to_string(&DaemonMessage::PsResponse(entries))?;
                            writer.write_all(msg.as_bytes()).await?;
                            writer.write_all(b"\n").await?;
                            writer.flush().await?;
                            continue;
                        }
                        ClientMessage::DumpGrid => {
                            let cells = make_grid_dump(&wm).await;
                            let msg = serde_json::to_string(&DaemonMessage::GridDump(cells))?;
                            writer.write_all(msg.as_bytes()).await?;
                            writer.write_all(b"\n").await?;
                            writer.flush().await?;
                            continue;
                        }
                        ClientMessage::Resize { cols: _, rows: _ } => {
                        }
                    }

                    // Send updated state
                    let state = make_daemon_state(&wm, &theme).await;
                    let msg = serde_json::to_string(&DaemonMessage::StateUpdate(state))?;
                    writer.write_all(msg.as_bytes()).await?;
                    writer.write_all(b"\n").await?;
                    writer.flush().await?;
                }
            }
        }
    }

    // Save session on detach
    let _ = save_daemon_state(&wm, &theme).await;
    Ok(())
}

async fn make_daemon_state(wm: &Arc<Mutex<WindowManager>>, theme: &Arc<Mutex<ThemeMode>>) -> DaemonState {
    let wm = wm.lock().await;
    let theme = theme.lock().await;

    // Only attach the full cell grid for the focused window. Shipping every
    // workspace grid on connect made CLI tools (`ps`, `launch`) block on a
    // multi‑MB JSON line. Unfocused windows get a short screen_buffer only.
    let workspaces = wm
        .workspaces
        .iter()
        .map(|windows| WorkspaceSnapshot {
            windows: windows
                .iter()
                .map(|w| {
                    if w.focused {
                        WindowSnapshot {
                            id: w.id.clone(),
                            title: w.title.clone(),
                            focused: true,
                            screen_buffer: None,
                            grid: w.pty_pane.get_grid(),
                        }
                    } else {
                        WindowSnapshot {
                            id: w.id.clone(),
                            title: w.title.clone(),
                            focused: false,
                            screen_buffer: w.pty_pane.get_screen_buffer(),
                            grid: None,
                        }
                    }
                })
                .collect(),
        })
        .collect();

    DaemonState {
        workspaces,
        active_workspace: wm.active_workspace,
        theme: theme.to_string(),
    }
}

async fn make_ps_response(wm: &Arc<Mutex<WindowManager>>) -> Vec<PsEntry> {
    let wm = wm.lock().await;
    let mut entries = Vec::new();
    
    for (ws_idx, windows) in wm.workspaces.iter().enumerate() {
        for window in windows {
            entries.push(PsEntry {
                workspace_idx: ws_idx,
                window_id: window.id.clone(),
                title: window.title.clone(),
                focused: window.focused,
            });
        }
    }
    
    entries
}



async fn make_grid_dump(wm: &Arc<Mutex<WindowManager>>) -> Vec<crate::ipc::GridCell> {
    let wm = wm.lock().await;
    let mut cells = Vec::new();
    
    for windows in wm.workspaces.iter() {
        for window in windows {
            if window.focused {
                if let Some(grid) = window.pty_pane.get_grid() {
                    for (y, row) in grid.rows.iter().enumerate() {
                        for (x, cell) in row.iter().enumerate() {
                            cells.push(crate::ipc::GridCell {
                                x,
                                y,
                                c: cell.c,
                                fg: cell.style.foreground,
                                bg: cell.style.background,
                                bold: cell.style.bold,
                                italic: cell.style.italic,
                                underline: cell.style.underline,
                            });
                        }
                    }
                    return cells;
                }
            }
        }
    }
    cells
}
async fn save_daemon_state(wm: &Arc<Mutex<WindowManager>>, theme: &Arc<Mutex<ThemeMode>>) -> Result<()> {
    let wm = wm.lock().await;
    let theme = theme.lock().await;

    let workspaces = wm
        .workspaces
        .iter()
        .map(|windows| SavedWorkspace {
            windows: windows
                .iter()
                .map(|w| SavedWindow {
                    title: w.title.clone(),
                    command: w.command.clone(),
                    cwd: None,
                })
                .collect(),
        })
        .collect();

    let session = SavedSession {
        workspaces,
        active_workspace: wm.active_workspace,
        theme: theme.to_string(),
    };

    save_session(&session)?;
    Ok(())
}

pub fn socket_path() -> Result<PathBuf> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/tmp".to_string());
    let dir = PathBuf::from(runtime_dir).join("desktop-tui");
    fs::create_dir_all(&dir)?;
    Ok(dir.join("socket"))
}

pub fn is_daemon_running() -> bool {
    socket_path().map(|p| p.exists()).unwrap_or(false)
}
