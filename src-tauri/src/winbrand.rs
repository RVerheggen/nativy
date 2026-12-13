//! Branding a copy of Nativy's runtime as one app on Windows, without a
//! compiler (REWRITE_PLAN.md section 5): its icon and version information
//! in the exe's resources, a Start menu shortcut that carries the app's
//! AppUserModelID, and an uninstall entry under the current user.
//!
//! The resource blobs (icon group, VERSIONINFO) are built by plain functions
//! that every platform compiles and tests; only writing them into the exe
//! and talking to the shell need Windows.
// Elsewhere only the icon reading is used (for the tray icon); the rest is
// compiled for its tests.
#![cfg_attr(not(windows), allow(dead_code))]

use std::io::Cursor;
use std::path::Path;

/// Icon sizes written into the exe, as Windows asks for them in Explorer,
/// the taskbar, Alt+Tab and the title bar.
const ICON_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

/// The app's icon as a set of sized images. ICO files are used as they are;
/// every other format (PNG, JPEG, WebP, SVG, ICNS) is scaled to each size.
pub fn icon_set(path: &Path) -> Result<ico::IconDir, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "ico" => {
            let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let dir = ico::IconDir::read(Cursor::new(bytes)).map_err(|e| format!("not a valid .ico file: {e}"))?;
            if dir.entries().is_empty() {
                return Err("the .ico file has no images".into());
            }
            Ok(dir)
        }
        _ => {
            let (rgba, w, h) = crate::appicons::decode(path)?;
            let (square, side) = square_canvas(&rgba, w, h);
            let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
            for size in ICON_SIZES {
                let rgba = resize(&square, side, side, size, size);
                let image = ico::IconImage::from_rgba_data(size, size, rgba);
                let entry = if size >= 256 {
                    ico::IconDirEntry::encode_as_png(&image)
                } else {
                    ico::IconDirEntry::encode_as_bmp(&image)
                };
                dir.add_entry(entry.map_err(|e| format!("cannot encode the icon: {e}"))?);
            }
            Ok(dir)
        }
    }
}

/// Any PNG as 8-bit RGBA. Sites serve palette, grey and 16-bit PNGs, which
/// `ico`'s own reader refuses.
pub(crate) fn decode_png(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size().ok_or("the image is too large")?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect(),
        png::ColorType::Rgb => buf.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        other => return Err(format!("unexpected colour type {other:?}")),
    };
    if rgba.len() != (info.width * info.height * 4) as usize {
        return Err("the image data is incomplete".into());
    }
    Ok((rgba, info.width, info.height))
}

/// The empty space an icon keeps around its drawing, per side, as a part of
/// the icon: about what Windows' own app icons leave.
const MARGIN: f64 = 1.0 / 16.0;

/// Centre an image on a transparent square, so scaling keeps its
/// proportions. A wide transparent border is cut down to [`MARGIN`]: site
/// icons often draw the logo in the middle two thirds (youtube.com's does),
/// which looks small in the taskbar beside other apps. A drawing that
/// already fills its image, or has a background, is left as it is.
pub(crate) fn square_canvas(rgba: &[u8], w: u32, h: u32) -> (Vec<u8>, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            // Faint pixels, such as the edge of a soft shadow, do not count.
            if rgba[((y * w + x) * 4 + 3) as usize] > 8 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    let drawn = (x0 <= x1).then(|| (x1 - x0 + 1).max(y1 - y0 + 1));
    let (x0, y0, cw, ch, side) = match drawn {
        Some(drawn) if (drawn as f64) < w.max(h) as f64 * (1.0 - 2.0 * MARGIN) => {
            let side = (drawn as f64 / (1.0 - 2.0 * MARGIN)).ceil() as u32;
            (x0, y0, x1 - x0 + 1, y1 - y0 + 1, side)
        }
        _ if w == h => return (rgba.to_vec(), w),
        _ => (0, 0, w, h, w.max(h)),
    };
    let mut out = vec![0u8; (side * side * 4) as usize];
    let (ox, oy) = ((side - cw) / 2, (side - ch) / 2);
    for y in 0..ch {
        let src = (((y + y0) * w + x0) * 4) as usize;
        let dst = (((y + oy) * side + ox) * 4) as usize;
        out[dst..dst + (cw * 4) as usize].copy_from_slice(&rgba[src..src + (cw * 4) as usize]);
    }
    (out, side)
}

