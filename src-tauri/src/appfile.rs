//! A website app's settings as one file (`.nativy`) to give to someone
//! else, who imports it into their own Nativy and makes the app there.
//!
//! The file is JSON: the address, name, every option, custom CSS and
//! JavaScript, and the icon embedded as base64. Options that name files or
//! folders on the sender's computer (extensions, extra CSS and JS files, the
//! download folder) are left out on export and cleared again on import.
//! Importing never makes anything: the editor opens with the file's
//! settings, so the user reviews them first.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::models::{AppEntry, AppInput, AppOptions, IconOrigin, SourceKind};
use crate::util;

/// The file name extension, without the dot.
pub const EXTENSION: &str = "nativy";

/// The format this Nativy writes and reads.
const FORMAT: u32 = 1;

/// A file larger than this is not a settings file.
const MAX_FILE: u64 = 8 * 1024 * 1024;

/// The largest icon carried, as Nativy accepts icons from disk.
const MAX_ICON: usize = 4 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppFile {
    /// The format version: a newer Nativy may write a higher one.
    nativy: u32,
    /// The Nativy version that wrote the file, for messages only.
    #[serde(default)]
    exported_by: String,
    app: SharedApp,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SharedApp {
    name: String,
    url: String,
    #[serde(default)]
    options: AppOptions,
    #[serde(default)]
    custom_css: String,
    #[serde(default)]
    custom_js: String,
    #[serde(default)]
    icon: Option<SharedIcon>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SharedIcon {
    /// `png`, `jpg`, `jpeg`, `webp`, `svg`, `ico` or `icns`.
    format: String,
    /// The icon file's bytes, base64.
    data: String,
}

/// Options that point at the sender's own files and folders.
fn without_local_paths(mut options: AppOptions) -> AppOptions {
    options.extensions.clear();
    options.inject.clear();
    options.download_dir.clear();
    options.use_local_file = false;
    options
}

/// The file's text for `app`, with its icon from `icon` (the stored icon
/// file) when it has one. Websites only: a local app's pages stay on this
/// computer.
pub fn export(app: &AppEntry, icon: Option<&Path>, version: &str) -> Result<String, String> {
    if app.source != SourceKind::Web {
        return Err("Only website apps can be exported: an app made from local files needs those files too.".into());
    }
    let icon = match icon {
        Some(path) => {
            let format = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let bytes = std::fs::read(path).map_err(|e| format!("cannot read the app's icon: {e}"))?;
            (bytes.len() <= MAX_ICON).then(|| SharedIcon { format, data: util::base64(&bytes) })
        }
        None => None,
    };
    let file = AppFile {
        nativy: FORMAT,
        exported_by: version.to_string(),
        app: SharedApp {
            name: app.name.clone(),
            url: app.url.clone(),
            options: without_local_paths(app.options.clone()),
            custom_css: app.custom_css.clone(),
            custom_js: app.custom_js.clone(),
            icon,
        },
    };
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
}

/// Read a settings file into the editor's input. The icon, if any, is
/// written into `icons_dir` (the editor's not-yet-saved icons) after it
/// decodes as an image.
pub fn import(path: &Path, icons_dir: &Path) -> Result<AppInput, String> {
    let size = std::fs::metadata(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?.len();
    if size > MAX_FILE {
        return Err("This is not a Nativy settings file: it is far too large.".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    parse(&text, icons_dir)
}

fn parse(text: &str, icons_dir: &Path) -> Result<AppInput, String> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| "This is not a Nativy settings file.".to_string())?;
    let format = value.get("nativy").and_then(|v| v.as_u64()).ok_or("This is not a Nativy settings file.")?;
    if format > FORMAT as u64 {
        let by = value.get("exportedBy").and_then(|v| v.as_str()).unwrap_or("a newer Nativy");
        return Err(format!("This file was made by Nativy {by}, which this version can't read. Update Nativy first."));
    }
    let file: AppFile = serde_json::from_value(value).map_err(|e| format!("This settings file is damaged: {e}"))?;
    let app = file.app;
    let icon = match app.icon {
        Some(icon) => Some(save_icon(&icon, icons_dir)?),
        None => None,
    };
    Ok(AppInput {
        name: app.name,
        source: SourceKind::Web,
        url: app.url,
        icon_origin: icon.as_ref().map(|_| IconOrigin::File),
        icon,
        options: without_local_paths(app.options),
        custom_css: app.custom_css,
        custom_js: app.custom_js,
    })
}

fn save_icon(icon: &SharedIcon, icons_dir: &Path) -> Result<String, String> {
    let format = icon.format.to_ascii_lowercase();
    if !crate::store::ICON_EXTENSIONS.contains(&format.as_str()) {
        return Err(format!("The file's icon is a {format} file, which Nativy doesn't take."));
    }
    let bytes = util::base64_decode(&icon.data).filter(|b| !b.is_empty() && b.len() <= MAX_ICON).ok_or("The file's icon is damaged.")?;
    std::fs::create_dir_all(icons_dir).map_err(|e| e.to_string())?;
    let target = icons_dir.join(format!("imported-{}.{format}", util::now_ms()));
    std::fs::write(&target, &bytes).map_err(|e| e.to_string())?;
    // Only a real image comes in: the same readers that make the app's icon.
    let readable = if format == "ico" { crate::winbrand::icon_set(&target).map(|_| ()) } else { crate::appicons::decode(&target).map(|_| ()) };
    if let Err(e) = readable {
        let _ = std::fs::remove_file(&target);
        return Err(format!("The file's icon can't be read: {e}"));
    }
    Ok(target.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> AppEntry {
        serde_json::from_value(serde_json::json!({
            "id": "abcdef123456",
            "identifier": "app.nativy.twitch.abcdef",
            "name": "Twitch",
            "url": "https://twitch.tv/",
            "icon": null,
            "lastBuild": null,
            "createdAt": 0,
            "updatedAt": 0,
        }))
        .unwrap()
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nativy-appfile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_exported_app_imports_with_its_settings_and_icon() {
        let dir = temp("round");
        let mut a = app();
        a.custom_css = "body { margin: 0 }".into();
        a.custom_js = "console.log(1)".into();
        a.options.width = 1000;
        a.options.block_ads = true;
        a.options.proxy_url = "http://127.0.0.1:8080".into();
        // The sender's own files and folders stay behind.
        a.options.extensions = vec!["C:/Users/me/ext".into()];
        a.options.inject = vec!["C:/Users/me/extra.css".into()];
        a.options.download_dir = "C:/Users/me/Downloads".into();
        let icon = dir.join("icon.png");
        {
            let mut encoder = png::Encoder::new(std::fs::File::create(&icon).unwrap(), 8, 8);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&[255, 0, 0, 255].repeat(64)).unwrap();
        }

        let text = export(&a, Some(&icon), "0.3.2").unwrap();
        assert!(!text.contains("C:/Users/me"), "{text}");
        let file = dir.join("Twitch.nativy");
        std::fs::write(&file, &text).unwrap();

        let input = import(&file, &dir.join("icons")).unwrap();
        assert_eq!((input.name.as_str(), input.url.as_str(), input.source), ("Twitch", "https://twitch.tv/", SourceKind::Web));
        assert_eq!((input.custom_css.as_str(), input.custom_js.as_str()), ("body { margin: 0 }", "console.log(1)"));
        assert_eq!((input.options.width, input.options.block_ads, input.options.proxy_url.as_str()), (1000, true, "http://127.0.0.1:8080"));
        assert!(input.options.extensions.is_empty() && input.options.inject.is_empty() && input.options.download_dir.is_empty());
        assert_eq!(input.icon_origin, Some(IconOrigin::File));
        let imported = input.icon.unwrap();
        assert_eq!(std::fs::read(&imported).unwrap(), std::fs::read(&icon).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_apps_are_not_exported() {
        let mut a = app();
        a.source = SourceKind::Local;
        assert!(export(&a, None, "0.3.2").unwrap_err().contains("Only website apps"));
    }

    #[test]
    fn other_files_newer_formats_and_bad_icons_are_refused() {
        let dir = temp("refuse");
        assert!(parse("not json", &dir).unwrap_err().contains("not a Nativy settings file"));
        assert!(parse(r#"{"name": "x"}"#, &dir).unwrap_err().contains("not a Nativy settings file"));
        let newer = r#"{"nativy": 2, "exportedBy": "9.0.0", "app": {"name": "X", "url": "https://x.com/"}}"#;
        assert!(parse(newer, &dir).unwrap_err().contains("Nativy 9.0.0"));
        let exe = format!(r#"{{"nativy": 1, "app": {{"name": "X", "url": "https://x.com/", "icon": {{"format": "exe", "data": "{}"}}}}}}"#, util::base64(b"MZ"));
        assert!(parse(&exe, &dir).unwrap_err().contains("exe file"));
        let fake = format!(r#"{{"nativy": 1, "app": {{"name": "X", "url": "https://x.com/", "icon": {{"format": "png", "data": "{}"}}}}}}"#, util::base64(b"not a png"));
        assert!(parse(&fake, &dir).unwrap_err().contains("can't be read"));
        // A refused icon leaves nothing behind.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        // No icon, no options: the defaults.
        let bare = parse(r#"{"nativy": 1, "app": {"name": "X", "url": "https://x.com/"}}"#, &dir).unwrap();
        assert_eq!((bare.icon, bare.options), (None, AppOptions::default()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
