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
