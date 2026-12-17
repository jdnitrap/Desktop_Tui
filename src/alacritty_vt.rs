use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi;
use std::sync::{Arc, Mutex};

struct Size {
    columns: usize,
    screen_lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines
    }
    fn screen_lines(&self) -> usize {
        self.screen_lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Clone, Default)]
struct DtuiListener {
    title: Arc<Mutex<Option<String>>>,
    clipboard: Arc<Mutex<Option<String>>>,
    bell: Arc<Mutex<bool>>,
}

impl EventListener for DtuiListener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Title(t) => {
                if let Ok(mut g) = self.title.lock() {
                    *g = Some(t);
                }
            }
            Event::ClipboardStore(_ty, text) => {
                if let Ok(mut g) = self.clipboard.lock() {
                    *g = Some(text);
                }
            }
            Event::Bell => {
                if let Ok(mut g) = self.bell.lock() {
                    *g = true;
                }
            }
            _ => {}
        }
    }
}

/// Thin alacritty-backed VT wired into PtyPane.
pub struct AlacrittyVt {
    term: Term<DtuiListener>,
    parser: ansi::Processor,
    title: Arc<Mutex<Option<String>>>,
    clipboard: Arc<Mutex<Option<String>>>,
    bell: Arc<Mutex<bool>>,
}

impl AlacrittyVt {
    pub fn new(cols: usize, rows: usize) -> Self {
        let size = Size {
            columns: cols.max(2),
            screen_lines: rows.max(2),
        };
        let title = Arc::new(Mutex::new(None));
        let clipboard = Arc::new(Mutex::new(None));
        let bell = Arc::new(Mutex::new(false));
        let listener = DtuiListener {
            title: title.clone(),
            clipboard: clipboard.clone(),
            bell: bell.clone(),
        };
        let term = Term::new(Config::default(), &size, listener);
        Self {
            term,
            parser: ansi::Processor::new(),
            title,
            clipboard,
            bell,
        }
    }

