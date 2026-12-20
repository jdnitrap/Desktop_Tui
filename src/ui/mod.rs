use crate::pty::PtyPane;
use crate::theme::{Theme, ThemeMode};
use ratatui::prelude::*;
use ratatui::widgets::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Normal,
    Launcher,
    ConfirmExit,
    Prefix,
    Switcher,
    Runner,
    SystemInfo,
    Tray,
    ClipboardHistory,
    CopyMode,
    NotificationCenter,
    Rename,
    LayoutSelection,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub message: String,
    pub created_at: std::time::Instant,
}

impl Notification {
    pub fn new(message: String) -> Self {
        Notification {
            message,
            created_at: std::time::Instant::now(),
        }
    }

    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed().as_secs() > 3
    }
}

#[derive(Debug, Clone)]
pub struct SwitcherEntry {
    pub workspace_idx: usize,
    pub window_idx: usize,
    pub title: String,
    pub focused: bool,
    pub attention: bool,
}

#[derive(Debug, Clone)]
pub struct RunnerAction {
    pub name: String,
    pub description: String,
}


pub fn scratch_panel_rect(full: Rect) -> Rect {
    let width = (full.width as f32 * 0.7).max(40.0).min(full.width as f32) as u16;
    let height = (full.height as f32 * 0.7).max(10.0).min(full.height as f32 - 3.0) as u16;
    let x = (full.width.saturating_sub(width)) / 2;
    let y = 1 + (full.height.saturating_sub(3).saturating_sub(height)) / 3;
    
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn draw_status_bar(f: &mut Frame, area: Rect, mode: AppMode, theme: ThemeMode, broadcast: bool, session_name: &str) {
    use chrono::Local;

    let now = Local::now();
    let time = now.format("%H:%M:%S").to_string();
    let hostname = crate::sys::hostname();
    let mark = "◇";

    let load = crate::sys::loadavg_1()
        .map(|l| format!("{:.2}", l))
        .unwrap_or_else(|| "?".into());
    let mem = crate::sys::mem_used_total_mib()
        .map(|(u, t)| format!("{}/{}M", u, t))
        .unwrap_or_else(|| "?M".into());
    let generation = crate::sys::get_nixos_generation().unwrap_or_default();

    // ◇ | host | HH:MM:SS | load | mem | gen N
    let mut status_text = format!(" {} | {} | {} | {} | {} ", mark, hostname, time, load, mem);
    if !generation.is_empty() {
        status_text.push_str("| ");
        status_text.push_str(&generation);
        status_text.push(' ');
    }

    let mut chips = Vec::new();
    if let Some((percent, charging)) = crate::sys::battery_status() {
        let charging_mark = if charging { "*" } else { "" };
        chips.push(format!("bat {}%{}", percent, charging_mark));
    }
    if let Some(iface) = crate::sys::primary_net_iface() {
        let truncated = if iface.len() > 8 {
            format!("{}…", &iface[..8])
        } else {
            iface
        };
        chips.push(truncated);
    }
    if let Some(vol) = crate::sys::audio_volume_percent() {
        chips.push(format!("vol {}%", vol));
    }
    if let Some((powered, connected)) = crate::sys::bluetooth_status() {
        let bt_text = if powered {
            if connected {
                "bt on*".to_string()
            } else {
                "bt on".to_string()
            }
        } else {
            "bt off".to_string()
        };
        chips.push(bt_text);
    }

    if !chips.is_empty() {
        status_text.push_str("| ");
        status_text.push_str(&chips.join(" | "));
        status_text.push(' ');
    }

    // Add mode hint chip before truncation
    let mode_hint = match mode {
        AppMode::Normal => "",
        AppMode::Prefix => " | PREFIX",
        AppMode::Launcher => " | LAUNCH",
        AppMode::Switcher => " | OVERVIEW",
        AppMode::Runner => " | RUNNER",
        AppMode::SystemInfo => " | INFO (c=copy rebuild, P=privileged)",
        AppMode::Tray => " | TRAY",
        AppMode::ClipboardHistory => " | CLIP",
        AppMode::CopyMode => " | COPY",
        AppMode::NotificationCenter => " | NOTIFY",
        AppMode::ConfirmExit => " | EXIT",
        AppMode::Rename => " | RENAME",
        AppMode::LayoutSelection => " | LAYOUT",
    };
    if !mode_hint.is_empty() {
        status_text.push_str(mode_hint);
    }

    if broadcast {
        status_text.push_str(" | BCAST");
    }

    if session_name != "default" {
        status_text.push_str(&format!(" | sess:{}", session_name));
    }

    // Keep within the bar width (truncate with ellipsis).
    let max = area.width as usize;
    if max > 1 && status_text.chars().count() > max {
        let trimmed: String = status_text.chars().take(max.saturating_sub(1)).collect();
        status_text = format!("{}…", trimmed);
    }

    let paragraph = Paragraph::new(status_text)
        .style(Theme::style_bar(theme))
        .alignment(Alignment::Left);

    f.render_widget(paragraph, area);
}

pub fn system_info_panel_rect(full: Rect) -> Rect {
    let width = 65u16.min(full.width.saturating_sub(4)).max(20);
    let height = 20u16.min(full.height.saturating_sub(4)).max(10);
    let x = full.x + (full.width.saturating_sub(width)) / 2;
    let y = full.y + (full.height.saturating_sub(height)) / 2;
    Rect { x, y, width, height }
}

pub fn draw_system_info(f: &mut Frame, full: Rect, theme: ThemeMode, selected: usize) {
    let area = system_info_panel_rect(full);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" ◇ System ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, area);
    f.render_widget(block.clone(), area);

    let inner = block.inner(area);

    let hostname = crate::sys::hostname();
    let loadavg = crate::sys::loadavg_1()
        .map(|l| format!("{:.2}", l))
        .unwrap_or_else(|| "?".to_string());
    let (mem_used, mem_total) = crate::sys::mem_used_total_mib()
        .map(|(u, t)| (u, t))
        .unwrap_or((0, 0));
    let nixos_gen = crate::sys::get_nixos_generation()
        .unwrap_or_else(|| "n/a".to_string());

    let mut lines = vec![
        Line::raw(format!("Host: {}", hostname)).style(Theme::style_text(theme)),
        Line::raw(format!("Load: {}", loadavg)).style(Theme::style_text(theme)),
        Line::raw(format!("Memory: {}/{}M", mem_used, mem_total)).style(Theme::style_text(theme)),
        Line::raw(format!("NixOS: {}", nixos_gen)).style(Theme::style_text(theme)),
        Line::raw("Generations:").style(Theme::style_text(theme)),
    ];

    let generations = crate::sys::list_nixos_generations(10);
    if generations.is_empty() {
        lines.push(Line::raw("  (none)").style(Theme::style_text(theme)));
    } else {
        for (idx, gen) in generations.iter().enumerate() {
            let style = if idx == selected {
                Theme::style_button_active(theme)
            } else {
                Theme::style_button_inactive(theme)
            };
            lines.push(Line::raw(format!("  {}", gen)).style(style));
        }
    }

    lines.push(Line::raw("").style(Theme::style_text(theme)));

    // Show failed units
    let failed_units = crate::sys::list_failed_user_units();
    if failed_units.is_empty() {
        lines.push(Line::raw("Failed units: none").style(Theme::style_text(theme)));
    } else {
        lines.push(Line::raw("Failed units:").style(Theme::style_text(theme)));
        for unit in failed_units.iter().take(3) {
            lines.push(Line::raw(format!("  {}", unit)).style(Theme::style_text(theme)));
        }
    }

    lines.push(Line::raw("").style(Theme::style_text(theme)));

    // Show rebuild guidance
    let rebuild_cmd = crate::sys::get_rebuild_command();
    lines.push(Line::raw("Rebuild NixOS:").style(Theme::style_text(theme)));
    lines.push(Line::raw(format!("  {}", rebuild_cmd)).style(Theme::style_accent(theme)));

    lines.push(Line::raw("").style(Theme::style_text(theme)));

    let priv_hint = if crate::config::Config::load().ok().map(|c| c.rebuild_privileged).unwrap_or(false) && crate::sys::can_privileged_rebuild() {
        " | P privileged"
    } else {
        ""
    };
    lines.push(Line::raw(format!("↑↓ gens | c copy | P{} | Esc", priv_hint)).style(Theme::style_accent(theme)));

    let paragraph = Paragraph::new(lines)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Left);
    f.render_widget(paragraph, inner);
}

