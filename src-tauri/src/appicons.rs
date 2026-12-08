//! An app's icon as the files macOS and Linux take: PNGs of given sizes, and
//! an ICNS file for a macOS bundle (REWRITE_PLAN.md section 5). Windows puts
//! its icons in the exe instead (`winbrand`). Pure Rust, so every platform
//! compiles and tests it.

use std::path::Path;

/// The icon as one square RGBA image, at its largest size.
pub struct Square {
    rgba: Vec<u8>,
    side: u32,
}

/// Read a PNG or ICO icon (the largest image of an ICO). Other formats keep
/// the runtime's own icon, as on Windows.
pub fn load(path: &Path) -> Result<Square, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (rgba, w, h) = match ext.as_str() {
        "png" => {
            let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            crate::winbrand::decode_png(&bytes).map_err(|e| format!("not a valid PNG: {e}"))?
        }
        "ico" => {
            let dir = crate::winbrand::icon_set(path)?;
            let largest = dir.entries().iter().max_by_key(|e| e.width()).ok_or("the .ico file has no images")?;
            let image = largest.decode().map_err(|e| format!("cannot read the .ico file: {e}"))?;
            (image.rgba_data().to_vec(), image.width(), image.height())
        }
        other => return Err(format!("{other} icons are not converted yet")),
    };
    let (rgba, side) = crate::winbrand::square_canvas(&rgba, w, h);
    Ok(Square { rgba, side })
}

impl Square {
    /// The icon as a PNG file of `size` pixels square.
    pub fn png(&self, size: u32) -> Result<Vec<u8>, String> {
        let rgba = if size == self.side {
            self.rgba.clone()
        } else {
            crate::winbrand::resize(&self.rgba, self.side, self.side, size, size)
        };
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| format!("cannot encode the icon: {e}"))?;
        writer.write_image_data(&rgba).map_err(|e| format!("cannot encode the icon: {e}"))?;
        writer.finish().map_err(|e| format!("cannot encode the icon: {e}"))?;
        Ok(out)
    }

    /// The icon as an ICNS file: PNG images from 16 to 1024 pixels, each
    /// size under the type codes macOS reads it by (`@2x` included).
    pub fn icns(&self) -> Result<Vec<u8>, String> {
        let mut body = Vec::new();
        for (code, size) in ICNS_TYPES {
            let png = self.png(size)?;
            body.extend_from_slice(code.as_bytes());
            body.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
            body.extend_from_slice(&png);
        }
        let mut out = Vec::with_capacity(body.len() + 8);
        out.extend_from_slice(b"icns");
        out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
        out.extend_from_slice(&body);
        Ok(out)
    }
}

/// ICNS type codes that hold PNG data, and their sizes in pixels.
const ICNS_TYPES: [(&str, u32); 10] = [
    ("icp4", 16),
    ("icp5", 32),
    ("ic11", 32),
    ("icp6", 64),
    ("ic12", 64),
    ("ic07", 128),
    ("ic08", 256),
    ("ic13", 256),
    ("ic09", 512),
    ("ic10", 1024),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: u32) -> Square {
        let rgba = (0..side * side).flat_map(|i| [(i % 251) as u8, 40, 200, 255]).collect();
        Square { rgba, side }
    }

    #[test]
    fn png_sizes_decode_back_at_their_size() {
        let icon = square(48);
        for size in [16, 48, 256] {
            let (_, w, h) = crate::winbrand::decode_png(&icon.png(size).unwrap()).unwrap();
            assert_eq!((w, h), (size, size));
        }
    }

    #[test]
    fn icns_lists_every_size_with_correct_lengths() {
        let data = square(64).icns().unwrap();
        assert_eq!(&data[..4], b"icns");
        assert_eq!(u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize, data.len());
        let mut at = 8;
        let mut found = Vec::new();
        while at < data.len() {
            let code = std::str::from_utf8(&data[at..at + 4]).unwrap().to_string();
            let len = u32::from_be_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
            let (_, w, _) = crate::winbrand::decode_png(&data[at + 8..at + len]).unwrap();
            found.push((code, w));
            at += len;
        }
        assert_eq!(at, data.len());
        let expected: Vec<(String, u32)> = ICNS_TYPES.iter().map(|(c, s)| (c.to_string(), *s)).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn non_square_and_ico_icons_load() {
        let dir = std::env::temp_dir().join(format!("nativy-appicons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wide = Square { rgba: vec![255; 40 * 20 * 4], side: 40 };
        // A 40 x 20 PNG becomes a 40 px square.
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 40, 20);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&wide.rgba[..40 * 20 * 4]).unwrap();
        writer.finish().unwrap();
        std::fs::write(dir.join("wide.png"), &out).unwrap();
        assert_eq!(load(&dir.join("wide.png")).unwrap().side, 40);
        // An ICO gives its largest image.
        let mut ico = ico::IconDir::new(ico::ResourceType::Icon);
        for size in [16, 32] {
            let image = ico::IconImage::from_rgba_data(size, size, vec![128; (size * size * 4) as usize]);
            ico.add_entry(ico::IconDirEntry::encode_as_png(&image).unwrap());
        }
        ico.write(std::fs::File::create(dir.join("app.ico")).unwrap()).unwrap();
        assert_eq!(load(&dir.join("app.ico")).unwrap().side, 32);
        assert!(load(&dir.join("app.svg")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
