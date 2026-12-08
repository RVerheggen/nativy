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

/// Pake's apps save some state that they put back on the next start, over
/// the app's own settings. Nativy calls this after a build and before it
/// launches an app, so a changed setting takes effect:
///
/// - whether the window had a title bar (the window-state plugin's
///   `decorated`), against Frameless window. Size and position stay as the
///   user left them.
/// - the last page (`last-url.txt`), when it is on another site than the
///   app's address, which happens when the address was changed.
///
/// The zoom the page remembers is reset by a script instead; see
/// `pake::zoom_script`.
pub fn sync_saved_state(handle: &AppHandle, app: &AppEntry) {
    // An app made from Nativy's runtime does this itself, at every start.
    if crate::runtimeapp::is_made_from_runtime(app) {
        return;
    }
    let resolver = handle.path();
    if let Ok(config) = resolver.config_dir() {
        let file = config.join(&app.identifier).join(".window-state.json");
        if let Ok(text) = std::fs::read_to_string(&file) {
            // macOS ignores the option; its apps always keep their decorations.
            let decorated = !(app.options.hide_window_decorations && std::env::consts::OS != "macos");
            if let Some(fixed) = with_decorated(&text, decorated) {
                let _ = crate::util::atomic_write(&file, fixed.as_bytes());
            }
        }
    }
    if let Ok(data) = resolver.data_dir() {
        let file = data.join(&app.identifier).join("last-url.txt");
        if let Ok(text) = std::fs::read_to_string(&file) {
            if !last_page_belongs(&text, &app.url) {
                let _ = std::fs::remove_file(&file);
            }
        }
    }
}

/// Whether a saved last page is on the same site as the app's address.
fn last_page_belongs(saved: &str, address: &str) -> bool {
    match (tauri::Url::parse(saved.trim()), tauri::Url::parse(address)) {
        (Ok(saved), Ok(address)) => crate::siteicon::same_site(&saved, &address),
        // Unreadable: Pake ignores it too.
        _ => true,
    }
}

/// `text` with every saved window's `decorated` set to `decorated`, or
/// `None` if nothing needs to change (or it isn't a window-state file).
fn with_decorated(text: &str, decorated: bool) -> Option<String> {
    let mut state: serde_json::Value = serde_json::from_str(text).ok()?;
    let mut changed = false;
    for window in state.as_object_mut()?.values_mut() {
        if let Some(value) = window.get_mut("decorated") {
            if value.as_bool() != Some(decorated) {
                *value = serde_json::Value::Bool(decorated);
                changed = true;
            }
        }
    }
    changed.then(|| serde_json::to_string_pretty(&state).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::{last_page_belongs, with_decorated};

    #[test]
    fn last_page_must_be_on_the_apps_site() {
        assert!(last_page_belongs("https://www.twitch.tv/directory", "https://twitch.tv/"));
        assert!(!last_page_belongs("https://www.twitch.tv/directory", "https://www.youtube.com/"));
        assert!(last_page_belongs("garbage", "https://twitch.tv/"));
    }

    const SAVED: &str = r#"{"pake":{"width":1200,"height":780,"x":221,"y":401,"maximized":false,"visible":true,"decorated":true,"fullscreen":false}}"#;

    #[test]
    fn decorated_follows_the_setting() {
        let fixed = with_decorated(SAVED, false).expect("changed");
        let v: serde_json::Value = serde_json::from_str(&fixed).unwrap();
        assert_eq!(v["pake"]["decorated"], false);
        assert_eq!(v["pake"]["width"], 1200);
        assert_eq!(v["pake"]["x"], 221);
        // Already right, or not a window-state file: leave it alone.
        assert_eq!(with_decorated(SAVED, true), None);
        assert_eq!(with_decorated("not json", false), None);
        assert_eq!(with_decorated("[1, 2]", false), None);
    }
}