pub fn tray_panel_rect(full: Rect) -> Rect {
    let width = 36u16.min(full.width.saturating_sub(2)).max(20);
    let height = 9u16.min(full.height.saturating_sub(2)).max(7);
    let x = full.x + (full.width.saturating_sub(width + 1));
    let y = full.y + 1;
    Rect { x, y, width, height }
}

pub fn draw_tray(f: &mut Frame, full: Rect, theme: ThemeMode) {
    let area = tray_panel_rect(full);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" ◇ Tray ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, area);
    f.render_widget(block.clone(), area);

    let inner = block.inner(area);

    let battery_text = crate::sys::battery_status()
        .map(|(percent, charging)| {
            if charging {
                format!("Battery: {}% (charging)", percent)
            } else {
                format!("Battery: {}%", percent)
            }
        })
        .unwrap_or_else(|| "Battery: n/a".to_string());

    let network_text = crate::sys::primary_net_iface()
        .map(|iface| format!("Network: {}", iface))
        .unwrap_or_else(|| "Network: n/a".to_string());

    let volume_text = crate::sys::audio_volume_percent()
        .map(|vol| format!("Volume: {}%", vol))
        .unwrap_or_else(|| "Volume: n/a".to_string());

    let bluetooth_text = crate::sys::bluetooth_status()
        .map(|(powered, connected)| {
            if powered {
                if connected {
                    "Bluetooth: on (connected)".to_string()
                } else {
                    "Bluetooth: on".to_string()
                }
            } else {
                "Bluetooth: off".to_string()
            }
        })
        .unwrap_or_else(|| "Bluetooth: n/a".to_string());

    let lines = vec![
        Line::raw(battery_text).style(Theme::style_text(theme)),
        Line::raw(network_text).style(Theme::style_text(theme)),
        Line::raw(volume_text).style(Theme::style_text(theme)),
        Line::raw(bluetooth_text).style(Theme::style_text(theme)),
        Line::raw("").style(Theme::style_text(theme)),
        Line::raw("Esc / click outside to close").style(Theme::style_accent(theme)),
    ];

    let paragraph = Paragraph::new(lines)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Left);
    f.render_widget(paragraph, inner);
}

