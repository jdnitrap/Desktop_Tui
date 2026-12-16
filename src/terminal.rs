use serde::{Deserialize, Serialize};
use std::cmp;
use std::cell::RefCell;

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
            foreground: 0xffffff,
            background: 0x000000,
            bold: false,
            italic: false,
            underline: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
        let rows = (0..height)
            .map(|_| {
                (0..width)
                    .map(|_| Cell {
                        c: ' ',
                        style: CellStyle::default(),
                    })
                    .collect()
            })
            .collect();
        TerminalGrid {
            rows,
            width,
            height,
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.rows.clear();
        self.rows = (0..height)
            .map(|_| {
                (0..width)
                    .map(|_| Cell {
                        c: ' ',
                        style: CellStyle::default(),
                    })
                    .collect()
            })
            .collect();
    }
}

pub struct TerminalState {
    grid: RefCell<TerminalGrid>,
    cursor_x: RefCell<usize>,
    cursor_y: RefCell<usize>,
    current_style: RefCell<CellStyle>,
    escape_seq: RefCell<Vec<u8>>,
}

impl TerminalState {
    pub fn new(width: usize, height: usize) -> Self {
        TerminalState {
            grid: RefCell::new(TerminalGrid::new(width, height)),
            cursor_x: RefCell::new(0),
            cursor_y: RefCell::new(0),
            current_style: RefCell::new(CellStyle::default()),
            escape_seq: RefCell::new(Vec::new()),
        }
    }

    pub fn process_byte(&self, byte: u8) {
        let mut seq = self.escape_seq.borrow_mut();
        
        if byte == 0x1b {
            seq.clear();
            seq.push(byte);
        } else if !seq.is_empty() {
            seq.push(byte);
            if seq.len() > 100 || (seq.len() > 2 && byte.is_ascii_alphabetic()) {
                self.process_escape_sequence(&seq);
                seq.clear();
            }
        } else {
            match byte {
                b'\r' => *self.cursor_x.borrow_mut() = 0,
                b'\n' => {
                    *self.cursor_x.borrow_mut() = 0;
                    let mut cy = self.cursor_y.borrow_mut();
                    *cy = cmp::min(*cy + 1, self.grid.borrow().height.saturating_sub(1));
                }
                b'\x08' => {
                    let mut cx = self.cursor_x.borrow_mut();
                    if *cx > 0 {
                        *cx -= 1;
                    }
                }
                c if c >= 32 && c < 127 => {
                    self.write_cell(c as char);
                }
                _ => {}
            }
        }
    }

    pub fn get_grid(&self) -> TerminalGrid {
        self.grid.borrow().clone()
    }

    pub fn resize(&self, width: usize, height: usize) {
        self.grid.borrow_mut().resize(width, height);
        let mut cx = self.cursor_x.borrow_mut();
        let mut cy = self.cursor_y.borrow_mut();
        *cx = cmp::min(*cx, width.saturating_sub(1));
        *cy = cmp::min(*cy, height.saturating_sub(1));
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
                *cy = cmp::min(*cy + 1, grid.height.saturating_sub(1));
            }
        }
    }

    fn process_escape_sequence(&self, seq: &[u8]) {
        if seq.len() < 2 {
            return;
        }

        if seq[1] == b'[' {
            if seq.len() < 3 {
                return;
            }

            if seq[seq.len() - 1] == b'm' {
                self.process_sgr(seq);
            } else if seq[seq.len() - 1] == b'H' || seq[seq.len() - 1] == b'f' {
                self.process_cursor_move(seq);
            } else if seq[seq.len() - 1] == b'J' {
                self.process_clear(seq);
            }
        }
    }

    fn process_sgr(&self, seq: &[u8]) {
        let s = String::from_utf8_lossy(&seq[2..seq.len() - 1]);
        for part in s.split(';') {
            if let Ok(code) = part.parse::<u32>() {
                self.handle_sgr(code);
            }
        }
    }

    fn process_cursor_move(&self, seq: &[u8]) {
        let s = String::from_utf8_lossy(&seq[2..seq.len() - 1]);
        let parts: Vec<&str> = s.split(';').collect();
        if !parts.is_empty() {
            let row = parts[0].parse::<usize>().unwrap_or(1);
            let col = if parts.len() > 1 {
                parts[1].parse::<usize>().unwrap_or(1)
            } else {
                1
            };
            let grid = self.grid.borrow();
            *self.cursor_y.borrow_mut() = cmp::min(row.saturating_sub(1), grid.height.saturating_sub(1));
            *self.cursor_x.borrow_mut() = cmp::min(col.saturating_sub(1), grid.width.saturating_sub(1));
        }
    }

    fn process_clear(&self, seq: &[u8]) {
        let s = String::from_utf8_lossy(&seq[2..seq.len() - 1]);
        let mode: u32 = s.parse().unwrap_or(0);
        if mode == 2 {
            let mut grid = self.grid.borrow_mut();
            for row in &mut grid.rows {
                for cell in row {
                    cell.c = ' ';
                    cell.style = CellStyle::default();
                }
            }
        }
    }

    fn handle_sgr(&self, code: u32) {
        let mut style = self.current_style.borrow_mut();
        match code {
            0 => *style = CellStyle::default(),
            1 => style.bold = true,
            3 => style.italic = true,
            4 => style.underline = true,
            30 => style.foreground = 0x000000,
            31 => style.foreground = 0xff0000,
            32 => style.foreground = 0x00ff00,
            33 => style.foreground = 0xffff00,
            34 => style.foreground = 0x0000ff,
            35 => style.foreground = 0xff00ff,
            36 => style.foreground = 0x00ffff,
            37 => style.foreground = 0xffffff,
            40 => style.background = 0x000000,
            41 => style.background = 0xff0000,
            42 => style.background = 0x00ff00,
            43 => style.background = 0xffff00,
            44 => style.background = 0x0000ff,
            45 => style.background = 0xff00ff,
            46 => style.background = 0x00ffff,
            47 => style.background = 0xffffff,
            _ => {}
        }
    }
}
