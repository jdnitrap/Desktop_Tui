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

pub fn yank_line(lines: &[String], row: usize) -> String {
    if row >= lines.len() {
        return String::new();
    }
    lines[row].clone()
}

pub fn count_matches(lines: &[String], query: &str) -> usize {
    if query.is_empty() || lines.is_empty() {
        return 0;
    }
    let query_chars: Vec<char> = query.to_lowercase().chars().collect();
    let qlen = query_chars.len();
    if qlen == 0 {
        return 0;
    }

    let mut count = 0;
    for line in lines {
        let line_chars: Vec<char> = line.to_lowercase().chars().collect();
        let last = line_chars.len().saturating_sub(qlen);
        for col in 0..=last {
            if line_chars[col..col + qlen] == query_chars[..] {
                count += 1;
            }
        }
    }
    count
}

pub fn find_match_index(
    lines: &[String],
    query: &str,
    from: (usize, usize),
    forward: bool,
) -> Option<usize> {
    if query.is_empty() || lines.is_empty() {
        return None;
    }

    let query_chars: Vec<char> = query.to_lowercase().chars().collect();
    let qlen = query_chars.len();
    if qlen == 0 {
        return None;
    }

    let mut match_index = 0;
    for (row, line) in lines.iter().enumerate() {
        let line_chars: Vec<char> = line.to_lowercase().chars().collect();
        let last = line_chars.len().saturating_sub(qlen);
        for col in 0..=last {
            if line_chars[col..col + qlen] == query_chars[..] {
                if forward && (row, col) > from {
                    return Some(match_index);
                }
                if !forward && (row, col) < from {
                    return Some(match_index);
                }
                match_index += 1;
            }
        }
    }
    None
}

pub fn find_match(
    lines: &[String],
    query: &str,
    from: (usize, usize),
    forward: bool,
) -> Option<(usize, usize)> {
    if query.is_empty() || lines.is_empty() {
        return None;
    }

    let query_chars: Vec<char> = query.to_lowercase().chars().collect();
    let qlen = query_chars.len();
    if qlen == 0 {
        return None;
    }
    let total_rows = lines.len();

    let line_chars = |line: &str| -> Vec<char> { line.to_lowercase().chars().collect() };

    let find_forward_in = |chars: &[char], from_col: usize| -> Option<usize> {
        if from_col >= chars.len() {
            return None;
        }
        let last = chars.len().saturating_sub(qlen);
        for col in from_col..=last {
            if chars[col..col + qlen] == query_chars[..] {
                return Some(col);
            }
        }
        None
    };

    let find_backward_in = |chars: &[char], to_col_inclusive: usize| -> Option<usize> {
        if chars.len() < qlen {
            return None;
        }
        let max_start = chars.len().saturating_sub(qlen).min(to_col_inclusive);
        for col in (0..=max_start).rev() {
            if chars[col..col + qlen] == query_chars[..] {
                return Some(col);
            }
        }
        None
    };

    if forward {
        let (start_row, start_col) = from;
        for offset in 0..total_rows {
            let row_idx = (start_row + offset) % total_rows;
            let chars = line_chars(&lines[row_idx]);
            let search_from = if row_idx == start_row && offset == 0 {
                start_col
            } else {
                0
            };
            if let Some(pos) = find_forward_in(&chars, search_from) {
                return Some((row_idx, pos));
            }
        }
    } else {
        let (start_row, start_col) = from;
        for offset in 0..total_rows {
            let row_idx = (start_row + total_rows - (offset % total_rows)) % total_rows;
            let chars = line_chars(&lines[row_idx]);
            let search_to = if row_idx == start_row && offset == 0 {
                start_col
            } else {
                chars.len().saturating_sub(1)
            };
            if let Some(pos) = find_backward_in(&chars, search_to) {
                return Some((row_idx, pos));
            }
        }
    }

    None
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

    #[test]
    fn find_match_forward_same_line() {
        let lines = vec!["hello world".into()];
        let result = find_match(&lines, "world", (0, 0), true);
        assert_eq!(result, Some((0, 6)));
    }

    #[test]
    fn find_match_forward_next_line() {
        let lines = vec!["hello".into(), "world foo".into(), "bar".into()];
        let result = find_match(&lines, "foo", (0, 0), true);
        assert_eq!(result, Some((1, 6)));
    }

    #[test]
    fn find_match_case_insensitive() {
        let lines = vec!["Hello World".into()];
        let result = find_match(&lines, "hello", (0, 0), true);
        assert_eq!(result, Some((0, 0)));
    }

    #[test]
    fn find_match_backward() {
        let lines = vec!["hello world".into(), "hello again".into()];
        let result = find_match(&lines, "hello", (1, 11), false);
        assert_eq!(result, Some((1, 0)));
    }

    #[test]
    fn find_match_wrap_forward() {
        let lines = vec!["foo bar".into(), "baz".into()];
        let result = find_match(&lines, "foo", (1, 0), true);
        assert_eq!(result, Some((0, 0)));
    }

    #[test]
    fn find_match_empty_query() {
        let lines = vec!["hello".into()];
        let result = find_match(&lines, "", (0, 0), true);
        assert_eq!(result, None);
    }

    #[test]
    fn find_match_no_match() {
        let lines = vec!["hello".into(), "world".into()];
        let result = find_match(&lines, "xyz", (0, 0), true);
        assert_eq!(result, None);
    }

    #[test]
    fn yank_entire_line() {
        let lines = vec!["hello world".into(), "foo bar".into()];
        let result = yank_line(&lines, 0);
        assert_eq!(result, "hello world");
    }

    #[test]
    fn yank_line_out_of_bounds() {
        let lines = vec!["hello".into()];
        let result = yank_line(&lines, 5);
        assert_eq!(result, "");
    }

    #[test]
    fn count_matches_simple() {
        let lines = vec!["hello hello world".into(), "hello".into()];
        let count = count_matches(&lines, "hello");
        assert_eq!(count, 3);
    }

    #[test]
    fn count_matches_case_insensitive() {
        let lines = vec!["Hello HELLO hello".into()];
        let count = count_matches(&lines, "hello");
        assert_eq!(count, 3);
    }

    #[test]
    fn count_matches_empty_query() {
        let lines = vec!["hello".into()];
        let count = count_matches(&lines, "");
        assert_eq!(count, 0);
    }
}
