use crate::ipc::{ClientMessage, DaemonMessage, DaemonState, PsEntry, WindowSnapshot, WorkspaceSnapshot};
use crate::session::{load_session, save_session, SavedSession, SavedWindow, SavedWorkspace};
use crate::theme::ThemeMode;
use crate::wm::WindowManager;
use crate::pty::PtyPane;
use anyhow::Result;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;
use std::time::Duration;
use std::time::SystemTime;
use std::os::unix::io::AsRawFd;

#[derive(Clone, Debug)]
pub struct ClientInfo {
    pub id: u64,
    pub pid: Option<u32>,
    pub started_at: SystemTime,
}

fn get_peer_pid(socket: &UnixStream) -> Option<u32> {
    unsafe {
        let mut ucred: libc::ucred = std::mem::zeroed();
        let mut ucred_len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;

        let ret = libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut ucred as *mut _ as *mut libc::c_void,
            &mut ucred_len,
        );

        if ret == 0 {
            Some(ucred.pid as u32)
        } else {
            None
        }
    }
}

pub struct Daemon {
    wm: Arc<Mutex<WindowManager>>,
    theme: Arc<Mutex<ThemeMode>>,
    listener: UnixListener,
    clients: Arc<Mutex<Vec<ClientInfo>>>,
    next_client_id: Arc<Mutex<u64>>,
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

        let config = crate::config::Config::load().unwrap_or_default();

        let mut wm = WindowManager::new();
        let mut had_saved_windows = false;

        // Restore workspace layouts from session
        for (i, layout_str) in session.workspace_layouts.iter().enumerate() {
            if i < 4 {
                let layout = match layout_str.as_str() {
                    "vsplit" => crate::wm::TileLayout::VSplit,
                    "hsplit" => crate::wm::TileLayout::HSplit,
                    "monocle" => crate::wm::TileLayout::Monocle,
                    "master" => crate::wm::TileLayout::Master,
                    _ => crate::wm::TileLayout::Single,
                };
                wm.workspace_layouts[i] = layout;
            }
        }

        // Apply default_layout from config to override
        if let Some(ref default_layout_str) = config.default_layout {
            if let Ok(layout) = crate::layouts::layout_name_to_enum(default_layout_str) {
                for i in 0..4 {
                    wm.workspace_layouts[i] = layout;
                }
            }
        }

        // Restore windows from saved session only if any exist
        for (ws_idx, workspace) in session.workspaces.iter().enumerate() {
            if !workspace.windows.is_empty() {
                had_saved_windows = true;
                wm.switch_workspace(ws_idx);
                for window in &workspace.windows {
                    let spawn_ok = if window.is_gui {
                        // Restore GUI placeholder
                        let pid = window.gui_pid.unwrap_or(1);
                        wm.spawn_gui_placeholder(&window.title, pid).await.is_ok()
                    } else {
                        // Regular shell spawn
                        let cmd = if window.command.is_empty() {
                            std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
                        } else {
                            window.command.clone()
                        };
                        let (program, args) = crate::session::spawn_argv_for_saved(&cmd);
                        let cwd_path = window.cwd.as_ref().map(std::path::Path::new);
                        let cwd = cwd_path.filter(|p| p.is_dir());
                        wm.spawn_window_command_in(&window.title, &program, &args, cwd).await.is_ok()
                    };
                    
                    if spawn_ok {
                        if window.title_locked {
                            if let Some(w) = wm.workspaces[ws_idx].last_mut() {
                                w.title_locked = true;
                            }
                        }
                        if window.is_floating {
                            if let Some(w) = wm.workspaces[ws_idx].last_mut() {
                                w.is_floating = true;
                                w.float_ox = window.float_ox;
                                w.float_oy = window.float_oy;
                                w.float_w = window.float_w;
                                w.float_h = window.float_h;
                            }
                        }
                    }
                }
                wm.update_layout();
            }
        }
        wm.switch_workspace(session.active_workspace);
        wm.split_ratio = session.split_ratio;
        wm.stack_weights = session.stack_weights.clone();
        wm.layout = wm.active_layout();

        // Restore scratch pane if saved
        if let Some(scratch_window) = session.scratch {
            let cmd = scratch_window.command.clone();
            let (program, args) = crate::session::spawn_argv_for_saved(&cmd);
            let cwd_path = scratch_window.cwd.as_ref().map(std::path::Path::new);
            let cwd = cwd_path.filter(|p| p.is_dir());
            if let Ok(pty_pane) = PtyPane::new_with_command_in(&program, &args, cwd).await {
                let (cols, rows) = wm.last_size;
                let mut pty = pty_pane;
                let _ = pty.resize(cols, rows);

                let id = uuid::Uuid::new_v4().to_string();
                wm.scratch = Some(crate::wm::ManagedWindow {
                    id,
                    title: scratch_window.title,
                    title_locked: scratch_window.title_locked,
                    command: cmd,
                    pty_pane: pty,
                    focused: false,
                    attention: false,
                    is_floating: scratch_window.is_floating,
                    graphics_seen: false,
                    is_gui: false,
                    gui_pid: None,
                    float_ox: scratch_window.float_ox,
                    float_oy: scratch_window.float_oy,
                    float_w: scratch_window.float_w,
                    float_h: scratch_window.float_h,
                    gui_preview: None,
                });
                had_saved_windows = true;
            }
        }

        // Clear saved session after successful restore to avoid duplicates on next start
        if had_saved_windows {
            let empty_session = SavedSession {
                workspaces: vec![SavedWorkspace { windows: vec![] }; 4],
                active_workspace: 0,
                theme: session.theme,
                layout: "single".into(),
                workspace_layouts: vec!["single".to_string(); 4],
                split_ratio: session.split_ratio,
                stack_weights: session.stack_weights.clone(),
                scratch: None,
            };
            let _ = save_session(&empty_session);
        }

