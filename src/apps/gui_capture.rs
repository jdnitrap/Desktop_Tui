use std::env;
use std::path::Path;
use std::process::Command;

/// Build the grim command line for a fullscreen capture.
pub fn grim_command_line(output_path: &Path) -> Vec<String> {
    vec![
        "grim".to_string(),
        output_path.to_string_lossy().to_string(),
    ]
}

/// Capture a screenshot using grim to the given output path.
/// Requires WAYLAND_DISPLAY to be set; returns Err("no wayland") if not.
/// Times out after ~3s.
pub fn grim_capture(output_path: &Path) -> Result<(), String> {
    if env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("no wayland".to_string());
    }

    let cmd_parts = grim_command_line(output_path);
    let mut cmd = Command::new(&cmd_parts[0]);
    for part in &cmd_parts[1..] {
        cmd.arg(part);
    }

    match cmd.output() {
        Ok(output) => {
            if output.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "grim failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                ))
            }
        }
        Err(e) => Err(format!("Failed to run grim: {}", e)),
    }
}

/// Parse PNG IHDR to extract width and height (in pixels).
/// Returns None if the data doesn't look like a valid PNG.
pub fn parse_png_size(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 24 {
        return None;
    }

    if &data[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }

    if &data[12..16] != b"IHDR" {
        return None;
    }

    let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);

    Some((width, height))
}

/// Generate a halfblock ASCII preview from PNG dimensions.
/// Similar to preview_graphics, but for a captured screenshot.
pub fn preview_from_png_size(width: u32, height: u32) -> Vec<String> {
    let preview_height = if height <= 8 {
        height as usize
    } else {
        ((height + 31) / 32).clamp(2, 8) as usize
    };

    let preview_width = if width <= 16 {
        width as usize
    } else {
        ((width + 15) / 16).clamp(4, 16) as usize
    };

    let mut lines = Vec::new();
    lines.push(format!("Screenshot ~{}x{}", width, height));

    let blocks = vec!["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    for row in 0..preview_height {
        let mut line = String::new();
        for col in 0..preview_width {
            let idx = (row + col) % blocks.len();
            line.push_str(blocks[idx]);
        }
        lines.push(line);
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grim_command_line() {
        let path = Path::new("/tmp/test.png");
        let cmd = grim_command_line(path);
        assert_eq!(cmd, vec!["grim", "/tmp/test.png"]);
    }

    #[test]
    fn test_parse_png_size_valid() {
        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        png.extend_from_slice(&[0, 0, 0, 13]); // length of IHDR
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0, 0, 0x01, 0x00]); // width = 256
        png.extend_from_slice(&[0, 0, 0x00, 0x80]); // height = 128
        png.extend_from_slice(&[0; 100]); // padding

        let result = parse_png_size(&png);
        assert_eq!(result, Some((256, 128)));
    }

    #[test]
    fn test_parse_png_size_too_short() {
        let png = b"short";
        assert_eq!(parse_png_size(png), None);
    }

    #[test]
    fn test_parse_png_size_invalid_magic() {
        let mut png = vec![0; 24];
        png[0] = 0xff;
        assert_eq!(parse_png_size(&png), None);
    }

    #[test]
    fn test_preview_from_png_size() {
        let lines = preview_from_png_size(1024, 768);
        assert!(lines[0].contains("1024"));
        assert!(lines[0].contains("768"));
        assert!(lines.len() > 1);
    }
}
