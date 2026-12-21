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
/// Extract the first complete graphics sequence (Kitty APC or Sixel DCS) from bytes.
/// Returns (GraphicsKind, complete_sequence_bytes) or None if no complete sequence found.
pub fn extract_graphics_sequence(bytes: &[u8]) -> Option<(GraphicsKind, Vec<u8>)> {
    let mut i = 0;
    while i < bytes.len() {
        // Check for Kitty APC: ESC _ G ... ST (ST = ESC \ or BEL)
        if i + 2 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'_' && bytes[i + 2] == b'G' {
            let start = i;
            i += 3;
            while i < bytes.len() {
                if bytes[i] == 0x07 {
                    i += 1;
                    return Some((GraphicsKind::Kitty, bytes[start..i].to_vec()));
                }
                if i + 1 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'\\' {
                    i += 2;
                    return Some((GraphicsKind::Kitty, bytes[start..i].to_vec()));
                }
                i += 1;
            }
        }
        // Check for Sixel DCS: ESC P ... q ... ST (ST = ESC \)
        else if i + 1 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'P' {
            let start = i;
            let mut j = i + 2;
            let mut found_q = false;
            // Look ahead for 'q' to confirm it's Sixel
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
            if found_q {
                i = j + 1;
                // Skip to the end of sequence: look for ESC \
                while i < bytes.len() {
                    if i + 1 < bytes.len() && bytes[i] == 0x1b && bytes[i + 1] == b'\\' {
                        i += 2;
                        return Some((GraphicsKind::Sixel, bytes[start..i].to_vec()));
                    }
                    i += 1;
                }
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Emit graphics sequence with CUP (cursor movement) to position it at col, row.
pub fn emit_graphics_with_cup(col: u16, row: u16, graphics_seq: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    // CUP (Cursor Position): ESC [ row ; col H
    let cup = format!("\x1b[{};{}H", row + 1, col + 1); // 1-indexed ANSI
    result.extend_from_slice(cup.as_bytes());
    // Append the graphics sequence
    result.extend_from_slice(graphics_seq);
    result
}

#[cfg(test)]
mod kitty_graphics_tests {
    use super::*;

    #[test]
    fn test_window_content_origin() {
        let (col, row) = window_content_origin(5, 10, 1);
        assert_eq!(col, 5);
        assert_eq!(row, 11);
    }

    #[test]
    fn test_window_content_origin_at_zero() {
        let (col, row) = window_content_origin(0, 0, 1);
        assert_eq!(col, 0);
        assert_eq!(row, 1);
    }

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

    #[test]
    fn test_kitty_place_rgb_has_base64_payload() {
        let seq = kitty_place_rgb();
        let seq_str = String::from_utf8_lossy(&seq);
        
        // Should have ESC _ G at start
        assert!(seq_str.contains("_G"), "Should start with ESC _ G");
        
        // Should have parameters
        assert!(seq_str.contains("a=T"), "Should have a=T");
        assert!(seq_str.contains("f=24"), "Should have f=24");
        
        // Should have semicolon separator
        assert!(seq_str.contains(";"), "Should have semicolon before payload");
        
        // Extract payload (between ; and ESC \)
        if let Some(semi_pos) = seq_str.find(';') {
            let after_semi = &seq_str[semi_pos + 1..];
            // Find the ESC character (octal 033 = hex 1b)
            let payload_end = after_semi.find('\u{001b}').unwrap_or(after_semi.len());
            let payload = &after_semi[..payload_end];
            
            // Payload should be base64 (alphanumeric, +, /, =)
            assert!(!payload.is_empty(), "Payload should not be empty");
            for ch in payload.chars() {
                assert!(ch.is_ascii_alphanumeric() || ch == '+' || ch == '/' || ch == '=',
                    "Payload should be valid base64, got '{}'", ch);
            }
        }
    }

    #[test]
    fn test_kitty_place_rgb_payload_decodes_to_12_bytes() {
        use base64::Engine;
        
        let seq = kitty_place_rgb();
        let seq_str = String::from_utf8_lossy(&seq);
        
        // Extract payload (between ; and ESC \)
        if let Some(semi_pos) = seq_str.find(';') {
            let after_semi = &seq_str[semi_pos + 1..];
            let payload_end = after_semi.find('\u{001b}').unwrap_or(after_semi.len());
            let payload = &after_semi[..payload_end];
            
            // Decode and check size
            let engine = base64::engine::general_purpose::STANDARD;
            if let Ok(decoded) = engine.decode(payload) {
                assert_eq!(decoded.len(), 12, "Decoded payload should be 12 bytes (2×2 RGB)");
                // Check that it's red (FF 00 00 repeated)
                assert_eq!(decoded[0], 0xFF, "First byte of first pixel should be red");
                assert_eq!(decoded[1], 0x00, "Second byte of first pixel should be 0");
                assert_eq!(decoded[2], 0x00, "Third byte of first pixel should be 0");
            } else {
                panic!("Payload should be valid base64");
            }
        }
    }

    #[test]
    fn test_extract_kitty_sequence() {
        let kitty_seq = b"hello\x1b_Ga=T,f=100,s=1,v=1,m=0;AAAA\x1b\\world";
        let result = extract_graphics_sequence(kitty_seq);
        assert!(result.is_some());
        let (kind, seq) = result.unwrap();
        assert_eq!(kind, GraphicsKind::Kitty);
        assert_eq!(seq, b"\x1b_Ga=T,f=100,s=1,v=1,m=0;AAAA\x1b\\");
    }

    #[test]
    fn test_extract_sixel_sequence() {
        let sixel_seq = b"hello\x1bPq\"1;1;1;1#0;2;0;0;0#0~~~\x1b\\world";
        let result = extract_graphics_sequence(sixel_seq);
        assert!(result.is_some());
        let (kind, seq) = result.unwrap();
        assert_eq!(kind, GraphicsKind::Sixel);
        assert_eq!(seq, b"\x1bPq\"1;1;1;1#0;2;0;0;0#0~~~\x1b\\");
    }

    #[test]
    fn test_emit_graphics_with_cup() {
        let graphics = b"\x1b_Ga=T,f=100,s=1,v=1;AAAA\x1b\\";
        let result = emit_graphics_with_cup(10, 5, graphics);
        let result_str = String::from_utf8_lossy(&result);
        assert!(result_str.contains("\x1b[6;11H"), "Expected 1-indexed CUP");
        assert!(result_str.contains("Ga=T"));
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

/// Generate a minimal Kitty graphics APC sequence for a 2×2 red square.
/// Returns the escape sequence as a Vec<u8> for transmission to a Kitty-compatible terminal.
/// The RGB payload is base64-encoded as required by the Kitty graphics protocol.
pub fn kitty_place_rgb() -> Vec<u8> {
    kitty_place_rgb_at(0, 0)
}

/// Compute window content cell origin given title bar height.
/// Window title bar is 1 cell tall; content starts at row offset `title_height`.
/// Input: (window_col, window_row) = on-screen cell position of window's top-left corner
/// Returns: (content_col, content_row) = cell position of the window's content area
pub fn window_content_origin(window_col: u16, window_row: u16, title_height: u16) -> (u16, u16) {
    (window_col, window_row + title_height)
}

/// Generate Kitty graphics placement command at screen cell position (col, row).
/// col/row are 0-indexed cell coordinates. Kitty uses C=column, R=row.
pub fn kitty_place_rgb_at(col: u16, row: u16) -> Vec<u8> {
    // Build a minimal Kitty graphics command:
    // Format: ESC _ G <params>;<base64_data> ESC \
    // We'll use:
    //   a=T    — transmit and place (not query)
    //   f=24   — direct RGB format (24-bit RGB)
    //   s=2    — width in pixels (2)
    //   v=2    — height in pixels (2)
    //   q=2    — quiet (no response)
    //   C=col  — column (cell coordinate)
    //   R=row  — row (cell coordinate)
    //   <data> — base64-encoded RGB bytes for 2×2 image (12 bytes: 2×2 pixels × 3 bytes per pixel)

    // 2×2 red square: each pixel is RGB(255, 0, 0)
    let rgb_data = vec![
        0xFF, 0x00, 0x00,
        0xFF, 0x00, 0x00,
        0xFF, 0x00, 0x00,
        0xFF, 0x00, 0x00,
    ];

    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let encoded_data = engine.encode(&rgb_data);

    let mut seq = Vec::new();
    seq.push(0x1b);
    seq.push(b'_');
    seq.push(b'G');

    let params = format!("a=T,f=24,s=2,v=2,q=2,C={},R={};", col, row);
    seq.extend_from_slice(params.as_bytes());
    seq.extend_from_slice(encoded_data.as_bytes());

    seq.push(0x1b);
    seq.push(b'\\');

    seq
}

pub fn sixel_place_rgb_at(col: u16, row: u16) -> Vec<u8> {
    // Minimal Sixel graphics command for a 2×2 red pixel block.
    // Format: ESC P <params> q <sixel-data> ESC \
    // Kept as a fixed placeholder sequence so sixel-pane-ok lab stays stable; sized RGB uses
    // `sixel_place_rgb_sized`.

    let mut seq = Vec::new();

    // Cursor position: ESC [ <row+1> ; <col+1> H
    let cup = format!("\x1b[{};{}H", row + 1, col + 1);
    seq.extend_from_slice(cup.as_bytes());

    // Sixel data: ESC P q <color-defs> <sixel-pixels> ESC \
    // Define color 0 as red (255, 0, 0) and emit a 2×2 block
    let sixel = "\x1bPq\"1;1;80;25#0;2;255;0;0#0!2-!2-\x1b\\";
    seq.extend_from_slice(sixel.as_bytes());

    seq
}

/// Place arbitrary RGB8 pixels as Sixel at cell (col, row) — 0-indexed.
/// `rgb_data` length must be `width * height * 3`.
pub fn sixel_place_rgb_sized(
    col: u16,
    row: u16,
    rgb_data: &[u8],
    width: u32,
    height: u32,
) -> Vec<u8> {
    let mut seq = Vec::new();

    let cup = format!("\x1b[{};{}H", row + 1, col + 1);
    seq.extend_from_slice(cup.as_bytes());

    // ESC P q "Pan;Pad;Ph;Pv …
    seq.extend_from_slice(b"\x1bPq");
    seq.extend_from_slice(format!("\"1;1;{};{}", width, height).as_bytes());

    let expected = (width as usize).saturating_mul(height as usize).saturating_mul(3);
    if width == 0 || height == 0 || rgb_data.len() < expected {
        seq.extend_from_slice(b"\x1b\\");
        return seq;
    }

    // Build palette (cap 256)
    let mut palette: Vec<(u8, u8, u8)> = Vec::new();
    let mut index_of = std::collections::HashMap::<(u8, u8, u8), u8>::new();
    let mut pixels: Vec<u8> = Vec::with_capacity((width * height) as usize);

    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 3) as usize;
            let rgb = (rgb_data[i], rgb_data[i + 1], rgb_data[i + 2]);
            let idx = if let Some(&n) = index_of.get(&rgb) {
                n
            } else if palette.len() < 256 {
                let n = palette.len() as u8;
                palette.push(rgb);
                index_of.insert(rgb, n);
                n
            } else {
                0
            };
            pixels.push(idx);
        }
    }

    for (n, &(r, g, b)) in palette.iter().enumerate() {
        let pr = (u32::from(r) * 100) / 255;
        let pg = (u32::from(g) * 100) / 255;
        let pb = (u32::from(b) * 100) / 255;
        seq.extend_from_slice(format!("#{};2;{};{};{}", n, pr, pg, pb).as_bytes());
    }

    let bands = (height as usize + 5) / 6;
    for band in 0..bands {
        let y0 = band * 6;
        for (color_idx, _) in palette.iter().enumerate() {
            let color_idx = color_idx as u8;
            seq.extend_from_slice(format!("#{}", color_idx).as_bytes());
            for x in 0..width as usize {
                let mut bits: u8 = 0;
                for dy in 0..6usize {
                    let y = y0 + dy;
                    if y < height as usize {
                        let p = pixels[y * width as usize + x];
                        if p == color_idx {
                            bits |= 1 << dy;
                        }
                    }
                }
                seq.push(bits + 63);
            }
            if (color_idx as usize) + 1 < palette.len() {
                seq.push(b'$'); // CR — next color same band
            }
        }
        seq.push(b'-'); // LF — next band
    }

    seq.extend_from_slice(b"\x1b\\");
    seq
}

#[cfg(test)]
mod sixel_sized_tests {
    use super::*;

    #[test]
    fn test_sixel_place_rgb_sized_2x2_red() {
        let rgb = vec![255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0];
        let seq = sixel_place_rgb_sized(0, 1, &rgb, 2, 2);
        assert!(seq.windows(2).any(|w| w == [0x1b, b'P']));
        assert!(seq.contains(&b'q'));
        assert!(seq.windows(2).any(|w| w == [0x1b, b'\\']));
        let s = String::from_utf8_lossy(&seq);
        assert!(s.contains("2;100;0;0") || s.contains("#0;2;100;0;0"));
        assert!(s.contains("\x1b[2;1H")); // row 1 → 2, col 0 → 1
    }
}