        Ok(Daemon {
            wm: Arc::new(Mutex::new(wm)),
            theme: Arc::new(Mutex::new(theme)),
            listener,
            clients: Arc::new(Mutex::new(Vec::new())),
            next_client_id: Arc::new(Mutex::new(1)),
        })
    }

    pub async fn run(&self) -> Result<()> {
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);
        let (notify_tx, _notify_rx) = tokio::sync::broadcast::channel::<String>(32);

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

        // Spawn systemd/generation polling task
        let notify_tx_poll = notify_tx.clone();
        let mut systemd_shutdown = shutdown_tx.subscribe();
        tokio::spawn(async move {
            use std::collections::HashSet;
            let mut last_failed: HashSet<String> = HashSet::new();
            let mut last_gen: Option<u64> = None;
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(20)) => {
                        // Check failed units
                        let current_failed = crate::sys::list_failed_user_units();
                        let current_failed_set: HashSet<String> = current_failed.iter().cloned().collect();

                        // Notify on new failures
                        for unit in current_failed_set.iter() {
                            if !last_failed.contains(unit) {
                                let msg = format!("Unit failed: {}", unit);
                                let _ = notify_tx_poll.send(msg);
                            }
                        }
                        last_failed = current_failed_set;

                        // Check generation
                        if let Some(gen) = crate::sys::current_system_generation() {
                            if let Some(old_gen) = last_gen {
                                if gen != old_gen {
                                    let msg = format!("NixOS generation now {} (was {})", gen, old_gen);
                                    let _ = notify_tx_poll.send(msg);
                                }
                            }
                            last_gen = Some(gen);
                        }
                    }
                    _ = systemd_shutdown.changed() => {
                        if *systemd_shutdown.borrow() {
                            break;
                        }
                    }
                }
            }
        });

        // Spawn graphics detection + GUI reap polling task
        let notify_tx_graphics = notify_tx.clone();
        let wm_graphics = self.wm.clone();
        let mut graphics_shutdown = shutdown_tx.subscribe();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(500)) => {
                        let mut wm = wm_graphics.lock().await;
                        let _ = wm.reap_dead_gui_windows();
                        for workspace in &mut wm.workspaces {
                            for window in workspace {
                                if let Ok(detected) = window.pty_pane.graphics_detected.lock() {
                                    if *detected && !window.graphics_seen {
                                        window.graphics_seen = true;
                                        let msg = format!("Graphics detected in {}: Kitty/Sixel rendering not yet supported in-grid", window.title);
                                        let _ = notify_tx_graphics.send(msg);
                                    }
                                }
                            }
                        }
                        if let Some(ref mut scratch) = &mut wm.scratch {
                            if let Ok(detected) = scratch.pty_pane.graphics_detected.lock() {
                                if *detected && !scratch.graphics_seen {
                                    scratch.graphics_seen = true;
                                    let msg = format!("Graphics detected in {}: Kitty/Sixel rendering not yet supported in-grid", scratch.title);
                                    let _ = notify_tx_graphics.send(msg);
                                }
                            }
                        }
                    }
                    _ = graphics_shutdown.changed() => {
                        if *graphics_shutdown.borrow() {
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
                            let peer_pid = get_peer_pid(&socket);

                            let wm = self.wm.clone();
                            let theme = self.theme.clone();
                            let shutdown_tx = shutdown_tx.clone();
                            let notify_tx = notify_tx.clone();
                            let clients = self.clients.clone();
                            let next_client_id = self.next_client_id.clone();

                            tokio::spawn(async move {
                                let client_id = {
                                    let mut id = next_client_id.lock().await;
                                    let cid = *id;
                                    *id += 1;
                                    cid
                                };

                                let client_info = ClientInfo {
                                    id: client_id,
                                    pid: peer_pid,
                                    started_at: SystemTime::now(),
                                };

                                {
                                    let mut c = clients.lock().await;
                                    c.push(client_info.clone());
                                }

                                let result = handle_client(socket, wm, theme, shutdown_tx, notify_tx, clients.clone()).await;

                                {
                                    let mut c = clients.lock().await;
                                    c.retain(|cl| cl.id != client_id);
                                }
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
    notify_tx: tokio::sync::broadcast::Sender<String>,
    clients: Arc<Mutex<Vec<ClientInfo>>>,
) -> Result<()> {
    let (reader, writer) = socket.into_split();
    let mut reader = BufReader::new(reader);
    let mut writer = writer;

    write_daemon_msg(&mut writer, &DaemonMessage::Attached).await?;

    let mut notify_rx = notify_tx.subscribe();

    let mut line = String::new();
    loop {
        tokio::select! {
            read_result = reader.read_line(&mut line) => {
                match read_result? {
                    0 => break,
                    _ => {
                        // Take the line so `continue` inside handlers cannot leave
                        // stale bytes for the next read_line (which appends).
                        let raw = std::mem::take(&mut line);
                        if let Ok(msg) = serde_json::from_str::<ClientMessage>(&raw) {
                            match msg {
                                ClientMessage::Sync => {
                                    let bells = drain_bells(&wm).await;
                                    for text in bells {
                                        let _ = notify_tx.send(text);
                                    }
                                    if let Some(text) = take_any_clipboard(&wm).await {
                                        write_daemon_msg(
                                            &mut writer,
                                            &DaemonMessage::Clipboard { text },
                                        )
                                        .await?;
                                    }
                                    let state = make_daemon_state(&wm, &theme).await;
                                    write_daemon_msg(
                                        &mut writer,
                                        &DaemonMessage::StateUpdate(state),
                                    )
                                    .await?;
                                    continue;
                                }
                                ClientMessage::Detach => break,
                                ClientMessage::Shutdown => {
                                    let _ = save_daemon_state(&wm, &theme).await;
                                    let _ = shutdown_tx.send(true);
                                    let _ = write_daemon_msg(
                                        &mut writer,
                                        &DaemonMessage::Error("shutting down".to_string()),
                                    )
                                    .await;
                                    break;
                                }
                                ClientMessage::Launch {
                                    command,
                                    args,
                                    workspace,
                                    title: msg_title,
                                } => {
                                    let title_locked = msg_title.is_some();
                                    let title = msg_title.unwrap_or_else(|| {
                                        if args.is_empty() {
                                            command.clone()
                                        } else {
                                            format!("{} {}", command, args.join(" "))
                                        }
                                    });
                                    let spawn_result =
                                        crate::pty::PtyPane::new_with_command(&command, &args).await;
                                    match spawn_result {
                                        Ok(pty_pane) => {
                                            let mut wm_guard = wm.lock().await;
                                            if let Some(ws_idx) = workspace {
                                                if ws_idx < 4 {
                                                    wm_guard.active_workspace = ws_idx;
                                                }
                                            }
                                            wm_guard.adopt_window(&title, &command, &args, pty_pane);
                                            if title_locked {
                                                let ws_idx = wm_guard.active_workspace;
                                                if let Some(w) = wm_guard.workspaces[ws_idx].last_mut() {
                                                    w.title_locked = true;
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            write_daemon_msg(
                                                &mut writer,
                                                &DaemonMessage::Error(e.to_string()),
                                            )
                                            .await?;
                                            continue;
                                        }
                                    }
                                    let entries = make_ps_response(&wm).await;
                                    write_daemon_msg(&mut writer, &DaemonMessage::PsResponse(entries))
                                        .await?;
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
                                        KeyCode::Esc => {
                                            if wm_guard.scratch_focused() {
                                                wm_guard.focus_tiles();
                                                should_send_to_pty = false;
                                            }
                                        }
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
                                        KeyCode::Char('t') if modifiers.contains(KeyModifiers::CONTROL) => {
                                            let mut theme_guard = theme.lock().await;
                                            *theme_guard = match *theme_guard {
                                                ThemeMode::Night => ThemeMode::Print,
                                                ThemeMode::Print => ThemeMode::Night,
                                            };
                                            should_send_to_pty = false;
                                        }
                                        _ => {}
                                    }

                                    let broadcast = wm_guard.broadcast;
                                    let active_ws = wm_guard.active_workspace;
                                    drop(wm_guard);

                                    if should_send_to_pty {
                                        let key = KeyEvent::new(code, modifiers);
                                        if broadcast {
                                            let mut wm_guard = wm.lock().await;
                                            for window in wm_guard.workspaces[active_ws].iter_mut() {
                                                let _ = window.pty_pane.send_key(key).await;
                                            }
                                        } else {
                                            if let Some(window) = wm.lock().await.get_focused_window() {
                                                let _ = window.pty_pane.send_key(key).await;
                                            }
                                        }
                                        continue;
                                    }
                                }
                                ClientMessage::Mouse(mouse) => {
                                    let mut wm_guard = wm.lock().await;
                                    let (term_cols, term_rows) = if mouse.cols >= 3 && mouse.rows >= 3 {
                                        (mouse.cols, mouse.rows)
                                    } else {
                                        wm_guard.last_size
                                    };
                                    let chrome_top = if mouse.chrome_top > 0 { mouse.chrome_top } else { 1 };
                                    let chrome_bottom = if mouse.chrome_bottom > 0 { mouse.chrome_bottom } else { 1 };
                                    let (ws_x, ws_y, ws_w, ws_h) = crate::wm::workspace_content_box_chrome(term_cols, term_rows, chrome_top, chrome_bottom);
                                    let in_workspace = mouse.row >= ws_y && mouse.row < ws_y + ws_h;

                                    let windows = &wm_guard.workspaces[wm_guard.active_workspace];
                                    let tiled_indices: Vec<usize> = windows.iter().enumerate()
                                        .filter_map(|(i, w)| if !w.is_floating { Some(i) } else { None })
                                        .collect();
                                    let floating_indices: Vec<usize> = windows.iter().enumerate()
                                        .filter_map(|(i, w)| if w.is_floating { Some(i) } else { None })
                                        .collect();
                                    let (float_x, float_y, float_w, float_h) = if let Some(&focused_float_idx) = floating_indices.last() {
                                        crate::wm::float_overlay_rect_with_offset(ws_x, ws_y, ws_w, ws_h,
                                            windows[focused_float_idx].float_ox,
                                            windows[focused_float_idx].float_oy)
                                    } else {
                                        crate::wm::float_overlay_rect(ws_x, ws_y, ws_w, ws_h)
                                    };

                                    if mouse.kind == "Scroll" && in_workspace {
                                        let scroll_code = match mouse.button {
                                            4 => 64u16,
                                            3 => 65u16,
                                            _ => {
                                                drop(wm_guard);
                                                continue;
                                            }
                                        };

                                        let in_float_overlay = crate::wm::point_in_rect(mouse.column, mouse.row, float_x, float_y, float_w, float_h);
                                        
                                        if in_float_overlay && !floating_indices.is_empty() {
                                            let focused_is_floating = windows.iter().any(|w| w.focused && w.is_floating);
                                            let target_window_idx = if focused_is_floating {
                                                windows.iter().position(|w| w.focused).unwrap_or(0)
                                            } else {
                                                floating_indices.last().copied().unwrap_or(0)
                                            };
                                            
                                            let local_col = mouse.column.saturating_sub(float_x) + 1;
                                            let local_row = mouse.row.saturating_sub(float_y) + 1;
                                            let seq = format!("\x1b[<{};{};{}M", scroll_code, local_col, local_row);
                                            if let Some(window) = windows.get(target_window_idx) {
                                                let _ = window.pty_pane.send_bytes(seq.as_bytes()).await;
                                            }
                                        } else if !tiled_indices.is_empty() {
                                            let n = tiled_indices.len() as u16;
                                            let (_pane_idx, col, row) = match wm_guard.layout {
                                                crate::wm::TileLayout::HSplit if n >= 2 => {
                                                    if n == 2 {
                                                        let pane0_h = (ws_h * wm_guard.split_ratio as u16 / 10).max(1);
                                                        let idx = if mouse.row < (ws_y + pane0_h) { 0 } else { 1 };
                                                        let pane_top = if idx == 0 { ws_y } else { ws_y + pane0_h };
                                                        let local_row = mouse.row.saturating_sub(pane_top) + 1;
                                                        (idx, mouse.column + 1, local_row)
                                                    } else {
                                                        let h = (ws_h / n).max(1);
                                                        let idx = ((mouse.row.saturating_sub(ws_y)) / h).min(n - 1) as usize;
                                                        let pane_top = ws_y + idx as u16 * h;
                                                        let local_row = mouse.row.saturating_sub(pane_top) + 1;
                                                        (idx, mouse.column + 1, local_row)
                                                    }
                                                }
                                                crate::wm::TileLayout::VSplit if n >= 2 => {
                                                    if n == 2 {
                                                        let pane0_w = (ws_w * wm_guard.split_ratio as u16 / 10).max(1);
                                                        let idx = if mouse.column < pane0_w { 0 } else { 1 };
                                                        let pane_left = if idx == 0 { ws_x } else { ws_x + pane0_w };
                                                        let local_col = mouse.column.saturating_sub(pane_left) + 1;
                                                        (idx, local_col, mouse.row)
                                                    } else {
                                                        let w = (ws_w / n).max(1);
                                                        let idx = (mouse.column / w).min(n - 1) as usize;
                                                        let pane_left = idx as u16 * w;
                                                        let local_col = mouse.column.saturating_sub(pane_left) + 1;
                                                        (idx, local_col, mouse.row)
                                                    }
                                                }
                                                crate::wm::TileLayout::Master if n >= 2 => {
                                                    let master_w = (ws_w * wm_guard.split_ratio as u16 / 10).max(2);
                                                    if mouse.column < master_w {
                                                        let focused_idx = windows.iter().position(|w| w.focused).unwrap_or(0);
                                                        (focused_idx, mouse.column + 1, mouse.row)
                                                    } else {
                                                        let h = (ws_h / (n - 1)).max(1);
                                                        let stack_row = mouse.row.saturating_sub(ws_y);
                                                        let idx_offset = (stack_row / h).min((n - 1) - 1) as usize;
                                                        let focused_idx = windows.iter().position(|w| w.focused).unwrap_or(0);
                                                        let stack_idx = if idx_offset >= focused_idx { idx_offset + 1 } else { idx_offset };
                                                        let local_col = mouse.column.saturating_sub(master_w) + 1;
                                                        (stack_idx, local_col, mouse.row)
                                                    }
                                                }
                                                _ => (0usize, mouse.column + 1, mouse.row),
                                            };

                                            let seq = format!("\x1b[<{};{};{}M", scroll_code, col, row);
                                            if let Some(window) = wm_guard.get_focused_window() {
                                                let _ = window.pty_pane.send_bytes(seq.as_bytes()).await;
                                            }
                                        }
                                        drop(wm_guard);
                                        continue;
                                    }

                                    if mouse.kind == "Drag" && in_workspace && mouse.button == 0 {
                                        let dx = mouse.column as i16 - wm_guard.last_mouse_col as i16;
                                        let dy = mouse.row as i16 - wm_guard.last_mouse_row as i16;
                                        if wm_guard.edge_drag_divider.is_some() {
                                            wm_guard.handle_mouse_drag_edge(mouse.column, mouse.row, ws_x, ws_y, ws_w, ws_h);
                                        } else if let Some(edge) = wm_guard.float_resize_edge {
                                            let ws_idx = wm_guard.active_workspace;
                                            if let Some(focused_float_idx) = wm_guard.workspaces[ws_idx].iter().position(|w| w.is_floating && w.focused) {
                                                if let Some(window) = wm_guard.workspaces[ws_idx].get_mut(focused_float_idx) {
                                                    let min_w: u16 = 20;
                                                    let min_h: u16 = 5;
                                                    let (curr_x, curr_y, curr_w, curr_h) = crate::wm::float_rect_for_window(window, ws_x, ws_y, ws_w, ws_h);

                                                    let (new_w, new_h, new_ox, new_oy) = match edge {
                                                        crate::wm::FloatEdge::N => {
                                                            let new_h = (curr_h as i16 - dy).max(min_h as i16) as u16;
                                                            let oy_delta = (curr_h as i16 - new_h as i16);
                                                            (curr_w, new_h, window.float_ox, window.float_oy.map(|v| v + oy_delta as i16).or(Some(oy_delta as i16)))
                                                        }
                                                        crate::wm::FloatEdge::S => {
                                                            let new_h = ((curr_h as i16 + dy).max(min_h as i16) as u16).min(ws_h);
                                                            (curr_w, new_h, window.float_ox, window.float_oy)
                                                        }
                                                        crate::wm::FloatEdge::E => {
                                                            let new_w = ((curr_w as i16 + dx).max(min_w as i16) as u16).min(ws_w);
                                                            (new_w, curr_h, window.float_ox, window.float_oy)
                                                        }
                                                        crate::wm::FloatEdge::W => {
                                                            let new_w = (curr_w as i16 - dx).max(min_w as i16) as u16;
                                                            let ox_delta = (curr_w as i16 - new_w as i16);
                                                            (new_w, curr_h, window.float_ox.map(|v| v + ox_delta as i16).or(Some(ox_delta as i16)), window.float_oy)
                                                        }
                                                        crate::wm::FloatEdge::NE => {
                                                            let new_w = ((curr_w as i16 + dx).max(min_w as i16) as u16).min(ws_w);
                                                            let new_h = (curr_h as i16 - dy).max(min_h as i16) as u16;
                                                            let oy_delta = (curr_h as i16 - new_h as i16);
                                                            (new_w, new_h, window.float_ox, window.float_oy.map(|v| v + oy_delta as i16).or(Some(oy_delta as i16)))
                                                        }
                                                        crate::wm::FloatEdge::NW => {
                                                            let new_w = (curr_w as i16 - dx).max(min_w as i16) as u16;
                                                            let new_h = (curr_h as i16 - dy).max(min_h as i16) as u16;
                                                            let ox_delta = (curr_w as i16 - new_w as i16);
                                                            let oy_delta = (curr_h as i16 - new_h as i16);
                                                            (new_w, new_h, window.float_ox.map(|v| v + ox_delta as i16).or(Some(ox_delta as i16)), window.float_oy.map(|v| v + oy_delta as i16).or(Some(oy_delta as i16)))
                                                        }
                                                        crate::wm::FloatEdge::SE => {
                                                            let new_w = ((curr_w as i16 + dx).max(min_w as i16) as u16).min(ws_w);
                                                            let new_h = ((curr_h as i16 + dy).max(min_h as i16) as u16).min(ws_h);
                                                            (new_w, new_h, window.float_ox, window.float_oy)
                                                        }
                                                        crate::wm::FloatEdge::SW => {
                                                            let new_w = (curr_w as i16 - dx).max(min_w as i16) as u16;
                                                            let new_h = ((curr_h as i16 + dy).max(min_h as i16) as u16).min(ws_h);
                                                            let ox_delta = (curr_w as i16 - new_w as i16);
                                                            (new_w, new_h, window.float_ox.map(|v| v + ox_delta as i16).or(Some(ox_delta as i16)), window.float_oy)
                                                        }
                                                    };
                                                    window.float_w = Some(new_w);
                                                    window.float_h = Some(new_h);
                                                    window.float_ox = new_ox;
                                                    window.float_oy = new_oy;
                                                }
                                            }
                                        } else {
                                            let ws_idx = wm_guard.active_workspace;
                                            let focused_float_idx = wm_guard.workspaces[ws_idx].iter().position(|w| w.is_floating && w.focused);
                                            if let Some(idx) = focused_float_idx {
                                                let (fw_x, fw_y, fw_w, fw_h) = {
                                                    let w = &wm_guard.workspaces[ws_idx][idx];
                                                    crate::wm::float_rect_for_window(w, ws_x, ws_y, ws_w, ws_h)
                                                };
                                                if crate::wm::point_in_rect(mouse.column, mouse.row, fw_x, fw_y, fw_w, fw_h) {
                                                    if let Some(window) = wm_guard.workspaces[ws_idx].get_mut(idx) {
                                                        window.float_ox = window.float_ox.map(|ox| ox + dx).or_else(|| Some(dx));
                                                        window.float_oy = window.float_oy.map(|oy| oy + dy).or_else(|| Some(dy));
                                                    }
                                                }
                                            } else if let Some(scratch) = &mut wm_guard.scratch {
                                                if scratch.is_floating && scratch.focused {
                                                    wm_guard.handle_mouse_drag_float(dx, dy, ws_x, ws_y, ws_w, ws_h);
                                                }
                                            }
                                        }
                                        wm_guard.last_mouse_col = mouse.column;
                                        wm_guard.last_mouse_row = mouse.row;
                                        drop(wm_guard);
                                        let state = make_daemon_state(&wm, &theme).await;
                                        write_daemon_msg(&mut writer, &DaemonMessage::StateUpdate(state)).await?;
                                        continue;
                                    }

                                    if mouse.kind == "Up" && in_workspace && mouse.button == 0 {
                                        wm_guard.edge_drag_active = false;
                                        wm_guard.edge_drag_divider = None;
                                        wm_guard.float_resize_edge = None;
                                        drop(wm_guard);
                                        let state = make_daemon_state(&wm, &theme).await;
                                        write_daemon_msg(&mut writer, &DaemonMessage::StateUpdate(state)).await?;
                                        continue;
                                    }

                                    let mut float_resize_activated = false;
                                    if mouse.kind == "Down" && in_workspace && mouse.button == 0 {
                                        if let Some(divider_idx) = wm_guard.get_edge_drag_hit(mouse.column, mouse.row, ws_x, ws_y, ws_w, ws_h) {
                                            wm_guard.edge_drag_active = true;
                                            wm_guard.edge_drag_divider = Some(divider_idx);
                                        }

                                        let ws_idx = wm_guard.active_workspace;
                                        if let Some(focused_float_idx) = wm_guard.workspaces[ws_idx].iter().position(|w| w.is_floating && w.focused) {
                                            let (fw_x, fw_y, fw_w, fw_h) = {
                                                let w = &wm_guard.workspaces[ws_idx][focused_float_idx];
                                                crate::wm::float_rect_for_window(w, ws_x, ws_y, ws_w, ws_h)
                                            };
                                            if let Some(edge) = crate::wm::detect_float_edge(mouse.column, mouse.row, fw_x, fw_y, fw_w, fw_h) {
                                                wm_guard.float_resize_edge = Some(edge);
                                                float_resize_activated = true;
                                            }
                                        }

                                        wm_guard.last_mouse_col = mouse.column;
                                        wm_guard.last_mouse_row = mouse.row;
                                    }

                                    // If Down activated float_resize, emit StateUpdate and exit
                                    if float_resize_activated {
                                        drop(wm_guard);
                                        let state = make_daemon_state(&wm, &theme).await;
                                        write_daemon_msg(&mut writer, &DaemonMessage::StateUpdate(state)).await?;
                                        continue;
                                    }

                                    if mouse.kind != "Down" || mouse.button != 0 {
                                        drop(wm_guard);
                                        continue;
                                    }

                                    if !in_workspace {
                                        drop(wm_guard);
                                        continue;
                                    }

                                    let in_float_overlay = crate::wm::point_in_rect(mouse.column, mouse.row, float_x, float_y, float_w, float_h);
                                    
                                    if in_float_overlay && !floating_indices.is_empty() {
                                        if let Some(&focused_float_idx) = floating_indices.last() {
                                            wm_guard.focus_window(focused_float_idx);
                                        }
                                        drop(wm_guard);
                                        continue;
                                    }

                                    if tiled_indices.is_empty() {
                                        drop(wm_guard);
                                        continue;
                                    }

                                    let n = tiled_indices.len() as u16;

                                    match wm_guard.layout {
                                        crate::wm::TileLayout::HSplit if n >= 2 => {
                                            if n == 2 {
                                                let pane0_h = (ws_h * wm_guard.split_ratio as u16 / 10).max(1);
                                                let pane_slot = if mouse.row < (ws_y + pane0_h) { 0 } else { 1 };
                                                if let Some(&pane_idx) = tiled_indices.get(pane_slot) {
                                                    wm_guard.focus_window(pane_idx);
                                                }
                                            } else {
                                                let h = (ws_h / n).max(1);
                                                let pane_slot = ((mouse.row.saturating_sub(ws_y)) / h).min(n - 1) as usize;
                                                if let Some(&pane_idx) = tiled_indices.get(pane_slot) {
                                                    wm_guard.focus_window(pane_idx);
                                                }
                                            }
                                        }
                                        crate::wm::TileLayout::VSplit if n >= 2 => {
                                            if n == 2 {
                                                let pane0_w = (ws_w * wm_guard.split_ratio as u16 / 10).max(1);
                                                let pane_slot = if mouse.column < pane0_w { 0 } else { 1 };
                                                if let Some(&pane_idx) = tiled_indices.get(pane_slot) {
                                                    wm_guard.focus_window(pane_idx);
                                                }
                                            } else {
                                                let w = (ws_w / n).max(1);
                                                let pane_slot = (mouse.column / w).min(n - 1) as usize;
                                                if let Some(&pane_idx) = tiled_indices.get(pane_slot) {
                                                    wm_guard.focus_window(pane_idx);
                                                }
                                            }
                                        }
                                        crate::wm::TileLayout::Single if n >= 2 => {
                                            drop(wm_guard);
                                            continue;
                                        }
                                        crate::wm::TileLayout::Master if n >= 2 => {
                                            let master_w = (ws_w * wm_guard.split_ratio as u16 / 10).max(2);
                                            if mouse.column < master_w {
                                                if let Some(&pane_idx) = tiled_indices.get(0) {
                                                    wm_guard.focus_window(pane_idx);
                                                }
                                            } else {
                                                let h = (ws_h / (n - 1)).max(1);
                                                let stack_row = mouse.row.saturating_sub(ws_y);
                                                let idx_offset = (stack_row / h).min((n - 1) - 1) as usize;
                                                let pane_slot = idx_offset + 1;
                                                if let Some(&pane_idx) = tiled_indices.get(pane_slot) {
                                                    wm_guard.focus_window(pane_idx);
                                                }
                                            }
                                        }
                                        _ => {
                                            if let Some(&pane_idx) = tiled_indices.get(0) {
                                                wm_guard.focus_window(pane_idx);
                                            }
                                        }
                                    }
                                }

                                ClientMessage::QueryPs => {
                                    let entries = make_ps_response(&wm).await;
                                    write_daemon_msg(&mut writer, &DaemonMessage::PsResponse(entries))
                                        .await?;
                                    continue;
                                }
                                ClientMessage::QueryClients => {
                                    use crate::ipc::ClientEntry;
                                    let c = clients.lock().await;
                                    let entries: Vec<ClientEntry> = c.iter().map(|info| {
                                        let secs = info.started_at
                                            .duration_since(SystemTime::UNIX_EPOCH)
                                            .map(|d| d.as_secs())
                                            .unwrap_or(0);
                                        ClientEntry {
                                            id: info.id,
                                            pid: info.pid,
                                            started_at_secs: secs,
                                        }
                                    }).collect();
                                    drop(c);
                                    write_daemon_msg(&mut writer, &DaemonMessage::ClientsResponse(entries))
                                        .await?;
                                    continue;
                                }
                                ClientMessage::DumpGrid => {
                                    let cells = make_grid_dump(&wm).await;
                                    write_daemon_msg(&mut writer, &DaemonMessage::GridDump(cells))
                                        .await?;
                                    continue;
                                }
                                ClientMessage::Resize { cols, rows } => {
                                    // If multiple clients send Resize, last one wins.
                                    // cols, rows are already content size from client (chrome subtracted).
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.last_size = (cols.max(2), rows.max(2));
                                    let ws = wm_guard.active_workspace;
                                    
                                    // For Resize, cols/rows are already workspace dimensions (content_size from client).
                                    let ws_x = 0u16;
                                    let ws_y = 0u16;
                                    let ws_w = cols;
                                    let ws_h = rows;
                                    let (float_x, float_y, float_w, float_h) = crate::wm::float_overlay_rect(ws_x, ws_y, ws_w, ws_h);
                                    
                                    let tiled_count = wm_guard.workspaces[ws].iter()
                                        .filter(|w| !w.is_floating).count() as u16;
                                    
                                    let n = tiled_count.max(1);
                                    let (per_cols, per_rows) = match wm_guard.layout {
                                        crate::wm::TileLayout::VSplit if n >= 2 => {
                                            ((cols / n).max(2), rows.max(2))
                                        }
                                        crate::wm::TileLayout::HSplit if n >= 2 => {
                                            (cols.max(2), (rows / n).max(2))
                                        }
                                        _ => (cols.max(2), rows.max(2)),
                                    };
                                    
                                    if wm_guard.layout == crate::wm::TileLayout::Master && n >= 2 {
                                        let master_cols = std::cmp::max(2, cols * wm_guard.split_ratio as u16 / 10);
                                        let stack_cols = cols - master_cols;
                                        let stack_rows = (rows / (n - 1)).max(2);
                                        for window in wm_guard.workspaces[ws].iter_mut() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if window.focused {
                                                let _ = window.pty_pane.resize(master_cols, rows.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(stack_cols.max(2), stack_rows);
                                            }
                                        }
                                    } else {
                                        for window in wm_guard.workspaces[ws].iter_mut() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(per_cols, per_rows);
                                            }
                                        }
                                    }
                                    if let Some(scratch) = wm_guard.scratch.as_mut() {
                                        let _ = scratch.pty_pane.resize(cols.max(2), rows.max(2));
                                    }
                                    drop(wm_guard);
                                    continue;
                                }

                                ClientMessage::Paste { text } => {
                                    let mut wm_guard = wm.lock().await;
                                    let broadcast = wm_guard.broadcast;
                                    let active_ws = wm_guard.active_workspace;
                                    if broadcast {
                                        for window in wm_guard.workspaces[active_ws].iter_mut() {
                                            let _ = window.pty_pane.send_bytes(text.as_bytes()).await;
                                        }
                                    } else {
                                        if let Some(window) = wm_guard.get_focused_window() {
                                            let _ = window.pty_pane.send_bytes(text.as_bytes()).await;
                                        }
                                    }
                                    continue;
                                }
                                ClientMessage::Notify { text } => {
                                    let _ = notify_tx.send(text);
                                    write_daemon_msg(&mut writer, &DaemonMessage::NotifyAck).await?;
                                    continue;
                                }
                                ClientMessage::FocusWindow {
                                    workspace_idx,
                                    window_idx,
                                } => {
                                    let mut wm_guard = wm.lock().await;
                                    if workspace_idx < wm_guard.workspaces.len()
                                        && window_idx < wm_guard.workspaces[workspace_idx].len()
                                    {
                                        wm_guard.active_workspace = workspace_idx;
                                        wm_guard.focus_window(window_idx);
                                    }
                                    drop(wm_guard);
                                }
                                ClientMessage::ToggleScratch => {
                                    let mut wm_guard = wm.lock().await;
                                    let _ = wm_guard.toggle_scratch().await;
                                    drop(wm_guard);
                                }
                                ClientMessage::FocusScratch => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.focus_scratch();
                                    drop(wm_guard);
                                }
                                ClientMessage::FocusTiles => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.focus_tiles();
                                    drop(wm_guard);
                                }
                                ClientMessage::SetTheme { theme: new_theme } => {
                                    let valid_theme = match new_theme.to_lowercase().as_str() {
                                        "print" => crate::theme::ThemeMode::Print,
                                        _ => crate::theme::ThemeMode::Night,
                                    };
                                    *theme.lock().await = valid_theme;
                                }
                                ClientMessage::ToggleBroadcast => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.toggle_broadcast();
                                    drop(wm_guard);
                                    let state = make_daemon_state(&wm, &theme).await;
                                    write_daemon_msg(&mut writer, &DaemonMessage::StateUpdate(state))
                                        .await?;
                                    continue;
                                }
                                ClientMessage::SetWindowTitle { title } => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.set_focused_title(title);
                                    drop(wm_guard);
                                }
                                ClientMessage::GetScrollback => {
                                    let wm_guard = wm.lock().await;
                                    let lines = if let Some(scratch) = &wm_guard.scratch {
                                        if scratch.focused {
                                            scratch.pty_pane.history_text_lines()
                                        } else {
                                            None.or_else(|| {
                                                wm_guard.workspaces
                                                    .get(wm_guard.active_workspace)
                                                    .and_then(|ws| ws.iter().find(|w| w.focused))
                                                    .map(|w| w.pty_pane.history_text_lines())
                                            }).unwrap_or_default()
                                        }
                                    } else {
                                        wm_guard.workspaces
                                            .get(wm_guard.active_workspace)
                                            .and_then(|ws| ws.iter().find(|w| w.focused))
                                            .map(|w| w.pty_pane.history_text_lines())
                                            .unwrap_or_default()
                                    };
                                    drop(wm_guard);
                                    write_daemon_msg(&mut writer, &DaemonMessage::Scrollback { lines })
                                        .await?;
                                    continue;
                                }
                                ClientMessage::ApplyLayout { name, workspace } => {
                                    match crate::layouts::LayoutConfig::load(&name) {
                                        Ok(layout_config) => {
                                            let mut wm_guard = wm.lock().await;
                                            let target_ws = workspace
                                                .map(|ws| ws as usize)
                                                .or(layout_config.workspace.map(|ws| ws as usize))
                                                .unwrap_or(wm_guard.active_workspace);

                                            if target_ws < wm_guard.workspaces.len() {
                                                match crate::layouts::layout_name_to_enum(&layout_config.layout) {
                                                    Ok(layout) => {
                                                        wm_guard.set_workspace_layout(target_ws, layout);
                                                    }
                                                    Err(e) => {
                                                        drop(wm_guard);
                                                        write_daemon_msg(&mut writer, &DaemonMessage::Error(e.to_string()))
                                                            .await?;
                                                        continue;
                                                    }
                                                }

                                                // Collect panes to launch and release lock
                                                let panes_to_launch: Vec<_> = if !layout_config.panes.is_empty() {
                                                    let current_windows = wm_guard.workspaces[target_ws].len();
                                                    let panes_needed = layout_config.panes.len();

                                                    if current_windows < panes_needed {
                                                        layout_config.panes.iter().skip(current_windows).cloned().collect()
                                                    } else {
                                                        Vec::new()
                                                    }
                                                } else {
                                                    Vec::new()
                                                };
                                                drop(wm_guard);

                                                // Launch panes after releasing the lock
                                                for pane in panes_to_launch {
                                                    let title = pane.title.clone().unwrap_or_else(|| pane.command.clone());
                                                    let spawn_result = crate::pty::PtyPane::new_with_command(&pane.command, &pane.args).await;
                                                    match spawn_result {
                                                        Ok(pty_pane) => {
                                                            let mut wm_guard = wm.lock().await;
                                                            wm_guard.active_workspace = target_ws;
                                                            wm_guard.adopt_window(&title, &pane.command, &pane.args, pty_pane);
                                                            if let Some(w) = wm_guard.workspaces[target_ws].last_mut() {
                                                                w.title_locked = true;
                                                            }
                                                            drop(wm_guard);
                                                        }
                                                        Err(e) => {
                                                            write_daemon_msg(&mut writer, &DaemonMessage::Error(e.to_string())).await?;
                                                        }
                                                    }
                                                }

                                                // Re-acquire lock for consistency check
                                                let _wm_guard = wm.lock().await;
                                            } else {
                                                drop(wm_guard);
                                                write_daemon_msg(&mut writer, &DaemonMessage::Error(
                                                    format!("Workspace {} out of range", target_ws)
                                                ))
                                                    .await?;
                                                continue;
                                            }
                                        }
                                        Err(e) => {
                                            write_daemon_msg(&mut writer, &DaemonMessage::Error(e.to_string()))
                                                .await?;
                                            continue;
                                        }
                                    }
                                }
                                ClientMessage::ToggleFloat { window_id } => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.toggle_float(&window_id);
                                    drop(wm_guard);
                                }
                                
                                ClientMessage::GrowSplit => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.grow_split();
                                    let ws = wm_guard.active_workspace;
                                    let (cols, rows) = wm_guard.last_size;
                                    let ws_x = 0u16;
                                    let ws_y = 0u16;
                                    let ws_w = cols;
                                    let ws_h = rows;
                                    let (float_x, float_y, float_w, float_h) = crate::wm::float_overlay_rect(ws_x, ws_y, ws_w, ws_h);
                                    
                                    let tiled_count = wm_guard.workspaces[ws].iter()
                                        .filter(|w| !w.is_floating).count() as u16;
                                    
                                    let n = tiled_count.max(1);
                                    if wm_guard.layout == crate::wm::TileLayout::Master && n >= 2 {
                                        let master_cols = std::cmp::max(2, cols * wm_guard.split_ratio as u16 / 10);
                                        let stack_cols = cols - master_cols;
                                        let stack_rows = (rows / (n - 1)).max(2);
                                        for window in wm_guard.workspaces[ws].iter_mut() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if window.focused {
                                                let _ = window.pty_pane.resize(master_cols, rows.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(stack_cols.max(2), stack_rows);
                                            }
                                        }
                                    } else if wm_guard.layout == crate::wm::TileLayout::VSplit && n == 2 {
                                        let pane0_width = std::cmp::max(1, cols * wm_guard.split_ratio as u16 / 10);
                                        let pane1_width = cols.saturating_sub(pane0_width);
                                        for (i, window) in wm_guard.workspaces[ws].iter_mut().enumerate() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if i == 0 {
                                                let _ = window.pty_pane.resize(pane0_width.max(2), rows.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(pane1_width.max(2), rows.max(2));
                                            }
                                        }
                                    } else if wm_guard.layout == crate::wm::TileLayout::HSplit && n == 2 {
                                        let pane0_height = std::cmp::max(1, rows * wm_guard.split_ratio as u16 / 10);
                                        let pane1_height = rows.saturating_sub(pane0_height);
                                        for (i, window) in wm_guard.workspaces[ws].iter_mut().enumerate() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if i == 0 {
                                                let _ = window.pty_pane.resize(cols.max(2), pane0_height.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(cols.max(2), pane1_height.max(2));
                                            }
                                        }
                                    } else {
                                        for window in wm_guard.workspaces[ws].iter_mut() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            }
                                        }
                                    }
                                    drop(wm_guard);
                                }
                                
                                ClientMessage::ShrinkSplit => {
                                    let mut wm_guard = wm.lock().await;
                                    wm_guard.shrink_split();
                                    let ws = wm_guard.active_workspace;
                                    let (cols, rows) = wm_guard.last_size;
                                    let ws_x = 0u16;
                                    let ws_y = 0u16;
                                    let ws_w = cols;
                                    let ws_h = rows;
                                    let (float_x, float_y, float_w, float_h) = crate::wm::float_overlay_rect(ws_x, ws_y, ws_w, ws_h);
                                    
                                    let tiled_count = wm_guard.workspaces[ws].iter()
                                        .filter(|w| !w.is_floating).count() as u16;
                                    
                                    let n = tiled_count.max(1);
                                    if wm_guard.layout == crate::wm::TileLayout::Master && n >= 2 {
                                        let master_cols = std::cmp::max(2, cols * wm_guard.split_ratio as u16 / 10);
                                        let stack_cols = cols - master_cols;
                                        let stack_rows = (rows / (n - 1)).max(2);
                                        for window in wm_guard.workspaces[ws].iter_mut() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if window.focused {
                                                let _ = window.pty_pane.resize(master_cols, rows.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(stack_cols.max(2), stack_rows);
                                            }
                                        }
                                    } else if wm_guard.layout == crate::wm::TileLayout::VSplit && n == 2 {
                                        let pane0_width = std::cmp::max(1, cols * wm_guard.split_ratio as u16 / 10);
                                        let pane1_width = cols.saturating_sub(pane0_width);
                                        for (i, window) in wm_guard.workspaces[ws].iter_mut().enumerate() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if i == 0 {
                                                let _ = window.pty_pane.resize(pane0_width.max(2), rows.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(pane1_width.max(2), rows.max(2));
                                            }
                                        }
                                    } else if wm_guard.layout == crate::wm::TileLayout::HSplit && n == 2 {
                                        let pane0_height = std::cmp::max(1, rows * wm_guard.split_ratio as u16 / 10);
                                        let pane1_height = rows.saturating_sub(pane0_height);
                                        for (i, window) in wm_guard.workspaces[ws].iter_mut().enumerate() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            } else if i == 0 {
                                                let _ = window.pty_pane.resize(cols.max(2), pane0_height.max(2));
                                            } else {
                                                let _ = window.pty_pane.resize(cols.max(2), pane1_height.max(2));
                                            }
                                        }
                                    } else {
                                        for window in wm_guard.workspaces[ws].iter_mut() {
                                            if window.is_floating {
                                                let _ = window.pty_pane.resize(float_w.max(2), float_h.max(2));
                                            }
                                        }
                                    }
                                    drop(wm_guard);
                                }
                                ClientMessage::SwitchWorkspace(idx) => {
                                    let mut wm_guard = wm.lock().await;
                                    if idx < wm_guard.workspaces.len() {
                                        wm_guard.switch_workspace(idx);
                                    }
                                    drop(wm_guard);
                                }
                                ClientMessage::SpawnGuiPlaceholder {
                                    title,
                                    pid,
                                    workspace,
                                } => {
                                    let mut wm_guard = wm.lock().await;
                                    if let Some(ws) = workspace {
                                        if ws < wm_guard.workspaces.len() {
                                            wm_guard.switch_workspace(ws);
                                        }
                                    }
                                    if let Err(e) =
                                        wm_guard.spawn_gui_placeholder(&title, pid).await
                                    {
                                        drop(wm_guard);
                                        write_daemon_msg(
                                            &mut writer,
                                            &DaemonMessage::Error(format!(
                                                "SpawnGuiPlaceholder failed: {}",
                                                e
                                            )),
                                        )
                                        .await?;
                                        line.clear();
                                        continue;
                                    }
                                    drop(wm_guard);
                                }
                            }

                            let state = make_daemon_state(&wm, &theme).await;
                            write_daemon_msg(&mut writer, &DaemonMessage::StateUpdate(state)).await?;
                        }
                        line.clear();
                    }
                }
            }
            notify_result = notify_rx.recv() => {
                match notify_result {
                    Ok(text) => {
                        write_daemon_msg(&mut writer, &DaemonMessage::Notification { text }).await?;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    let _ = save_daemon_state(&wm, &theme).await;
    Ok(())
}
/// Write one JSON line to the client; time out so a stuck attach cannot wedge the task.
async fn write_daemon_msg(
    writer: &mut tokio::net::unix::OwnedWriteHalf,
    msg: &DaemonMessage,
) -> Result<()> {
    let mut json = serde_json::to_string(msg)?;
    json.push('\n');
    match tokio::time::timeout(Duration::from_secs(3), async {
        writer.write_all(json.as_bytes()).await?;
        writer.flush().await?;
        Ok::<(), std::io::Error>(())
    })
    .await
    {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e.into()),
        Err(_) => anyhow::bail!("client write timed out"),
    }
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
                    let title = if w.title_locked {
                        w.title.clone()
                    } else {
                        w.pty_pane
                            .get_osc_title()
                            .unwrap_or_else(|| w.title.clone())
                    };
                    // Sync graphics_detected from PTY to graphics_seen
                    let graphics_seen = w.graphics_seen || 
                        w.pty_pane.graphics_detected.lock().ok().map(|g| *g).unwrap_or(false);
                    if w.focused {
                        WindowSnapshot {
                            id: w.id.clone(),
                            title,
                            focused: true,
                            attention: w.attention,
                            screen_buffer: None,
                            grid: w.pty_pane.get_grid(),
                            is_floating: w.is_floating,
                            graphics_seen,
                            graphics_payload: w.pty_pane.last_graphics_payload(),
                            is_gui: w.is_gui,
                            float_ox: w.float_ox,
                            float_oy: w.float_oy,
                            float_w: w.float_w,
                            float_h: w.float_h,
                            gui_preview: w.gui_preview.clone(),
                        }
                    } else {
                        WindowSnapshot {
                            id: w.id.clone(),
                            title,
                            focused: false,
                            attention: w.attention,
                            screen_buffer: w.pty_pane.get_screen_buffer(),
                            grid: None,
                            is_floating: w.is_floating,
                            graphics_seen,
                            graphics_payload: None,
                            is_gui: w.is_gui,
                            float_ox: w.float_ox,
                            float_oy: w.float_oy,
                            float_w: w.float_w,
                            float_h: w.float_h,
                            gui_preview: w.gui_preview.clone(),
                        }
                    }
                })
                .collect(),
        })
        .collect();

    let layout = match wm.layout {
        crate::wm::TileLayout::Single => "single",
        crate::wm::TileLayout::VSplit => "vsplit",
        crate::wm::TileLayout::HSplit => "hsplit",
        crate::wm::TileLayout::Monocle => "monocle",
        crate::wm::TileLayout::Master => "master",
    };

    let scratch = wm.scratch.as_ref().map(|s| {
        let title = if s.title_locked {
            s.title.clone()
        } else {
            s.pty_pane
                .get_osc_title()
                .unwrap_or_else(|| s.title.clone())
        };
        if s.focused {
            WindowSnapshot {
                id: s.id.clone(),
                title,
                focused: true,
                attention: s.attention,
                screen_buffer: None,
                grid: s.pty_pane.get_grid(),
                is_floating: s.is_floating,
                graphics_seen: s.graphics_seen,
                graphics_payload: s.pty_pane.last_graphics_payload(),
                is_gui: s.is_gui,
                float_ox: s.float_ox,
                float_oy: s.float_oy,
                float_w: s.float_w,
                float_h: s.float_h,
                gui_preview: s.gui_preview.clone(),
            }
        } else {
            WindowSnapshot {
                id: s.id.clone(),
                title,
                focused: false,
                attention: s.attention,
                screen_buffer: s.pty_pane.get_screen_buffer(),
                grid: None,
                is_floating: s.is_floating,
                graphics_seen: s.graphics_seen,
                is_gui: s.is_gui,
                graphics_payload: None,
                float_ox: s.float_ox,
                float_oy: s.float_oy,
                float_w: s.float_w,
                float_h: s.float_h,
                gui_preview: s.gui_preview.clone(),
            }
        }
    });

    let workspace_layouts: Vec<String> = wm.workspace_layouts.iter().map(|l| {
        match l {
            crate::wm::TileLayout::Single => "single",
            crate::wm::TileLayout::VSplit => "vsplit",
            crate::wm::TileLayout::HSplit => "hsplit",
            crate::wm::TileLayout::Monocle => "monocle",
            crate::wm::TileLayout::Master => "master",
        }.to_string()
    }).collect();

    DaemonState {
        workspaces,
        active_workspace: wm.active_workspace,
        theme: theme.to_string(),
        layout: layout.to_string(),
        workspace_layouts,
        scratch,
        broadcast: wm.broadcast,
        split_ratio: wm.split_ratio,
        stack_weights: wm.stack_weights.clone(),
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

async fn take_any_clipboard(wm: &Arc<Mutex<WindowManager>>) -> Option<String> {
    let wm = wm.lock().await;
    if let Some(scratch) = &wm.scratch {
        if scratch.focused {
            if let Some(text) = scratch.pty_pane.take_osc_clipboard() {
                return Some(text);
            }
        }
    }
    // Prefer focused window on active workspace; else first pending on active workspace.
    let ws = &wm.workspaces[wm.active_workspace];
    for window in ws {
        if window.focused {
            if let Some(text) = window.pty_pane.take_osc_clipboard() {
                return Some(text);
            }
        }
    }
    for window in ws {
        if let Some(text) = window.pty_pane.take_osc_clipboard() {
            return Some(text);
        }
    }
    None
}

/// Drain BEL from every PTY. Mark attention. Return toast strings "Bell: {title}".
async fn drain_bells(wm: &Arc<Mutex<WindowManager>>) -> Vec<String> {
    let mut bells = Vec::new();
    let mut wm_guard = wm.lock().await;

    if let Some(scratch) = &mut wm_guard.scratch {
        if scratch.pty_pane.take_bell() {
            scratch.attention = true;
            let title = scratch.title.clone();
            bells.push(format!("Bell: {}", title));
        }
    }

    for workspace in &mut wm_guard.workspaces {
        for window in workspace {
            if window.pty_pane.take_bell() {
                window.attention = true;
                let title = window.title.clone();
                bells.push(format!("Bell: {}", title));
            }
        }
    }

    bells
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
                    cwd: w.pty_pane.current_cwd(),
                    title_locked: w.title_locked,
                    is_floating: w.is_floating,
                    float_ox: w.float_ox,
                    float_oy: w.float_oy,
                    float_w: w.float_w,
                    float_h: w.float_h,
                    is_gui: w.is_gui,
                    gui_pid: w.gui_pid,
                })
                .collect(),
        })
        .collect();

    let workspace_layouts: Vec<String> = wm.workspace_layouts.iter().map(|l| {
        match l {
            crate::wm::TileLayout::Single => "single",
            crate::wm::TileLayout::VSplit => "vsplit",
            crate::wm::TileLayout::HSplit => "hsplit",
            crate::wm::TileLayout::Monocle => "monocle",
            crate::wm::TileLayout::Master => "master",
        }.to_string()
    }).collect();

    let scratch = wm.scratch.as_ref().map(|s| SavedWindow {
        title: s.title.clone(),
        command: s.command.clone(),
        cwd: s.pty_pane.current_cwd(),
        title_locked: s.title_locked,
        is_floating: s.is_floating,
        float_ox: s.float_ox,
        float_oy: s.float_oy,
        float_w: s.float_w,
        float_h: s.float_h,
        is_gui: s.is_gui,
        gui_pid: s.gui_pid,
    });

    let session = SavedSession {
        workspaces,
        active_workspace: wm.active_workspace,
        theme: theme.to_string(),
        layout: match wm.layout {
            crate::wm::TileLayout::Single => "single".to_string(),
            crate::wm::TileLayout::VSplit => "vsplit".to_string(),
            crate::wm::TileLayout::HSplit => "hsplit".to_string(),
            crate::wm::TileLayout::Monocle => "monocle".to_string(),
            crate::wm::TileLayout::Master => "master".to_string(),
        },
        workspace_layouts,
        split_ratio: wm.split_ratio,
        stack_weights: wm.stack_weights.clone(),
        scratch,
    };

    save_session(&session)?;
    Ok(())
}

