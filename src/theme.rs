use ratatui::style::{Color, Modifier, Style};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Night,
    Print,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            ThemeMode::Night => ThemeMode::Print,
            ThemeMode::Print => ThemeMode::Night,
        }
    }
}

use std::fmt;

impl fmt::Display for ThemeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ThemeMode::Night => write!(f, "night"),
            ThemeMode::Print => write!(f, "print"),
        }
    }
}
impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Night
    }
}

pub struct Theme;

impl Theme {
    pub fn bg_deep(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(5, 5, 5),
            ThemeMode::Print => Color::Rgb(246, 239, 227),
        }
    }

    pub fn bg(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(10, 10, 10),
            ThemeMode::Print => Color::Rgb(246, 239, 227),
        }
    }

    pub fn bg_raised(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(18, 18, 18),
            ThemeMode::Print => Color::Rgb(251, 246, 238),
        }
    }

    pub fn bg_hover(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(26, 22, 18),
            ThemeMode::Print => Color::Rgb(246, 239, 227),
        }
    }

    pub fn bg_active(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(36, 28, 20),
            ThemeMode::Print => Color::Rgb(246, 239, 227),
        }
    }

    pub fn border(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(58, 48, 40),
            ThemeMode::Print => Color::Rgb(201, 184, 160),
        }
    }

    pub fn line(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(74, 64, 52),
            ThemeMode::Print => Color::Rgb(201, 184, 160),
        }
    }

    pub fn line_strong(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(201, 160, 106),
            ThemeMode::Print => Color::Rgb(110, 86, 68),
        }
    }

    pub fn fg(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(232, 224, 212),
            ThemeMode::Print => Color::Rgb(42, 34, 28),
        }
    }

    pub fn fg_strong(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(255, 248, 240),
            ThemeMode::Print => Color::Rgb(20, 14, 10),
        }
    }

    pub fn fg_muted(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(184, 168, 152),
            ThemeMode::Print => Color::Rgb(90, 74, 60),
        }
    }

    pub fn fg_faint(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(122, 110, 98),
            ThemeMode::Print => Color::Rgb(122, 106, 88),
        }
    }

    pub fn accent(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(232, 168, 90),
            ThemeMode::Print => Color::Rgb(184, 92, 56),
        }
    }

    pub fn accent_strong(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(245, 200, 120),
            ThemeMode::Print => Color::Rgb(143, 64, 40),
        }
    }

    pub fn accent_fill(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(212, 137, 58),
            ThemeMode::Print => Color::Rgb(184, 92, 56),
        }
    }

    pub fn on_accent(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(10, 10, 10),
            ThemeMode::Print => Color::Rgb(255, 248, 240),
        }
    }

    pub fn ok(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(143, 191, 122),
            ThemeMode::Print => Color::Rgb(61, 107, 56),
        }
    }

    pub fn warn(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(240, 200, 112),
            ThemeMode::Print => Color::Rgb(138, 98, 0),
        }
    }

    pub fn err(mode: ThemeMode) -> Color {
        match mode {
            ThemeMode::Night => Color::Rgb(232, 120, 106),
            ThemeMode::Print => Color::Rgb(168, 50, 40),
        }
    }

    pub fn style_text(mode: ThemeMode) -> Style {
        Style::default().fg(Self::fg(mode)).bg(Self::bg(mode))
    }

    pub fn style_bar(mode: ThemeMode) -> Style {
        Style::default()
            .fg(Self::fg(mode))
            .bg(Self::bg_raised(mode))
    }

    pub fn style_accent(mode: ThemeMode) -> Style {
        Style::default()
            .fg(Self::accent(mode))
            .add_modifier(Modifier::BOLD)
    }

    pub fn style_accent_bg(mode: ThemeMode) -> Style {
        Style::default()
            .fg(Self::on_accent(mode))
            .bg(Self::accent(mode))
    }

    pub fn style_button_active(mode: ThemeMode) -> Style {
        Style::default()
            .fg(Self::on_accent(mode))
            .bg(Self::accent(mode))
    }

    pub fn style_button_inactive(mode: ThemeMode) -> Style {
        Style::default()
            .fg(Self::fg_muted(mode))
            .bg(Self::bg_hover(mode))
    }

    pub fn style_panel(mode: ThemeMode) -> Style {
        Style::default()
            .fg(Self::fg(mode))
            .bg(Self::bg_raised(mode))
    }

    pub fn style_border(mode: ThemeMode) -> Style {
        Style::default().fg(Self::border(mode))
    }

    pub fn config_dir() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".config/desktop-tui")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }
}