pub fn clipboard_history_panel_rect(full: Rect) -> Rect {
    let width = 56u16.min(full.width.saturating_sub(2)).max(20);
    let height = 16u16.min(full.height.saturating_sub(2)).max(7);
    let x = (full.width.saturating_sub(width)) / 2;
    let y = (full.height.saturating_sub(height)) / 2;
    Rect {
        x: full.x + x,
        y: full.y + y,
        width,
        height,
    }
}

pub fn draw_clipboard_history(
    f: &mut Frame,
    full: Rect,
    entries: &[String],
    selected: usize,
    theme: ThemeMode,
) {
    let area = clipboard_history_panel_rect(full);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" ◇ Clipboard ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, area);
    f.render_widget(block.clone(), area);

    let inner = block.inner(area);

    let mut lines = Vec::new();

    if entries.is_empty() {
        lines.push(Line::raw("(empty — copy from a PTY app via OSC 52)").style(Theme::style_text(theme)));
    } else {
        for (idx, entry) in entries.iter().take((inner.height as usize).saturating_sub(2)).enumerate() {
            let display = entry
                .replace('\n', "⏎")
                .replace('\r', "⏎");
            let max_chars = (inner.width as usize).saturating_sub(4);
            let truncated = if display.chars().count() > max_chars {
                let take = max_chars.saturating_sub(1);
                format!("{}…", display.chars().take(take).collect::<String>())
            } else {
                display
            };

            let style = if idx == selected {
                Theme::style_button_active(theme)
            } else {
                Theme::style_button_inactive(theme)
            };
            lines.push(Line::raw(truncated).style(style));
        }
    }

    lines.push(Line::raw("").style(Theme::style_text(theme)));
    lines.push(Line::raw("Enter paste · Esc close · ↑↓").style(Theme::style_accent(theme)));

    let paragraph = Paragraph::new(lines)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Left);
    f.render_widget(paragraph, inner);
}

pub fn draw_workspace(
    f: &mut Frame,
    area: Rect,
    pty_pane: &PtyPane,
    _focused: bool,
    theme: ThemeMode,
) {
    draw_pane(f, area, pty_pane, true, false, "bash", theme);
}

pub fn draw_pane(
    f: &mut Frame,
    area: Rect,
    pty_pane: &PtyPane,
    focused: bool,
    attention: bool,
    title: &str,
    theme: ThemeMode,
) {
    // Title bar
    let title_area = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };

    // Content area
    let content_area = Rect {
        x: area.x,
        y: area.y + 1,
        width: area.width,
        height: area.height.saturating_sub(1),
    };

    // Draw title bar with focus mark
    let focus_mark = if focused {
        "●"
    } else if attention {
        "!"
    } else {
        "○"
    };
    let title_text = format!(" {} {} [─][□][×]", focus_mark, title);
    let title_style = if focused {
        Theme::style_accent(theme)
    } else {
        Theme::style_panel(theme)
    };

    let title_para = Paragraph::new(title_text)
        .style(title_style)
        .alignment(Alignment::Left);
    f.render_widget(title_para, title_area);

    // Draw border around content
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if focused {
            Theme::style_accent(theme)
        } else {
            Theme::style_border(theme)
        })
        .style(Theme::style_panel(theme));

    let inner = block.inner(content_area);
    f.render_widget(block, content_area);

    // Draw PTY content
    if let Some(buffer) = pty_pane.get_screen_buffer() {
        let lines: Vec<Line> = buffer
            .lines()
            .take(inner.height as usize)
            .map(|line| Line::raw(line.to_string()).style(Theme::style_text(theme)))
            .collect();

        let paragraph = Paragraph::new(lines).style(Theme::style_text(theme));
        f.render_widget(paragraph, inner);
    }
}

