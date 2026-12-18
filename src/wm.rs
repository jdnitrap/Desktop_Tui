use crate::apps::{grim_capture, parse_png_size, preview_from_png_size};
use crate::pty::PtyPane;
use anyhow::Result;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileLayout {
    Single,
    VSplit,
    HSplit,
    Monocle,
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatEdge {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

pub struct ManagedWindow {
    pub id: String,
    pub title: String,
    pub title_locked: bool,
    pub command: String,
    pub pty_pane: PtyPane,
    pub focused: bool,
    pub attention: bool,
    pub is_floating: bool,
    pub graphics_seen: bool,
    pub is_gui: bool,
    pub gui_pid: Option<u32>,
    pub float_ox: Option<i16>,
    pub float_oy: Option<i16>,
    pub float_w: Option<u16>,
    pub float_h: Option<u16>,
    pub gui_preview: Option<Vec<String>>,
}

pub struct WindowManager {
    pub workspaces: Vec<Vec<ManagedWindow>>,
    pub active_workspace: usize,
    pub workspace_layouts: Vec<TileLayout>,
    pub layout: TileLayout,  // cache of active workspace layout
    /// Last client-reported content size (cols, rows) for new PTYs.
    pub last_size: (u16, u16),
    pub scratch: Option<ManagedWindow>,
    pub broadcast: bool,
    /// Primary split ratio in tenths: 1..=9 meaning primary pane gets ratio/10 of the axis.
    /// Default 5 (even) for vsplit/hsplit; 6 matches current master ~3/5 when layout is Master.
    pub split_ratio: u8,
    pub edge_drag_active: bool,
    pub last_mouse_col: u16,
    pub last_mouse_row: u16,
    pub float_resize_edge: Option<FloatEdge>,
}

impl WindowManager {
    pub fn new() -> Self {
        let mut workspaces = Vec::new();
        for _ in 0..4 {
            workspaces.push(Vec::new());
        }

        WindowManager {
            workspaces,
            workspace_layouts: vec![TileLayout::Single; 4],
            active_workspace: 0,
            layout: TileLayout::Single,
            last_size: (80, 24),
            scratch: None,
            broadcast: false,
            split_ratio: 5,
            edge_drag_active: false,
            last_mouse_col: 0,
            last_mouse_row: 0,
            float_resize_edge: None,
        }
    }

    pub async fn spawn_window(&mut self, title: &str) -> Result<()> {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        self.spawn_window_command(title, &shell, &[]).await
    }

    pub async fn spawn_window_command(
        &mut self,
        title: &str,
        command: &str,
        args: &[String],
    ) -> Result<()> {
        self.spawn_window_command_in(title, command, args, None).await
    }

    pub async fn spawn_window_command_in(
        &mut self,
        title: &str,
        command: &str,
        args: &[String],
        cwd: Option<&std::path::Path>,
    ) -> Result<()> {
        let pty_pane = PtyPane::new_with_command_in(command, args, cwd).await?;
        self.adopt_window(title, command, args, pty_pane);
        Ok(())
    }

    /// Insert an already-opened PTY as a focused window (lock-friendly path).
    pub fn adopt_window(
        &mut self,
        title: &str,
        command: &str,
        args: &[String],
        mut pty_pane: PtyPane,
    ) {
        let (cols, rows) = self.last_size;
        let _ = pty_pane.resize(cols, rows);

        let id = Uuid::new_v4().to_string();
        let windows = &mut self.workspaces[self.active_workspace];

        for w in windows.iter_mut() {
            w.focused = false;
        }

        let cmdline = if args.is_empty() {
            command.to_string()
        } else {
            format!("{} {}", command, args.join(" "))
        };

        windows.push(ManagedWindow {
            id,
            title: if title.is_empty() {
                cmdline.clone()
            } else {
                title.to_string()
            },
            title_locked: false,
            command: cmdline,
            pty_pane,
            focused: true,
            attention: false,
            is_floating: false,
            graphics_seen: false,
            is_gui: false,
            gui_pid: None,
            float_ox: None,
            float_oy: None,
            float_w: None,
            float_h: None,
            gui_preview: None,
        });
        self.update_layout();
    }

    pub fn close_focused(&mut self) {
        let windows = &mut self.workspaces[self.active_workspace];
        if windows.is_empty() {
            return;
        }

        if let Some(focused_idx) = windows.iter().position(|w| w.focused) {
            windows.remove(focused_idx);

            if !windows.is_empty() {
                let new_idx = focused_idx.min(windows.len() - 1);
                for (i, w) in windows.iter_mut().enumerate() {
                    w.focused = i == new_idx;
                }
            }
        }

        self.update_layout();
    }

    pub fn focus_next(&mut self) {
        let windows = &mut self.workspaces[self.active_workspace];
        if windows.is_empty() {
            return;
        }

        if let Some(focused_idx) = windows.iter().position(|w| w.focused) {
            windows[focused_idx].focused = false;
            let next_idx = (focused_idx + 1) % windows.len();
            windows[next_idx].focused = true;
            windows[next_idx].attention = false;
        }
    }

    pub fn focus_prev(&mut self) {
        let windows = &mut self.workspaces[self.active_workspace];
        if windows.is_empty() {
            return;
        }

        if let Some(focused_idx) = windows.iter().position(|w| w.focused) {
            windows[focused_idx].focused = false;
            let prev_idx = if focused_idx == 0 {
                windows.len() - 1
            } else {
                focused_idx - 1
            };
            windows[prev_idx].focused = true;
            windows[prev_idx].attention = false;
        }
    }

    pub fn switch_workspace(&mut self, ws: usize) {
        if ws < self.workspaces.len() {
            self.active_workspace = ws;
            self.layout = self.active_layout();
            self.update_layout();
        }
    }

    pub fn get_focused_window(&mut self) -> Option<&mut ManagedWindow> {
        if self.scratch.as_ref().map(|s| s.focused) == Some(true) {
            return self.scratch.as_mut();
        }
        self.workspaces[self.active_workspace]
            .iter_mut()
            .find(|w| w.focused)
    }

    pub fn get_window_areas(&self, total_area: (u16, u16)) -> Vec<(u16, u16, u16, u16)> {
        let (width, height) = total_area;
        let windows = &self.workspaces[self.active_workspace];

        match self.layout {
            TileLayout::Single if !windows.is_empty() => {
                vec![(0, 0, width, height)]
            }
            TileLayout::VSplit if windows.len() >= 2 => {
                let n = windows.len();
                if n == 2 {
                    let pane0_width = std::cmp::max(1, width * self.split_ratio as u16 / 10);
                    let pane1_width = width.saturating_sub(pane0_width);
                    vec![
                        (0, 0, pane0_width, height),
                        (pane0_width, 0, pane1_width, height),
                    ]
                } else {
                    let w = width / n as u16;
                    (0..n)
                        .map(|i| {
                            let x = i as u16 * w;
                            let pw = if i + 1 == n {
                                width.saturating_sub(x)
                            } else {
                                w
                            };
                            (x, 0, pw, height)
                        })
                        .collect()
                }
            }
            TileLayout::HSplit if windows.len() >= 2 => {
                let n = windows.len();
                if n == 2 {
                    let pane0_height = std::cmp::max(1, height * self.split_ratio as u16 / 10);
                    let pane1_height = height.saturating_sub(pane0_height);
                    vec![
                        (0, 0, width, pane0_height),
                        (0, pane0_height, width, pane1_height),
                    ]
                } else {
                    // For 3+ windows: first pane uses split_ratio, rest divide remaining height
                    let pane0_height = std::cmp::max(1, height * self.split_ratio as u16 / 10);
                    let remaining_height = height.saturating_sub(pane0_height);
                    let remaining_n = n - 1;
                    let stack_h = remaining_height / remaining_n as u16;

                    let mut result = vec![(0, 0, width, pane0_height)];
                    for i in 1..n {
                        let stack_idx = i - 1;
                        let y = pane0_height + stack_idx as u16 * stack_h;
                        let ph = if i + 1 == n {
                            height.saturating_sub(y)
                        } else {
                            stack_h
                        };
                        result.push((0, y, width, ph));
                    }
                    result
                }
            }
            TileLayout::Monocle if !windows.is_empty() => {
                if let Some(focused_idx) = windows.iter().position(|w| w.focused) {
                    (0..windows.len())
                        .map(|i| {
                            if i == focused_idx {
                                (0, 0, width, height)
                            } else {
                                (0, 0, 0, 0)
                            }
                        })
                        .collect()
                } else {
                    vec![(0, 0, width, height)]
                }
            }
            TileLayout::Master if !windows.is_empty() => {
                if windows.len() == 1 {
                    vec![(0, 0, width, height)]
                } else if let Some(focused_idx) = windows.iter().position(|w| w.focused) {
                    let master_width = std::cmp::max(2, width * self.split_ratio as u16 / 10);
                    let stack_width = width - master_width;
                    let stack_height_base = height / (windows.len() - 1) as u16;
                    
                    (0..windows.len())
                        .map(|i| {
                            if i == focused_idx {
                                (0, 0, master_width, height)
                            } else {
                                let stack_idx = if i < focused_idx { i } else { i - 1 };
                                let y = stack_idx as u16 * stack_height_base;
                                (master_width, y, stack_width, stack_height_base)
                            }
                        })
                        .collect()
                } else {
                    vec![(0, 0, width, height)]
                }
            }
            _ => {
                (0..windows.len())
                    .map(|_| (0, 0, 1, 1))
                    .collect()
            }
        }
    }

    pub fn update_layout(&mut self) {
        // Keep explicit layouts from ApplyLayout / cycle (monocle, master).
        match self.layout {
            TileLayout::Monocle | TileLayout::Master => return,
            _ => {}
        }
        let len = self.workspaces[self.active_workspace]
            .iter()
            .filter(|w| !w.is_floating)
            .count();
        let new_layout = match len {
            0 | 1 => TileLayout::Single,
            2 => TileLayout::VSplit,
            _ => TileLayout::HSplit,
        };
        self.layout = new_layout;
        // Update workspace_layouts to track auto-computed layout
        if self.active_workspace < self.workspace_layouts.len() {
            self.workspace_layouts[self.active_workspace] = new_layout;
        }
    }

    pub fn focus_window(&mut self, idx: usize) {
        let windows = &mut self.workspaces[self.active_workspace];
        for (i, w) in windows.iter_mut().enumerate() {
            w.focused = i == idx;
            if w.focused {
                w.attention = false;
            }
        }
    }

    pub fn clear_all_windows(&mut self) {
        for ws in &mut self.workspaces {
            for window in ws.iter_mut() {
                window.pty_pane.kill_child();
            }
            ws.clear();
        }
        if let Some(mut scratch) = self.scratch.take() {
            scratch.pty_pane.kill_child();
        }
    }

    pub fn cycle_layout(&mut self) {
        if self.workspaces[self.active_workspace].len() <= 1 {
            return;
        }
        let next = match self.active_layout() {
            TileLayout::Single => TileLayout::VSplit,
            TileLayout::VSplit => TileLayout::HSplit,
            TileLayout::HSplit => TileLayout::Monocle,
            TileLayout::Monocle => TileLayout::Master,
            TileLayout::Master => TileLayout::Single,
        };
        self.set_active_layout(next);
    }

    pub async fn toggle_scratch(&mut self) -> Result<()> {
        if let Some(mut scratch_window) = self.scratch.take() {
            scratch_window.pty_pane.kill_child();
        } else {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
            let pty_pane = PtyPane::new_with_command(&shell, &[]).await?;
            let (cols, rows) = self.last_size;
            let mut pty = pty_pane;
            let _ = pty.resize(cols, rows);
            
            let windows = &mut self.workspaces[self.active_workspace];
            for w in windows.iter_mut() {
                w.focused = false;
            }
            
            let id = uuid::Uuid::new_v4().to_string();
            self.scratch = Some(ManagedWindow {
                id,
                title: "scratch".to_string(),
                title_locked: false,
                command: shell,
                pty_pane: pty,
                focused: true,
                attention: false,
                is_floating: false,
                graphics_seen: false,
                is_gui: false,
                gui_pid: None,
                float_ox: None,
                float_oy: None,
                float_w: None,
                float_h: None,
                gui_preview: None,
            });
        }
        Ok(())
    }

    pub fn focus_scratch(&mut self) {
        if let Some(scratch) = &mut self.scratch {
            let windows = &mut self.workspaces[self.active_workspace];
            for w in windows.iter_mut() {
                w.focused = false;
            }
            scratch.focused = true;
        }
    }

    pub fn focus_tiles(&mut self) {
        if let Some(scratch) = &mut self.scratch {
            scratch.focused = false;
        }
        let windows = &mut self.workspaces[self.active_workspace];
        if !windows.is_empty() {
            if !windows.iter().any(|w| w.focused) {
                windows[0].focused = true;
            }
        }
    }

    pub fn scratch_focused(&self) -> bool {
        self.scratch.as_ref().map(|s| s.focused).unwrap_or(false)
    }

    pub fn toggle_broadcast(&mut self) -> bool {
        self.broadcast = !self.broadcast;
        self.broadcast
    }

    pub fn toggle_float(&mut self, window_id: &str) {
        // Search in current workspace
        if let Some(window) = self.workspaces[self.active_workspace]
            .iter_mut()
            .find(|w| w.id == window_id)
        {
            window.is_floating = !window.is_floating;
            self.update_layout();
        }
    }

    pub fn set_focused_title(&mut self, title: String) {
        if let Some(window) = self.get_focused_window() {
            window.title = title;
            window.title_locked = true;
        }
    }

    pub fn grow_split(&mut self) {
        self.split_ratio = (self.split_ratio + 1).min(9);
    }

    pub fn shrink_split(&mut self) {
        self.split_ratio = self.split_ratio.saturating_sub(1).max(1);
    }

    /// Placeholder pane for a nested/external GUI (not a real app PTY).
    /// Uses a tiny sleep PTY so tiling/paint keep working; marks `is_gui` + `gui_pid`.
    /// Attempts to capture a screenshot with grim and store a text preview.
    pub async fn spawn_gui_placeholder(&mut self, title: &str, pid: u32) -> Result<()> {
        let label = if title.is_empty() {
            format!("gui:{}", pid)
        } else {
            title.to_string()
        };
        let script = format!(
            "printf '%s\\n' '[gui] {}' 'pid {}' '(snapshot pending)'; exec sleep infinity",
            label.replace('\'', ""),
            pid
        );
        self.spawn_window_command_in(
            &label,
            "sh",
            &["-c".to_string(), script],
            None,
        )
        .await?;

        let mut preview = None;
        if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
            let png_path = PathBuf::from(&runtime_dir)
                .join(format!("dtui_gui_capture_{}.png", pid));

            tokio::time::sleep(Duration::from_millis(300)).await;

            if let Ok(()) = grim_capture(&png_path) {
                if let Ok(png_data) = fs::read(&png_path) {
                    if let Some((width, height)) = parse_png_size(&png_data) {
                        preview = Some(preview_from_png_size(width, height));
                    }
                }
                let _ = fs::remove_file(&png_path);
            }
        }

        if let Some(w) = self.workspaces[self.active_workspace].last_mut() {
            w.is_gui = true;
            w.gui_pid = Some(pid);
            w.command = format!("gui:{}", label);
            w.title_locked = true;
            w.gui_preview = preview;
        }
        Ok(())
    }

    pub fn reap_dead_gui_windows(&mut self) -> usize {
        let mut removed = 0;
        for ws in &mut self.workspaces {
            let before = ws.len();
            ws.retain(|w| {
                if w.is_gui {
                    if let Some(pid) = w.gui_pid {
                        let proc_path = format!("/proc/{}", pid);
                        if !std::path::Path::new(&proc_path).exists() {
                            return false;
                        }
                    }
                }
                true
            });
            removed += before - ws.len();
        }
        if removed > 0 {
            self.update_layout();
        }
        removed
    }

    pub fn active_layout(&self) -> TileLayout {
        self.workspace_layouts.get(self.active_workspace)
            .copied()
            .unwrap_or(TileLayout::Single)
    }

    pub fn set_active_layout(&mut self, layout: TileLayout) {
        if self.active_workspace < self.workspace_layouts.len() {
            self.workspace_layouts[self.active_workspace] = layout;
            self.layout = layout;
        }
    }

    pub fn set_workspace_layout(&mut self, ws: usize, layout: TileLayout) {
        if ws < self.workspace_layouts.len() {
            self.workspace_layouts[ws] = layout;
            if ws == self.active_workspace {
                self.layout = layout;
            }
        }
    }

    pub fn handle_mouse_down_float(
        &mut self,
        col: u16,
        row: u16,
        ws_x: u16,
        ws_y: u16,
        ws_w: u16,
        ws_h: u16,
    ) -> bool {
        if let Some(scratch) = &self.scratch {
            if scratch.is_floating {
                let (fx, fy, fw, fh) = float_overlay_rect_with_offset(
                    ws_x,
                    ws_y,
                    ws_w,
                    ws_h,
                    scratch.float_ox,
                    scratch.float_oy,
                );
                if point_in_rect(col, row, fx, fy, fw, fh) {
                    return true;
                }
            }
        }
        false
    }

    pub fn handle_mouse_drag_float(
        &mut self,
        dx: i16,
        dy: i16,
        ws_x: u16,
        ws_y: u16,
        ws_w: u16,
        ws_h: u16,
    ) {
        if let Some(ref mut scratch) = self.scratch {
            if scratch.is_floating {
                let (fw, fh) = {
                    let (_, _, w, h) = float_overlay_rect(ws_x, ws_y, ws_w, ws_h);
                    (w, h)
                };
                let new_ox = scratch.float_ox.unwrap_or(0) + dx;
                let new_oy = scratch.float_oy.unwrap_or(0) + dy;
                let clamped_ox = new_ox
                    .max((ws_x as i16 - float_overlay_rect(ws_x, ws_y, ws_w, ws_h).0 as i16))
                    .min((ws_x as i16 + ws_w as i16 - fw as i16 - float_overlay_rect(ws_x, ws_y, ws_w, ws_h).0 as i16));
                let clamped_oy = new_oy
                    .max((ws_y as i16 - float_overlay_rect(ws_x, ws_y, ws_w, ws_h).1 as i16))
                    .min((ws_y as i16 + ws_h as i16 - fh as i16 - float_overlay_rect(ws_x, ws_y, ws_w, ws_h).1 as i16));
                scratch.float_ox = Some(clamped_ox);
                scratch.float_oy = Some(clamped_oy);
            }
        }
    }

    pub fn get_edge_drag_hit(
        &self,
        col: u16,
        row: u16,
        ws_x: u16,
        ws_y: u16,
        ws_w: u16,
        ws_h: u16,
    ) -> bool {
        let windows = &self.workspaces[self.active_workspace];
        let tiled_count = windows.iter().filter(|w| !w.is_floating).count();
        if tiled_count < 2 {
            return false;
        }
        match self.layout {
            TileLayout::VSplit if tiled_count == 2 => {
                let pane0_width = std::cmp::max(1, ws_w * self.split_ratio as u16 / 10);
                let divider_x = ws_x + pane0_width;
                col >= divider_x.saturating_sub(1) && col <= divider_x.saturating_add(1) && row >= ws_y && row < ws_y + ws_h
            }
            TileLayout::HSplit if tiled_count >= 2 => {
                // Always use split_ratio for the first pane
                let pane0_height = std::cmp::max(1, ws_h * self.split_ratio as u16 / 10);
                let divider_y = ws_y + pane0_height;
                row >= divider_y.saturating_sub(1) && row <= divider_y.saturating_add(1) && col >= ws_x && col < ws_x + ws_w
            }
            TileLayout::Master if tiled_count >= 2 => {
                let master_width = std::cmp::max(2, ws_w * self.split_ratio as u16 / 10);
                let divider_x = ws_x + master_width;
                col >= divider_x.saturating_sub(1) && col <= divider_x.saturating_add(1) && row >= ws_y && row < ws_y + ws_h
            }
            _ => false,
        }
    }

    pub fn handle_mouse_drag_edge(&mut self, col: u16, row: u16, ws_x: u16, ws_y: u16, ws_w: u16, ws_h: u16) {
        let new_ratio = match self.layout {
            TileLayout::HSplit => split_ratio_from_pointer(row, ws_y, ws_h),
            _ => split_ratio_from_pointer(col, ws_x, ws_w),
        };
        self.split_ratio = new_ratio;
    }
}



/// Returns (workspace_y, workspace_height, chrome_rows_total) for a terminal size.
/// hints_position is "top" or anything else treated as "bottom".
pub fn workspace_chrome(
    term_cols: u16,
    term_rows: u16,
    hints_enabled: bool,
    hints_position: &str,
) -> (u16, u16, u16) {
    let chrome_total = if hints_enabled { 3 } else { 2 };
    let ws_y = if hints_enabled && hints_position == "top" { 2 } else { 1 };
    let ws_h = term_rows.saturating_sub(chrome_total).max(1);
    (ws_y, ws_h, chrome_total)
}

/// Returns (cols, rows) for content size that matches workspace_chrome().
pub fn content_size_for_chrome(
    term_cols: u16,
    term_rows: u16,
    hints_enabled: bool,
    hints_position: &str,
) -> (u16, u16) {
    let (_ws_y, ws_h, _chrome_total) = workspace_chrome(term_cols, term_rows, hints_enabled, hints_position);
    let cols = term_cols.max(2);
    let rows = ws_h.max(2);
    (cols, rows)
}

pub fn workspace_content_box(term_cols: u16, term_rows: u16) -> (u16, u16, u16, u16) {
    workspace_content_box_chrome(term_cols, term_rows, 1, 1)
}

pub fn workspace_content_box_chrome(term_cols: u16, term_rows: u16, chrome_top: u16, chrome_bottom: u16) -> (u16, u16, u16, u16) {
    let ws_x = 0u16;
    let ws_y = chrome_top;
    let ws_h = term_rows.saturating_sub(chrome_top + chrome_bottom);
    let ws_w = term_cols;
    (ws_x, ws_y, ws_w, ws_h)
}

pub fn float_overlay_rect(ws_x: u16, ws_y: u16, ws_w: u16, ws_h: u16) -> (u16, u16, u16, u16) {
    let float_width = ((ws_w as f32 * 0.5).max(40.0).min(ws_w as f32)) as u16;
    let float_height = ((ws_h as f32 * 0.5).max(10.0).min(ws_h as f32)) as u16;
    let float_x = ws_x + ws_w.saturating_sub(float_width) / 2;
    let float_y = ws_y + ws_h.saturating_sub(float_height) / 2;
    (float_x, float_y, float_width, float_height)
}

pub fn float_overlay_rect_with_offset(
    ws_x: u16,
    ws_y: u16,
    ws_w: u16,
    ws_h: u16,
    float_ox: Option<i16>,
    float_oy: Option<i16>,
) -> (u16, u16, u16, u16) {
    let (base_x, base_y, fw, fh) = float_overlay_rect(ws_x, ws_y, ws_w, ws_h);
    let x = if let Some(ox) = float_ox {
        ((base_x as i16 + ox).max(ws_x as i16).min((ws_x as i16 + ws_w as i16 - fw as i16).max(ws_x as i16))) as u16
    } else {
        base_x
    };
    let y = if let Some(oy) = float_oy {
        ((base_y as i16 + oy).max(ws_y as i16).min((ws_y as i16 + ws_h as i16 - fh as i16).max(ws_y as i16))) as u16
    } else {
        base_y
    };
    (x, y, fw, fh)
}

pub fn float_rect_for_window(w: &ManagedWindow, ws_x: u16, ws_y: u16, ws_w: u16, ws_h: u16) -> (u16, u16, u16, u16) {
    let (base_x, base_y, default_w, default_h) = float_overlay_rect(ws_x, ws_y, ws_w, ws_h);
    let fw = w.float_w.unwrap_or(default_w).min(ws_w);
    let fh = w.float_h.unwrap_or(default_h).min(ws_h);
    let x = if let Some(ox) = w.float_ox {
        ((base_x as i16 + ox).max(ws_x as i16).min((ws_x as i16 + ws_w as i16 - fw as i16).max(ws_x as i16))) as u16
    } else {
        base_x
    };
    let y = if let Some(oy) = w.float_oy {
        ((base_y as i16 + oy).max(ws_y as i16).min((ws_y as i16 + ws_h as i16 - fh as i16).max(ws_y as i16))) as u16
    } else {
        base_y
    };
    (x, y, fw, fh)
}

pub fn detect_float_edge(col: u16, row: u16, x: u16, y: u16, w: u16, h: u16) -> Option<FloatEdge> {
    let border = 1;
    let on_top = row < y + border && row >= y;
    let on_bottom = row >= y + h.saturating_sub(border) && row < y + h;
    let on_left = col < x + border && col >= x;
    let on_right = col >= x + w.saturating_sub(border) && col < x + w;

    match (on_top, on_bottom, on_left, on_right) {
        (true, _, true, _) => Some(FloatEdge::NW),
        (true, _, false, true) => Some(FloatEdge::NE),
        (_, true, true, _) => Some(FloatEdge::SW),
        (_, true, false, true) => Some(FloatEdge::SE),
        (true, _, _, _) => Some(FloatEdge::N),
        (_, true, _, _) => Some(FloatEdge::S),
        (_, _, true, _) => Some(FloatEdge::W),
        (_, _, false, true) => Some(FloatEdge::E),
        _ => None,
    }
}

pub fn split_ratio_from_pointer(
    pointer_pos: u16,
    ws_origin: u16,
    ws_span: u16,
) -> u8 {
    if ws_span == 0 {
        return 5;
    }
    let ratio_f = 10.0 * (pointer_pos.saturating_sub(ws_origin)) as f32 / ws_span as f32;
    (ratio_f.round() as u8).clamp(1, 9)
}

pub fn point_in_rect(col: u16, row: u16, x: u16, y: u16, w: u16, h: u16) -> bool {
    col >= x && col < x.saturating_add(w) && row >= y && row < y.saturating_add(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_float_overlay_rect_basic() {
        let (x, y, w, h) = float_overlay_rect(0, 1, 80, 24);
        assert_eq!(w, 40);
        assert_eq!(h, 12);
        assert_eq!(x, 20);
        assert_eq!(y, 7);
    }

    #[test]
    fn test_float_overlay_rect_small() {
        let (x, y, w, h) = float_overlay_rect(0, 1, 50, 15);
        assert_eq!(w, 40);
        assert_eq!(h, 10);
        assert_eq!(x, 5);
        assert_eq!(y, 3);
    }

    #[test]
    fn test_point_in_rect() {
        assert!(point_in_rect(21, 8, 20, 7, 40, 12));
        assert!(point_in_rect(20, 7, 20, 7, 40, 12));
        assert!(!point_in_rect(19, 7, 20, 7, 40, 12));
        assert!(!point_in_rect(60, 7, 20, 7, 40, 12));
    }

    #[test]
    fn test_float_overlay_rect_with_offset_no_offset() {
        let (x, y, w, h) = float_overlay_rect_with_offset(0, 1, 80, 24, None, None);
        let (base_x, base_y, _, _) = float_overlay_rect(0, 1, 80, 24);
        assert_eq!(x, base_x);
        assert_eq!(y, base_y);
    }

    #[test]
    fn test_float_overlay_rect_with_offset_positive() {
        let (x, y, _, _) = float_overlay_rect_with_offset(0, 1, 80, 24, Some(5), Some(2));
        let (base_x, base_y, _, _) = float_overlay_rect(0, 1, 80, 24);
        assert_eq!(x, (base_x as i16 + 5) as u16);
        assert_eq!(y, (base_y as i16 + 2) as u16);
    }

    #[test]
    fn test_float_overlay_rect_with_offset_clamped() {
        let (x, y, w, h) = float_overlay_rect_with_offset(0, 1, 80, 24, Some(100), Some(100));
        // Should be clamped to workspace bounds
        assert!(x + w <= 80);
        assert!(y + h <= 25);
    }

    #[test]
    fn test_split_ratio_from_pointer_half() {
        let ratio = split_ratio_from_pointer(40, 0, 80);
        assert_eq!(ratio, 5);
    }

    #[test]
    fn test_split_ratio_from_pointer_quarter() {
        let ratio = split_ratio_from_pointer(20, 0, 80);
        assert_eq!(ratio, 3);
    }

    #[test]
    fn test_split_ratio_from_pointer_clamped_low() {
        let ratio = split_ratio_from_pointer(0, 0, 80);
        assert!(ratio >= 1);
    }

    #[test]
    fn test_split_ratio_from_pointer_clamped_high() {
        let ratio = split_ratio_from_pointer(80, 0, 80);
        assert!(ratio <= 9);
    }

    #[test]
    fn test_split_ratio_from_pointer_hsplit_drag() {
        // HSplit: row=15 out of 22 total height (starting at y=1)
        // 15-1=14 relative offset, 14/22 ≈ 0.636 → 10*0.636 ≈ 6.36 → rounds to 6
        let ratio = split_ratio_from_pointer(15, 1, 22);
        assert!(ratio > 5, "Expected ratio > 5 for HSplit drag, got {}", ratio);
        assert!(ratio <= 9);
    }

    #[test]
    fn test_workspace_chrome_no_hints() {
        let (ws_y, ws_h, chrome_total) = workspace_chrome(80, 24, false, "bottom");
        assert_eq!(ws_y, 1);
        assert_eq!(chrome_total, 2);
        assert_eq!(ws_h, 22);
    }

    #[test]
    fn test_workspace_chrome_hints_bottom() {
        let (ws_y, ws_h, chrome_total) = workspace_chrome(80, 24, true, "bottom");
        assert_eq!(ws_y, 1);
        assert_eq!(chrome_total, 3);
        assert_eq!(ws_h, 21);
    }

    #[test]
    fn test_workspace_chrome_hints_top() {
        let (ws_y, ws_h, chrome_total) = workspace_chrome(80, 24, true, "top");
        assert_eq!(ws_y, 2);
        assert_eq!(chrome_total, 3);
        assert_eq!(ws_h, 21);
    }

    #[test]
    fn test_content_size_for_chrome_no_hints() {
        let (cols, rows) = content_size_for_chrome(80, 24, false, "bottom");
        assert_eq!(cols, 80);
        assert_eq!(rows, 22);
    }

    #[test]
    fn test_content_size_for_chrome_hints_bottom() {
        let (cols, rows) = content_size_for_chrome(80, 24, true, "bottom");
        assert_eq!(cols, 80);
        assert_eq!(rows, 21);
    }

    #[test]
    fn test_content_size_for_chrome_hints_top() {
        let (cols, rows) = content_size_for_chrome(80, 24, true, "top");
        assert_eq!(cols, 80);
        assert_eq!(rows, 21);
    }

    #[test]
    fn test_workspace_content_box_chrome() {
        let (ws_x, ws_y, ws_w, ws_h) = workspace_content_box_chrome(80, 24, 1, 2);
        assert_eq!(ws_x, 0);
        assert_eq!(ws_y, 1);
        assert_eq!(ws_w, 80);
        assert_eq!(ws_h, 21);
    }

    #[test]
    fn test_workspace_content_box_chrome_top() {
        let (ws_x, ws_y, ws_w, ws_h) = workspace_content_box_chrome(80, 24, 2, 1);
        assert_eq!(ws_x, 0);
        assert_eq!(ws_y, 2);
        assert_eq!(ws_w, 80);
        assert_eq!(ws_h, 21);
    }

    #[test]
    fn test_detect_float_edge_right_border() {
        let edge = detect_float_edge(79, 10, 50, 5, 30, 10);
        assert_eq!(edge, Some(FloatEdge::E));
    }

    #[test]
    fn test_detect_float_edge_left_border() {
        let edge = detect_float_edge(50, 10, 50, 5, 30, 10);
        assert_eq!(edge, Some(FloatEdge::W));
    }

    #[test]
    fn test_detect_float_edge_top_border() {
        let edge = detect_float_edge(60, 5, 50, 5, 30, 10);
        assert_eq!(edge, Some(FloatEdge::N));
    }

    #[test]
    fn test_detect_float_edge_bottom_border() {
        let edge = detect_float_edge(60, 14, 50, 5, 30, 10);
        assert_eq!(edge, Some(FloatEdge::S));
    }

    #[test]
    fn test_detect_float_edge_corner_se() {
        let edge = detect_float_edge(79, 14, 50, 5, 30, 10);
        assert_eq!(edge, Some(FloatEdge::SE));
    }

    #[test]
    fn test_detect_float_edge_corner_nw() {
        let edge = detect_float_edge(50, 5, 50, 5, 30, 10);
        assert_eq!(edge, Some(FloatEdge::NW));
    }

    #[test]
    fn test_detect_float_edge_interior() {
        let edge = detect_float_edge(60, 10, 50, 5, 30, 10);
        assert_eq!(edge, None);
    }

    #[test]
    fn test_detect_float_edge_outside_rect() {
        let edge = detect_float_edge(100, 100, 50, 5, 30, 10);
        assert_eq!(edge, None);
    }
}