/// Scale RGBA by area averaging with premultiplied alpha: sharp when
/// shrinking (the usual case, from 180–512 px site icons), smooth enough
/// when growing a small favicon.
pub(crate) fn resize(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    let (fx, fy) = (sw as f64 / dw as f64, sh as f64 / dh as f64);
    for dy in 0..dh {
        let (y0, y1) = (dy as f64 * fy, (dy + 1) as f64 * fy);
        for dx in 0..dw {
            let (x0, x1) = (dx as f64 * fx, (dx + 1) as f64 * fx);
            let mut acc = [0f64; 4];
            let mut total = 0f64;
            let mut sy = y0.floor() as u32;
            while (sy as f64) < y1 && sy < sh {
                let wy = (y1.min(sy as f64 + 1.0) - y0.max(sy as f64)).max(0.0);
                let mut sx = x0.floor() as u32;
                while (sx as f64) < x1 && sx < sw {
                    let wx = (x1.min(sx as f64 + 1.0) - x0.max(sx as f64)).max(0.0);
                    let weight = wx * wy;
                    let i = ((sy * sw + sx) * 4) as usize;
                    let alpha = src[i + 3] as f64 / 255.0;
                    acc[0] += src[i] as f64 * alpha * weight;
                    acc[1] += src[i + 1] as f64 * alpha * weight;
                    acc[2] += src[i + 2] as f64 * alpha * weight;
                    acc[3] += alpha * weight;
                    total += weight;
                    sx += 1;
                }
                sy += 1;
            }
            let o = ((dy * dw + dx) * 4) as usize;
            if total > 0.0 && acc[3] > 0.0 {
                for c in 0..3 {
                    out[o + c] = (acc[c] / acc[3]).round().clamp(0.0, 255.0) as u8;
                }
                out[o + 3] = (acc[3] / total * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// An icon group resource (GRPICONDIR) for `dir`, whose images are stored
/// as RT_ICON resources numbered from `first_id`.
pub fn group_icon(dir: &ico::IconDir, first_id: u16) -> Vec<u8> {
    let entries = dir.entries();
    let mut out = Vec::with_capacity(6 + 14 * entries.len());
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (i, entry) in entries.iter().enumerate() {
        let side = |v: u32| if v >= 256 { 0u8 } else { v as u8 };
        out.push(side(entry.width()));
        out.push(side(entry.height()));
        out.push(0); // colour count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&entry.bits_per_pixel().to_le_bytes());
        out.extend_from_slice(&(entry.data().len() as u32).to_le_bytes());
        out.extend_from_slice(&(first_id + i as u16).to_le_bytes());
    }
    out
}

/// What the exe's version information says about the app. Windows shows
/// `description` as the process name in Task Manager and in the taskbar's
/// jump list, so every app shows its own name, not the runtime's.
pub struct VersionText<'a> {
    pub description: &'a str,
    pub product: &'a str,
    pub version: &'a str,
    pub company: &'a str,
    pub copyright: &'a str,
    pub file_name: &'a str,
}

/// "1.2.3" (or "1.2", "1.2.3.4") as the four 16-bit parts VS_FIXEDFILEINFO
/// wants; missing or non-numeric parts count as 0.
fn version_parts(version: &str) -> [u16; 4] {
    let mut parts = [0u16; 4];
    for (slot, piece) in parts.iter_mut().zip(version.split('.')) {
        let digits: String = piece.chars().take_while(char::is_ascii_digit).collect();
        *slot = digits.parse().unwrap_or(0);
    }
    parts
}

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect()
}

fn pad4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

/// One node of a VERSIONINFO tree: wLength, wValueLength, wType, the key,
/// padding, the value, padding, then the children.
fn version_node(key: &str, value: &[u8], value_length: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut node = vec![0u8; 6];
    node.extend_from_slice(&utf16z(key));
    pad4(&mut node);
    node.extend_from_slice(value);
    for child in children {
        pad4(&mut node);
        node.extend_from_slice(child);
    }
    let length = node.len() as u16;
    node[0..2].copy_from_slice(&length.to_le_bytes());
    node[2..4].copy_from_slice(&value_length.to_le_bytes());
    node[4..6].copy_from_slice(&(text as u16).to_le_bytes());
    node
}

/// A complete VS_VERSIONINFO resource, US English with Unicode strings.
pub fn version_info(text: &VersionText) -> Vec<u8> {
    let [a, b, c, d] = version_parts(text.version);
    let ms = ((a as u32) << 16) | b as u32;
    let ls = ((c as u32) << 16) | d as u32;
    let mut fixed = Vec::with_capacity(52);
    for value in [
        0xFEEF_04BDu32, // signature
        0x0001_0000,    // structure version
        ms,
        ls, // file version
        ms,
        ls,          // product version
        0x3F,        // flags mask
        0,           // flags
        0x0004_0004, // VOS_NT_WINDOWS32
        1,           // VFT_APP
        0,           // subtype
        0,
        0, // date
    ] {
        fixed.extend_from_slice(&value.to_le_bytes());
    }
    let string = |key: &str, value: &str| {
        let data = utf16z(value);
        version_node(key, &data, (data.len() / 2) as u16, true, &[])
    };
    let strings = [
        string("CompanyName", text.company),
        string("FileDescription", text.description),
        string("FileVersion", text.version),
        string("InternalName", text.file_name),
        string("LegalCopyright", text.copyright),
        string("OriginalFilename", text.file_name),
        string("ProductName", text.product),
        string("ProductVersion", text.version),
    ];
    let table = version_node("040904B0", &[], 0, true, &strings);
    let string_info = version_node("StringFileInfo", &[], 0, true, &[table]);
    let translation = (0x04B0u32 << 16 | 0x0409).to_le_bytes();
    let var = version_node("Translation", &translation, 4, false, &[]);
    let var_info = version_node("VarFileInfo", &[], 0, true, &[var]);
    version_node("VS_VERSION_INFO", &fixed, 52, false, &[string_info, var_info])
}

#[cfg(windows)]
pub use windows_impl::{
    create_shortcut, refresh_icons, register_uninstall, remove_login_item, remove_shortcut, set_login_item, unregister_uninstall, write_resources,
};

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, EnumResourceLanguagesW, EnumResourceNamesW, EnumResourceTypesW,
        FindResourceExW, LoadLibraryExW, LoadResource, LockResource, SizeofResource, UpdateResourceW,
        LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_IDLIST, SHCNF_PATHW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON, RT_VERSION};

    /// A resource named by number, as MAKEINTRESOURCEW does: the number as a
    /// pointer value that points nowhere.
    fn int_resource(id: usize) -> PCWSTR {
        PCWSTR(std::ptr::without_provenance(id))
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    /// A resource type or name: a number (MAKEINTRESOURCE) or a string.
    #[derive(Clone)]
    enum Id {
        Num(u16),
        Text(Vec<u16>),
    }

    impl Id {
        fn from(p: PCWSTR) -> Id {
            let raw = p.0 as usize;
            if raw >> 16 == 0 {
                Id::Num(raw as u16)
            } else {
                // SAFETY: a non-integer resource id is a NUL-terminated string.
                let text = unsafe { p.as_wide() }.iter().copied().chain(std::iter::once(0)).collect();
                Id::Text(text)
            }
        }
        fn as_pcwstr(&self) -> PCWSTR {
            match self {
                Id::Num(n) => PCWSTR(*n as usize as *const u16),
                Id::Text(t) => PCWSTR(t.as_ptr()),
            }
        }
        fn is(&self, kind: PCWSTR) -> bool {
            matches!(self, Id::Num(n) if *n as usize == kind.0 as usize)
        }
    }

    struct Resource {
        kind: Id,
        name: Id,
        lang: u16,
        data: Vec<u8>,
    }

    /// Every resource in `exe` except icons, icon groups and version
    /// information, which the app replaces. Keeps the manifest (DPI
    /// awareness, common controls) and anything else Tauri compiled in.
    fn kept_resources(exe: &Path) -> Result<Vec<Resource>, String> {
        let path = wide(exe);
        // SAFETY: loaded as data only, never executed; freed below.
        let module = unsafe {
            LoadLibraryExW(PCWSTR(path.as_ptr()), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE)
        }
        .map_err(|e| format!("cannot open the runtime's resources: {e}"))?;
        let mut found: Vec<(Id, Id, u16)> = Vec::new();
        unsafe extern "system" fn on_lang(_: HMODULE, kind: PCWSTR, name: PCWSTR, lang: u16, param: isize) -> windows::core::BOOL {
            let found = &mut *(param as *mut Vec<(Id, Id, u16)>);
            found.push((Id::from(kind), Id::from(name), lang));
            true.into()
        }
        unsafe extern "system" fn on_name(module: HMODULE, kind: PCWSTR, name: PCWSTR, param: isize) -> windows::core::BOOL {
            let _ = EnumResourceLanguagesW(Some(module), kind, name, Some(on_lang), param);
            true.into()
        }
        unsafe extern "system" fn on_type(module: HMODULE, kind: PCWSTR, param: isize) -> windows::core::BOOL {
            let _ = EnumResourceNamesW(Some(module), kind, Some(on_name), param);
            true.into()
        }
        // SAFETY: the callbacks only push into `found`, which outlives the call.
        let _ = unsafe { EnumResourceTypesW(Some(module), Some(on_type), &mut found as *mut _ as isize) };
        let mut kept = Vec::new();
        for (kind, name, lang) in found {
            if kind.is(RT_ICON) || kind.is(RT_GROUP_ICON) || kind.is(RT_VERSION) {
                continue;
            }
            // SAFETY: the module stays loaded while the bytes are copied out.
            let data = unsafe {
                let info = FindResourceExW(Some(module), kind.as_pcwstr(), name.as_pcwstr(), lang);
                if info.is_invalid() {
                    continue;
                }
                let size = SizeofResource(Some(module), info) as usize;
                let Ok(handle) = LoadResource(Some(module), info) else { continue };
                let ptr = LockResource(handle) as *const u8;
                if ptr.is_null() {
                    continue;
                }
                std::slice::from_raw_parts(ptr, size).to_vec()
            };
            kept.push(Resource { kind, name, lang, data });
        }
        // SAFETY: loaded above; nothing borrows from it any more.
        unsafe {
            let _ = FreeLibrary(module);
        }
        Ok(kept)
    }

    /// Replace the icons and version information of `exe` (a fresh copy of
    /// the runtime, not running). The other resources are written back as
    /// they were.
    pub fn write_resources(exe: &Path, icon: Option<&ico::IconDir>, version: &[u8]) -> Result<(), String> {
        let kept = kept_resources(exe)?;
        // The old icons are kept when the app has none of its own.
        let icon_parts: Option<Vec<(u16, Vec<u8>)>> =
            icon.map(|dir| dir.entries().iter().enumerate().map(|(i, e)| (i as u16 + 1, e.data().to_vec())).collect());
        let old_icons = if icon.is_none() { icon_resources(exe)? } else { Vec::new() };

        let path = wide(exe);
        // SAFETY: `path` is NUL-terminated; the handle is closed below.
        let update = unsafe { BeginUpdateResourceW(PCWSTR(path.as_ptr()), true) }
            .map_err(|e| format!("cannot update {}: {e}", exe.display()))?;
        let put = |kind: PCWSTR, name: PCWSTR, lang: u16, data: &[u8]| -> Result<(), String> {
            // SAFETY: `data` outlives the call; UpdateResourceW copies it.
            unsafe { UpdateResourceW(update, kind, name, lang, Some(data.as_ptr() as *const c_void), data.len() as u32) }
                .map_err(|e| format!("cannot write a resource: {e}"))
        };
        let english = 0x0409u16;
        let result = (|| {
            for r in &kept {
                put(r.kind.as_pcwstr(), r.name.as_pcwstr(), r.lang, &r.data)?;
            }
            if let (Some(dir), Some(parts)) = (icon, &icon_parts) {
                for (id, data) in parts {
                    put(RT_ICON, int_resource(*id as usize), english, data)?;
                }
                let group = super::group_icon(dir, 1);
                put(RT_GROUP_ICON, int_resource(1), english, &group)?;
            } else {
                for r in &old_icons {
                    put(r.kind.as_pcwstr(), r.name.as_pcwstr(), r.lang, &r.data)?;
                }
            }
            put(RT_VERSION, int_resource(1), english, version)
        })();
        // SAFETY: `update` came from BeginUpdateResourceW; discard on error.
        let end = unsafe { EndUpdateResourceW(update, result.is_err()) };
        result?;
        end.map_err(|e| format!("cannot save {}: {e}", exe.display()))
    }

    /// The icon and icon-group resources of `exe`, to write back unchanged.
    fn icon_resources(exe: &Path) -> Result<Vec<Resource>, String> {
        let path = wide(exe);
        // SAFETY: as in `kept_resources`.
        let module = unsafe {
            LoadLibraryExW(PCWSTR(path.as_ptr()), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE)
        }
        .map_err(|e| format!("cannot open the runtime's resources: {e}"))?;
        let mut found: Vec<(Id, Id, u16)> = Vec::new();
        unsafe extern "system" fn on_lang(_: HMODULE, kind: PCWSTR, name: PCWSTR, lang: u16, param: isize) -> windows::core::BOOL {
            let found = &mut *(param as *mut Vec<(Id, Id, u16)>);
            found.push((Id::from(kind), Id::from(name), lang));
            true.into()
        }
        unsafe extern "system" fn on_name(module: HMODULE, kind: PCWSTR, name: PCWSTR, param: isize) -> windows::core::BOOL {
            let _ = EnumResourceLanguagesW(Some(module), kind, name, Some(on_lang), param);
            true.into()
        }
        for kind in [RT_ICON, RT_GROUP_ICON] {
            // SAFETY: the callbacks only push into `found`.
            let _ = unsafe { EnumResourceNamesW(Some(module), kind, Some(on_name), &mut found as *mut _ as isize) };
        }
        let mut out = Vec::new();
        for (kind, name, lang) in found {
            // SAFETY: as in `kept_resources`.
            let data = unsafe {
                let info = FindResourceExW(Some(module), kind.as_pcwstr(), name.as_pcwstr(), lang);
                if info.is_invalid() {
                    continue;
                }
                let size = SizeofResource(Some(module), info) as usize;
                let Ok(handle) = LoadResource(Some(module), info) else { continue };
                let ptr = LockResource(handle) as *const u8;
                if ptr.is_null() {
                    continue;
                }
                std::slice::from_raw_parts(ptr, size).to_vec()
            };
            out.push(Resource { kind, name, lang, data });
        }
        // SAFETY: loaded above.
        unsafe {
            let _ = FreeLibrary(module);
        }
        Ok(out)
    }

    /// A Start menu shortcut to `exe`. Its AppUserModelID is the app's
    /// identifier, the same one the runtime sets on its process, so the
    /// taskbar groups the running app with its pinned shortcut and toasts
    /// carry its name and icon.
    pub fn create_shortcut(lnk: &Path, exe: &Path, aumid: &str, description: &str) -> Result<(), String> {
        if let Some(dir) = lnk.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        // SAFETY: COM is initialised for this call only and released below;
        // every interface pointer is owned by its wrapper.
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let result = (|| -> windows::core::Result<()> {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(&HSTRING::from(exe.as_os_str()))?;
                if let Some(dir) = exe.parent() {
                    link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
                }
                link.SetDescription(&HSTRING::from(description))?;
                link.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)?;
                let store: IPropertyStore = link.cast()?;
                store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(aumid))?;
                store.Commit()?;
                let file: IPersistFile = link.cast()?;
                file.Save(&HSTRING::from(lnk.as_os_str()), true)?;
                Ok(())
            })();
            if init.is_ok() {
                CoUninitialize();
            }
            result.map_err(|e| format!("cannot create the shortcut {}: {e}", lnk.display()))
        }
    }

    pub fn remove_shortcut(lnk: &Path) {
        let _ = std::fs::remove_file(lnk);
    }

    /// Tell Explorer that these files changed, and that icons should be
    /// read again. A remade app keeps its exe and shortcut paths, and
    /// Explorer caches icons by path: without this, the Start menu and the
    /// taskbar (which shows the shortcut's icon for the app's windows) keep
    /// the old icon until the cache is rebuilt.
    pub fn refresh_icons(paths: &[&Path]) {
        for path in paths {
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: `wide` is a NUL-terminated path that outlives the call.
            unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(wide.as_ptr() as *const c_void), None) };
        }
        // SAFETY: this event takes no items.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST | SHCNF_FLUSHNOWAIT, None, None) };
    }

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\";
    /// The user's login items (Open at sign-in), one value per app.
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    /// An entry in Settings > Apps for the app, under the current user (no
    /// administrator rights). Uninstalling it closes the app and removes
    /// its folder, shortcut and this entry; the app's data (sign-ins) stays,
    /// as a browser profile would. The `ping` waits two seconds for the
    /// closed app to let go of its files (cmd has no plain sleep).
    pub fn register_uninstall(
        identifier: &str,
        name: &str,
        version: &str,
        exe: &Path,
        dir: &Path,
        lnk: &Path,
        size_kb: u32,
    ) -> Result<(), String> {
        let exe_name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let uninstall = format!(
            "cmd.exe /d /c \"taskkill /f /im \"{exe_name}\" >nul 2>&1 & ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\" & del /f /q \"{}\" & reg delete \"HKCU\\{RUN}\" /v \"{identifier}\" /f >nul 2>&1 & reg delete \"HKCU\\{UNINSTALL}{identifier}\" /f >nul\"",
            dir.display(),
            lnk.display(),
        );
        let key_path = HSTRING::from(format!("{UNINSTALL}{identifier}"));
        let mut key = HKEY::default();
        // SAFETY: `key` is closed below; every string is a NUL-terminated HSTRING.
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &key_path,
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
            .ok()
            .map_err(|e| format!("cannot register the app: {e}"))?;
            let text = |name: &str, value: &str| {
                let data: Vec<u8> = value.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
                RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(&data))
            };
            let number = |name: &str, value: u32| RegSetValueExW(key, &HSTRING::from(name), None, REG_DWORD, Some(&value.to_le_bytes()));
            let results = [
                text("DisplayName", name),
                text("DisplayVersion", version),
                text("DisplayIcon", &format!("{},0", exe.display())),
                text("Publisher", "Made with Nativy"),
                text("InstallLocation", &dir.display().to_string()),
                text("UninstallString", &uninstall),
                number("NoModify", 1),
                number("NoRepair", 1),
                number("EstimatedSize", size_kb),
            ];
            let _ = RegCloseKey(key);
            for r in results {
                r.ok().map_err(|e| format!("cannot register the app: {e}"))?;
            }
        }
        Ok(())
    }

    /// Removes the app's value from the user's Run key, which the app sets
    /// itself when it starts with Open at sign-in on.
    pub fn remove_login_item(identifier: &str) {
        let run = HSTRING::from(RUN);
        let name = HSTRING::from(identifier);
        // SAFETY: a plain registry call with NUL-terminated strings.
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &run, &name);
        }
    }

    /// Sets the app's value in the user's Run key: its quoted path, as the
    /// app itself writes it (the runtime's autostart.rs).
    pub fn set_login_item(identifier: &str, exe: &Path) -> Result<(), String> {
        let mut key = HKEY::default();
        let command: Vec<u8> =
            format!("\"{}\"", exe.display()).encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
        // SAFETY: `key` is closed below; every string is a NUL-terminated HSTRING.
        unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(RUN), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None)
                .ok()
                .map_err(|e| format!("cannot open the login items: {e}"))?;
            let set = RegSetValueExW(key, &HSTRING::from(identifier), None, REG_SZ, Some(&command));
            let _ = RegCloseKey(key);
            set.ok().map_err(|e| format!("cannot add the login item: {e}"))
        }
    }

    pub fn unregister_uninstall(identifier: &str) {
        let key_path = HSTRING::from(format!("{UNINSTALL}{identifier}"));
        // SAFETY: a plain registry call with a NUL-terminated path.
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &key_path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }

    #[test]
    fn version_parts_read_semver_and_tolerate_suffixes() {
        assert_eq!(version_parts("1.2.3"), [1, 2, 3, 0]);
        assert_eq!(version_parts("2.0.0-beta.1"), [2, 0, 0, 1]);
        assert_eq!(version_parts("10"), [10, 0, 0, 0]);
        assert_eq!(version_parts(""), [0, 0, 0, 0]);
    }

    #[test]
    fn version_info_is_well_formed() {
        let blob = version_info(&VersionText {
            description: "Twitch",
            product: "Twitch",
            version: "1.2.3",
            company: "Made with Nativy",
            copyright: "",
            file_name: "Twitch.exe",
        });
        // The root length covers the whole blob; 32-bit aligned throughout.
        assert_eq!(read_u16(&blob, 0) as usize, blob.len());
        assert_eq!(read_u16(&blob, 2), 52);
        assert_eq!(blob.len() % 4, 0);
        // VS_FIXEDFILEINFO follows the padded "VS_VERSION_INFO" key at 40.
        assert_eq!(&blob[40..44], &0xFEEF_04BDu32.to_le_bytes());
        assert_eq!(&blob[48..52], &((1u32 << 16) | 2).to_le_bytes());
        assert_eq!(&blob[52..56], &(3u32 << 16).to_le_bytes());
        // The strings are there in UTF-16.
        let text: Vec<u16> = blob.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let text = String::from_utf16_lossy(&text);
        for needle in ["StringFileInfo", "040904B0", "FileDescription", "Twitch.exe", "VarFileInfo", "Translation"] {
            assert!(text.contains(needle), "{needle}");
        }
    }

    #[test]
    fn a_wide_transparent_border_is_cut_to_the_margin() {
        // youtube.com's icon: 512 px, the logo only 334 x 233 in the middle.
        let (w, h) = (512u32, 512u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 140..373 {
            for x in 89..423 {
                rgba[((y * w + x) * 4) as usize..][..4].copy_from_slice(&[255, 0, 51, 255]);
            }
        }
        let (out, side) = square_canvas(&rgba, w, h);
        // The logo now spans the icon but for 1/16 on each side.
        assert_eq!(side, (334.0 / (1.0 - 2.0 * MARGIN)).ceil() as u32);
        let alpha = |x: u32, y: u32| out[((y * side + x) * 4 + 3) as usize];
        let (left, top) = ((side - 334) / 2, (side - 233) / 2);
        assert_eq!(alpha(left, top), 255);
        assert_eq!(alpha(left - 1, top), 0);
        assert_eq!(alpha(left + 333, top + 232), 255);
        assert_eq!(alpha(left + 334, top + 232), 0);

        // A drawing that fills its square, or a blank image, stays as it is.
        let full = [9u8, 9, 9, 255].repeat(64 * 64);
        assert_eq!(square_canvas(&full, 64, 64), (full.clone(), 64));
        let blank = vec![0u8; 64 * 64 * 4];
        assert_eq!(square_canvas(&blank, 64, 64), (blank.clone(), 64));
        // A margin already near 1/16 is kept, not tightened.
        let mut near = vec![0u8; 64 * 64 * 4];
        for y in 3..61 {
            for x in 3..61 {
                near[((y * 64 + x) * 4 + 3) as usize] = 255;
            }
        }
        assert_eq!(square_canvas(&near, 64, 64).1, 64);
    }

    #[test]
    fn png_icons_become_every_size_and_keep_their_colour() {
        let dir = std::env::temp_dir().join(format!("nativy-winbrand-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A 300x200 opaque red image: not square, not a listed size.
        let image = ico::IconImage::from_rgba_data(300, 200, [255u8, 0, 0, 255].repeat(300 * 200));
        let png = dir.join("icon.png");
        image.write_png(std::fs::File::create(&png).unwrap()).unwrap();
        let set = icon_set(&png).unwrap();
        let sizes: Vec<u32> = set.entries().iter().map(|e| e.width()).collect();
        assert_eq!(sizes, ICON_SIZES.to_vec());
        assert!(set.entries().last().unwrap().is_png());
        // The centre stays red; the padded top edge is transparent.
        let big = set.entries()[3].decode().unwrap();
        let px = |x: u32, y: u32| big.rgba_data()[((y * 48 + x) * 4) as usize..][..4].to_vec();
        assert_eq!(px(24, 24), vec![255, 0, 0, 255]);
        assert_eq!(px(24, 0)[3], 0);

        let group = group_icon(&set, 1);
        assert_eq!(read_u16(&group, 4), ICON_SIZES.len() as u16);
        // The 256 px entry is written as 0, as GRPICONDIR requires.
        assert_eq!(group[6 + 14 * 5], 0);
        assert_eq!(read_u16(&group, 6 + 14 * 5 + 12), 6);

        // A palette PNG, as sites often serve (twitch.tv's touch icon is one).
        let indexed = dir.join("indexed.png");
        {
            let mut encoder = png::Encoder::new(std::fs::File::create(&indexed).unwrap(), 2, 1);
            encoder.set_color(png::ColorType::Indexed);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_palette(vec![0u8, 0, 255, 0, 255, 0]);
            encoder.set_trns(vec![255u8, 0]);
            encoder.write_header().unwrap().write_image_data(&[0, 1]).unwrap();
        }
        assert_eq!(decode_png(&std::fs::read(&indexed).unwrap()).unwrap(), (vec![0, 0, 255, 255, 0, 255, 0, 0], 2, 1));
        assert_eq!(icon_set(&indexed).unwrap().entries().len(), ICON_SIZES.len());

        let ico_path = dir.join("icon.ico");
        set.write(std::fs::File::create(&ico_path).unwrap()).unwrap();
        assert_eq!(icon_set(&ico_path).unwrap().entries().len(), ICON_SIZES.len());
        assert!(icon_set(&dir.join("icon.svg")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
