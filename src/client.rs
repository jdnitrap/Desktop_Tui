use crate::daemon::socket_path;
use crate::ipc::{ClientMessage, DaemonMessage, DaemonState, SerializedKeyEvent, SerializedMouseEvent};
use crate::theme::ThemeMode;
use crate::ui::{self, AppMode};
use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::prelude::*;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::UnixStream;
use tokio::sync::mpsc;

pub struct Client {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    /// Shared with the writer task; used to flush Detach past a Sync backlog.
    writer: Arc<tokio::sync::Mutex<OwnedWriteHalf>>,
    state: Arc<Mutex<DaemonState>>,
    running: bool,
    mode: AppMode,
    launcher_input: String,
    launcher_matches: Vec<crate::config::App>,
    launcher_selected: usize,
    all_apps: Vec<crate::config::App>,
    prefix_active: bool,
    switcher_selected: usize,
    switcher_filter: String,
    runner_actions: Vec<crate::ui::RunnerAction>,
    runner_selected: usize,
    runner_filter: String,
    clipboard_history: Arc<Mutex<Vec<String>>>,
    clipboard_selected: usize,
    system_info_selected: usize,
    notification: Arc<Mutex<Option<crate::ui::Notification>>>,
    notification_log: Arc<Mutex<Vec<String>>>,
    /// `None` until a `Scrollback` IPC reply arrives; then `Some(lines)`.
    scrollback: Arc<Mutex<Option<Vec<String>>>>,
    copy_lines: Vec<String>,
    copy_cursor: (usize, usize),
    copy_anchor: Option<(usize, usize)>,
    copy_selecting: bool,
    copy_pending_scrollback: bool,
    copy_searching: bool,
    copy_search: String,
    rename_input: String,
    layout_input: String,
    hints_enabled: bool,
    hints_position: String,
    focus_mode: bool,
    rebuild_priv_pending: bool,
    dock_icons: bool,
    wallpaper_path: Option<String>,
    wallpaper_path_toasted: bool,
    wallpaper_png_placed: bool,
    dock_png_placed: bool,
    dock_icon_paths: Vec<String>,
    desktop_icons: Vec<crate::config::DesktopIcon>,
    desktop_icons_png_placed: bool,
    #[cfg(feature = "gpm")]
    gpm: crate::input::GpmMouse,
}

