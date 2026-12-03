//! "Reset app data": the folders a Pake-built app keeps its WebView profile,
//! window state and last URL in (FEATURES R-SES-7). Pake only offers this
//! from the macOS menu.
//!
//! - WebView profile: `<config dir>/<product name>` on Windows/Linux
//!   (`EBWebView` inside it on Windows); WebKit's per-bundle stores keyed by
//!   identifier on macOS.
//! - Tauri app folders (`last-url.txt`, `.window-state.json`): keyed by the
//!   identifier, which Nativy generates, so they never belong to another
//!   program.
//!
//! A name-keyed folder could collide with an unrelated program of the same
//! name, so on Windows only its `EBWebView` profile is removed, and the
//! confirmation dialog always lists every path first.

use crate::models::AppEntry;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub fn candidate_paths(handle: &AppHandle, app: &AppEntry) -> Vec<PathBuf> {
    let resolver = handle.path();
    let id = &app.identifier;
    let mut paths = Vec::new();
    for base in [resolver.config_dir(), resolver.data_dir(), resolver.local_data_dir(), resolver.cache_dir()]
        .into_iter()
        .flatten()
    {
        paths.push(base.join(id));
    }

    #[cfg(windows)]
    if let Ok(config) = resolver.config_dir() {
        paths.push(config.join(&app.name).join("EBWebView"));
    }
    #[cfg(target_os = "linux")]
    if let Ok(config) = resolver.config_dir() {
        paths.push(config.join(crate::validate::linux_package_name(&app.name)));
    }
    #[cfg(target_os = "macos")]
    if let Ok(home) = resolver.home_dir() {
        let lib = home.join("Library");
        paths.push(lib.join("WebKit").join(id));
        paths.push(lib.join("HTTPStorages").join(id));
        paths.push(lib.join("HTTPStorages").join(format!("{id}.binarycookies")));
        paths.push(lib.join("Saved Application State").join(format!("{id}.savedState")));
    }

    paths.sort();
    paths.dedup();
    paths
}

/// Paths that exist right now, for the confirmation dialog.
pub fn existing_paths(handle: &AppHandle, app: &AppEntry) -> Vec<String> {
    candidate_paths(handle, app).into_iter().filter(|p| p.exists()).map(|p| p.display().to_string()).collect()
}

/// Remove the app's data. Returns the removed paths; fails on the first path
/// that cannot be removed (usually because the app is still running).
pub fn reset(handle: &AppHandle, app: &AppEntry) -> Result<Vec<String>, String> {
    let mut removed = Vec::new();
    for path in candidate_paths(handle, app) {
        if !path.exists() {
            continue;
        }
        let result = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        match result {
            Ok(()) => removed.push(path.display().to_string()),
            Err(err) => {
                return Err(format!(
                    "Could not remove {}: {err}. Quit {} and try again.",
                    path.display(),
                    app.name
                ))
            }
        }
    }
    Ok(removed)
}