pub fn draw_launcher(
    f: &mut Frame,
    area: Rect,
    input: &str,
    matches: &[String],
    selected: usize,
    theme: ThemeMode,
) {
    let popup_width = (area.width as usize * 80) / 100;
    let popup_height = matches.len().min(10) as u16 + 3;

    let popup_x = (area.width as usize - popup_width) / 2;
    let popup_y = (area.height as usize - popup_height as usize) / 2;

    let popup_area = Rect {
        x: popup_x as u16,
        y: popup_y as u16,
        width: popup_width as u16,
        height: popup_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Launcher ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, popup_area);
    f.render_widget(block.clone(), popup_area);

    let inner = block.inner(popup_area);

    let input_height = 1;
    let list_height = inner.height.saturating_sub(input_height + 1);

    let input_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: input_height,
    };

    let list_area = Rect {
        x: inner.x,
        y: inner.y + input_height + 1,
        width: inner.width,
        height: list_height,
    };

    let input_text = format!("> {}", input);
    let input_widget = Paragraph::new(input_text)
        .style(Theme::style_accent(theme));
    f.render_widget(input_widget, input_area);

    let list_items: Vec<ListItem> = matches
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let style = if idx == selected {
                Theme::style_button_active(theme)
            } else {
                Theme::style_button_inactive(theme)
            };
            ListItem::new(item.as_str()).style(style)
        })
        .collect();

    let list = List::new(list_items);
    f.render_widget(list, list_area);
}

pub fn draw_confirm_exit(f: &mut Frame, area: Rect, theme: ThemeMode) {
    let dialog_width = 40;
    let dialog_height = 7;

    let dialog_x = (area.width as usize - dialog_width) / 2;
    let dialog_y = (area.height as usize - dialog_height) / 2;

    let dialog_area = Rect {
        x: dialog_x as u16,
        y: dialog_y as u16,
        width: dialog_width as u16,
        height: dialog_height as u16,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Exit ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, dialog_area);
    f.render_widget(block.clone(), dialog_area);

    let inner = block.inner(dialog_area);

    let text = vec![
        Line::raw(""),
        Line::raw("Really exit? (y/n)").style(Theme::style_text(theme)),
        Line::raw(""),
    ];

    let paragraph = Paragraph::new(text)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Center);
    f.render_widget(paragraph, inner);
}

pub fn draw_prefix_hint(f: &mut Frame, area: Rect, theme: ThemeMode) {
    let hint_width = 50_u16;

    let hints = vec![
        Line::raw("c/Enter — New shell window").style(Theme::style_text(theme)),
        Line::raw("x       — Close focused window").style(Theme::style_text(theme)),
        Line::raw("1-4     — Switch workspace").style(Theme::style_text(theme)),
        Line::raw("d       — Detach").style(Theme::style_text(theme)),
        Line::raw("l       — Cycle layout (single/vsplit/hsplit/monocle/master)").style(Theme::style_text(theme)),
        Line::raw("t       — Toggle theme").style(Theme::style_text(theme)),
        Line::raw("s       — Toggle scratch pane").style(Theme::style_text(theme)),
        Line::raw("b       — Toggle broadcast input").style(Theme::style_text(theme)),
        Line::raw(",       — Rename focused window").style(Theme::style_text(theme)),
        Line::raw("v       — Clipboard history").style(Theme::style_text(theme)),
        Line::raw("[       — Copy mode (yank visible pane)").style(Theme::style_text(theme)),
        Line::raw("n       — Notification center").style(Theme::style_text(theme)),
        Line::raw("r       — Reload config (theme + apps)").style(Theme::style_text(theme)),
        Line::raw("SPC/    — Open launcher").style(Theme::style_text(theme)),
        Line::raw("?       — Keep help open").style(Theme::style_text(theme)),
        Line::raw("Esc/q   — Exit prefix mode").style(Theme::style_text(theme)),
    ];

    let hint_height = (hints.len() as u16 + 2).max(8);

    let hint_x = (area.width.saturating_sub(hint_width)) / 2;
    let hint_y = (area.height.saturating_sub(hint_height)) / 2;

    let hint_area = Rect {
        x: hint_x,
        y: hint_y,
        width: hint_width,
        height: hint_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Prefix Mode (Ctrl+Space) ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, hint_area);
    f.render_widget(block.clone(), hint_area);

    let inner = block.inner(hint_area);

    let paragraph = Paragraph::new(hints)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Left);
    f.render_widget(paragraph, inner);
}