impl Client {
    pub async fn new() -> Result<Self> {
        let socket_path = socket_path()?;
        let socket = UnixStream::connect(&socket_path).await?;

        let (reader, writer) = socket.into_split();
        let mut reader = BufReader::new(reader);
        let writer = Arc::new(tokio::sync::Mutex::new(writer));
        let writer_clone = writer.clone();

        // Greeting is Attached only; request Sync for initial StateUpdate.
        let mut line = String::new();
        reader.read_line(&mut line).await?;
        let _attached: DaemonMessage = serde_json::from_str(&line)?;

        {
            let mut w = writer.lock().await;
            let mut sync = serde_json::to_string(&ClientMessage::Sync)?;
            sync.push('\n');
            w.write_all(sync.as_bytes()).await?;
            w.flush().await?;
        }

        line.clear();
        reader.read_line(&mut line).await?;
        let DaemonMessage::StateUpdate(state) = serde_json::from_str::<DaemonMessage>(&line)? else {
            anyhow::bail!("Expected StateUpdate after Sync");
        };

        let state = Arc::new(Mutex::new(state));
        let state_clone = state.clone();

        let clipboard_history = Arc::new(Mutex::new(Vec::new()));
        let clipboard_clone = clipboard_history.clone();

        let notification = Arc::new(Mutex::new(None));
        let notification_clone = notification.clone();

        let notification_log = Arc::new(Mutex::new(Vec::new()));
        let notification_log_clone = notification_log.clone();

        let scrollback = Arc::new(Mutex::new(None));
        let scrollback_clone = scrollback.clone();

        // Spawn reader task
        tokio::spawn(async move {
            let mut reader = reader;
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) => break,
                    Ok(_) => {
                        if let Ok(msg) = serde_json::from_str::<DaemonMessage>(&line) {
                            match msg {
                                DaemonMessage::StateUpdate(new_state) => {
                                    if let Ok(mut s) = state_clone.lock() {
                                        *s = new_state;
                                    }
                                }
                                DaemonMessage::Clipboard { text } => {
                                    use base64::Engine;
                                    let b64 = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
                                    let seq = format!("\x1b]52;c;{}\x07", b64);
                                    let _ = write!(std::io::stdout(), "{}", seq);
                                    let _ = std::io::stdout().flush();
                                    if let Ok(mut hist) = clipboard_clone.lock() {
                                        crate::clipboard_history::push_clipboard_history(&mut hist, text);
                                    }
                                }
                                DaemonMessage::Notification { text } => {
                                    if let Ok(mut n) = notification_clone.lock() {
                                        *n = Some(crate::ui::Notification::new(text.clone()));
                                    }
                                    if let Ok(mut log) = notification_log_clone.lock() {
                                        log.insert(0, text);
                                        log.truncate(30);
                                    }
                                }
                                DaemonMessage::Scrollback { lines } => {
                                    if let Ok(mut sb) = scrollback_clone.lock() {
                                        *sb = Some(lines);
                                    }
                                }
                                DaemonMessage::Error(text) => {
                                    if let Ok(mut n) = notification_clone.lock() {
                                        *n = Some(crate::ui::Notification::new(text.clone()));
                                    }
                                    if let Ok(mut log) = notification_log_clone.lock() {
                                        log.insert(0, text);
                                        log.truncate(30);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        let (tx, rx): (mpsc::UnboundedSender<Vec<u8>>, _) = mpsc::unbounded_channel();

        // Spawn writer task
        tokio::spawn(async move {
            let mut rx = rx;
            while let Some(data) = rx.recv().await {
                let mut w = writer_clone.lock().await;
                let _ = w.write_all(&data).await;
                let _ = w.flush().await;
            }
        });

        let all_apps = crate::config::Config::discover_apps().unwrap_or_default();

        #[cfg(feature = "gpm")]
        let gpm = crate::input::GpmMouse::open();

        // Empty session: open a shell so attach is never a blank desk.
        {
            let empty = {
                let s = state.lock().unwrap();
                s.workspaces
                    .get(s.active_workspace)
                    .map(|ws| ws.windows.is_empty())
                    .unwrap_or(true)
            };
            if empty {
                let command = std::env::var("SHELL").unwrap_or_else(|_| "bash".to_string());
                let config = crate::config::Config::load().unwrap_or_default();
                let matched_rule = crate::config::match_rule(&config.rules, &command, &command);
                let (workspace, title) = matched_rule
                    .map(|rule| (rule.workspace, rule.title.clone()))
                    .unwrap_or((None, None));

                let msg = ClientMessage::Launch {
                    command,
                    args: vec![],
                    workspace,
                    title,
                };
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                tx.send(json.into_bytes())?;
            }
        }

        // Load config to get hints settings for initial resize
        let config = crate::config::Config::load().unwrap_or_default();
        let dock_icons = config.dock_icons;
        let dock_icon_paths = config.dock_icon_paths.clone().into_iter().take(4).collect::<Vec<_>>();
        let wallpaper_path = config.wallpaper_path.clone();
        let desktop_icons = config.desktop_icons.clone().into_iter().take(12).collect::<Vec<_>>();

        // Tell the daemon the pane content size so bash gets a correct winsize.
        if let Ok((cols, rows)) = crossterm::terminal::size() {
            let (c, r) = crate::wm::content_size_for_chrome(cols, rows, config.hints, &config.hints_position);
            let msg = ClientMessage::Resize { cols: c, rows: r };
            let mut json = serde_json::to_string(&msg)?;
            json.push('\n');
            let _ = tx.send(json.into_bytes());
        }
        
        Ok(Client {
            tx,
            writer,
            state,
            running: true,
            mode: AppMode::Normal,
            launcher_input: String::new(),
            launcher_matches: all_apps.clone(),
            launcher_selected: 0,
            all_apps,
            prefix_active: false,
            switcher_selected: 0,
            switcher_filter: String::new(),
            runner_actions: vec![
                crate::ui::RunnerAction {
                    name: "calc".to_string(),
                    description: "Evaluate arithmetic expression".to_string(),
                },
                crate::ui::RunnerAction {
                    name: "generations".to_string(),
                    description: "List recent NixOS generations".to_string(),
                },
                crate::ui::RunnerAction {
                    name: "rebuild".to_string(),
                    description: "Copy rebuild command to clipboard".to_string(),
                },
            ],
            runner_selected: 0,
            runner_filter: String::new(),
            clipboard_history,
            clipboard_selected: 0,
            notification,
            system_info_selected: 0,
            notification_log,
            scrollback,
            copy_lines: Vec::new(),
            copy_cursor: (0, 0),
            copy_anchor: None,
            copy_selecting: false,
            copy_pending_scrollback: false,
            copy_searching: false,
            copy_search: String::new(),
            rename_input: String::new(),
            layout_input: String::new(),
            hints_enabled: config.hints,
            hints_position: config.hints_position,
            focus_mode: false,
            rebuild_priv_pending: false,
            dock_icons,
            wallpaper_path,
            wallpaper_path_toasted: false,
            wallpaper_png_placed: false,
            dock_png_placed: false,
            dock_icon_paths,
            desktop_icons,
            desktop_icons_png_placed: false,
            #[cfg(feature = "gpm")]
            gpm,
        })
    }

    /// Send Detach and shut down the write half so the daemon sees EOF promptly
    /// even if Sync messages are still queued on `tx`.
    async fn detach_now(&mut self) -> Result<()> {
        self.running = false;
        let mut json = serde_json::to_string(&ClientMessage::Detach)?;
        json.push('\n');
        let mut w = self.writer.lock().await;
        let _ = w.write_all(json.as_bytes()).await;
        let _ = w.flush().await;
        let _ = w.shutdown().await;
        Ok(())
    }

    pub async fn run(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let result = self.event_loop(&mut terminal).await;

        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
        terminal.show_cursor()?;

        result
    }

    async fn event_loop<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        let mut ticks_since_sync: u8 = 0;
        loop {
            // Close switcher if all windows are gone
            if self.mode == AppMode::Switcher {
                let state = self.state.lock().unwrap();
                let has_windows = state.workspaces.iter().any(|ws| !ws.windows.is_empty());
                drop(state);
                if !has_windows {
                    self.mode = AppMode::Normal;
                    self.switcher_filter.clear();
                    self.switcher_selected = 0;
                }
            }

            terminal.draw(|f| self.draw(f))?;

            // Check wallpaper path once
            if !self.wallpaper_path_toasted {
                if let Some(path) = &self.wallpaper_path {
                    let exists = std::path::Path::new(path).exists();
                    let msg = if exists {
                        format!("Wallpaper: {}", path)
                    } else {
                        format!("Wallpaper missing: {}", path)
                    };
                    if let Ok(mut n) = self.notification.lock() {
                        *n = Some(crate::ui::Notification::new(msg.clone()));
                    }
                    if let Ok(mut log) = self.notification_log.lock() {
                        log.insert(0, msg);
                        log.truncate(30);
                    }
                    self.wallpaper_path_toasted = true;
                }
            }

            // Decode and place PNG wallpaper once per session
            if !self.wallpaper_png_placed {
                if let Some(path) = &self.wallpaper_path {
                    if path.ends_with(".png") || path.ends_with(".PNG") {
                        match crate::wallpaper::decode_png_wallpaper(path, 80, 24) {
                            Some((width, height, rgb_data)) => {
                                let use_sixel = std::env::var("DTUI_SIXEL")
                                    .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                                    .unwrap_or(false);
                                let seq = if use_sixel {
                                    crate::vt_graphics::sixel_place_rgb_sized(
                                        0, 1, &rgb_data, width, height,
                                    )
                                } else {
                                    crate::wallpaper::kitty_place_png_at(
                                        0, 1, &rgb_data, width, height,
                                    )
                                };
                                let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                                let _ = std::io::stdout().flush();
                                if let Ok(mut n) = self.notification.lock() {
                                    let msg = if use_sixel {
                                        "PNG wallpaper: sixel placed"
                                    } else {
                                        "PNG wallpaper: placed"
                                    };
                                    *n = Some(crate::ui::Notification::new(msg.to_string()));
                                }
                            }
                            None => {
                                if let Ok(mut n) = self.notification.lock() {
                                    *n = Some(crate::ui::Notification::new(
                                        "PNG wallpaper: decode failed".to_string(),
                                    ));
                                }
                            }
                        }
                        self.wallpaper_png_placed = true;
                    }
                }
            }

            // Decode and place dock PNG icons once per session
            if !self.dock_png_placed && self.dock_icons && !self.dock_icon_paths.is_empty() {
                if let Ok((cols, rows)) = crossterm::terminal::size() {
                    let (ws_y, ws_h, _) = crate::wm::workspace_chrome(
                        cols,
                        rows,
                        self.hints_enabled,
                        &self.hints_position,
                    );
                    let dock_row = ws_y.saturating_add(ws_h);
                    let mut placed_count = 0;
                    for (i, path) in self.dock_icon_paths.iter().take(4).enumerate() {
                        if let Some((width, height, rgb_data)) =
                            crate::wallpaper::decode_png_wallpaper(path, 16, 16)
                        {
                            let col = 17u16 + (i as u16 * 7);
                            let seq = crate::wallpaper::kitty_place_png_at(
                                col, dock_row, &rgb_data, width, height,
                            );
                            let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                            let _ = std::io::stdout().flush();
                            placed_count += 1;
                        }
                    }
                    if let Ok(mut n) = self.notification.lock() {
                        if placed_count > 0 {
                            *n = Some(crate::ui::Notification::new(format!(
                                "Dock PNG: placed {}",
                                placed_count
                            )));
                        } else {
                            *n = Some(crate::ui::Notification::new(
                                "Dock PNG: decode failed".to_string(),
                            ));
                        }
                    }
                    self.dock_png_placed = true;
                }
            }

            // Place desktop icon PNGs once per session (feature gated)
            #[cfg(feature = "wallpaper-png")]
            if !self.desktop_icons_png_placed && !self.desktop_icons.is_empty() {
                if let Ok((cols, rows)) = crossterm::terminal::size() {
                    let (ws_y, ws_h, _) = crate::wm::workspace_chrome(
                        cols,
                        rows,
                        self.hints_enabled,
                        &self.hints_position,
                    );
                    let workspace_area = ratatui::prelude::Rect {
                        x: 0,
                        y: ws_y,
                        width: cols,
                        height: ws_h,
                    };
                    let cells = crate::desktop_icons::layout_icons(workspace_area, &self.desktop_icons);
                    let mut placed_count = 0;
                    for (cell_idx, cell) in cells.iter().enumerate() {
                        if cell_idx < self.desktop_icons.len() {
                            if let Some(ref path) = self.desktop_icons[cell_idx].icon {
                                if let Some((width, height, rgb_data)) =
                                    crate::wallpaper::decode_png_wallpaper(path, 16, 16)
                                {
                                    let seq = crate::wallpaper::kitty_place_png_at(
                                        cell.x,
                                        cell.y,
                                        &rgb_data,
                                        width,
                                        height,
                                    );
                                    let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                                    let _ = std::io::stdout().flush();
                                    placed_count += 1;
                                }
                            }
                        }
                    }
                    if placed_count > 0 {
                        if let Ok(mut n) = self.notification.lock() {
                            *n = Some(crate::ui::Notification::new(format!(
                                "Desktop icons PNG: placed {}",
                                placed_count
                            )));
                        }
                    }
                    self.desktop_icons_png_placed = true;
                }
            }

            // Emit Kitty placement for focused window with graphics
            self.emit_kitty_placement_if_graphics().await?;

            // Load scrollback once the GetScrollback reply arrives (do not clear pending early).
            if self.copy_pending_scrollback && self.mode == AppMode::CopyMode {
                if let Ok(mut sb) = self.scrollback.lock() {
                    if let Some(lines) = sb.take() {
                        if !lines.is_empty() {
                            self.copy_lines = lines;
                            self.copy_cursor = (self.copy_lines.len().saturating_sub(1), 0);
                            self.copy_anchor = None;
                            self.copy_selecting = false;
                        }
                        self.copy_pending_scrollback = false;
                    }
                }
            }

            if !self.running {
                break;
            }

            if event::poll(Duration::from_millis(50))? {
                match event::read()? {
                    Event::Key(key) => {
                        self.handle_key(key).await?;
                    }
                    Event::Mouse(mouse) => {
                        #[cfg(feature = "gpm")]
                        if !self.gpm.available {
                            self.handle_mouse(mouse).await?;
                        }
                        #[cfg(not(feature = "gpm"))]
                        self.handle_mouse(mouse).await?;
                    }
                    Event::Resize(cols, rows) => {
                        self.send_resize(cols, rows)?;
                    }
                    _ => {}
                }
            } else if self.running {
                // Pull fresh PTY grids without requiring a keypress (~200ms).
                ticks_since_sync = ticks_since_sync.wrapping_add(1);
                if ticks_since_sync >= 4 {
                    ticks_since_sync = 0;
                    self.send_sync()?;
                }
            }

            #[cfg(feature = "gpm")]
            {
                if self.gpm.available {
                    let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
                    let events = self.gpm.poll_events(cols, rows);
                    for gpm_event in events {
                        self.handle_gpm_click(gpm_event).await?;
                    }
                }
            }
        }

        Ok(())
    }

    fn send_sync(&self) -> Result<()> {
        let mut json = serde_json::to_string(&ClientMessage::Sync)?;
        json.push('\n');
        self.tx.send(json.into_bytes())?;
        Ok(())
    }


    async fn emit_kitty_placement_if_graphics(&self) -> Result<()> {
        let state = self.state.lock().unwrap();
        if let Some(workspace) = state.workspaces.get(state.active_workspace) {
            if let Some(focused_window) = workspace.windows.iter().find(|w| w.focused) {
                if focused_window.graphics_seen {
                    let win_x = 0u16;
                    let win_y = 1u16;
                    let (col, row) = crate::vt_graphics::window_content_origin(win_x, win_y, 1);
                    
                    // Try to use captured graphics payload from PTY
                    let mut emitted = false;
                    if let Some(payload) = &focused_window.graphics_payload {
                        let seq = crate::vt_graphics::emit_graphics_with_cup(col, row, payload);
                        let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                        let _ = std::io::stdout().flush();
                        emitted = true;
                    }
                    
                    // Fall back to minimal placeholder sequence if no captured graphics found
                    if !emitted {
                        let seq = crate::vt_graphics::kitty_place_rgb_at(col, row);
                        let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                        let _ = std::io::stdout().flush();
                    }
                }
            }
        }

        // Emit Sixel if DTUI_SIXEL=1 or if we detected graphics
        if std::env::var("DTUI_SIXEL").is_ok() {
            let state = self.state.lock().unwrap();
            if let Some(workspace) = state.workspaces.get(state.active_workspace) {
                if let Some(focused_window) = workspace.windows.iter().find(|w| w.focused) {
                    let win_x = 0u16;
                    let win_y = 1u16;
                    let (col, row) = crate::vt_graphics::window_content_origin(win_x, win_y, 1);
                    
                    // Try to use captured Sixel graphics payload from PTY
                    let mut emitted = false;
                    if let Some(payload) = &focused_window.graphics_payload {
                        // Check if this is actually a Sixel sequence
                        if payload.len() > 2 && payload[0] == 0x1b && payload[1] == b'P' {
                            let seq = crate::vt_graphics::emit_graphics_with_cup(col, row, payload);
                            let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                            let _ = std::io::stdout().flush();
                            emitted = true;
                        }
                    }
                    
                    // Fall back to minimal placeholder sequence if no captured Sixel graphics found
                    if !emitted {
                        let seq = crate::vt_graphics::sixel_place_rgb_at(col, row);
                        let _ = std::io::Write::write_all(&mut std::io::stdout(), &seq);
                        let _ = std::io::stdout().flush();
                    }
                }
            }
        }
        Ok(())
    }

        fn send_resize(&self, term_cols: u16, term_rows: u16) -> Result<()> {
        let (cols, rows) = if self.focus_mode {
            // In focus mode, ignore hints and dock
            let content_height = term_rows.saturating_sub(1).max(1); // just status bar
            (term_cols.max(2), content_height.max(2))
        } else {
            crate::wm::content_size_for_chrome(term_cols, term_rows, self.hints_enabled, &self.hints_position)
        };
        let msg = ClientMessage::Resize { cols, rows };
        let mut json = serde_json::to_string(&msg)?;
        json.push('\n');
        self.tx.send(json.into_bytes())?;
        Ok(())
    }

    async fn handle_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::{KeyCode, KeyEventKind};

        // Ignore key release/repeat so characters are not doubled or dropped.
        if key.kind != KeyEventKind::Press {
            return Ok(());
        }

        if self.prefix_active {
            return self.handle_prefix_key(key).await;
        }

        match self.mode {
            AppMode::Launcher => self.handle_launcher_key(key).await?,
            AppMode::ConfirmExit => self.handle_exit_key(key).await?,
            AppMode::Prefix => self.handle_prefix_key(key).await?,
            AppMode::Switcher => self.handle_switcher_key(key).await?,
            AppMode::Runner => self.handle_runner_key(key).await?,
            AppMode::SystemInfo => {
                use crossterm::event::KeyCode;
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') if self.rebuild_priv_pending => {
                        self.confirm_privileged_rebuild();
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') if self.rebuild_priv_pending => {
                        if let Ok(mut n) = self.notification.lock() {
                            *n = Some(crate::ui::Notification::new("Cancelled".to_string()));
                        }
                        self.rebuild_priv_pending = false;
                    }
                    KeyCode::Esc => {
                        if self.rebuild_priv_pending {
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new("Cancelled".to_string()));
                            }
                            self.rebuild_priv_pending = false;
                        } else {
                            self.mode = AppMode::Normal;
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.system_info_selected = self.system_info_selected.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        let gens = crate::sys::list_nixos_generations(10);
                        self.system_info_selected = (self.system_info_selected + 1).min(gens.len().saturating_sub(1));
                    }
                    KeyCode::Char('c') | KeyCode::Enter => {
                        // Copy rebuild command to clipboard via OSC 52
                        let rebuild_cmd = crate::sys::get_rebuild_command();
                        let osc52_seq = crate::sys::generate_osc52_copy_sequence(&rebuild_cmd);

                        // Send OSC 52 sequence to stdout so it gets captured by the terminal
                        use std::io::Write;
                        let _ = std::io::stdout().write_all(osc52_seq.as_bytes());
                        let _ = std::io::stdout().flush();

                        // Show notification
                        if let Ok(mut n) = self.notification.lock() {
                            *n = Some(crate::ui::Notification::new(format!("Copied to clipboard: {}", rebuild_cmd)));
                        }
                        if let Ok(mut log) = self.notification_log.lock() {
                            log.push(format!("Copied rebuild command: {}", rebuild_cmd));
                        }
                    }
                    KeyCode::Char('P') | KeyCode::Char('p') => {
                        let config = crate::config::Config::load().ok();
                        let rebuild_enabled = config.as_ref().map(|c| c.rebuild_privileged).unwrap_or(false);

                        if !rebuild_enabled {
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new("Privileged rebuild disabled (config)".to_string()));
                            }
                        } else if !crate::sys::can_privileged_rebuild() {
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new("pkexec not available".to_string()));
                            }
                        } else {
                            self.rebuild_priv_pending = true;
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new("Privileged rebuild? y/n".to_string()));
                            }
                        }
                    }
                    _ => {}
                }
            }
            AppMode::Tray => {
                use crossterm::event::KeyCode;
                if key.code == KeyCode::Esc {
                    self.mode = AppMode::Normal;
                }
            }
            AppMode::ClipboardHistory => {
                use crossterm::event::KeyCode;
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.mode = AppMode::Normal;
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.clipboard_selected = self.clipboard_selected.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        let hist = self.clipboard_history.lock().unwrap();
                        self.clipboard_selected = (self.clipboard_selected + 1).min(hist.len().saturating_sub(1));
                    }
                    KeyCode::Enter => {
                        if let Ok(hist) = self.clipboard_history.lock() {
                            if let Some(text) = hist.get(self.clipboard_selected).cloned() {
                                let msg = ClientMessage::Paste { text };
                                let mut json = serde_json::to_string(&msg)?;
                                json.push('\n');
                                self.tx.send(json.into_bytes())?;
                            }
                        }
                        self.mode = AppMode::Normal;
                    }
                    _ => {}
                }
            }
            AppMode::NotificationCenter => {
                use crossterm::event::KeyCode;
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.mode = AppMode::Normal;
                    }
                    _ => {}
                }
            }
            AppMode::CopyMode => self.handle_copy_mode_key(key).await?,
            AppMode::Rename => self.handle_rename_key(key).await?,
            AppMode::LayoutSelection => self.handle_layout_selection_key(key).await?,
            AppMode::Normal => {
                if self.rebuild_priv_pending {
                    match key.code {
                        KeyCode::Char('y') | KeyCode::Char('Y') => {
                            self.confirm_privileged_rebuild();
                            return Ok(());
                        }
                        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new("Cancelled".to_string()));
                            }
                            self.rebuild_priv_pending = false;
                            return Ok(());
                        }
                        _ => return Ok(()),
                    }
                }

                if key.code == KeyCode::Tab && key.modifiers.contains(crossterm::event::KeyModifiers::ALT) {
                    self.mode = AppMode::Switcher;
                    self.switcher_filter.clear();
                    // Select the currently focused window in the flat overview list.
                    let state = self.state.lock().unwrap();
                    let mut selected = 0usize;
                    let mut i = 0usize;
                    for (ws_idx, ws) in state.workspaces.iter().enumerate() {
                        for window in &ws.windows {
                            if ws_idx == state.active_workspace && window.focused {
                                selected = i;
                            }
                            i += 1;
                        }
                    }
                    drop(state);
                    self.switcher_selected = selected;
                    return Ok(());
                }

                if key.code == KeyCode::Char(' ') && key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) {
                    self.prefix_active = true;
                    return Ok(());
                }

                if key.code == KeyCode::Char('/') {
                    self.mode = AppMode::Launcher;
                    self.launcher_input.clear();
                    self.launcher_selected = 0;
                    self.launcher_matches = self.all_apps.clone();
                    return Ok(());
                }

                if key.code == KeyCode::Char('c') && key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) {
                    self.mode = AppMode::ConfirmExit;
                    return Ok(());
                }

                if key.code == KeyCode::Char('d') && key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) {
                    return self.detach_now().await;
                }

                // Theme: Ctrl+t only (bare t must reach the shell for typing).
                if key.code == KeyCode::Char('t')
                    && key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL)
                {
                    let msg = ClientMessage::Key(SerializedKeyEvent {
                        key_code: "t".to_string(),
                        modifiers: crossterm::event::KeyModifiers::CONTROL.bits(),
                        kind: "Press".to_string(),
                    });
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                    return Ok(());
                }

                // Split resize: Alt+Right and Alt+Left
                if key.code == KeyCode::Right && key.modifiers.contains(crossterm::event::KeyModifiers::ALT) {
                    let msg = ClientMessage::GrowSplit;
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                    return Ok(());
                }

                if key.code == KeyCode::Left && key.modifiers.contains(crossterm::event::KeyModifiers::ALT) {
                    let msg = ClientMessage::ShrinkSplit;
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                    return Ok(());
                }

                // Dock icon launches: keys 1-4 when dock_icons enabled
                if self.dock_icons {
                    if let KeyCode::Char(c @ '1'..='4') = key.code {
                        let commands = ["sh", "htop", "top", "bash"];
                        let idx = (c as usize) - ('1' as usize);
                        if idx < commands.len() {
                            let command = commands[idx].to_string();
                            let config = crate::config::Config::load().unwrap_or_default();
                            let matched_rule = crate::config::match_rule(&config.rules, &command, &command);
                            let (workspace, title) = matched_rule
                                .map(|rule| (rule.workspace, rule.title.clone()))
                                .unwrap_or((None, None));

                            let msg = ClientMessage::Launch {
                                command,
                                args: vec![],
                                workspace,
                                title,
                            };
                            let mut json = serde_json::to_string(&msg)?;
                            json.push('\n');
                            self.tx.send(json.into_bytes())?;
                            return Ok(());
                        }
                    }
                }

                self.send_key_to_daemon(key).await?;
            }
        }

        Ok(())
    }

    async fn confirm_launcher_selection(&mut self) -> Result<()> {
        if let Some(app) = self.launcher_matches.get(self.launcher_selected) {
            if app.kind == crate::config::AppKind::Gui {
                let (msg, pid) = match crate::apps::gui_launch::spawn_gui(&app.command, &app.args)
                {
                    Ok((msg, pid)) => (msg, pid),
                    Err(msg) => (msg, None),
                };
                if let Some(pid) = pid {
                    let ipc = ClientMessage::SpawnGuiPlaceholder {
                        title: app.name.clone(),
                        pid,
                        workspace: None,
                    };
                    let mut json = serde_json::to_string(&ipc)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                }
                if let Ok(mut n) = self.notification.lock() {
                    *n = Some(crate::ui::Notification::new(msg.clone()));
                }
                if let Ok(mut log) = self.notification_log.lock() {
                    log.insert(0, msg);
                    log.truncate(30);
                }
            } else {
                let config = crate::config::Config::load().unwrap_or_default();
                let matched_rule =
                    crate::config::match_rule(&config.rules, &app.name, &app.command);

                let (workspace, title) = matched_rule
                    .map(|rule| (rule.workspace, rule.title.clone()))
                    .unwrap_or((None, None));

                let msg = ClientMessage::Launch {
                    command: app.command.clone(),
                    args: app.args.clone(),
                    workspace,
                    title,
                };
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
            }
        }
        self.mode = AppMode::Normal;
        self.launcher_input.clear();
        self.launcher_selected = 0;
        Ok(())
    }

    async fn handle_launcher_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.launcher_input.clear();
                self.launcher_selected = 0;
            }
            KeyCode::Enter => {
                self.confirm_launcher_selection().await?;
            }
            KeyCode::Up => {
                if self.launcher_selected > 0 {
                    self.launcher_selected -= 1;
                }
            }
            KeyCode::Down => {
                if self.launcher_selected < self.launcher_matches.len().saturating_sub(1) {
                    self.launcher_selected += 1;
                }
            }
            KeyCode::Backspace => {
                self.launcher_input.pop();
                self.update_launcher_matches();
                self.launcher_selected = 0;
            }
            KeyCode::Char(c) => {
                self.launcher_input.push(c);
                self.update_launcher_matches();
                self.launcher_selected = 0;
            }
            _ => {}
        }

        Ok(())
    }

    async fn handle_exit_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Char('y') => {
                let msg = ClientMessage::Shutdown;
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.running = false;
            }
            KeyCode::Char('n') | KeyCode::Esc => {
                self.mode = AppMode::Normal;
            }
            _ => {}
        }

        Ok(())
    }

    async fn handle_prefix_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Char('c') | KeyCode::Enter => {
                let command = std::env::var("SHELL").unwrap_or_else(|_| "bash".to_string());
                let config = crate::config::Config::load().unwrap_or_default();
                let matched_rule = crate::config::match_rule(&config.rules, &command, &command);
                let (workspace, title) = matched_rule
                    .map(|rule| (rule.workspace, rule.title.clone()))
                    .unwrap_or((None, None));

                let msg = ClientMessage::Launch {
                    command,
                    args: vec![],
                    workspace,
                    title,
                };
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('x') => {
                let msg = ClientMessage::Key(SerializedKeyEvent {
                    key_code: "w".to_string(),
                    modifiers: crossterm::event::KeyModifiers::CONTROL.bits(),
                    kind: "Press".to_string(),
                });
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char(c @ '1'..='4') => {
                // Daemon expects Ctrl+1..4 with key_code equal to the digit.
                let ws_idx = (c as u8 - b'1') as usize;
                if let Ok(mut s) = self.state.lock() {
                    s.active_workspace = ws_idx;
                }
                let msg = ClientMessage::Key(SerializedKeyEvent {
                    key_code: c.to_string(),
                    modifiers: crossterm::event::KeyModifiers::CONTROL.bits(),
                    kind: "Press".to_string(),
                });
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('d') => {
                self.prefix_active = false;
                self.mode = AppMode::Normal;
                return self.detach_now().await;
            }
            KeyCode::Char(' ') | KeyCode::Char('/') => {
                self.mode = AppMode::Launcher;
                self.launcher_input.clear();
                self.launcher_selected = 0;
                self.launcher_matches = self.all_apps.clone();
                self.prefix_active = false;
            }
            KeyCode::Char('l') => {
                let msg = ClientMessage::Key(SerializedKeyEvent {
                    key_code: "m".to_string(),
                    modifiers: crossterm::event::KeyModifiers::ALT.bits(),
                    kind: "Press".to_string(),
                });
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('t') => {
                let msg = ClientMessage::Key(SerializedKeyEvent {
                    key_code: "t".to_string(),
                    modifiers: crossterm::event::KeyModifiers::CONTROL.bits(),
                    kind: "Press".to_string(),
                });
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('s') => {
                let msg = ClientMessage::ToggleScratch;
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('v') => {
                self.clipboard_selected = 0;
                self.mode = AppMode::ClipboardHistory;
                self.prefix_active = false;
            }
            KeyCode::Char('[') => {
                self.enter_copy_mode();
                self.prefix_active = false;
            }
            KeyCode::Char('n') => {
                self.mode = AppMode::NotificationCenter;
                self.prefix_active = false;
            }
            KeyCode::Char('r') => {
                self.reload_config().ok();
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('b') => {
                let msg = ClientMessage::ToggleBroadcast;
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char(',') => {
                let state = self.state.lock().unwrap();
                let focused_title = if let Some(scratch) = state.scratch.as_ref() {
                    if scratch.focused {
                        Some(scratch.title.clone())
                    } else {
                        state
                            .workspaces
                            .get(state.active_workspace)
                            .and_then(|ws| {
                                ws.windows
                                    .iter()
                                    .find(|w| w.focused)
                                    .map(|w| w.title.clone())
                            })
                    }
                } else {
                    state
                        .workspaces
                        .get(state.active_workspace)
                        .and_then(|ws| {
                            ws.windows
                                .iter()
                                .find(|w| w.focused)
                                .map(|w| w.title.clone())
                        })
                };
                drop(state);

                self.rename_input = focused_title.unwrap_or_default();
                self.mode = AppMode::Rename;
                self.prefix_active = false;
            }
            KeyCode::Char('f') => {
                let state = self.state.lock().unwrap();
                let focused_id = if let Some(scratch) = state.scratch.as_ref() {
                    if scratch.focused {
                        Some(scratch.id.clone())
                    } else {
                        state
                            .workspaces
                            .get(state.active_workspace)
                            .and_then(|ws| {
                                ws.windows
                                    .iter()
                                    .find(|w| w.focused)
                                    .map(|w| w.id.clone())
                            })
                    }
                } else {
                    state
                        .workspaces
                        .get(state.active_workspace)
                        .and_then(|ws| {
                            ws.windows
                                .iter()
                                .find(|w| w.focused)
                                .map(|w| w.id.clone())
                        })
                };
                drop(state);

                if let Some(window_id) = focused_id {
                    let msg = ClientMessage::ToggleFloat { window_id };
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                }
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('L') => {
                self.layout_input.clear();
                self.mode = AppMode::LayoutSelection;
                self.prefix_active = false;
            }
            KeyCode::Char(';') => {
                self.runner_filter.clear();
                self.runner_selected = 0;
                self.mode = AppMode::Runner;
                self.prefix_active = false;
            }
            KeyCode::Char('h') => {
                self.hints_enabled = !self.hints_enabled;
                // Save to config
                let config = crate::config::Config {
                    hints: self.hints_enabled,
                    ..crate::config::Config::load().unwrap_or_default()
                };
                let _ = config.save();
                // Send resize to daemon so PTYs match new chrome
                if let Ok((cols, rows)) = crossterm::terminal::size() {
                    let _ = self.send_resize(cols, rows);
                }
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('z') => {
                self.focus_mode = !self.focus_mode;
                // Send resize to daemon so PTYs match new chrome
                if let Ok((cols, rows)) = crossterm::terminal::size() {
                    let _ = self.send_resize(cols, rows);
                }
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('>') => {
                let msg = ClientMessage::GrowSplit;
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('<') => {
                let msg = ClientMessage::ShrinkSplit;
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            KeyCode::Char('?') => {
                // Stay in prefix mode so the cheatsheet overlay remains visible.
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
            _ => {
                self.prefix_active = false;
                self.mode = AppMode::Normal;
            }
        }

        Ok(())
    }

    fn enter_copy_mode(&mut self) {
        let state = self.state.lock().unwrap();
        let window = if let Some(scratch) = state.scratch.as_ref() {
            if scratch.focused {
                Some(scratch.clone())
            } else {
                None
            }
        } else {
            None
        };
        let window = window.or_else(|| {
            state
                .workspaces
                .get(state.active_workspace)
                .and_then(|ws| {
                    ws.windows
                        .iter()
                        .find(|w| w.focused)
                        .or_else(|| ws.windows.first())
                        .cloned()
                })
        });
        drop(state);

        self.copy_lines = window
            .as_ref()
            .map(crate::copy_mode::snapshot_window_lines)
            .unwrap_or_default();
        self.copy_cursor = (0, 0);
        self.copy_anchor = None;
        self.copy_selecting = false;
        self.copy_searching = false;
        self.copy_search.clear();

        // Request scrollback history (clear any stale reply first)
        if let Ok(mut sb) = self.scrollback.lock() {
            *sb = None;
        }
        let msg = ClientMessage::GetScrollback;
        if let Ok(mut json) = serde_json::to_string(&msg) {
            json.push('\n');
            let _ = self.tx.send(json.into_bytes());
        }
        self.copy_pending_scrollback = true;

        self.mode = AppMode::CopyMode;
    }

    async fn handle_copy_mode_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;
        use crate::copy_mode::{clamp_cursor, yank_selection, find_match};

        if self.copy_searching {
            match key.code {
                KeyCode::Esc => {
                    self.copy_searching = false;
                }
                KeyCode::Enter => {
                    if !self.copy_search.is_empty() {
                        if let Some(pos) =
                            find_match(&self.copy_lines, &self.copy_search, self.copy_cursor, true)
                        {
                            self.copy_cursor = pos;
                        }
                    }
                    self.copy_searching = false;
                }
                KeyCode::Char('n') => {
                    if !self.copy_search.is_empty() {
                        let (r, c) = self.copy_cursor;
                        let start = (r, c.saturating_add(1));
                        if let Some(pos) = find_match(&self.copy_lines, &self.copy_search, start, true)
                        {
                            self.copy_cursor = pos;
                        }
                    }
                }
                KeyCode::Char('N') => {
                    if !self.copy_search.is_empty() {
                        if let Some(pos) =
                            find_match(&self.copy_lines, &self.copy_search, self.copy_cursor, false)
                        {
                            self.copy_cursor = pos;
                        }
                    }
                }
                KeyCode::Backspace => {
                    self.copy_search.pop();
                }
                KeyCode::Char(c) => {
                    self.copy_search.push(c);
                }
                _ => {}
            }
            return Ok(());
        }

        match key.code {
            KeyCode::Char('/') => {
                self.copy_searching = true;
                self.copy_search.clear();
            }
            KeyCode::Char('n') => {
                if !self.copy_search.is_empty() {
                    let (r, c) = self.copy_cursor;
                    let search_start = (r, c.saturating_add(1));
                    if let Some(pos) = find_match(&self.copy_lines, &self.copy_search, search_start, true) {
                        self.copy_cursor = pos;
                    }
                }
            }
            KeyCode::Char('N') => {
                if !self.copy_search.is_empty() {
                    if let Some(pos) = find_match(&self.copy_lines, &self.copy_search, self.copy_cursor, false) {
                        self.copy_cursor = pos;
                    }
                }
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = AppMode::Normal;
                self.copy_selecting = false;
                self.copy_anchor = None;
            }
            KeyCode::Left | KeyCode::Char('h') => {
                let (r, c) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r, c.saturating_sub(1));
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let (r, c) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r, c + 1);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                let (r, c) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r.saturating_sub(1), c);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let (r, c) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r + 1, c);
            }
            KeyCode::Char('0') => {
                let (r, _) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r, 0);
            }
            KeyCode::Char('$') => {
                let (r, _) = self.copy_cursor;
                let col = self
                    .copy_lines
                    .get(r)
                    .map(|l| l.chars().count().saturating_sub(1))
                    .unwrap_or(0);
                self.copy_cursor = clamp_cursor(&self.copy_lines, r, col);
            }
            KeyCode::Char(' ') | KeyCode::Char('v') => {
                if self.copy_selecting {
                    self.copy_selecting = false;
                    self.copy_anchor = None;
                } else {
                    self.copy_selecting = true;
                    self.copy_anchor = Some(self.copy_cursor);
                }
            }
            KeyCode::Char('y') | KeyCode::Enter => {
                let text = if self.copy_selecting {
                    let anchor = self.copy_anchor.unwrap_or(self.copy_cursor);
                    yank_selection(&self.copy_lines, anchor, self.copy_cursor)
                } else {
                    yank_selection(&self.copy_lines, self.copy_cursor, self.copy_cursor)
                };
                if !text.is_empty() {
                    let n = text.chars().count();
                    if let Ok(mut hist) = self.clipboard_history.lock() {
                        crate::clipboard_history::push_clipboard_history(&mut hist, text.clone());
                    }
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
                    let seq = format!("\x1b]52;c;{}\x07", b64);
                    let _ = write!(std::io::stdout(), "{}", seq);
                    let _ = std::io::stdout().flush();
                    let msg = format!("Yanked {} chars", n);
                    if let Ok(mut ntf) = self.notification.lock() {
                        *ntf = Some(crate::ui::Notification::new(msg.clone()));
                    }
                    if let Ok(mut log) = self.notification_log.lock() {
                        log.insert(0, msg);
                        log.truncate(30);
                    }
                }
                self.mode = AppMode::Normal;
                self.copy_selecting = false;
                self.copy_anchor = None;
            }
            KeyCode::Char('Y') => {
                let (row, _) = self.copy_cursor;
                let text = crate::copy_mode::yank_line(&self.copy_lines, row);
                if !text.is_empty() {
                    if let Ok(mut hist) = self.clipboard_history.lock() {
                        crate::clipboard_history::push_clipboard_history(&mut hist, text.clone());
                    }
                    use base64::Engine;
                    let b64 = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
                    let seq = format!("\x1b]52;c;{}\x07", b64);
                    let _ = write!(std::io::stdout(), "{}", seq);
                    let _ = std::io::stdout().flush();
                    let msg = "Yanked line".to_string();
                    if let Ok(mut ntf) = self.notification.lock() {
                        *ntf = Some(crate::ui::Notification::new(msg.clone()));
                    }
                    if let Ok(mut log) = self.notification_log.lock() {
                        log.insert(0, msg);
                        log.truncate(30);
                    }
                }
                self.mode = AppMode::Normal;
                self.copy_selecting = false;
                self.copy_anchor = None;
            }
            KeyCode::PageUp => {
                let (r, c) = self.copy_cursor;
                let visible_rows = 10;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r.saturating_sub(visible_rows), c);
            }
            KeyCode::PageDown => {
                let (r, c) = self.copy_cursor;
                let visible_rows = 10;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r + visible_rows, c);
            }
            KeyCode::Char('u') if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) => {
                let (r, c) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r.saturating_sub(10), c);
            }
            KeyCode::Char('d') if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) => {
                let (r, c) = self.copy_cursor;
                self.copy_cursor = clamp_cursor(&self.copy_lines, r + 10, c);
            }
            KeyCode::Char('g') => {
                self.copy_cursor = clamp_cursor(&self.copy_lines, 0, 0);
            }
            KeyCode::Char('G') => {
                let last_row = self.copy_lines.len().saturating_sub(1);
                self.copy_cursor = clamp_cursor(&self.copy_lines, last_row, 0);
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_rename_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.rename_input.clear();
            }
            KeyCode::Enter => {
                if !self.rename_input.is_empty() {
                    let msg = ClientMessage::SetWindowTitle {
                        title: self.rename_input.clone(),
                    };
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                }
                self.mode = AppMode::Normal;
                self.rename_input.clear();
            }
            KeyCode::Backspace => {
                self.rename_input.pop();
            }
            KeyCode::Char(c) => {
                self.rename_input.push(c);
            }
            _ => {}
        }

        Ok(())
    }

    async fn handle_layout_selection_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Esc => {
                self.mode = AppMode::Normal;
                self.layout_input.clear();
            }
            KeyCode::Enter => {
                if !self.layout_input.is_empty() {
                    let msg = ClientMessage::ApplyLayout {
                        name: self.layout_input.clone(),
                        workspace: None,
                    };
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                }
                self.mode = AppMode::Normal;
                self.layout_input.clear();
            }
            KeyCode::Backspace => {
                self.layout_input.pop();
            }
            KeyCode::Char(c) => {
                self.layout_input.push(c);
            }
            _ => {}
        }

        Ok(())
    }

    async fn handle_switcher_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        let state = self.state.lock().unwrap();
        let mut entries: Vec<(usize, usize)> = Vec::new();
        for (ws_idx, ws) in state.workspaces.iter().enumerate() {
            for (win_idx, _) in ws.windows.iter().enumerate() {
                entries.push((ws_idx, win_idx));
            }
        }
        drop(state);

        // Calculate filtered indices
        let filter_lower = self.switcher_filter.to_lowercase();
        let filtered_indices: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter_map(|(idx, (ws_idx, win_idx))| {
                let state = self.state.lock().unwrap();
                if let Some(ws) = state.workspaces.get(*ws_idx) {
                    if let Some(window) = ws.windows.get(*win_idx) {
                        if filter_lower.is_empty() || window.title.to_lowercase().contains(&filter_lower) {
                            return Some(idx);
                        }
                    }
                }
                None
            })
            .collect();

        match key.code {
            KeyCode::Tab | KeyCode::Down => {
                if !filtered_indices.is_empty() {
                    if self.switcher_selected >= filtered_indices.len() {
                        self.switcher_selected = 0;
                    } else {
                        self.switcher_selected = (self.switcher_selected + 1) % filtered_indices.len();
                    }
                }
            }
            KeyCode::BackTab | KeyCode::Up => {
                if !filtered_indices.is_empty() {
                    if self.switcher_selected >= filtered_indices.len() {
                        self.switcher_selected = filtered_indices.len() - 1;
                    } else {
                        self.switcher_selected = if self.switcher_selected == 0 {
                            filtered_indices.len() - 1
                        } else {
                            self.switcher_selected - 1
                        };
                    }
                }
            }
            KeyCode::Char('j') => {
                if !filtered_indices.is_empty() {
                    if self.switcher_selected >= filtered_indices.len() {
                        self.switcher_selected = 0;
                    } else {
                        self.switcher_selected = (self.switcher_selected + 1) % filtered_indices.len();
                    }
                }
            }
            KeyCode::Char('k') => {
                if !filtered_indices.is_empty() {
                    if self.switcher_selected >= filtered_indices.len() {
                        self.switcher_selected = filtered_indices.len() - 1;
                    } else {
                        self.switcher_selected = if self.switcher_selected == 0 {
                            filtered_indices.len() - 1
                        } else {
                            self.switcher_selected - 1
                        };
                    }
                }
            }
            KeyCode::Enter => {
                if self.switcher_selected < filtered_indices.len() {
                    let entry_idx = filtered_indices[self.switcher_selected];
                    if let Some((workspace_idx, window_idx)) = entries.get(entry_idx) {
                        if let Ok(mut s) = self.state.lock() {
                            s.active_workspace = *workspace_idx;
                        }
                        let msg = ClientMessage::FocusWindow {
                            workspace_idx: *workspace_idx,
                            window_idx: *window_idx,
                        };
                        let mut json = serde_json::to_string(&msg)?;
                        json.push('\n');
                        self.tx.send(json.into_bytes())?;
                    }
                }
                self.mode = AppMode::Normal;
                self.switcher_filter.clear();
                self.switcher_selected = 0;
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = AppMode::Normal;
                self.switcher_filter.clear();
                self.switcher_selected = 0;
            }
            KeyCode::Backspace => {
                self.switcher_filter.pop();
                self.switcher_selected = 0;
            }
            KeyCode::Char('x') | KeyCode::Char('d') => {
                if self.switcher_selected < filtered_indices.len() {
                    let entry_idx = filtered_indices[self.switcher_selected];
                    if let Some((workspace_idx, window_idx)) = entries.get(entry_idx) {
                        // Focus the window first
                        let focus_msg = ClientMessage::FocusWindow {
                            workspace_idx: *workspace_idx,
                            window_idx: *window_idx,
                        };
                        let mut json = serde_json::to_string(&focus_msg)?;
                        json.push('\n');
                        self.tx.send(json.into_bytes())?;

                        // Then send Ctrl+W to close it
                        let close_msg = ClientMessage::Key(SerializedKeyEvent {
                            key_code: "w".to_string(),
                            modifiers: crossterm::event::KeyModifiers::CONTROL.bits(),
                            kind: "Press".to_string(),
                        });
                        let mut json = serde_json::to_string(&close_msg)?;
                        json.push('\n');
                        self.tx.send(json.into_bytes())?;

                        // Clear filter to refresh the list
                        self.switcher_filter.clear();
                        self.switcher_selected = 0;
                    }
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL | crossterm::event::KeyModifiers::ALT) => {
                self.switcher_filter.push(c);
                self.switcher_selected = 0;
            }
            _ => {}
        }

        Ok(())
    }

    async fn handle_runner_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        // Calculate filtered indices
        let filter_lower = self.runner_filter.to_lowercase();
        let filtered_indices: Vec<usize> = self
            .runner_actions
            .iter()
            .enumerate()
            .filter_map(|(idx, action)| {
                let action_lower = action.name.to_lowercase();
                if filter_lower.is_empty()
                    || filter_lower.starts_with(&action_lower)
                    || action_lower.starts_with(&filter_lower) {
                    Some(idx)
                } else {
                    None
                }
            })
            .collect();

        match key.code {
            KeyCode::Tab | KeyCode::Down => {
                if !filtered_indices.is_empty() {
                    if self.runner_selected >= filtered_indices.len() {
                        self.runner_selected = 0;
                    } else {
                        self.runner_selected = (self.runner_selected + 1) % filtered_indices.len();
                    }
                }
            }
            KeyCode::BackTab | KeyCode::Up => {
                if !filtered_indices.is_empty() {
                    if self.runner_selected >= filtered_indices.len() {
                        self.runner_selected = filtered_indices.len() - 1;
                    } else {
                        self.runner_selected = if self.runner_selected == 0 {
                            filtered_indices.len() - 1
                        } else {
                            self.runner_selected - 1
                        };
                    }
                }
            }
            KeyCode::Enter => {
                if self.runner_selected < filtered_indices.len() {
                    let action_idx = filtered_indices[self.runner_selected];
                    if action_idx < self.runner_actions.len() {
                        let action_name = self.runner_actions[action_idx].name.clone();
                        let filter = self.runner_filter.clone();
                        self.execute_runner_action(&action_name, &filter).await?;
                    }
                }
                self.mode = AppMode::Normal;
                self.runner_filter.clear();
                self.runner_selected = 0;
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = AppMode::Normal;
                self.runner_filter.clear();
                self.runner_selected = 0;
            }
            KeyCode::Backspace => {
                self.runner_filter.pop();
                self.runner_selected = 0;
            }
            KeyCode::Char(c) if !key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL | crossterm::event::KeyModifiers::ALT) => {
                self.runner_filter.push(c);
                self.runner_selected = 0;
            }
            _ => {}
        }

        Ok(())
    }

    async fn execute_runner_action(&mut self, action: &str, param: &str) -> Result<()> {
        match action {
            "calc" => {
                // Strip leading "calc" from param and trim
                let expr = if param.to_lowercase().starts_with("calc") {
                    param[4..].trim()
                } else {
                    param.trim()
                };

                if expr.is_empty() {
                    if let Ok(mut n) = self.notification.lock() {
                        *n = Some(crate::ui::Notification::new("Usage: calc <expr>".to_string()));
                    }
                } else {
                    match crate::runner::evaluate_expr(expr) {
                        Ok(result) => {
                            let result_str = if result.fract() == 0.0 {
                                format!("{}", result as i64)
                            } else {
                                format!("{}", result)
                            };
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new(format!("= {}", result_str)));
                            }
                        }
                        Err(e) => {
                            if let Ok(mut n) = self.notification.lock() {
                                *n = Some(crate::ui::Notification::new(format!("Error: {}", e)));
                            }
                        }
                    }
                }
            }
            "generations" => {
                let gens = crate::sys::list_nixos_generations(5);
                let gen_text = if gens.is_empty() {
                    "No generations found".to_string()
                } else {
                    gens.iter().map(|g| g.to_string()).collect::<Vec<_>>().join(" | ")
                };
                if let Ok(mut n) = self.notification.lock() {
                    *n = Some(crate::ui::Notification::new(format!("Generations: {}", gen_text)));
                }
            }
            "rebuild" => {
                let rebuild_cmd = crate::sys::get_rebuild_command();
                let osc52_seq = crate::sys::generate_osc52_copy_sequence(&rebuild_cmd);
                let _ = std::io::stdout().write_all(osc52_seq.as_bytes());
                let _ = std::io::stdout().flush();
                if let Ok(mut n) = self.notification.lock() {
                    *n = Some(crate::ui::Notification::new(format!("Copied: {}", rebuild_cmd)));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn update_launcher_matches(&mut self) {
        let input_lower = self.launcher_input.to_lowercase();
        self.launcher_matches = self
            .all_apps
            .iter()
            .filter(|app| app.name.to_lowercase().contains(&input_lower))
            .cloned()
            .collect();
    }

    fn reload_config(&mut self) -> Result<()> {
        let config = crate::config::Config::load().unwrap_or_default();
        self.all_apps = crate::config::Config::discover_apps().unwrap_or_default();
        self.hints_enabled = config.hints;
        self.hints_position = config.hints_position.clone();
        
        // If launcher is open, refresh matches
        if self.mode == crate::ui::AppMode::Launcher {
            let filter_lower = self.launcher_input.to_lowercase();
            self.launcher_matches = self.all_apps
                .iter()
                .filter(|app| {
                    filter_lower.is_empty() || app.name.to_lowercase().contains(&filter_lower)
                })
                .cloned()
                .collect();
            if self.launcher_selected >= self.launcher_matches.len() {
                self.launcher_selected = self.launcher_matches.len().saturating_sub(1);
            }
        }
        
        // Send SetTheme message
        let theme_str = match config.theme {
            crate::theme::ThemeMode::Night => "night",
            crate::theme::ThemeMode::Print => "print",
        }.to_string();
        let msg = crate::ipc::ClientMessage::SetTheme {
            theme: theme_str,
        };
        let mut json = serde_json::to_string(&msg)?;
        json.push('\n');
        self.tx.send(json.into_bytes())?;
        
        let msg = "Reloaded config".to_string();
        if let Ok(mut n) = self.notification.lock() {
            *n = Some(crate::ui::Notification::new(msg.clone()));
        }
        if let Ok(mut log) = self.notification_log.lock() {
            log.insert(0, msg);
            log.truncate(30);
        }

        Ok(())
    }

    async fn send_key_to_daemon(&self, key: crossterm::event::KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        let key_code = match key.code {
            KeyCode::Null => "Null".to_string(),
            KeyCode::Esc => "Esc".to_string(),
            KeyCode::Backspace => "Backspace".to_string(),
            KeyCode::Enter => "Enter".to_string(),
            KeyCode::Left => "Left".to_string(),
            KeyCode::Right => "Right".to_string(),
            KeyCode::Up => "Up".to_string(),
            KeyCode::Down => "Down".to_string(),
            KeyCode::Home => "Home".to_string(),
            KeyCode::End => "End".to_string(),
            KeyCode::PageUp => "PageUp".to_string(),
            KeyCode::PageDown => "PageDown".to_string(),
            KeyCode::Tab => "Tab".to_string(),
            KeyCode::Delete => "Delete".to_string(),
            KeyCode::Insert => "Insert".to_string(),
            KeyCode::F(n) => format!("F{}", n),
            KeyCode::Char(c) => c.to_string(),
            _ => "Other".to_string(),
        };

        let modifiers = key.modifiers.bits();
        let msg = ClientMessage::Key(SerializedKeyEvent {
            key_code,
            modifiers,
            kind: "Press".to_string(),
        });
        let mut json = serde_json::to_string(&msg)?;
        json.push('\n');
        self.tx.send(json.into_bytes())?;

        Ok(())
    }

    #[cfg(feature = "gpm")]
    async fn handle_gpm_click(&mut self, click: crate::input::GpmClick) -> Result<()> {
        let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
        if rows < 3 {
            return Ok(());
        }

        let (ws_y, ws_h, _) = crate::wm::workspace_chrome(cols, rows, self.hints_enabled, &self.hints_position);
        let chrome_bottom = rows.saturating_sub(ws_y + ws_h);

        let msg = ClientMessage::Mouse(SerializedMouseEvent {
            column: click.column,
            row: click.row,
            button: click.button,
            kind: click.kind.to_string(),
            cols,
            rows,
            chrome_top: ws_y,
            chrome_bottom,
        });
        let mut json = serde_json::to_string(&msg)?;
        json.push('\n');
        self.tx.send(json.into_bytes())?;
        Ok(())
    }

    async fn handle_mouse(&mut self, mouse: crossterm::event::MouseEvent) -> Result<()> {
        let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
        if rows < 3 {
            return Ok(());
        }

        const TRAY_HIT_ZONE: u16 = 28;

        // Status bar (row 0) click to toggle SystemInfo or Tray
        if matches!(
            mouse.kind,
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
        ) && mouse.row == 0
        {
            let tray_zone_start = cols.saturating_sub(TRAY_HIT_ZONE);
            if mouse.column >= tray_zone_start {
                if self.mode == AppMode::Normal || self.mode == AppMode::Prefix {
                    self.mode = AppMode::Tray;
                } else if self.mode == AppMode::Tray {
                    self.mode = AppMode::Normal;
                } else if self.mode == AppMode::SystemInfo {
                    self.mode = AppMode::Tray;
                }
            } else {
                if self.mode == AppMode::Normal || self.mode == AppMode::Prefix {
                    self.system_info_selected = 0;
                    self.mode = AppMode::SystemInfo;
                } else if self.mode == AppMode::SystemInfo {
                    self.mode = AppMode::Normal;
                } else if self.mode == AppMode::Tray {
                    self.mode = AppMode::SystemInfo;
                    self.system_info_selected = 0;
                }
            }
            return Ok(());
        }

        // Chrome: dock workspace clicks (client knows layout).
        if matches!(
            mouse.kind,
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
        ) && mouse.row + 1 == rows
        {
            // Check for dock icon clicks first (if enabled)
            if self.dock_icons && mouse.column >= 17 {
                let icon_col = ((mouse.column - 17) / 7) as usize;
                if icon_col < 4 {
                    let commands = ["sh", "htop", "top", "bash"];
                    let command = commands[icon_col].to_string();
                    let config = crate::config::Config::load().unwrap_or_default();
                    let matched_rule = crate::config::match_rule(&config.rules, &command, &command);
                    let (workspace, title) = matched_rule
                        .map(|rule| (rule.workspace, rule.title.clone()))
                        .unwrap_or((None, None));

                    let msg = ClientMessage::Launch {
                        command,
                        args: vec![],
                        workspace,
                        title,
                    };
                    let mut json = serde_json::to_string(&msg)?;
                    json.push('\n');
                    self.tx.send(json.into_bytes())?;
                    return Ok(());
                }
            }

            // Dock draws four 3-column slots: `[1]` / ` 2 ` …
            let slot = (mouse.column / 3) as usize;
            if slot < 4 {
                if let Ok(mut s) = self.state.lock() {
                    s.active_workspace = slot;
                }
                let digit = (b'1' + slot as u8) as char;
                let msg = ClientMessage::Key(SerializedKeyEvent {
                    key_code: digit.to_string(),
                    modifiers: crossterm::event::KeyModifiers::CONTROL.bits(),
                    kind: "Press".to_string(),
                });
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
            }
            return Ok(());
        }

        // SystemInfo click outside panel to close
        if self.mode == AppMode::SystemInfo {
            if matches!(
                mouse.kind,
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
            ) {
                let panel = ui::system_info_panel_rect(Rect {
                    x: 0,
                    y: 0,
                    width: cols,
                    height: rows,
                });
                if mouse.column >= panel.x
                    && mouse.column < panel.x + panel.width
                    && mouse.row >= panel.y
                    && mouse.row < panel.y + panel.height
                {
                    // Click inside panel: no-op
                    return Ok(());
                } else {
                    // Click outside: close
                    self.mode = AppMode::Normal;
                    return Ok(());
                }
            }
            return Ok(());
        }

        // Tray click outside panel to close
        if self.mode == AppMode::Tray {
            if matches!(
                mouse.kind,
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
            ) {
                let panel = ui::tray_panel_rect(Rect {
                    x: 0,
                    y: 0,
                    width: cols,
                    height: rows,
                });
                if mouse.column >= panel.x
                    && mouse.column < panel.x + panel.width
                    && mouse.row >= panel.y
                    && mouse.row < panel.y + panel.height
                {
                    // Click inside panel: no-op
                    return Ok(());
                } else {
                    // Click outside: close
                    self.mode = AppMode::Normal;
                    return Ok(());
                }
            }
            return Ok(());
        }

        // ClipboardHistory click outside panel to close
        if self.mode == AppMode::ClipboardHistory {
            if matches!(
                mouse.kind,
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
            ) {
                let panel = ui::clipboard_history_panel_rect(Rect {
                    x: 0,
                    y: 0,
                    width: cols,
                    height: rows,
                });
                if mouse.column >= panel.x
                    && mouse.column < panel.x + panel.width
                    && mouse.row >= panel.y
                    && mouse.row < panel.y + panel.height
                {
                    // Click inside panel: no-op
                    return Ok(());
                } else {
                    // Click outside: close
                    self.mode = AppMode::Normal;
                    return Ok(());
                }
            }
            return Ok(());
        }

        // Switcher click outside panel to close, or click a row to focus
        if self.mode == AppMode::Switcher {
            if matches!(
                mouse.kind,
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
            ) {
                let panel = ui::switcher_panel_rect(Rect {
                    x: 0,
                    y: 0,
                    width: cols,
                    height: rows,
                });
                if mouse.column >= panel.x
                    && mouse.column < panel.x + panel.width
                    && mouse.row >= panel.y
                    && mouse.row < panel.y + panel.height
                {
                    // Click inside panel - calculate which row was clicked
                    let rel_row = (mouse.row - panel.y) as usize;
                    let header_rows = if self.switcher_filter.is_empty() { 0 } else { 2 };
                    let footer_rows = 2;
                    let content_rows = (panel.height as usize).saturating_sub(header_rows + footer_rows);
                    
                    if rel_row > header_rows && rel_row < header_rows + content_rows {
                        let list_row = rel_row - header_rows - 1;
                        
                        // Calculate filtered indices
                        let state = self.state.lock().unwrap();
                        let mut entries: Vec<(usize, usize)> = Vec::new();
                        for (ws_idx, ws) in state.workspaces.iter().enumerate() {
                            for (win_idx, _) in ws.windows.iter().enumerate() {
                                entries.push((ws_idx, win_idx));
                            }
                        }
                        drop(state);
                        
                        let filter_lower = self.switcher_filter.to_lowercase();
                        let filtered_indices: Vec<usize> = entries
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, (ws_idx, win_idx))| {
                                let state = self.state.lock().unwrap();
                                if let Some(ws) = state.workspaces.get(*ws_idx) {
                                    if let Some(window) = ws.windows.get(*win_idx) {
                                        if filter_lower.is_empty() || window.title.to_lowercase().contains(&filter_lower) {
                                            return Some(idx);
                                        }
                                    }
                                }
                                None
                            })
                            .collect();
                        
                        if list_row < filtered_indices.len() {
                            let entry_idx = filtered_indices[list_row];
                            if let Some((workspace_idx, window_idx)) = entries.get(entry_idx) {
                                if let Ok(mut s) = self.state.lock() {
                                    s.active_workspace = *workspace_idx;
                                }
                                let msg = ClientMessage::FocusWindow {
                                    workspace_idx: *workspace_idx,
                                    window_idx: *window_idx,
                                };
                                let mut json = serde_json::to_string(&msg)?;
                                json.push('\n');
                                self.tx.send(json.into_bytes())?;
                            }
                        }
                        self.mode = AppMode::Normal;
                        self.switcher_filter.clear();
                        self.switcher_selected = 0;
                    }
                    return Ok(());
                } else {
                    // Click outside: close
                    self.mode = AppMode::Normal;
                    self.switcher_filter.clear();
                    self.switcher_selected = 0;
                    return Ok(());
                }
            }
            return Ok(());
        }

        // NotificationCenter click outside panel to close
        if self.mode == AppMode::NotificationCenter {
            if matches!(
                mouse.kind,
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
            ) {
                let panel = ui::notification_center_panel_rect(Rect {
                    x: 0,
                    y: 0,
                    width: cols,
                    height: rows,
                });
                if mouse.column >= panel.x
                    && mouse.column < panel.x + panel.width
                    && mouse.row >= panel.y
                    && mouse.row < panel.y + panel.height
                {
                    // Click inside panel: no-op
                    return Ok(());
                } else {
                    // Click outside: close
                    self.mode = AppMode::Normal;
                    return Ok(());
                }
            }
            return Ok(());
        }

        // Launcher scroll / click while open.
        if self.mode == AppMode::Launcher {
            match mouse.kind {
                crossterm::event::MouseEventKind::ScrollUp => {
                    if self.launcher_selected > 0 {
                        self.launcher_selected -= 1;
                    }
                    return Ok(());
                }
                crossterm::event::MouseEventKind::ScrollDown => {
                    if self.launcher_selected + 1 < self.launcher_matches.len() {
                        self.launcher_selected += 1;
                    }
                    return Ok(());
                }
                crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                    self.confirm_launcher_selection().await?;
                    return Ok(());
                }
                _ => return Ok(()),
            }
        }

        // Middle-click paste into focused PTY.
        if matches!(mouse.kind, crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Middle)) {
            if rows >= 3 && mouse.row > 0 && mouse.row + 1 < rows && self.mode != AppMode::Launcher && self.mode != AppMode::Tray && self.mode != AppMode::ClipboardHistory {
                if let Ok(hist) = self.clipboard_history.lock() {
                    if let Some(text) = hist.first() {
                        if !text.is_empty() {
                            let msg = ClientMessage::Paste { text: text.clone() };
                            let mut json = serde_json::to_string(&msg)?;
                            json.push('\n');
                            self.tx.send(json.into_bytes())?;
                        }
                    }
                }
            }
            return Ok(());
        }

        // Don't forward workspace mouse to daemon while overlay modes are open
        if self.mode == AppMode::Tray
            || self.mode == AppMode::ClipboardHistory
            || self.mode == AppMode::CopyMode
            || self.mode == AppMode::Rename
            || self.mode == AppMode::LayoutSelection
        {
            return Ok(());
        }

        // Scratch float focus: click inside → FocusScratch; click tiles → FocusTiles.
        if matches!(
            mouse.kind,
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
        ) {
            let has_scratch = self
                .state
                .lock()
                .ok()
                .and_then(|s| s.scratch.as_ref().map(|_| true))
                .unwrap_or(false);
            if has_scratch && rows >= 3 && mouse.row > 0 && mouse.row + 1 < rows {
                let panel = ui::scratch_panel_rect(Rect {
                    x: 0,
                    y: 0,
                    width: cols,
                    height: rows,
                });
                let inside = mouse.column >= panel.x
                    && mouse.column < panel.x + panel.width
                    && mouse.row >= panel.y
                    && mouse.row < panel.y + panel.height;
                let msg = if inside {
                    ClientMessage::FocusScratch
                } else {
                    ClientMessage::FocusTiles
                };
                let mut json = serde_json::to_string(&msg)?;
                json.push('\n');
                self.tx.send(json.into_bytes())?;
                // Still forward the click so tile hit-testing / PTY mouse can run after focus.
            }
        }

        // Check for desktop icon clicks: only when active workspace has zero tiled windows
        if matches!(
            mouse.kind,
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left)
        ) && rows >= 3 && mouse.row > 0 && mouse.row + 1 < rows && !self.desktop_icons.is_empty()
        {
            let state = self.state.lock().unwrap();
            if let Some(workspace) = state.workspaces.get(state.active_workspace) {
                let tiled_count = workspace.windows.iter().filter(|w| !w.is_floating).count();
                if tiled_count == 0 {
                    let (ws_y, ws_h, _) = crate::wm::workspace_chrome(cols, rows, self.hints_enabled, &self.hints_position);
                    let workspace_area = Rect {
                        x: 0,
                        y: ws_y,
                        width: cols,
                        height: ws_h,
                    };

                    let cells = crate::desktop_icons::layout_icons(workspace_area, &self.desktop_icons);
                    if let Some(icon_idx) = crate::desktop_icons::hit_test(&cells, mouse.column, mouse.row) {
                        if icon_idx < self.desktop_icons.len() {
                            let icon = &self.desktop_icons[icon_idx];
                            let config = crate::config::Config::load().unwrap_or_default();
                            let matched_rule = crate::config::match_rule(&config.rules, &icon.name, &icon.command);
                            let (workspace, title) = matched_rule
                                .map(|rule| (rule.workspace, rule.title.clone()))
                                .unwrap_or((None, None));

                            let msg = ClientMessage::Launch {
                                command: icon.command.clone(),
                                args: vec![],
                                workspace,
                                title,
                            };
                            let mut json = serde_json::to_string(&msg)?;
                            json.push('\n');
                            self.tx.send(json.into_bytes())?;
                            return Ok(());
                        }
                    }
                }
            }
        }

        let (button, kind) = match mouse.kind {
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => (0, "Down"),
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Right) => (2, "Down"),
            crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Middle) => (1, "Down"),
            crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left) => (0, "Up"),
            crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Right) => (2, "Up"),
            crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Middle) => (1, "Up"),
            crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Left) => (0, "Drag"),
            crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Right) => (2, "Drag"),
            crossterm::event::MouseEventKind::Drag(crossterm::event::MouseButton::Middle) => (1, "Drag"),
            crossterm::event::MouseEventKind::ScrollUp => (4, "Scroll"),
            crossterm::event::MouseEventKind::ScrollDown => (3, "Scroll"),
            _ => return Ok(()),
        };

        // Include terminal size and chrome so the daemon can hit-test panes correctly.
        let (ws_y, ws_h, _) = crate::wm::workspace_chrome(cols, rows, self.hints_enabled, &self.hints_position);
        let chrome_bottom = rows.saturating_sub(ws_y + ws_h);
        let msg = ClientMessage::Mouse(SerializedMouseEvent {
            column: mouse.column,
            row: mouse.row,
            button,
            kind: kind.to_string(),
            cols,
            rows,
            chrome_top: ws_y,
            chrome_bottom,
        });
        let mut json = serde_json::to_string(&msg)?;
        json.push('\n');
        self.tx.send(json.into_bytes())?;
        Ok(())
    }

    fn draw(&self, f: &mut Frame) {
        let state = self.state.lock().unwrap();

        let size = f.area();

        if size.height < 3 {
            return;
        }

        let status_bar_area = Rect {
            x: 0,
            y: 0,
            width: size.width,
            height: 1,
        };

        let theme = match state.theme.as_str() {
            "print" => ThemeMode::Print,
            _ => ThemeMode::Night,
        };

        let status_mode = if self.prefix_active {
            AppMode::Prefix
        } else {
            self.mode
        };
        let session_name = crate::daemon::get_session_name();
        ui::draw_status_bar(f, status_bar_area, status_mode, theme, state.broadcast, &session_name);

        // Determine hints and workspace positioning
        let hints_height = if self.hints_enabled && !self.focus_mode { 1 } else { 0 };
        let dock_height = if self.focus_mode { 0 } else { 1 };
        let min_height_needed = 1 + dock_height + hints_height; // status + dock (optional) + hints (optional)

        if size.height < min_height_needed + 1 {
            // Not enough room for workspace
            return;
        }

        let (workspace_y, workspace_height, _) = if self.focus_mode {
            // In focus mode, skip dock and hints
            (1, size.height.saturating_sub(1).max(1), 1)
        } else {
            crate::wm::workspace_chrome(
                size.width,
                size.height,
                self.hints_enabled,
                &self.hints_position,
            )
        };

        // Draw hints if enabled (not in focus mode)
        if self.hints_enabled && !self.focus_mode {
            if self.hints_position == "top" {
                let hints_area = Rect {
                    x: 0,
                    y: 1,
                    width: size.width,
                    height: 1,
                };
                ui::draw_hints(f, hints_area, status_mode, theme, true);
            }
        }

        let workspace_area = Rect {
            x: 0,
            y: workspace_y,
            width: size.width,
            height: workspace_height,
        };

        // Draw wallpaper background
        let config = crate::config::Config::load().unwrap_or_default();
        ui::draw_wallpaper(f, workspace_area, &config.wallpaper, theme);

        if let Some(workspace) = state.workspaces.get(state.active_workspace) {
            let layout = state.layout.as_str();

            // Separate tiled and floating windows
            let tiled_windows: Vec<_> = workspace.windows.iter().filter(|w| !w.is_floating).collect();
            let floating_windows: Vec<_> = workspace.windows.iter().filter(|w| w.is_floating).collect();

            let n = tiled_windows.len();
            if n == 0 {
                // No tiled windows, draw desktop icons if available
                if !self.desktop_icons.is_empty() {
                    crate::desktop_icons::draw_desktop_icons(f, workspace_area, &self.desktop_icons, theme);
                }
            } else if self.focus_mode {
                // In focus mode, draw only the focused tiled window
                let window = tiled_windows
                    .iter()
                    .find(|w| w.focused)
                    .or_else(|| tiled_windows.first())
                    .copied();
                if let Some(w) = window {
                    self.draw_pane_snapshot(f, workspace_area, w, theme);
                }
            } else if layout == "hsplit" && n >= 2 {
                // Horizontal split layout
                if n == 2 {
                    // MVP: special case for 2 panes
                    let pane0_height = workspace_area.height * state.split_ratio as u16 / 10;
                    let pane1_height = workspace_area.height.saturating_sub(pane0_height);
                    
                    for (idx, window) in tiled_windows.iter().enumerate() {
                        let (y, height) = if idx == 0 {
                            (workspace_area.y, pane0_height)
                        } else {
                            (workspace_area.y + pane0_height, pane1_height)
                        };
                        let pane_area = Rect {
                            x: workspace_area.x,
                            y,
                            width: workspace_area.width,
                            height,
                        };
                        self.draw_pane_snapshot(f, pane_area, window, theme);
                    }
                } else {
                    // For n >= 3: pane0 uses split_ratio, rest split by stack_weights
                    let pane0_height = workspace_area.height * state.split_ratio as u16 / 10;
                    let remaining_height = workspace_area.height.saturating_sub(pane0_height);
                    let remaining_n = n - 1;

                    let weights = if state.stack_weights.len() == remaining_n && state.stack_weights.iter().all(|w| *w > 0) {
                        state.stack_weights.clone()
                    } else {
                        vec![1u8; remaining_n]
                    };
                    let total_weight: u32 = weights.iter().map(|w| *w as u32).sum();

                    // Draw pane 0
                    let pane_area = Rect {
                        x: workspace_area.x,
                        y: workspace_area.y,
                        width: workspace_area.width,
                        height: pane0_height,
                    };
                    self.draw_pane_snapshot(f, pane_area, tiled_windows[0], theme);

                    // Draw remaining panes
                    let mut y = workspace_area.y + pane0_height;
                    for i in 1..n {
                        let stack_idx = i - 1;
                        let weight = weights.get(stack_idx).copied().unwrap_or(1) as u32;
                        let height = if i + 1 == n {
                            workspace_area.y + workspace_area.height - y
                        } else {
                            ((remaining_height as u32 * weight / total_weight).max(1)) as u16
                        };
                        let pane_area = Rect {
                            x: workspace_area.x,
                            y,
                            width: workspace_area.width,
                            height,
                        };
                        self.draw_pane_snapshot(f, pane_area, tiled_windows[i], theme);
                        y += height;
                    }
                }
            } else if layout == "vsplit" && n >= 2 {
                // Vertical split layout
                if n == 2 {
                    // MVP: special case for 2 panes
                    let pane0_width = workspace_area.width * state.split_ratio as u16 / 10;
                    let pane1_width = workspace_area.width.saturating_sub(pane0_width);
                    
                    for (idx, window) in tiled_windows.iter().enumerate() {
                        let (x, width) = if idx == 0 {
                            (workspace_area.x, pane0_width)
                        } else {
                            (workspace_area.x + pane0_width, pane1_width)
                        };
                        let pane_area = Rect {
                            x,
                            y: workspace_area.y,
                            width,
                            height: workspace_area.height,
                        };
                        self.draw_pane_snapshot(f, pane_area, window, theme);
                    }
                } else {
                    // For n >= 3: pane0 uses split_ratio, rest split by stack_weights
                    let pane0_width = workspace_area.width * state.split_ratio as u16 / 10;
                    let remaining_width = workspace_area.width.saturating_sub(pane0_width);
                    let remaining_n = n - 1;

                    let weights = if state.stack_weights.len() == remaining_n && state.stack_weights.iter().all(|w| *w > 0) {
                        state.stack_weights.clone()
                    } else {
                        vec![1u8; remaining_n]
                    };
                    let total_weight: u32 = weights.iter().map(|w| *w as u32).sum();

                    // Draw pane 0
                    let pane_area = Rect {
                        x: workspace_area.x,
                        y: workspace_area.y,
                        width: pane0_width,
                        height: workspace_area.height,
                    };
                    self.draw_pane_snapshot(f, pane_area, tiled_windows[0], theme);

                    // Draw remaining panes
                    let mut x = workspace_area.x + pane0_width;
                    for i in 1..n {
                        let stack_idx = i - 1;
                        let weight = weights.get(stack_idx).copied().unwrap_or(1) as u32;
                        let width = if i + 1 == n {
                            workspace_area.x + workspace_area.width - x
                        } else {
                            ((remaining_width as u32 * weight / total_weight).max(1)) as u16
                        };
                        let pane_area = Rect {
                            x,
                            y: workspace_area.y,
                            width,
                            height: workspace_area.height,
                        };
                        self.draw_pane_snapshot(f, pane_area, tiled_windows[i], theme);
                        x += width;
                    }
                }
            } else if layout == "master" && n >= 2 {
                // Master layout: focused window on left (using split_ratio), others stacked on right
                let master_width = workspace_area.width * state.split_ratio as u16 / 10;
                let stack_width = workspace_area.width - master_width;
                let focused_idx = tiled_windows.iter().position(|w| w.focused).unwrap_or(0);

                // Draw focused window on left
                let focused_window = tiled_windows[focused_idx];
                let pane_area = Rect {
                    x: workspace_area.x,
                    y: workspace_area.y,
                    width: master_width,
                    height: workspace_area.height,
                };
                self.draw_pane_snapshot(f, pane_area, focused_window, theme);

                // Draw stacked windows on right
                let stack_count = n - 1;
                if stack_count > 0 {
                    let stack_height = workspace_area.height / stack_count as u16;
                    let mut stack_idx = 0;
                    for (idx, window) in tiled_windows.iter().enumerate() {
                        if idx != focused_idx {
                            let y = workspace_area.y + stack_idx as u16 * stack_height;
                            let height = if stack_idx + 1 == stack_count {
                                workspace_area.y + workspace_area.height - y
                            } else {
                                stack_height
                            };
                            let pane_area = Rect {
                                x: workspace_area.x + master_width,
                                y,
                                width: stack_width,
                                height,
                            };
                            self.draw_pane_snapshot(f, pane_area, window, theme);
                            stack_idx += 1;
                        }
                    }
                }
            } else if layout == "monocle" || layout == "single" || n < 2 {
                // Monocle/Single layout or n < 2: draw only focused window in full area
                let window = tiled_windows
                    .iter()
                    .find(|w| w.focused)
                    .or_else(|| tiled_windows.first())
                    .copied();
                if let Some(w) = window {
                    self.draw_pane_snapshot(f, workspace_area, w, theme);
                }
            } else {
                // Fallback: draw only focused window in full area
                let window = tiled_windows
                    .iter()
                    .find(|w| w.focused)
                    .or_else(|| tiled_windows.first())
                    .copied();
                if let Some(w) = window {
                    self.draw_pane_snapshot(f, workspace_area, w, theme);
                }
            }

            // Draw floating windows on top of tiled windows
            for window in floating_windows {
                let default_width = (workspace_area.width as f32 * 0.5).max(40.0).min(workspace_area.width as f32) as u16;
                let default_height = (workspace_area.height as f32 * 0.5).max(10.0).min(workspace_area.height as f32) as u16;
                let float_width = window.float_w.unwrap_or(default_width).min(workspace_area.width);
                let float_height = window.float_h.unwrap_or(default_height).min(workspace_area.height);
                let base_x = workspace_area.x + (workspace_area.width.saturating_sub(float_width)) / 2;
                let base_y = workspace_area.y + (workspace_area.height.saturating_sub(float_height)) / 2;

                let float_x = if let Some(ox) = window.float_ox {
                    ((base_x as i16 + ox).max(workspace_area.x as i16).min((workspace_area.x as i16 + workspace_area.width as i16 - float_width as i16).max(workspace_area.x as i16))) as u16
                } else {
                    base_x
                };
                let float_y = if let Some(oy) = window.float_oy {
                    ((base_y as i16 + oy).max(workspace_area.y as i16).min((workspace_area.y as i16 + workspace_area.height as i16 - float_height as i16).max(workspace_area.y as i16))) as u16
                } else {
                    base_y
                };

                let float_area = Rect {
                    x: float_x,
                    y: float_y,
                    width: float_width,
                    height: float_height,
                };

                // Clear behind the float so tiles do not bleed through.
                f.render_widget(ratatui::widgets::Clear, float_area);
                self.draw_pane_snapshot(f, float_area, window, theme);
            }
        }

        if let Some(scratch) = &state.scratch {
            let scratch_area = ui::scratch_panel_rect(Rect {
                x: 0,
                y: 0,
                width: size.width,
                height: size.height,
            });
            // Clear behind the float so tiles do not bleed through.
            f.render_widget(ratatui::widgets::Clear, scratch_area);
            self.draw_pane_snapshot(f, scratch_area, scratch, theme);
        }

        // Draw dock only if not in focus mode
        if !self.focus_mode {
            let dock_area = Rect {
                x: 0,
                y: workspace_y + workspace_height,
                width: size.width,
                height: 1,
            };

            let workspace_attention: [bool; 4] = [
                state.workspaces.get(0).map(|ws| ws.windows.iter().any(|w| w.attention)).unwrap_or(false),
                state.workspaces.get(1).map(|ws| ws.windows.iter().any(|w| w.attention)).unwrap_or(false),
                state.workspaces.get(2).map(|ws| ws.windows.iter().any(|w| w.attention)).unwrap_or(false),
                state.workspaces.get(3).map(|ws| ws.windows.iter().any(|w| w.attention)).unwrap_or(false),
            ];

            ui::draw_dock(
                f,
                dock_area,
                state.active_workspace,
                state
                    .workspaces
                    .get(state.active_workspace)
                    .map(|w| w.windows.len())
                    .unwrap_or(0),
                &workspace_attention,
                theme,
                self.dock_icons,
            );

            // Draw hints at bottom if enabled and position is "bottom"
            if self.hints_enabled && self.hints_position == "bottom" && size.height > dock_area.y + 1 {
                let hints_area = Rect {
                    x: 0,
                    y: dock_area.y + 1,
                    width: size.width,
                    height: 1,
                };
                ui::draw_hints(f, hints_area, status_mode, theme, true);
            }
        }

        if self.prefix_active {
            ui::draw_prefix_hint(f, size, theme);
        }

        match self.mode {
            AppMode::Launcher => {
                let launcher_matches: Vec<String> = self
                    .launcher_matches
                    .iter()
                    .map(|app| app.name.clone())
                    .collect();
                ui::draw_launcher(
                    f,
                    size,
                    &self.launcher_input,
                    &launcher_matches,
                    self.launcher_selected,
                    theme,
                );
            }
            AppMode::ConfirmExit => {
                ui::draw_confirm_exit(f, size, theme);
            }
            AppMode::Switcher => {
                let state = self.state.lock().unwrap();
                let mut all_entries = Vec::new();
                for (ws_idx, ws) in state.workspaces.iter().enumerate() {
                    for (win_idx, window) in ws.windows.iter().enumerate() {
                        all_entries.push(ui::SwitcherEntry {
                            workspace_idx: ws_idx,
                            window_idx: win_idx,
                            title: window.title.clone(),
                            focused: window.focused,
                            attention: window.attention,
                        });
                    }
                }
                drop(state);

                // Calculate filtered indices
                let filter_lower = self.switcher_filter.to_lowercase();
                let filtered_indices: Vec<usize> = all_entries
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, entry)| {
                        if filter_lower.is_empty() || entry.title.to_lowercase().contains(&filter_lower) {
                            Some(idx)
                        } else {
                            None
                        }
                    })
                    .collect();

                ui::draw_switcher(f, size, &all_entries, &filtered_indices, self.switcher_selected, &self.switcher_filter, theme);
            }
            AppMode::Runner => {
                // Calculate filtered indices
                let filter_lower = self.runner_filter.to_lowercase();
                let filtered_indices: Vec<usize> = self
                    .runner_actions
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, action)| {
                        let action_lower = action.name.to_lowercase();
                        if filter_lower.is_empty()
                            || filter_lower.starts_with(&action_lower)
                            || action_lower.starts_with(&filter_lower) {
                            Some(idx)
                        } else {
                            None
                        }
                    })
                    .collect();

                ui::draw_runner(f, size, &self.runner_actions, &filtered_indices, self.runner_selected, &self.runner_filter, theme);
            }
            AppMode::SystemInfo => {
                ui::draw_system_info(f, size, theme, self.system_info_selected);
            }
            AppMode::Tray => {
                ui::draw_tray(f, size, theme);
            }
            AppMode::ClipboardHistory => {
                if let Ok(hist) = self.clipboard_history.lock() {
                    ui::draw_clipboard_history(f, size, &hist, self.clipboard_selected, theme);
                }
            }
            AppMode::CopyMode => {
                let workspace_height = size.height.saturating_sub(2);
                let copy_area = Rect {
                    x: 0,
                    y: 1,
                    width: size.width,
                    height: workspace_height,
                };
                ui::draw_copy_mode(
                    f,
                    copy_area,
                    &self.copy_lines,
                    self.copy_cursor,
                    self.copy_anchor,
                    self.copy_selecting,
                    theme,
                    self.copy_searching,
                    &self.copy_search,
                );
            }
            AppMode::NotificationCenter => {
                if let Ok(log) = self.notification_log.lock() {
                    let rect = ui::notification_center_panel_rect(size);
                    ui::draw_notification_center(f, rect, &log, theme);
                }
            }
            AppMode::Rename => {
                ui::draw_rename_prompt(f, size, &self.rename_input, theme);
            }
            AppMode::LayoutSelection => {
                ui::draw_layout_selection_prompt(f, size, &self.layout_input, theme);
            }
            AppMode::Normal | AppMode::Prefix => {}
        }

        // Draw notification if present and not expired
        if let Ok(mut n) = self.notification.lock() {
            if let Some(notification) = n.as_ref() {
                if !notification.is_expired() {
                    ui::draw_notification(f, size, notification, theme);
                } else {
                    *n = None;
                }
            }
        }
    }

}

