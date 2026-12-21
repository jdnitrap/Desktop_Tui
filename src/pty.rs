use crate::terminal::TerminalGrid;
use anyhow::Result;
use crossterm::event::KeyEvent;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::io::Write;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

pub struct PtyPane {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    terminal: Arc<Mutex<crate::alacritty_vt::AlacrittyVt>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    child: Mutex<Option<Box<dyn portable_pty::Child + Send + Sync>>>,
    dead: bool,
    width: u16,
    height: u16,
    pub graphics_detected: Arc<Mutex<bool>>,
    pub graphics_payload: Arc<Mutex<Option<Vec<u8>>>>, // Last complete graphics sequence
}

impl PtyPane {
    pub fn child_pid(&self) -> Option<u32> {
        self.child.lock().ok()?.as_ref()?.process_id()
    }

    pub fn current_cwd(&self) -> Option<String> {
        let pid = self.child_pid()?;
        let link = std::fs::read_link(format!("/proc/{}/cwd", pid)).ok()?;
        Some(link.to_string_lossy().into_owned())
    }

    pub async fn new() -> Result<Self> {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Self::new_with_command(&shell, &[]).await
    }

    pub async fn new_with_command(command: &str, args: &[String]) -> Result<Self> {
        Self::new_with_command_in(command, args, None).await
    }

    pub async fn new_with_command_in(
        command: &str,
        args: &[String],
        cwd: Option<&std::path::Path>,
    ) -> Result<Self> {
        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();

        let pty_system = native_pty_system();
        let cols = 80u16;
        let rows = 24u16;

        let pty_pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let mut cmd = CommandBuilder::new(command);
        for arg in args {
            cmd.arg(arg);
        }
        if let Some(dir) = cwd {
            if dir.is_dir() {
                cmd.cwd(dir);
            }
        }
        let child = pty_pair.slave.spawn_command(cmd)?;

        let writer = Arc::new(Mutex::new(pty_pair.master.take_writer()?));
        let writer_clone = writer.clone();

        let terminal = Arc::new(Mutex::new(crate::alacritty_vt::AlacrittyVt::new(cols as usize, rows as usize)));
        let terminal_clone = terminal.clone();

        let graphics_detected = Arc::new(Mutex::new(false));
        let graphics_detected_clone = graphics_detected.clone();
        let graphics_payload = Arc::new(Mutex::new(None));
        let graphics_payload_clone = graphics_payload.clone();

        // Blocking PTY reads must not run on the tokio worker threads — that
        // starves accept/IPC (symptoms: `ps` hangs after `launch`).
        let master_reader = pty_pair.master.try_clone_reader()?;
        tokio::task::spawn_blocking(move || {
            use std::io::Read;
            let mut reader = master_reader;
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let graphics = crate::vt_graphics::scan_graphics(&buf[..n]);
                        if !graphics.is_empty() {
                            if let Ok(mut detected) = graphics_detected_clone.lock() {
                                *detected = true;
                            }
                            // Extract the graphics payload from this chunk
                            if let Some((_kind, payload)) = crate::vt_graphics::extract_graphics_sequence(&buf[..n]) {
                                if let Ok(mut payload_slot) = graphics_payload_clone.lock() {
                                    *payload_slot = Some(payload);
                                }
                            }
                        }
                        if let Ok(mut term) = terminal_clone.lock() {
                            term.process_bytes(&buf[..n]);
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        tokio::spawn(async move {
            while let Some(data) = rx.recv().await {
                let writer_clone = writer_clone.clone();
                let data = data;
                let _ = tokio::task::spawn_blocking(move || {
                    if let Ok(mut w) = writer_clone.lock() {
                        let _ = w.write_all(&data);
                        let _ = w.flush();
                    }
                })
                .await;
            }
        });

        Ok(PtyPane {
            tx,
            terminal,
            master: Mutex::new(pty_pair.master),
            child: Mutex::new(Some(child)),
            dead: false,
            width: cols,
            height: rows,
            graphics_detected,
            graphics_payload,
        })
    }

    pub fn kill_child(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            if let Some(mut child) = child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        self.dead = true;
    }

    pub async fn send_key(&self, key: KeyEvent) -> Result<()> {
        use crossterm::event::KeyCode;

        let bytes = match key.code {
            KeyCode::Char(c) => {
                let mut s = String::new();
                s.push(c);
                s.into_bytes()
            }
            KeyCode::Enter => b"\r".to_vec(),
            KeyCode::Tab => b"\t".to_vec(),
            KeyCode::Backspace => b"\x08".to_vec(),
            KeyCode::Esc => b"\x1b".to_vec(),
            KeyCode::Up => b"\x1b[A".to_vec(),
            KeyCode::Down => b"\x1b[B".to_vec(),
            KeyCode::Right => b"\x1b[C".to_vec(),
            KeyCode::Left => b"\x1b[D".to_vec(),
            KeyCode::Home => b"\x1b[H".to_vec(),
            KeyCode::End => b"\x1b[F".to_vec(),
            KeyCode::PageUp => b"\x1b[5~".to_vec(),
            KeyCode::PageDown => b"\x1b[6~".to_vec(),
            _ => return Ok(()),
        };

        self.tx.send(bytes)?;
        Ok(())
    }

    pub async fn send_bytes(&self, data: &[u8]) -> Result<()> {
        self.tx.send(data.to_vec())?;
        Ok(())
    }

    pub async fn run_command(&self, cmd: &str) -> Result<()> {
        let command = format!("{}\r", cmd);
        self.tx.send(command.into_bytes())?;
        Ok(())
    }

    pub async fn update(&mut self) -> Result<()> {
        Ok(())
    }

    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        let cols = cols.max(2);
        let rows = rows.max(2);
        if self.width == cols && self.height == rows {
            return Ok(());
        }
        self.width = cols;
        self.height = rows;
        if let Ok(master) = self.master.lock() {
            let _ = master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        if let Ok(mut terminal) = self.terminal.lock() {
            terminal.resize(cols as usize, rows as usize);
        }
        Ok(())
    }

    pub fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    pub fn get_grid(&self) -> Option<TerminalGrid> {
        self.terminal.lock().ok().map(|t| t.to_terminal_grid())
    }

    pub fn get_osc_title(&self) -> Option<String> {
        self.terminal.lock().ok().and_then(|t| t.take_title())
    }

    pub fn get_screen_buffer(&self) -> Option<String> {
        self.get_grid().map(|g| {
            g.rows
                .iter()
                .map(|row| row.iter().map(|c| c.c).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        })
    }
    pub fn last_graphics_payload(&self) -> Option<Vec<u8>> {
        self.graphics_payload.lock().ok().and_then(|p| p.clone())
    }


    pub fn take_osc_clipboard(&self) -> Option<String> {
        self.terminal.lock().ok().and_then(|t| t.take_clipboard())
    }

    pub fn take_bell(&self) -> bool {
        self.terminal.lock().ok().map(|t| t.take_bell()).unwrap_or(false)
    }

    pub fn history_text_lines(&self) -> Vec<String> {
        self.terminal.lock().ok().map(|t| t.history_text_lines()).unwrap_or_default()
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }
}

impl Drop for PtyPane {
    fn drop(&mut self) {
        self.kill_child();
    }
}
