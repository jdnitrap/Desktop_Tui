//! Visible-pane copy mode helpers (no scrollback yet).

use crate::ipc::WindowSnapshot;

/// Normalize selection endpoints and extract text between them (inclusive).
/// Multi-line: full middle lines; first/last clipped to columns.
pub fn yank_selection(lines: &[String], a: (usize, usize), b: (usize, usize)) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let (r1, c1) = a;
    let (r2, c2) = b;
    let (start_row, start_col, end_row, end_col) = if (r1, c1) <= (r2, c2) {
        (r1, c1, r2, c2)
    } else {
        (r2, c2, r1, c1)
    };

    let mut out = String::new();
    for row in start_row..=end_row {
        if row >= lines.len() {
            break;
        }
        let line = &lines[row];
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            if row < end_row {
                out.push('\n');
            }
            continue;
        }
        let sc = if row == start_row {
            start_col.min(chars.len().saturating_sub(1))
        } else {
            0
        };
        let ec = if row == end_row {
            end_col.min(chars.len().saturating_sub(1))
        } else {
            chars.len().saturating_sub(1)
        };
        if sc <= ec {
            out.extend(chars[sc..=ec].iter().copied());
        }
        if row < end_row {
            out.push('\n');
        }
    }
    out
}

pub fn snapshot_window_lines(window: &WindowSnapshot) -> Vec<String> {
    if let Some(grid) = &window.grid {
        grid.rows
            .iter()
            .map(|row| {
                let s: String = row.iter().map(|c| c.c).collect();
                s.trim_end().to_string()
            })
            .collect()
    } else if let Some(buffer) = &window.screen_buffer {
        buffer.lines().map(|l| l.to_string()).collect()
    } else {
        Vec::new()
    }
}

pub fn clamp_cursor(lines: &[String], row: usize, col: usize) -> (usize, usize) {
    if lines.is_empty() {
        return (0, 0);
    }
    let row = row.min(lines.len() - 1);
    let len = lines[row].chars().count();
    let col = if len == 0 { 0 } else { col.min(len - 1) };
    (row, col)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yank_two_line_range() {
        let lines = vec!["abcdef".into(), "ghijkl".into()];
        let text = yank_selection(&lines, (0, 1), (1, 2));
        assert_eq!(text, "bcdef\nghi");
    }

    #[test]
    fn yank_single_char() {
        let lines = vec!["hello".into()];
        assert_eq!(yank_selection(&lines, (0, 1), (0, 1)), "e");
    }
}
