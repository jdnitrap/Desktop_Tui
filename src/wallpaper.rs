#[cfg(feature = "wallpaper-png")]
pub fn decode_png_wallpaper(path: &str, max_width: u32, max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    use image::io::Reader;
    use std::path::Path;

    let path_obj = Path::new(path);
    if !path_obj.exists() {
        return None;
    }

    let reader = Reader::open(path_obj).ok()?;
    let img = reader.decode().ok()?;
    let img_rgb = img.to_rgb8();

    let (width, height) = (img_rgb.width(), img_rgb.height());
    let scale = ((width / max_width).max(height / max_height)).max(1);
    let new_width = (width / scale).max(1);
    let new_height = (height / scale).max(1);

    let resized = image::imageops::resize(
        &img_rgb,
        new_width,
        new_height,
        image::imageops::FilterType::Lanczos3,
    );

    Some((new_width, new_height, resized.into_raw()))
}

#[cfg(not(feature = "wallpaper-png"))]
pub fn decode_png_wallpaper(_path: &str, _max_width: u32, _max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    None
}

pub fn kitty_place_png_at(col: u16, row: u16, rgb_data: &[u8], width: u32, height: u32) -> Vec<u8> {
    use base64::Engine;

    let engine = base64::engine::general_purpose::STANDARD;
    let encoded = engine.encode(rgb_data);

    let mut seq = Vec::new();
    seq.push(0x1b);
    seq.push(b'_');
    seq.push(b'G');

    let params = format!(
        "a=T,f=24,s={},v={},q=2,C={},R={};",
        width, height, col, row
    );
    seq.extend_from_slice(params.as_bytes());
    seq.extend_from_slice(encoded.as_bytes());

    seq.push(0x1b);
    seq.push(b'\\');

    seq
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kitty_png_place() {
        let rgb = vec![255, 0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0];
        let seq = kitty_place_png_at(0, 0, &rgb, 2, 2);
        assert!(seq.starts_with(&[0x1b, b'_', b'G']));
        assert!(seq.ends_with(&[0x1b, b'\\']));
        let seq_str = String::from_utf8_lossy(&seq);
        assert!(seq_str.contains("s=2"));
        assert!(seq_str.contains("v=2"));
    }

    #[cfg(feature = "wallpaper-png")]
    #[test]
    fn test_decode_tiny_png() {
        use std::io::Write;

        // Minimal 2×2 RGB PNG (red), hand-built
        let png = {
            use std::io::Cursor;
            let mut img = image::RgbImage::new(2, 2);
            for p in img.pixels_mut() {
                *p = image::Rgb([255, 0, 0]);
            }
            let mut buf = Cursor::new(Vec::new());
            img.write_to(&mut buf, image::ImageOutputFormat::Png)
                .expect("encode png");
            buf.into_inner()
        };
        let path = std::env::temp_dir().join("dtui_tiny_wall.png");
        {
            let mut f = std::fs::File::create(&path).expect("create");
            f.write_all(&png).expect("write");
        }
        let (w, h, rgb) = decode_png_wallpaper(path.to_str().unwrap(), 80, 24)
            .expect("decode");
        assert_eq!((w, h), (2, 2));
        assert_eq!(rgb.len(), 12);
        assert_eq!(&rgb[0..3], &[255, 0, 0]);
        let _ = std::fs::remove_file(&path);
    }
}