pub fn draw_rename_prompt(f: &mut Frame, area: Rect, input: &str, theme: ThemeMode) {
    let dialog_width = 50_u16.min(area.width.saturating_sub(4)).max(30);
    let dialog_height = 7_u16;
    let dialog_x = (area.width.saturating_sub(dialog_width)) / 2;
    let dialog_y = (area.height.saturating_sub(dialog_height)) / 2;

    let dialog_area = Rect {
        x: dialog_x,
        y: dialog_y,
        width: dialog_width,
        height: dialog_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" ◇ Rename ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, dialog_area);
    f.render_widget(block.clone(), dialog_area);

    let inner = block.inner(dialog_area);

    if inner.height < 2 {
        return;
    }

    let input_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };

    let help_area = Rect {
        x: inner.x,
        y: inner.y + 1,
        width: inner.width,
        height: inner.height.saturating_sub(1),
    };

    let display_input = if input.len() > (input_area.width as usize).saturating_sub(3) {
        let take = (input_area.width as usize).saturating_sub(4);
        format!("…{}", input.chars().skip(input.len().saturating_sub(take)).collect::<String>())
    } else {
        input.to_string()
    };

    let input_text = format!("{}_", display_input);
    let input_para = Paragraph::new(input_text)
        .style(Theme::style_button_active(theme));
    f.render_widget(input_para, input_area);

    let help_lines = vec![
        Line::raw("Enter — confirm · Esc — cancel").style(Theme::style_accent(theme)),
    ];
    let help_para = Paragraph::new(help_lines)
        .style(Theme::style_text(theme));
    f.render_widget(help_para, help_area);
}

pub fn draw_layout_selection_prompt(f: &mut Frame, area: Rect, input: &str, theme: ThemeMode) {
    let dialog_width = 60_u16.min(area.width.saturating_sub(4)).max(40);
    let dialog_height = 10_u16;
    let dialog_x = (area.width.saturating_sub(dialog_width)) / 2;
    let dialog_y = (area.height.saturating_sub(dialog_height)) / 2;

    let dialog_area = Rect {
        x: dialog_x,
        y: dialog_y,
        width: dialog_width,
        height: dialog_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" ◇ Apply Layout ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, dialog_area);
    f.render_widget(block.clone(), dialog_area);

    let inner = block.inner(dialog_area);

    if inner.height < 3 {
        return;
    }

    let input_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 1,
    };

    let layouts_area = Rect {
        x: inner.x,
        y: inner.y + 2,
        width: inner.width,
        height: inner.height.saturating_sub(3),
    };

    let display_input = if input.len() > (input_area.width as usize).saturating_sub(3) {
        let take = (input_area.width as usize).saturating_sub(4);
        format!("…{}", input.chars().skip(input.len().saturating_sub(take)).collect::<String>())
    } else {
        input.to_string()
    };

    let input_text = format!("{}_", display_input);
    let input_para = Paragraph::new(input_text)
        .style(Theme::style_button_active(theme));
    f.render_widget(input_para, input_area);

    let layouts = vec!["single", "vsplit", "hsplit", "monocle", "master"];
    let layout_lines: Vec<Line> = layouts
        .iter()
        .map(|layout| Line::raw(format!("  • {}", layout)).style(Theme::style_text(theme)))
        .collect();
    let layouts_para = Paragraph::new(layout_lines);
    f.render_widget(layouts_para, layouts_area);

    let help_lines = vec![
        Line::raw("Enter — confirm · Esc — cancel").style(Theme::style_accent(theme)),
    ];
    let help_area = Rect {
        x: inner.x,
        y: inner.y + inner.height.saturating_sub(1),
        width: inner.width,
        height: 1,
    };
    let help_para = Paragraph::new(help_lines)
        .style(Theme::style_text(theme));
    f.render_widget(help_para, help_area);
}

