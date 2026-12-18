#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsKind {
    Kitty,
    Sixel,
}

/// Scan a byte chunk for Kitty APC (`\x1b_G` … `\x1b\\` or BEL) or Sixel DCS (`\x1bP` … `q` … ST).
/// Returns kinds found (deduped). Only detects complete sequences in this chunk.
pub fn scan_graphics(bytes: &[u8]) -> Vec<GraphicsKind> {
    let mut kinds = Vec::new();
    let mut has_kitty = false;
    let mut has_sixel = false;

    let mut i = 0;
    while i < bytes.len() {
        // Check for Kitty APC: ESC _ G ... ST (ST = ESC \ or BEL)
        if i + 2 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'_' && bytes[i + 2] == b'G' {
            if !has_kitty {
                has_kitty = true;
                kinds.push(GraphicsKind::Kitty);
            }
            // Skip to the end of sequence: look for ESC \ or BEL
            i += 3;
            while i < bytes.len() {
                if bytes[i] == 0x07 {
                    i += 1;
                    break;
                }
                if i + 1 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'\\' {
                    i += 2;
                    break;
                }
                i += 1;
            }
        }
        // Check for Sixel DCS: ESC P ... q ... ST (ST = ESC \)
        else if i + 1 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'P' {
            // Look ahead for 'q' to confirm it's Sixel
            let mut j = i + 2;
            let mut found_q = false;
            while j < bytes.len() && j < i + 20 {
                if bytes[j] == b'q' {
                    found_q = true;
                    break;
                }
                if bytes[j] == 0x1b || bytes[j] == 0x07 {
                    break;
                }
                j += 1;
            }
            if found_q && !has_sixel {
                has_sixel = true;
                kinds.push(GraphicsKind::Sixel);
            }
            // Skip to the end of sequence: look for ESC \
            i += 2;
            while i < bytes.len() {
                if i + 1 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'\\' {
                    i += 2;
                    break;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }

    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kitty_minimal() {
        let kitty_seq = b"\x1b_Ga=T,f=100,s=1,v=1,m=0;AAAA\x1b\\";
        let result = scan_graphics(kitty_seq);
        assert_eq!(result, vec![GraphicsKind::Kitty]);
    }

    #[test]
    fn test_sixel_minimal() {
        let sixel_seq = b"\x1bPq\"1;1;1;1#0;2;0;0;0#0~~~\x1b\\";
        let result = scan_graphics(sixel_seq);
        assert_eq!(result, vec![GraphicsKind::Sixel]);
    }

    #[test]
    fn test_no_graphics() {
        let normal_text = b"hello world";
        let result = scan_graphics(normal_text);
        assert!(result.is_empty());
    }

    #[test]
    fn test_csi_colors_no_match() {
        let csi_seq = b"\x1b[31mred text\x1b[0m";
        let result = scan_graphics(csi_seq);
        assert!(result.is_empty());
    }

    #[test]
    fn test_kitty_with_bel_terminator() {
        let kitty_seq = b"\x1b_Ga=T;data\x07";
        let result = scan_graphics(kitty_seq);
        assert_eq!(result, vec![GraphicsKind::Kitty]);
    }

    #[test]
    fn test_mixed_graphics() {
        let mut mixed = Vec::new();
        mixed.extend_from_slice(b"hello ");
        mixed.extend_from_slice(b"\x1b_Ga=T;AA\x1b\\");
        mixed.extend_from_slice(b" world ");
        mixed.extend_from_slice(b"\x1bPq\"1;1#0~\x1b\\");

        let result = scan_graphics(&mixed);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&GraphicsKind::Kitty));
        assert!(result.contains(&GraphicsKind::Sixel));
    }

    #[test]
    fn test_duplicate_kitty() {
        let mut doubled = Vec::new();
        doubled.extend_from_slice(b"\x1b_Ga=T;AA\x1b\\");
        doubled.extend_from_slice(b"\x1b_Ga=T;BB\x1b\\");

        let result = scan_graphics(&doubled);
        assert_eq!(result, vec![GraphicsKind::Kitty]);
    }
}

/// Build a small ASCII preview (max 8 rows × 16 cols of half-blocks or simple chars)
/// from a Kitty or Sixel graphics sequence. Returns placeholder with size info if decodable,
/// or None if not graphics.
pub fn preview_graphics(bytes: &[u8]) -> Option<(GraphicsKind, Vec<String>)> {
    let kinds = scan_graphics(bytes);
    if kinds.is_empty() {
        return None;
    }

    let kind = kinds[0];
    
    match kind {
        GraphicsKind::Kitty => preview_kitty(bytes),
        GraphicsKind::Sixel => preview_sixel(bytes),
    }
}

fn preview_kitty(bytes: &[u8]) -> Option<(GraphicsKind, Vec<String>)> {
    // Look for Kitty APC: ESC _ ... ESC \
    let start = bytes.windows(2).position(|w| w == b"\x1b_")?;
    let end = bytes[start + 2..].windows(2).position(|w| w == b"\x1b\\")?;
    let apc_body = &bytes[start + 2..start + 2 + end];

    // Kitty keys are comma- or semicolon-separated: G a=T,s=12,v=8;payload
    let mut width = 0;
    let mut height = 0;
    for part in apc_body.split(|&b| b == b';' || b == b',') {
        let part = if part.first() == Some(&b'G') {
            &part[1..]
        } else {
            part
        };
        if part.len() >= 3 && part[1] == b'=' {
            if part[0] == b's' {
                if let Ok(s) = std::str::from_utf8(&part[2..]) {
                    if let Ok(w) = s.parse::<usize>() {
                        width = w;
                    }
                }
            } else if part[0] == b'v' {
                if let Ok(s) = std::str::from_utf8(&part[2..]) {
                    if let Ok(h) = s.parse::<usize>() {
                        height = h;
                    }
                }
            }
        }
    }

    // Half-block pattern, max 8×16 cells. Small s/v treated as cell counts; large as pixels.
    let preview_height = if height == 0 {
        2
    } else if height <= 8 {
        height
    } else {
        ((height + 31) / 32).clamp(2, 8)
    };
    let preview_width = if width == 0 {
        4
    } else if width <= 16 {
        width
    } else {
        ((width + 15) / 16).clamp(4, 16)
    };

    let mut lines = Vec::new();
    
    // Add header with size
    if width > 0 && height > 0 {
        lines.push(format!("Kitty ~{}x{}", width, height));
    } else {
        lines.push("Kitty graphic".to_string());
    }

    // Add half-block pattern
    let blocks = vec!["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    for row in 0..preview_height {
        let mut line = String::new();
        for col in 0..preview_width {
            let idx = (row + col) % blocks.len();
            line.push_str(blocks[idx]);
        }
        lines.push(line);
    }

    Some((GraphicsKind::Kitty, lines))
}

fn preview_sixel(bytes: &[u8]) -> Option<(GraphicsKind, Vec<String>)> {
    // Simple placeholder for Sixel
    let lines = vec!["[Sixel graphics]".to_string()];
    Some((GraphicsKind::Sixel, lines))
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn test_preview_kitty_with_size() {
        let kitty_seq = b"\x1b_Ga=T;s=256;v=200;data\x1b\\";
        let result = preview_graphics(kitty_seq);
        assert!(result.is_some());
        let (kind, lines) = result.unwrap();
        assert_eq!(kind, GraphicsKind::Kitty);
        assert!(!lines.is_empty());
        assert!(lines[0].contains("256"));
        assert!(lines[0].contains("200"));
    }

    #[test]
    fn test_preview_sixel() {
        let sixel_seq = b"\x1bPq\"1;1;1;1#0;2;0;0;0#0~~~\x1b\\";
        let result = preview_graphics(sixel_seq);
        assert!(result.is_some());
        let (kind, lines) = result.unwrap();
        assert_eq!(kind, GraphicsKind::Sixel);
        assert_eq!(lines[0], "[Sixel graphics]");
    }

    #[test]
    fn test_preview_plain_text() {
        let plain = b"hello world";
        let result = preview_graphics(plain);
        assert!(result.is_none());
    }
}