use std::sync::Mutex as StdMutex;

/// Set by `main` from `--session` or `DTUI_SESSION` (CLI flag wins). Empty → "default".
static SESSION_NAME: StdMutex<String> = StdMutex::new(String::new());

pub fn set_session_name(name: String) {
    if let Ok(mut s) = SESSION_NAME.lock() {
        *s = name;
    }
}

pub fn get_session_name() -> String {
    if let Ok(s) = SESSION_NAME.lock() {
        if s.is_empty() {
            return "default".to_string();
        }
        return s.clone();
    }
    "default".to_string()
}

pub fn socket_path() -> Result<PathBuf> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/tmp".to_string());
    let session = get_session_name();

    let dir = if session == "default" {
        PathBuf::from(runtime_dir).join("desktop-tui")
    } else {
        PathBuf::from(runtime_dir).join("desktop-tui").join(format!("session-{}", session))
    };
    fs::create_dir_all(&dir)?;
    Ok(dir.join("socket"))
}

pub fn session_state_dir() -> Result<PathBuf> {
    let state_home = std::env::var("XDG_STATE_HOME")
        .unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_else(|_| ".".to_string())));
    let session = get_session_name();

    let dir = if session == "default" {
        PathBuf::from(state_home).join("desktop-tui")
    } else {
        PathBuf::from(state_home).join("desktop-tui").join("sessions").join(&session)
    };
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn is_daemon_running() -> bool {
    socket_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn discover_sessions() -> Result<Vec<(String, bool)>> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/tmp".to_string());
    let runtime_path = PathBuf::from(runtime_dir.clone()).join("desktop-tui");

    let mut sessions = vec![("default".to_string(), false)];
    let mut seen = std::collections::HashSet::new();
    seen.insert("default".to_string());

    // Check default session socket (always at $XDG_RUNTIME_DIR/desktop-tui/socket)
    let default_socket = PathBuf::from(runtime_dir.clone()).join("desktop-tui").join("socket");
    if default_socket.exists() {
        sessions[0].1 = true;
    }

    // Discover named sessions from XDG_RUNTIME_DIR
    if let Ok(entries) = fs::read_dir(&runtime_path) {
        for entry in entries.flatten() {
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.starts_with("session-") {
                            let session_name = name.strip_prefix("session-").unwrap_or("").to_string();
                            if !session_name.is_empty() && !seen.contains(&session_name) {
                                let socket_path = entry.path().join("socket");
                                let is_up = socket_path.exists();
                                sessions.push((session_name.clone(), is_up));
                                seen.insert(session_name);
                            }
                        }
                    }
                }
            }
        }
    }

    // Also check XDG_STATE_HOME for sessions that might have state but no socket
    let state_home = std::env::var("XDG_STATE_HOME")
        .unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_else(|_| ".".to_string())));
    let state_sessions_path = PathBuf::from(state_home).join("desktop-tui").join("sessions");

    if let Ok(entries) = fs::read_dir(&state_sessions_path) {
        for entry in entries.flatten() {
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        if !seen.contains(name) {
                            let session_name = name.to_string();
                            let runtime_path = PathBuf::from(runtime_dir.clone())
                                .join("desktop-tui")
                                .join(format!("session-{}", session_name))
                                .join("socket");
                            let is_up = runtime_path.exists();
                            sessions.push((session_name.clone(), is_up));
                            seen.insert(session_name);
                        }
                    }
                }
            }
        }
    }

    Ok(sessions)
}