/// Draw copy-mode overlay over the workspace content area (below status, above dock).
pub fn draw_copy_mode(
    f: &mut Frame,
    area: Rect,
    lines: &[String],
    cursor: (usize, usize),
    anchor: Option<(usize, usize)>,
    selecting: bool,
    theme: ThemeMode,
    searching: bool,
    search_query: &str,
) {
    if area.height < 2 {
        return;
    }
    let content = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height.saturating_sub(1),
    };
    let footer = Rect {
        x: area.x,
        y: area.y + content.height,
        width: area.width,
        height: 1,
    };

    f.render_widget(Clear, area);

    let (sel_a, sel_b) = if selecting {
        match anchor {
            Some(a) => {
                if a <= cursor {
                    (a, cursor)
                } else {
                    (cursor, a)
                }
            }
            None => (cursor, cursor),
        }
    } else {
        (cursor, cursor)
    };

    let mut out_lines: Vec<Line> = Vec::new();
    let max_rows = content.height as usize;
    for (ri, line) in lines.iter().take(max_rows).enumerate() {
        let mut spans = Vec::new();
        let chars: Vec<char> = line.chars().collect();
        let width = content.width as usize;
        for (ci, ch) in chars.iter().take(width).enumerate() {
            let in_sel = selecting
                && (
                    (ri > sel_a.0 && ri < sel_b.0)
                        || (ri == sel_a.0 && ri == sel_b.0 && ci >= sel_a.1 && ci <= sel_b.1)
                        || (ri == sel_a.0 && ri < sel_b.0 && ci >= sel_a.1)
                        || (ri == sel_b.0 && ri > sel_a.0 && ci <= sel_b.1)
                );
            let is_cursor = ri == cursor.0 && ci == cursor.1;
            let style = if is_cursor {
                Theme::style_accent(theme)
            } else if in_sel {
                Theme::style_button_active(theme)
            } else {
                Theme::style_text(theme)
            };
            spans.push(Span::styled(ch.to_string(), style));
        }
        if chars.is_empty() && ri == cursor.0 {
            spans.push(Span::styled(" ", Theme::style_accent(theme)));
        }
        out_lines.push(Line::from(spans));
    }

    f.render_widget(Paragraph::new(out_lines), content);

    let footer_text = if searching || !search_query.is_empty() {
        let count = crate::copy_mode::count_matches(lines, search_query);
        let match_text = if count == 0 {
            "no match".to_string()
        } else {
            format!("{} match{}", count, if count == 1 { "" } else { "es" })
        };
        format!("SEARCH: /{}{} ({})", search_query, if searching { "_" } else { "" }, match_text)
    } else {
        "COPY  hjkl move · PgUp/PgDn scroll · g/G first/last · Space/v select · y yank · Y yank line · / search · n/N next/prev · Esc".to_string()
    };

    f.render_widget(
        Paragraph::new(footer_text)
            .style(Theme::style_accent(theme)),
        footer,
    );
}

