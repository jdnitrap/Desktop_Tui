use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::cmp;
use base64::Engine;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct CellStyle {
    pub foreground: u32,
    pub background: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Default for CellStyle {
    fn default() -> Self {
        CellStyle {
            foreground: 0xe8e0d4,
            background: 0x0a0a0a,
            bold: false,
            italic: false,
            underline: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Cell {
    pub c: char,
    pub style: CellStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalGrid {
    pub rows: Vec<Vec<Cell>>,
    pub width: usize,
    pub height: usize,
}

impl TerminalGrid {
    pub fn new(width: usize, height: usize) -> Self {
        let blank = Cell {
            c: ' ',
            style: CellStyle::default(),
        };
        let rows = (0..height)
            .map(|_| vec![blank; width])
            .collect();
        TerminalGrid {
            rows,
            width,
            height,
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        let blank = Cell {
            c: ' ',
            style: CellStyle::default(),
        };
        self.rows.truncate(height);
        while self.rows.len() < height {
            self.rows.push(vec![blank; width]);
        }
        for row in &mut self.rows {
            row.truncate(width);
            while row.len() < width {
                row.push(blank);
            }
        }
        self.width = width;
        self.height = height;
    }
}

pub struct TerminalState {
    grid: RefCell<TerminalGrid>,
    cursor_x: RefCell<usize>,
    cursor_y: RefCell<usize>,
    current_style: RefCell<CellStyle>,
    escape_seq: RefCell<Vec<u8>>,
    /// Last OSC 0/2 window title from the child, if any.
    title: RefCell<Option<String>>,
    /// OSC 52 clipboard text from the child.
    clipboard: RefCell<Option<String>>,
}

impl TerminalState {
    pub fn new(width: usize, height: usize) -> Self {
        TerminalState {
            grid: RefCell::new(TerminalGrid::new(width, height)),
            cursor_x: RefCell::new(0),
            cursor_y: RefCell::new(0),
            current_style: RefCell::new(CellStyle::default()),
            escape_seq: RefCell::new(Vec::new()),
            title: RefCell::new(None),
            clipboard: RefCell::new(None),
        }
    }

    pub fn process_byte(&self, byte: u8) {
        let mut seq = self.escape_seq.borrow_mut();

        if byte == 0x1b {
            seq.clear();
            seq.push(byte);
            return;
        }

        if !seq.is_empty() {
            seq.push(byte);

            // OSC: ESC ] ... BEL or ST (ESC \)
            if seq.len() >= 2 && seq[1] == b']' {
                if byte == 0x07 {
                    let owned = seq.clone();
                    seq.clear();
                    drop(seq);
                    self.process_osc(&owned);
                } else if byte == b'\\' && seq.len() >= 3 && seq[seq.len() - 2] == 0x1b {
                    let owned = seq.clone();
                    seq.clear();
                    drop(seq);
                    self.process_osc(&owned);
                } else if seq.len() > 512 {
                    seq.clear();
                }
                return;
            }

            // CSI / other ESC sequences ending in final byte
            if seq.len() > 100 {
                seq.clear();
                return;
            }

            if seq.len() >= 3 && seq[1] == b'[' {
                // CSI final bytes are @A–Z except intermediates
                if (0x40..=0x7e).contains(&byte) {
                    let owned = seq.clone();
                    seq.clear();
                    drop(seq);
                    self.process_csi(&owned);
                }
                return;
            }

            // ESC + single char (e.g. ESC 7 / ESC 8) — ignore for now
            if seq.len() == 2 && seq[1] != b'[' && seq[1] != b']' {
                seq.clear();
            }
            return;
        }

        match byte {
            b'\r' => *self.cursor_x.borrow_mut() = 0,
            b'\n' => self.line_feed(),
            b'\x08' => {
                let mut cx = self.cursor_x.borrow_mut();
                if *cx > 0 {
                    *cx -= 1;
                }
            }
            b'\t' => {
                let mut cx = self.cursor_x.borrow_mut();
                let w = self.grid.borrow().width;
                *cx = (*cx + 8) / 8 * 8;
                if *cx >= w {
                    *cx = w.saturating_sub(1);
                }
            }
            b'\x07' => {} // BEL
            c if (32..127).contains(&c) => self.write_cell(c as char),
            _ => {}
        }
    }

    pub fn get_grid(&self) -> TerminalGrid {
        self.grid.borrow().clone()
    }

    pub fn get_title(&self) -> Option<String> {
        self.title.borrow().clone()
    }

    pub fn take_clipboard(&self) -> Option<String> {
        self.clipboard.borrow_mut().take()
    }

    fn process_osc(&self, seq: &[u8]) {
        // seq is ESC ] ... BEL or ESC ] ... ESC \
        if seq.len() < 4 {
            return;
        }
        let end = if seq.last() == Some(&0x07) {
            seq.len() - 1
        } else if seq.len() >= 2 && seq[seq.len() - 2] == 0x1b {
            seq.len() - 2
        } else {
            return;
        };
        let body = String::from_utf8_lossy(&seq[2..end]);
        // OSC 0 ; title  or  OSC 2 ; title
        if let Some((code, rest)) = body.split_once(';') {
            if code == "0" || code == "2" {
                let t = rest.trim();
                if !t.is_empty() {
                    *self.title.borrow_mut() = Some(t.to_string());
                }
            } else if code == "52" {
                // OSC 52 ; c ; <base64>  or  OSC 52 ; p ; <base64>  etc.
                // Extract base64 from the last semicolon-separated part.
                if let Some(b64_part) = rest.rsplit(';').next() {
                    let b64 = b64_part.trim();
                    if !b64.is_empty() && b64 != "?" {
                        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(b64) {
                            if let Ok(text) = String::from_utf8(decoded) {
                                *self.clipboard.borrow_mut() = Some(text);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn resize(&self, width: usize, height: usize) {
        self.grid.borrow_mut().resize(width, height);
        let mut cx = self.cursor_x.borrow_mut();
        let mut cy = self.cursor_y.borrow_mut();
        *cx = cmp::min(*cx, width.saturating_sub(1));
        *cy = cmp::min(*cy, height.saturating_sub(1));
    }

    fn line_feed(&self) {
        let mut cy = self.cursor_y.borrow_mut();
        let h = self.grid.borrow().height;
        if *cy + 1 >= h {
            let mut grid = self.grid.borrow_mut();
            let width = grid.width;
            if !grid.rows.is_empty() {
                grid.rows.remove(0);
                grid.rows.push(vec![
                    Cell {
                        c: ' ',
                        style: CellStyle::default(),
                    };
                    width
                ]);
            }
            *cy = h.saturating_sub(1);
        } else {
            *cy += 1;
        }
    }

    fn write_cell(&self, c: char) {
        let mut grid = self.grid.borrow_mut();
        let mut cx = self.cursor_x.borrow_mut();
        let mut cy = self.cursor_y.borrow_mut();
        let style = *self.current_style.borrow();

        if *cy < grid.height && *cx < grid.width {
            grid.rows[*cy][*cx] = Cell { c, style };
            *cx += 1;
            if *cx >= grid.width {
                *cx = 0;
                drop(cx);
                drop(cy);
                drop(grid);
                self.line_feed();
            }
        }
    }

    fn process_csi(&self, seq: &[u8]) {
        if seq.len() < 3 {
            return;
        }
        let final_byte = seq[seq.len() - 1];
        let params = String::from_utf8_lossy(&seq[2..seq.len() - 1]);
        let nums: Vec<usize> = params
            .split(';')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        let n = |i: usize, default: usize| nums.get(i).copied().unwrap_or(default);

        match final_byte {
            b'm' => {
                if nums.is_empty() {
                    self.handle_sgr(0);
                } else {
                    for code in &nums {
                        self.handle_sgr(*code as u32);
                    }
                }
            }
            b'H' | b'f' => {
                let row = n(0, 1);
                let col = n(1, 1);
                let grid = self.grid.borrow();
                *self.cursor_y.borrow_mut() =
                    cmp::min(row.saturating_sub(1), grid.height.saturating_sub(1));
                *self.cursor_x.borrow_mut() =
                    cmp::min(col.saturating_sub(1), grid.width.saturating_sub(1));
            }
            b'A' => {
                let mut cy = self.cursor_y.borrow_mut();
                *cy = cy.saturating_sub(n(0, 1));
            }
            b'B' => {
                let h = self.grid.borrow().height;
                let mut cy = self.cursor_y.borrow_mut();
                *cy = cmp::min(*cy + n(0, 1), h.saturating_sub(1));
            }
            b'C' => {
                let w = self.grid.borrow().width;
                let mut cx = self.cursor_x.borrow_mut();
                *cx = cmp::min(*cx + n(0, 1), w.saturating_sub(1));
            }
            b'D' => {
                let mut cx = self.cursor_x.borrow_mut();
                *cx = cx.saturating_sub(n(0, 1));
            }
            b'G' => {
                let w = self.grid.borrow().width;
                let col = n(0, 1);
                *self.cursor_x.borrow_mut() = cmp::min(col.saturating_sub(1), w.saturating_sub(1));
            }
            b'J' => self.erase_display(n(0, 0)),
            b'K' => self.erase_line(n(0, 0)),
            _ => {}
        }
    }

    fn erase_line(&self, mode: usize) {
        let mut grid = self.grid.borrow_mut();
        let cy = *self.cursor_y.borrow();
        let cx = *self.cursor_x.borrow();
        if cy >= grid.height {
            return;
        }
        let blank = Cell {
            c: ' ',
            style: CellStyle::default(),
        };
        let row = &mut grid.rows[cy];
        match mode {
            0 => {
                // cursor to end of line
                for cell in row.iter_mut().skip(cx) {
                    *cell = blank;
                }
            }
            1 => {
                // start of line to cursor
                for cell in row.iter_mut().take(cx + 1) {
                    *cell = blank;
                }
            }
            2 => {
                for cell in row.iter_mut() {
                    *cell = blank;
                }
            }
            _ => {}
        }
    }

    fn erase_display(&self, mode: usize) {
        let mut grid = self.grid.borrow_mut();
        let cy = *self.cursor_y.borrow();
        let cx = *self.cursor_x.borrow();
        let blank = Cell {
            c: ' ',
            style: CellStyle::default(),
        };
        match mode {
            0 => {
                // cursor to end of screen
                if cy < grid.height {
                    for cell in grid.rows[cy].iter_mut().skip(cx) {
                        *cell = blank;
                    }
                    for row in grid.rows.iter_mut().skip(cy + 1) {
                        for cell in row.iter_mut() {
                            *cell = blank;
                        }
                    }
                }
            }
            1 => {
                for row in grid.rows.iter_mut().take(cy) {
                    for cell in row.iter_mut() {
                        *cell = blank;
                    }
                }
                if cy < grid.height {
                    for cell in grid.rows[cy].iter_mut().take(cx + 1) {
                        *cell = blank;
                    }
                }
            }
            2 | 3 => {
                for row in &mut grid.rows {
                    for cell in row {
                        *cell = blank;
                    }
                }
                *self.cursor_x.borrow_mut() = 0;
                *self.cursor_y.borrow_mut() = 0;
            }
            _ => {}
        }
    }

    fn handle_sgr(&self, code: u32) {
        let mut style = self.current_style.borrow_mut();
        match code {
            0 => *style = CellStyle::default(),
            1 => style.bold = true,
            3 => style.italic = true,
            4 => style.underline = true,
            22 => style.bold = false,
            23 => style.italic = false,
            24 => style.underline = false,
            30 => style.foreground = 0x000000,
            31 => style.foreground = 0xff0000,
            32 => style.foreground = 0x00ff00,
            33 => style.foreground = 0xffff00,
            34 => style.foreground = 0x0000ff,
            35 => style.foreground = 0xff00ff,
            36 => style.foreground = 0x00ffff,
            37 | 39 => style.foreground = 0xe8e0d4,
            40 => style.background = 0x000000,
            41 => style.background = 0xff0000,
            42 => style.background = 0x00ff00,
            43 => style.background = 0xffff00,
            44 => style.background = 0x0000ff,
            45 => style.background = 0xff00ff,
            46 => style.background = 0x00ffff,
            47 | 49 => style.background = 0x0a0a0a,
            90..=97 => {
                let bright = [
                    0x808080, 0xff8080, 0x80ff80, 0xffff80, 0x8080ff, 0xff80ff, 0x80ffff, 0xffffff,
                ];
                style.foreground = bright[(code - 90) as usize];
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_osc_52_clipboard() {
        let term = TerminalState::new(80, 24);

        // OSC 52 ; c ; <base64("hi")> BEL
        // base64("hi") = "aGk="
        let seq = b"\x1b]52;c;aGk=\x07";
        for &byte in seq {
            term.process_byte(byte);
        }

        assert_eq!(term.take_clipboard(), Some("hi".to_string()));
    }
}