    pub fn process_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.parser.advance(&mut self.term, b);
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let size = Size {
            columns: cols.max(2),
            screen_lines: rows.max(2),
        };
        self.term.resize(size);
    }

    /// Visible screen as lines of characters (no styling). For tests / later bridge.
    pub fn visible_text(&self) -> Vec<String> {
        let grid = self.term.grid();
        let mut lines: Vec<String> = vec![String::new(); grid.screen_lines()];
        let topmost_line = grid.topmost_line().0;

        for indexed in grid.display_iter() {
            let line_offset = indexed.point.line.0 - topmost_line;
            let line_index = line_offset as usize;
            if line_index < lines.len() {
                lines[line_index].push(indexed.cell.c);
            }
        }

        for line in &mut lines {
            while line.ends_with(' ') {
                line.pop();
            }
        }

        lines
    }

    pub fn take_title(&self) -> Option<String> {
        self.title.lock().ok().and_then(|mut g| g.take())
    }

    pub fn take_clipboard(&self) -> Option<String> {
        self.clipboard.lock().ok().and_then(|mut g| g.take())
    }

    pub fn take_bell(&self) -> bool {
        self.bell.lock().ok().map(|mut g| {
            let v = *g;
            *g = false;
            v
        }).unwrap_or(false)
    }

    /// All text lines from history top through the bottom of the screen (trim end spaces).
    /// Uses `term.grid()` line range `topmost_line()..=bottommost_line()` (or equivalent).
    pub fn history_text_lines(&self) -> Vec<String> {
        use alacritty_terminal::index::Column;

        let grid = self.term.grid();
        let topmost_line = grid.topmost_line().0;
        let bottommost_line = grid.bottommost_line().0;
        let columns = grid.columns();

        let mut lines = Vec::new();

        for line_num in topmost_line..=bottommost_line {
            let mut line = String::new();

            for col in 0..columns {
                let cell = &grid[alacritty_terminal::index::Line(line_num)][Column(col)];
                line.push(cell.c);
            }

            while line.ends_with(' ') {
                line.pop();
            }

            lines.push(line);
        }

        lines
    }

    pub fn to_terminal_grid(&self) -> crate::terminal::TerminalGrid {
        use alacritty_terminal::vte::ansi::{Color, NamedColor};
        use alacritty_terminal::term::cell::Flags;

        let grid = self.term.grid();
        let width = grid.columns();
        let height = grid.screen_lines();

        let color_map = |c: &Color| -> u32 {
            match c {
                Color::Named(nc) => match nc {
                    NamedColor::Black => 0x000000,
                    NamedColor::Red => 0xff0000,
                    NamedColor::Green => 0x00ff00,
                    NamedColor::Yellow => 0xffff00,
                    NamedColor::Blue => 0x0000ff,
                    NamedColor::Magenta => 0xff00ff,
                    NamedColor::Cyan => 0x00ffff,
                    NamedColor::White => 0xe8e0d4,
                    NamedColor::BrightBlack => 0x808080,
                    NamedColor::BrightRed => 0xff8080,
                    NamedColor::BrightGreen => 0x80ff80,
                    NamedColor::BrightYellow => 0xffff80,
                    NamedColor::BrightBlue => 0x8080ff,
                    NamedColor::BrightMagenta => 0xff80ff,
                    NamedColor::BrightCyan => 0x80ffff,
                    NamedColor::BrightWhite => 0xffffff,
                    NamedColor::Foreground => 0xe8e0d4,
                    NamedColor::Background => 0x0a0a0a,
                    NamedColor::Cursor => 0xe8e0d4,
                    _ => 0xe8e0d4,
                },
                Color::Spec(rgb) => {
                    ((rgb.r as u32) << 16) | ((rgb.g as u32) << 8) | (rgb.b as u32)
                }
                Color::Indexed(n) => {
                    let table = [
                        0x000000, 0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff,
                        0xe8e0d4, 0x808080, 0xff8080, 0x80ff80, 0xffff80, 0x8080ff, 0xff80ff,
                        0x80ffff, 0xffffff,
                    ];
                    if (*n as usize) < 16 {
                        table[*n as usize]
                    } else {
                        0xe8e0d4
                    }
                }
            }
        };

        let mut rows = Vec::with_capacity(height);
        let topmost_line = grid.topmost_line().0;

        for display_cell in grid.display_iter() {
            let line_offset = display_cell.point.line.0 - topmost_line;
            let line_index = line_offset as usize;

            while rows.len() <= line_index {
                rows.push(Vec::new());
            }

            let cell = &display_cell.cell;
            let fg = color_map(&cell.fg);
            let bg = color_map(&cell.bg);

            let bold = cell.flags.contains(Flags::BOLD) || cell.flags.contains(Flags::DIM_BOLD);
            let italic = cell.flags.contains(Flags::ITALIC);
            let underline = cell.flags.intersects(Flags::ALL_UNDERLINES);

            let style = crate::terminal::CellStyle {
                foreground: fg,
                background: bg,
                bold,
                italic,
                underline,
            };

            rows[line_index].push(crate::terminal::Cell {
                c: cell.c,
                style,
            });
        }

        for row in &mut rows {
            while row.len() < width {
                row.push(crate::terminal::Cell {
                    c: ' ',
                    style: crate::terminal::CellStyle::default(),
                });
            }
            row.truncate(width);
        }

        while rows.len() < height {
            rows.push(vec![
                crate::terminal::Cell {
                    c: ' ',
                    style: crate::terminal::CellStyle::default(),
                };
                width
            ]);
        }
        rows.truncate(height);

        crate::terminal::TerminalGrid {
            rows,
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeds_plain_text() {
        let mut vt = AlacrittyVt::new(80, 24);
        vt.process_bytes(b"hello");
        let lines = vt.visible_text();
        assert!(lines[0].starts_with("hello"), "{:?}", lines[0]);
    }

    #[test]
    fn cup_and_text() {
        let mut vt = AlacrittyVt::new(80, 24);
        // ESC [ 2 ; 1 H  then XYZ
        vt.process_bytes(b"\x1b[2;1HXYZ");
        let lines = vt.visible_text();
        assert!(lines[1].starts_with("XYZ"), "{:?}", lines[1]);
    }

    #[test]
    fn osc_52_clipboard_via_event_listener() {
        let mut vt = AlacrittyVt::new(80, 24);
        // OSC 52 ; c ; base64("hi") BEL  — base64("hi") = "aGk="
        vt.process_bytes(b"\x1b]52;c;aGk=\x07");
        assert_eq!(vt.take_clipboard(), Some("hi".to_string()));
    }

    #[test]
    fn bel_sets_take_bell() {
        let mut vt = AlacrittyVt::new(80, 24);
        vt.process_bytes(b"\x07");
        assert!(vt.take_bell());
        assert!(!vt.take_bell());
    }

    #[test]
    fn history_text_includes_scrolled_lines() {
        let mut vt = AlacrittyVt::new(20, 5);
        // Feed more than 5 lines of text with newlines so history grows
        for i in 0..20 {
            vt.process_bytes(format!("line-{i}\n").as_bytes());
        }
        let lines = vt.history_text_lines();
        assert!(lines.len() > 5, "expected history beyond viewport, got {}", lines.len());
        assert!(lines.iter().any(|l| l.contains("line-0")) || lines.iter().any(|l| l.contains("line-1")));
    }
}