pub fn switcher_panel_rect(full: Rect) -> Rect {
    let width = 64_u16.min(full.width.saturating_sub(4)).max(30);
    let height = ((full.height as usize).min(18) as u16) + 4;
    let x = (full.width.saturating_sub(width)) / 2;
    let y = (full.height.saturating_sub(height)) / 2;
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn draw_switcher(f: &mut Frame, area: Rect, entries: &[SwitcherEntry], filtered_indices: &[usize], selected_filtered_idx: usize, filter: &str, theme: ThemeMode) {
    let list_width = 64_u16.min(area.width.saturating_sub(4));
    let max_height = entries.len().min(18) as u16;
    let list_height = (max_height + 4).min(area.height.saturating_sub(2));

    let list_x = (area.width.saturating_sub(list_width)) / 2;
    let list_y = (area.height.saturating_sub(list_height)) / 2;

    let list_area = Rect {
        x: list_x,
        y: list_y,
        width: list_width,
        height: list_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" ◇ Overview ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, list_area);
    f.render_widget(block.clone(), list_area);

    let inner = block.inner(list_area);

    let mut lines = Vec::new();

    // Add filter display if active
    if !filter.is_empty() {
        let filter_line = format!("Filter: {}", filter);
        lines.push(Line::raw(filter_line).style(Theme::style_accent(theme)));
        lines.push(Line::raw(""));
    }

    // Build list items from filtered entries or show empty state
    if filtered_indices.is_empty() {
        let empty_msg = if !filter.is_empty() {
            "No windows match".to_string()
        } else {
            "(no windows)".to_string()
        };
        lines.push(Line::raw("").style(Theme::style_text(theme)));
        lines.push(Line::raw(empty_msg).style(Theme::style_button_inactive(theme)));
    } else {
        for (filtered_idx, &entry_idx) in filtered_indices.iter().enumerate() {
            if entry_idx >= entries.len() {
                continue;
            }

            let entry = &entries[entry_idx];
            let focus_mark = if entry.focused {
                "●"
            } else if entry.attention {
                "!"
            } else {
                "○"
            };

            let ws_label = format!("ws{}", entry.workspace_idx + 1);

            // Truncate title to fit
            let max_title_len = (inner.width as usize).saturating_sub(ws_label.len() + 10);
            let title = if entry.title.len() > max_title_len {
                format!("{}…", entry.title.chars().take(max_title_len.saturating_sub(1)).collect::<String>())
            } else {
                entry.title.clone()
            };

            let select_mark = if filtered_idx == selected_filtered_idx { ">" } else { " " };
            let row_text = format!("{} {}  {}  {}", select_mark, ws_label, focus_mark, title);

            let style = if filtered_idx == selected_filtered_idx {
                Theme::style_button_active(theme)
            } else {
                Theme::style_button_inactive(theme)
            };

            lines.push(Line::raw(row_text).style(style));
        }
    }

    // Add footer with help text
    lines.push(Line::raw(""));
    lines.push(Line::raw("Tab/↓ next · Shift+Tab/↑ prev · Enter focus · x/d kill · type to filter").style(Theme::style_accent(theme)));

    let paragraph = Paragraph::new(lines)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Left);

    f.render_widget(paragraph, inner);
}

pub fn draw_runner(
    f: &mut Frame,
    area: Rect,
    actions: &[RunnerAction],
    filtered_indices: &[usize],
    selected_idx: usize,
    filter: &str,
    theme: ThemeMode,
) {
    let list_width = 64_u16.min(area.width.saturating_sub(4));
    let max_height = actions.len().min(12) as u16;
    let list_height = (max_height + 4).min(area.height.saturating_sub(2));

    let list_x = (area.width.saturating_sub(list_width)) / 2;
    let list_y = (area.height.saturating_sub(list_height)) / 2;

    let list_area = Rect {
        x: list_x,
        y: list_y,
        width: list_width,
        height: list_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Runner ")
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, list_area);
    f.render_widget(block.clone(), list_area);

    let inner = block.inner(list_area);

    let mut lines = Vec::new();

    // Add filter display if active
    if !filter.is_empty() {
        let filter_line = format!("Filter: {}", filter);
        lines.push(Line::raw(filter_line).style(Theme::style_accent(theme)));
        lines.push(Line::raw(""));
    }

    // Build list items
    if filtered_indices.is_empty() {
        lines.push(Line::raw("").style(Theme::style_text(theme)));
        lines.push(Line::raw("No actions match").style(Theme::style_button_inactive(theme)));
    } else {
        for (displayed_idx, &entry_idx) in filtered_indices.iter().enumerate() {
            if entry_idx >= actions.len() {
                continue;
            }

            let action = &actions[entry_idx];
            let select_mark = if displayed_idx == selected_idx { ">" } else { " " };
            let row_text = format!("{} {}", select_mark, action.name);

            let style = if displayed_idx == selected_idx {
                Theme::style_button_active(theme)
            } else {
                Theme::style_button_inactive(theme)
            };

            lines.push(Line::raw(row_text).style(style));
        }
    }

    // Show description of selected action
    if !filtered_indices.is_empty() && selected_idx < filtered_indices.len() {
        let entry_idx = filtered_indices[selected_idx];
        if entry_idx < actions.len() {
            let action = &actions[entry_idx];
            if !action.description.is_empty() {
                lines.push(Line::raw(""));
                lines.push(Line::raw(action.description.clone()).style(Theme::style_accent(theme)));
            }
        }
    }

    // Add footer with help text
    lines.push(Line::raw(""));
    lines.push(Line::raw("↑↓ = select | Enter = run | type to filter | Esc = close").style(Theme::style_accent(theme)));

    let paragraph = Paragraph::new(lines)
        .style(Theme::style_text(theme))
        .alignment(Alignment::Left);

    f.render_widget(paragraph, inner);
}

pub fn draw_dock(
    f: &mut Frame,
    area: Rect,
    active_workspace: usize,
    num_windows: usize,
    workspace_attention: &[bool],
    theme: ThemeMode,
    dock_icons: bool,
) {
    let mut dock_text = String::new();

    // Workspace indicators
    for i in 0..4 {
        let has_attention = workspace_attention.get(i).copied().unwrap_or(false);
        let ws_char = (b'1' + i as u8) as char;
        // Keep every workspace slot exactly 3 columns so dock click math (col/3) stays valid.
        if i == active_workspace {
            if has_attention {
                dock_text.push('!');
                dock_text.push(ws_char);
                dock_text.push(']');
            } else {
                dock_text.push('[');
                dock_text.push(ws_char);
                dock_text.push(']');
            }
        } else if has_attention {
            dock_text.push('!');
            dock_text.push(ws_char);
            dock_text.push(' ');
        } else {
            dock_text.push(' ');
            dock_text.push(ws_char);
            dock_text.push(' ');
        }
    }

    if dock_icons {
        dock_text.push_str("  |  1:sh  2:htop  3:top  4:bash");
    } else {
        dock_text.push_str("  |  ");

        // Window count
        if num_windows == 0 {
            dock_text.push_str("(no windows)");
        } else {
            dock_text.push_str(&format!("({} window{})", num_windows, if num_windows == 1 { "" } else { "s" }));
        }

        dock_text.push_str("  |  Ctrl+Space+? for help");
    }

    let dock_para = Paragraph::new(dock_text)
        .style(Theme::style_bar(theme))
        .alignment(Alignment::Left);

    f.render_widget(dock_para, area);
}

pub fn draw_notification(f: &mut Frame, area: Rect, notification: &Notification, theme: ThemeMode) {
    let toast_width = 40_u16;
    let toast_height = 3_u16;

    let toast_x = area.width.saturating_sub(toast_width + 2);
    let toast_y = 2;

    let toast_area = Rect {
        x: toast_x,
        y: toast_y,
        width: toast_width,
        height: toast_height,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    f.render_widget(Clear, toast_area);
    f.render_widget(block.clone(), toast_area);

    let inner = block.inner(toast_area);
    let msg_para = Paragraph::new(notification.message.clone())
        .style(Theme::style_accent(theme))
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });

    f.render_widget(msg_para, inner);
}

