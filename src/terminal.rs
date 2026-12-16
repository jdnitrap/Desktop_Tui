use serde::{Deserialize, Serialize};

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