/// Pane inner size matching `draw_pane_snapshot`: status + dock + title + borders.
fn content_size(term_cols: u16, term_rows: u16) -> (u16, u16) {
    crate::wm::content_size_for_chrome(term_cols, term_rows, false, "bottom")
}

impl Client {
    /// Runs only after the explicit `y` on the `rebuild_priv_pending` prompt.
    /// `DTUI_REBUILD_DRY_RUN=1` → `pkexec true` only (Dry-run privileged rebuild toast).
    /// Unset → `pkexec sh -c <rebuild_cmd>` with the same string the panel copies via OSC52.
    /// Output goes to `<state>/rebuild.log`; a second toast reports the exit status.
    fn confirm_privileged_rebuild(&mut self) {
        self.rebuild_priv_pending = false;
        let rebuild_cmd = crate::sys::get_rebuild_command();
        let action = crate::sys::RebuildAction::plan(rebuild_cmd.clone(), crate::sys::rebuild_dry_run_enabled());
        let log_path = crate::daemon::session_state_dir()
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("rebuild.log");

        let mut command = match &action {
            crate::sys::RebuildAction::DryRun { .. } => {
                let mut c = std::process::Command::new("pkexec");
                c.arg("true");
                c
            }
            crate::sys::RebuildAction::Run { .. } => {
                let mut c = std::process::Command::new("pkexec");
                c.arg("sh").arg("-c").arg(&rebuild_cmd);
                c
            }
        };
        command.stdin(std::process::Stdio::null());
        match std::fs::File::create(&log_path).and_then(|f| Ok((f.try_clone()?, f))) {
            Ok((out, err)) => {
                command.stdout(out).stderr(err);
            }
            Err(_) => {
                command.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            }
        }

        let spawned = command.spawn();
        let start = action.start_toast(&spawned.as_ref().map(|c| c.id()).map_err(|e| io::Error::new(e.kind(), e.to_string())));
        if let Ok(mut n) = self.notification.lock() {
            *n = Some(crate::ui::Notification::new(start.clone()));
        }
        if let Ok(mut log) = self.notification_log.lock() {
            log.push(start);
        }

        if let Ok(mut child) = spawned {
            let notification = self.notification.clone();
            let notification_log = self.notification_log.clone();
            std::thread::spawn(move || {
                let msg = action.exit_toast(&child.wait(), &log_path);
                if let Ok(mut n) = notification.lock() {
                    *n = Some(crate::ui::Notification::new(msg.clone()));
                }
                if let Ok(mut log) = notification_log.lock() {
                    log.push(msg);
                }
            });
        }
    }

