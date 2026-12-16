use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi;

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

/// Thin alacritty-backed VT (not wired into PtyPane yet).
pub struct AlacrittyVt {
    term: Term<VoidListener>,
    parser: ansi::Processor,
}

impl AlacrittyVt {
    pub fn new(cols: usize, rows: usize) -> Self {
        let size = Size {
            columns: cols.max(2),
            screen_lines: rows.max(2),
        };
        let term = Term::new(Config::default(), &size, VoidListener);
        Self {
            term,
            parser: ansi::Processor::new(),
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
}
