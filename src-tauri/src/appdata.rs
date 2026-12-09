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

/// Moving an app to the runtime keeps its logins (REWRITE_PLAN.md §9): a
/// pake-cli app keeps its WebView profile under the app's name, a runtime
/// app under its identifier. The first time the app is made from the
/// runtime, the old profile is copied over; a copy, so the old install
/// still works until the user removes it. macOS keys WebKit's stores by the
/// identifier for both, so nothing moves there.
pub fn carry_over_profile(handle: &AppHandle, app: &AppEntry, log: &mut impl FnMut(String)) {
    // Only an app built before, and not yet made from the runtime: a new
    // app must not pick up another program's profile of the same name.
    match &app.last_build {
        Some(record) if !(record.runtime && record.ok) => {}
        _ => return,
    }
    let Ok(config) = handle.path().config_dir() else { return };
    let Some((old, new)) = profile_folders(&config, app, std::env::consts::OS) else { return };
    match copy_profile(&old, &new) {
        Ok(true) => log(format!("[nativy] Logins: the app's sign-ins were copied from {}.", old.display())),
        Ok(false) => {}
        Err(e) => log(format!("[nativy] Logins: the app's earlier sign-ins could not be copied ({e}); sign in again in the app.")),
    }
}

/// The pake-cli profile and where the runtime keeps it, on Windows and Linux.
fn profile_folders(config: &std::path::Path, app: &AppEntry, os: &str) -> Option<(PathBuf, PathBuf)> {
    match os {
        "windows" => Some((config.join(&app.name).join("EBWebView"), config.join(&app.identifier).join("EBWebView"))),
        "linux" => Some((config.join(crate::validate::linux_package_name(&app.name)), config.join(&app.identifier))),
        _ => None,
    }
}

/// Caches a profile can do without: they rebuild, and they are most of its size.
const CACHES: [&str; 9] =
    ["Cache", "Code Cache", "GPUCache", "ShaderCache", "GrShaderCache", "DawnCache", "DawnGraphiteCache", "CacheStorage", "ScriptCache"];

/// Copy the profile `old` to `new` unless `new` already has one. Linux's
/// runtime folder also holds the window state, so only the files it lacks
/// are added there. Staged, so a failed copy leaves nothing half-done.
/// Returns whether anything was copied.
fn copy_profile(old: &std::path::Path, new: &std::path::Path) -> std::io::Result<bool> {
    if !old.is_dir() {
        return Ok(false);
    }
    let windows_profile = new.file_name().is_some_and(|n| n == "EBWebView");
    if windows_profile && new.exists() {
        return Ok(false);
    }
    // Linux: a runtime profile is there once WebKit wrote its storage.
    if !windows_profile && ["localstorage", "storage", "cookies.db"].iter().any(|f| new.join(f).exists()) {
        return Ok(false);
    }
    let mut stage = new.as_os_str().to_owned();
    stage.push(".nativy-copy");
    let stage = PathBuf::from(stage);
    let _ = std::fs::remove_dir_all(&stage);
    if let Err(e) = copy_dir(old, &stage) {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(e);
    }
    if windows_profile || !new.exists() {
        std::fs::rename(&stage, new)?;
    } else {
        // Into the existing folder, without replacing anything in it.
        for entry in std::fs::read_dir(&stage)? {
            let entry = entry?;
            let to = new.join(entry.file_name());
            if !to.exists() {
                std::fs::rename(entry.path(), to)?;
            }
        }
        let _ = std::fs::remove_dir_all(&stage);
    }
    Ok(true)
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if kind.is_symlink() || CACHES.iter().any(|c| name == *c) {
            continue;
        }
        if kind.is_dir() {
            copy_dir(&entry.path(), &to.join(&name))?;
        } else {
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{copy_profile, last_page_belongs, profile_folders, with_decorated};
    use std::path::Path;

    #[test]
    fn a_pake_cli_profile_is_copied_once_without_its_caches() {
        let root = std::env::temp_dir().join(format!("nativy-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app: crate::models::AppEntry = serde_json::from_value(serde_json::json!({
            "id": "x", "name": "Mail", "identifier": "app.nativy.mail", "url": "https://mail.example",
            "source": "web", "status": "ready", "createdAt": 0, "updatedAt": 0, "options": {}
        }))
        .unwrap();
        let (old, new) = profile_folders(&root, &app, "windows").unwrap();
        assert_eq!(old, root.join("Mail").join("EBWebView"));
        assert_eq!(new, root.join("app.nativy.mail").join("EBWebView"));
        assert!(profile_folders(&root, &app, "macos").is_none());
        assert_eq!(profile_folders(&root, &app, "linux").unwrap().1, root.join("app.nativy.mail"));

        assert!(!copy_profile(&old, &new).unwrap(), "no old profile, nothing to do");
        std::fs::create_dir_all(old.join("Default").join("Cache")).unwrap();
        std::fs::write(old.join("Default").join("Cookies"), b"session").unwrap();
        std::fs::write(old.join("Default").join("Cache").join("data_0"), b"big").unwrap();
        assert!(copy_profile(&old, &new).unwrap());
        assert_eq!(std::fs::read(new.join("Default").join("Cookies")).unwrap(), b"session");
        assert!(!new.join("Default").join("Cache").exists(), "caches stay behind");
        assert!(old.join("Default").join("Cookies").is_file(), "the old app keeps its profile");
        // The runtime's own profile is never replaced.
        std::fs::write(old.join("Default").join("Cookies"), b"older").unwrap();
        assert!(!copy_profile(&old, &new).unwrap());
        assert_eq!(std::fs::read(new.join("Default").join("Cookies")).unwrap(), b"session");

        // Linux: added beside the window state the folder already holds.
        let (old, new) = profile_folders(&root, &app, "linux").unwrap();
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("cookies.db"), b"c").unwrap();
        std::fs::write(old.join(".window-state.json"), b"old").unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join(".window-state.json"), b"new").unwrap();
        assert!(copy_profile(&old, &new).unwrap());
        assert_eq!(std::fs::read(new.join("cookies.db")).unwrap(), b"c");
        assert_eq!(std::fs::read(new.join(".window-state.json")).unwrap(), b"new");
        assert!(!Path::new(&format!("{}.nativy-copy", new.display())).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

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
