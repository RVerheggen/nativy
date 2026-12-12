//! Nativy's on-disk state: the JSON app library, icon store, logs and the
//! folders builds use. All writes to `library.json` are atomic.

use crate::error::{AppError, AppResult};
use crate::models::{AppEntry, Library};
use crate::util;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Generic default app icon. Pake must never fetch a logo from third-party
/// services, so Nativy always passes an icon (FEATURES R-IN-6).
const DEFAULT_ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
<rect x="64" y="64" width="896" height="896" rx="208" fill="#292524"/>
<rect x="262" y="302" width="500" height="420" rx="60" fill="none" stroke="#FAFAF9" stroke-width="44"/>
<path d="M262 418H762" stroke="#FAFAF9" stroke-width="44"/>
<circle cx="334" cy="360" r="20" fill="#F97316"/>
</svg>
"##;

#[derive(Debug, Clone)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub library_file: PathBuf,
    pub icons_dir: PathBuf,
    pub logs_dir: PathBuf,
    /// Per-build config, custom CSS/JS files.
    pub work_dir: PathBuf,
    /// The cargo cache pake-cli builds shared (before 0.3.0). Settings offers
    /// to remove it while it is there.
    pub cargo_target_dir: PathBuf,
    pub default_icon: PathBuf,
    /// Site icons fetched for the editor, until the app is saved (they are
    /// then copied into `icons_dir`). Kept apart from `icons_dir` on purpose.
    pub fetched_icons_dir: PathBuf,
}

impl Paths {
    pub fn resolve(app: &AppHandle) -> AppResult<Self> {
        let resolver = app.path();
        let data_dir = resolver.app_data_dir()?;
        let cache_root = resolver.app_cache_dir().unwrap_or_else(|_| data_dir.join("cache"));
        Ok(Self {
            library_file: data_dir.join("library.json"),
            icons_dir: data_dir.join("icons"),
            logs_dir: data_dir.join("logs"),
            work_dir: data_dir.join("work"),
            default_icon: data_dir.join("icons").join("default-icon.svg"),
            fetched_icons_dir: cache_root.join("fetched-icons"),
            cargo_target_dir: cache_root.join("cargo-target"),
            data_dir,
        })
    }

    pub fn ensure(&self) -> AppResult<()> {
        for dir in [&self.data_dir, &self.icons_dir, &self.logs_dir, &self.work_dir] {
            std::fs::create_dir_all(dir)?;
        }
        if std::fs::read_to_string(&self.default_icon).ok().as_deref() != Some(DEFAULT_ICON_SVG) {
            util::atomic_write(&self.default_icon, DEFAULT_ICON_SVG.as_bytes())?;
        }
        Ok(())
    }

    pub fn log_file(&self, app_id: &str) -> PathBuf {
        self.logs_dir.join(format!("{app_id}.log"))
    }

    pub fn app_work_dir(&self, app_id: &str) -> PathBuf {
        self.work_dir.join(app_id)
    }
}

/// Where the UI's monogram for an app without an icon is written before a
/// make, so the app looks like it does in Nativy.
pub fn monogram_path(paths: &Paths, app_id: &str) -> PathBuf {
    paths.app_work_dir(app_id).join("monogram.png")
}

/// The image an app is made with. No icon of its own: the monogram Nativy
/// shows for the app (drawn by the UI, see `monogram_path`), else the
/// neutral default.
pub fn icon_for(paths: &Paths, app: &AppEntry) -> PathBuf {
    let monogram = monogram_path(paths, &app.id);
    match &app.icon {
        Some(icon) => PathBuf::from(icon),
        None if monogram.is_file() => monogram,
        None => paths.default_icon.clone(),
    }
}

/// Read the library. A file that cannot be parsed is moved aside (never
/// silently overwritten) and an empty library is returned.
pub fn load(paths: &Paths) -> Library {
    let Ok(text) = std::fs::read_to_string(&paths.library_file) else {
        return Library::default();
    };
    match serde_json::from_str::<Library>(&text) {
        Ok(lib) => lib,
        Err(err) => {
            let backup = paths.data_dir.join(format!("library.corrupt-{}.json", util::now_ms()));
            let _ = std::fs::rename(&paths.library_file, &backup);
            eprintln!("[nativy] library.json was unreadable ({err}); moved to {}", backup.display());
            Library::default()
        }
    }
}

pub fn save(paths: &Paths, library: &Library) -> AppResult<()> {
    let json = serde_json::to_vec_pretty(library)?;
    util::atomic_write(&paths.library_file, &json)
        .map_err(|e| AppError::new("IO", format!("Could not save the app library: {e}")))
}

pub const ICON_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "webp", "svg", "ico", "icns"];

pub fn icon_extension_ok(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| ICON_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Copy a user-chosen icon into the icon store (unless it is already there)
/// and return the stored path. Old icons of the app are removed.
pub fn import_icon(paths: &Paths, app_id: &str, source: &str) -> AppResult<String> {
    let source_path = PathBuf::from(source);
    if source_path.starts_with(&paths.icons_dir) && source_path.is_file() {
        return Ok(source.to_string());
    }
    if !source_path.is_file() {
        return Err(AppError::invalid(format!("The icon file \"{source}\" does not exist.")));
    }
    if !icon_extension_ok(&source_path) {
        return Err(AppError::invalid("Icons must be PNG, JPG, WebP, SVG, ICO or ICNS files."));
    }
    let ext = source_path.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    remove_icons(paths, app_id);
    let target = paths.icons_dir.join(format!("{app_id}-{}.{ext}", util::now_ms()));
    std::fs::copy(&source_path, &target)?;
    Ok(target.to_string_lossy().into_owned())
}

pub fn remove_icons(paths: &Paths, app_id: &str) {
    if let Ok(entries) = std::fs::read_dir(&paths.icons_dir) {
        let prefix = format!("{app_id}-");
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
