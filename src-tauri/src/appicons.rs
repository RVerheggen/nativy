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

/// Read an icon in any format Nativy accepts (the largest image of an ICO).
pub fn load(path: &Path) -> Result<Square, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (rgba, w, h) = if ext == "ico" {
        let dir = crate::winbrand::icon_set(path)?;
        let largest = dir.entries().iter().max_by_key(|e| e.width()).ok_or("the .ico file has no images")?;
        let image = largest.decode().map_err(|e| format!("cannot read the .ico file: {e}"))?;
        (image.rgba_data().to_vec(), image.width(), image.height())
    } else {
        decode(path)?
    };
    let (rgba, side) = crate::winbrand::square_canvas(&rgba, w, h);
    Ok(Square { rgba, side })
}

/// The side an SVG icon is drawn at: the largest size any platform asks for.
const SVG_SIDE: f32 = 1024.0;

/// A PNG, JPEG, WebP, SVG or ICNS icon as one RGBA image (an ICNS file's
/// largest PNG). ICO files have several images: `winbrand::icon_set` reads
/// those.
pub fn decode(path: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    match ext.as_str() {
        "png" => crate::winbrand::decode_png(&bytes).map_err(|e| format!("not a valid PNG: {e}")),
        "jpg" | "jpeg" | "webp" => {
            let format = if ext == "webp" { image::ImageFormat::WebP } else { image::ImageFormat::Jpeg };
            let image = image::load_from_memory_with_format(&bytes, format)
                .map_err(|e| format!("not a valid {} image: {e}", ext.to_uppercase()))?
                .to_rgba8();
            let (w, h) = image.dimensions();
            Ok((image.into_raw(), w, h))
        }
        "svg" => svg(&bytes),
        "icns" => icns(&bytes),
        other => Err(format!("{other} icons are not supported")),
    }
}

/// An SVG drawn with its longer side at [`SVG_SIDE`]. Text and embedded
/// images are left out: Nativy carries no fonts, and an icon from a site
/// should not read other files.
fn svg(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    use resvg::{tiny_skia, usvg};
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) },
    };
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &resolvers).map_err(|e| format!("not a valid SVG: {e}"))?;
    let size = tree.size();
    let scale = SVG_SIDE / size.width().max(size.height());
    let (w, h) = (((size.width() * scale).round() as u32).max(1), ((size.height() * scale).round() as u32).max(1));
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or("the SVG has no size")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok((pixmap.take_demultiplied(), w, h))
}

/// The largest PNG image in an ICNS file. Current icons hold their 128 px
/// and larger sizes as PNG; older ones only as Apple's own bitmap formats,
/// which are not read.
fn icns(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    if bytes.len() < 8 || &bytes[..4] != b"icns" {
        return Err("not a valid .icns file".into());
    }
    let mut best: Option<(Vec<u8>, u32, u32)> = None;
    let mut at = 8;
    while at + 8 <= bytes.len() {
        let length = u32::from_be_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]) as usize;
        if length < 8 || at + length > bytes.len() {
            break;
        }
        let data = &bytes[at + 8..at + length];
        if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            if let Ok(image) = crate::winbrand::decode_png(data) {
                if !best.as_ref().is_some_and(|b| b.1 >= image.1) {
                    best = Some(image);
                }
            }
        }
        at += length;
    }
    best.ok_or_else(|| "the .icns file has no PNG images; save it as a PNG instead".into())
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

    /// Real icons, to look at: `NATIVY_ICONS` lists files (separated by `;`),
    /// each written as a 256 px PNG into `NATIVY_ICONS_OUT`.
    #[test]
    #[ignore = "reads files named in NATIVY_ICONS"]
    fn real_icons_decode() {
        let out = std::path::PathBuf::from(std::env::var("NATIVY_ICONS_OUT").unwrap());
        std::fs::create_dir_all(&out).unwrap();
        for file in std::env::var("NATIVY_ICONS").unwrap().split(';').filter(|f| !f.is_empty()) {
            let path = Path::new(file);
            let icon = load(path).unwrap_or_else(|e| panic!("{file}: {e}"));
            let name = format!("{}-{}.png", path.parent().unwrap().file_name().unwrap().to_string_lossy(), path.file_stem().unwrap().to_string_lossy());
            std::fs::write(out.join(name), icon.png(256).unwrap()).unwrap();
        }
    }

    /// The colour at the centre of an RGBA image.
    fn centre((rgba, w, h): &(Vec<u8>, u32, u32)) -> [u8; 4] {
        let at = (((h / 2) * w + w / 2) * 4) as usize;
        [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
    }

    #[test]
    fn jpeg_webp_svg_and_icns_icons_decode() {
        let dir = std::env::temp_dir().join(format!("nativy-appicons-formats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let red = image::RgbaImage::from_pixel(30, 20, image::Rgba([255, 0, 0, 255]));

        // JPEG has no alpha and is lossy: close to red, opaque.
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(red.clone()).to_rgb8().write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        std::fs::write(dir.join("icon.jpg"), jpeg.into_inner()).unwrap();
        let decoded = decode(&dir.join("icon.jpg")).unwrap();
        assert_eq!((decoded.1, decoded.2), (30, 20));
        let [r, g, b, a] = centre(&decoded);
        assert!(r > 240 && g < 20 && b < 20 && a == 255, "{:?}", centre(&decoded));

        let mut webp = std::io::Cursor::new(Vec::new());
        red.write_to(&mut webp, image::ImageFormat::WebP).unwrap();
        std::fs::write(dir.join("icon.webp"), webp.into_inner()).unwrap();
        let decoded = decode(&dir.join("icon.webp")).unwrap();
        assert_eq!(((decoded.1, decoded.2), centre(&decoded)), ((30, 20), [255, 0, 0, 255]));

        // An SVG is drawn with its longer side at 1024 px; its text and an
        // image pointing at a local file are left out, not an error.
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 20 10">
            <rect width="20" height="10" fill="#00ff00"/>
            <text x="1" y="8">N</text>
            <image href="file:///etc/passwd" width="2" height="2"/>
        </svg>"##;
        std::fs::write(dir.join("icon.svg"), svg).unwrap();
        let decoded = decode(&dir.join("icon.svg")).unwrap();
        assert_eq!(((decoded.1, decoded.2), centre(&decoded)), ((1024, 512), [0, 255, 0, 255]));
        assert_eq!(load(&dir.join("icon.svg")).unwrap().side, 1024);
        std::fs::write(dir.join("broken.svg"), "<svg").unwrap();
        assert!(decode(&dir.join("broken.svg")).is_err());

        // An ICNS gives its largest PNG; one with no PNG images is refused.
        let square = Square { rgba: [0u8, 0, 255, 255].repeat(64 * 64), side: 64 };
        std::fs::write(dir.join("icon.icns"), square.icns().unwrap()).unwrap();
        let decoded = decode(&dir.join("icon.icns")).unwrap();
        assert_eq!(((decoded.1, decoded.2), centre(&decoded)), ((1024, 1024), [0, 0, 255, 255]));
        let old = [b"icns".as_slice(), &24u32.to_be_bytes(), b"is32", &16u32.to_be_bytes(), &[0; 8]].concat();
        std::fs::write(dir.join("old.icns"), old).unwrap();
        assert!(decode(&dir.join("old.icns")).unwrap_err().contains("no PNG images"));

        // Windows makes its exe icon from them too.
        assert_eq!(crate::winbrand::icon_set(&dir.join("icon.webp")).unwrap().entries().len(), 6);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