pub fn notification_center_panel_rect(full: Rect) -> Rect {
    let width = 60u16.min(full.width.saturating_sub(4)).max(30);
    let height = 15u16.min(full.height.saturating_sub(4)).max(10);

    let x = (full.width.saturating_sub(width)) / 2;
    let y = (full.height.saturating_sub(height)) / 2;

    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn draw_notification_center(
    f: &mut Frame,
    area: Rect,
    entries: &[String],
    theme: ThemeMode,
) {
    let block = Block::default()
        .title(" ◇ Notifications ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_style(Theme::style_accent(theme))
        .style(Theme::style_panel(theme));

    let inner = block.inner(area);
    f.render_widget(Clear, area);
    f.render_widget(block, area);

    if entries.is_empty() {
        let empty_para = Paragraph::new("(no notifications yet)")
            .style(Theme::style_text(theme))
            .alignment(Alignment::Center);
        f.render_widget(empty_para, inner);
    } else {
        let lines: Vec<Line> = entries
            .iter()
            .take(inner.height.saturating_sub(2) as usize)
            .map(|entry| {
                let truncated = if entry.len() > inner.width as usize {
                    format!(
                        "{}…",
                        entry
                            .chars()
                            .take(inner.width.saturating_sub(1) as usize)
                            .collect::<String>()
                    )
                } else {
                    entry.clone()
                };
                Line::raw(truncated).style(Theme::style_text(theme))
            })
            .collect();

        let list_para = Paragraph::new(lines);
        let list_area = Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: inner.height.saturating_sub(1),
        };
        f.render_widget(list_para, list_area);

        let footer = "Esc close · prefix n";
        let footer_para = Paragraph::new(footer)
            .style(Theme::style_accent(theme))
            .alignment(Alignment::Center);
        let footer_area = Rect {
            x: inner.x,
            y: inner.y + inner.height.saturating_sub(1),
            width: inner.width,
            height: 1,
        };
        f.render_widget(footer_para, footer_area);
    }
}

pub fn get_hints_for_mode(mode: AppMode) -> &'static str {
    match mode {
        AppMode::Normal => "Ctrl+Space = menu | Ctrl+N = new | Ctrl+C = quit | prefix = p",
        AppMode::Launcher => "type to search | ↑↓ = select | Enter = launch | Esc = close",
        AppMode::ConfirmExit => "Enter = exit | Esc = cancel",
        AppMode::Prefix => "c = shell | x = kill | r = reload | ; = runner | 1-4 = workspace | space/ = menu | [ = copy | f = float | L = layout | z = focus | h = hints | < > resize split",
        AppMode::Switcher => "type to search | ↑↓ = select | Enter = switch | x/d = kill | Esc = close",
        AppMode::Runner => "type to search | ↑↓ = select | Enter = run | Esc = close",
        AppMode::SystemInfo => "↑↓ gens | c copy | P privileged | Esc close",
        AppMode::Tray => "Esc = close",
        AppMode::ClipboardHistory => "↑↓ = select | Enter = paste | Esc = close",
        AppMode::CopyMode => "j/k = scroll | /n = search | y = yank | q = quit",
        AppMode::NotificationCenter => "Esc = close",
        AppMode::Rename => "Enter = save | Esc = cancel",
        AppMode::LayoutSelection => "type name | Enter = apply | Esc = cancel",
    }
}

pub fn draw_hints(f: &mut Frame, area: Rect, mode: AppMode, theme: ThemeMode, hints_enabled: bool) {
    if !hints_enabled {
        return;
    }

    let hints = get_hints_for_mode(mode);
    let hint_para = Paragraph::new(hints)
        .style(Theme::style_accent(theme))
        .alignment(Alignment::Left);

    f.render_widget(hint_para, area);
}

pub fn draw_wallpaper(f: &mut Frame, area: Rect, wallpaper_mode: &str, theme: ThemeMode) {
    if wallpaper_mode == "none" {
        return;
    }

    let fill_char = if wallpaper_mode == "dim" { "·" } else { "◇" };
    let fill_style = if wallpaper_mode == "dim" {
        Theme::style_panel(theme)
    } else {
        Theme::style_accent(theme)
    };

    let fill_line = Line::raw(fill_char.repeat(area.width as usize)).style(fill_style);
    let lines = vec![fill_line; area.height as usize];
    let para = Paragraph::new(lines).style(fill_style);
    f.render_widget(para, area);
}