    fn draw_pane_snapshot(&self, f: &mut Frame, area: Rect, window: &crate::ipc::WindowSnapshot, theme: ThemeMode) {
        let title_area = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: 1,
        };

        let focus_mark = if window.focused {
            "●"
        } else if window.attention {
            "!"
        } else {
            "○"
        };
        let title_text = format!(" {} {} [─][□][×]", focus_mark, window.title);
        let title_style = if window.focused {
            crate::theme::Theme::style_accent(theme)
        } else {
            crate::theme::Theme::style_panel(theme)
        };

        let title_para = ratatui::widgets::Paragraph::new(title_text)
            .style(title_style)
            .alignment(ratatui::prelude::Alignment::Left);
        f.render_widget(title_para, title_area);

        let content_area = Rect {
            x: area.x,
            y: area.y + 1,
            width: area.width,
            height: area.height.saturating_sub(1),
        };

        let block = ratatui::widgets::Block::default()
            .borders(ratatui::widgets::Borders::ALL)
            .border_style(if window.focused {
                crate::theme::Theme::style_accent(theme)
            } else {
                crate::theme::Theme::style_border(theme)
            })
            .style(crate::theme::Theme::style_panel(theme));

        let inner = block.inner(content_area);
        f.render_widget(block, content_area);

        if window.is_gui && window.gui_preview.as_ref().map(|v| !v.is_empty()).unwrap_or(false) {
            if let Some(preview_lines) = &window.gui_preview {
                let lines: Vec<ratatui::text::Line> = preview_lines
                    .iter()
                    .take(inner.height as usize)
                    .map(|line| {
                        ratatui::text::Line::raw(line.to_string())
                            .style(crate::theme::Theme::style_text(theme))
                            .alignment(ratatui::prelude::Alignment::Center)
                    })
                    .collect();

                let paragraph = ratatui::widgets::Paragraph::new(lines)
                    .style(crate::theme::Theme::style_text(theme))
                    .alignment(ratatui::prelude::Alignment::Center);
                f.render_widget(paragraph, inner);
            }
        } else if let Some(grid) = &window.grid {
            let lines: Vec<ratatui::text::Line> = grid
                .rows
                .iter()
                .take(inner.height as usize)
                .map(|row| {
                    let spans: Vec<ratatui::text::Span> = row
                        .iter()
                        .take(inner.width as usize)
                        .map(|cell| {
                            let style = ratatui::style::Style::default()
                                .fg(ratatui::style::Color::Rgb(
                                    ((cell.style.foreground >> 16) & 0xff) as u8,
                                    ((cell.style.foreground >> 8) & 0xff) as u8,
                                    (cell.style.foreground & 0xff) as u8,
                                ))
                                .bg(ratatui::style::Color::Rgb(
                                    ((cell.style.background >> 16) & 0xff) as u8,
                                    ((cell.style.background >> 8) & 0xff) as u8,
                                    (cell.style.background & 0xff) as u8,
                                ))
                                .add_modifier(
                                    if cell.style.bold {
                                        ratatui::style::Modifier::BOLD
                                    } else {
                                        ratatui::style::Modifier::empty()
                                    }
                                    | if cell.style.italic {
                                        ratatui::style::Modifier::ITALIC
                                    } else {
                                        ratatui::style::Modifier::empty()
                                    }
                                    | if cell.style.underline {
                                        ratatui::style::Modifier::UNDERLINED
                                    } else {
                                        ratatui::style::Modifier::empty()
                                    }
                                );
                            ratatui::text::Span::styled(cell.c.to_string(), style)
                        })
                        .collect();
                    ratatui::text::Line::from(spans)
                })
                .collect();

            let paragraph = ratatui::widgets::Paragraph::new(lines);
            f.render_widget(paragraph, inner);
        } else if let Some(buffer) = &window.screen_buffer {
            let lines: Vec<ratatui::text::Line> = buffer
                .lines()
                .take(inner.height as usize)
                .map(|line| ratatui::text::Line::raw(line.to_string()).style(crate::theme::Theme::style_text(theme)))
                .collect();

            let paragraph = ratatui::widgets::Paragraph::new(lines).style(crate::theme::Theme::style_text(theme));
            f.render_widget(paragraph, inner);
        }
    }
}
