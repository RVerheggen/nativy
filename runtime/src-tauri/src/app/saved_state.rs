//! Nativy: a changed setting wins over what the app saved last time
//! (FEATURE_AUDIT section 13). Pake puts back the last page, the window's
//! size and position, and whether it had a title bar on every start, so a
//! new address, size or Frameless window setting seemed to do nothing.
//!
//! The runtime keeps the settings it last started with in
//! `<app data>/nativy-settings.json`. At start, before the window-state
//! plugin reads its file, it drops each saved value whose setting changed:
//!
//! - a new address: the last page (`last-url.txt`);
//! - a new size or Maximize: the main window's saved size and position;
//! - Frameless window on or off: the saved `decorated` flag.
//!
//! The zoom the page remembers is reset per site by `zoom_setting_script`.

use crate::app::config::WindowConfig;
use serde::{Deserialize, Serialize};
use std::path::Path;

const RECORD: &str = "nativy-settings.json";
const LAST_URL: &str = "last-url.txt";
const WINDOW_STATE: &str = ".window-state.json";
const MAIN_WINDOW: &str = "pake";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Started {
    url: String,
    width: f64,
    height: f64,
    maximize: bool,
    decorated: bool,
}

impl Started {
    fn from(window: &WindowConfig) -> Started {
        Started {
            url: window.url.clone(),
            width: window.width,
            height: window.height,
            maximize: window.maximize,
            // macOS keeps its title bar; Pake ignores the option there.
            decorated: !(window.hide_window_decorations && !cfg!(target_os = "macos")),
        }
    }
}

/// Apply the rules above for the app with `identifier`, in the folders
/// Tauri gives it (`<config dir>/<id>` and `<data dir>/<id>`).
pub fn reconcile(identifier: &str, window: &WindowConfig) {
    let (Some(config), Some(data)) = (dirs::config_dir(), dirs::data_dir()) else {
        return;
    };
    if let Err(error) = reconcile_in(&config.join(identifier), &data.join(identifier), window) {
        eprintln!("[Nativy] Could not compare the settings with the saved state: {error}");
    }
}

fn reconcile_in(config_dir: &Path, data_dir: &Path, window: &WindowConfig) -> std::io::Result<()> {
    let now = Started::from(window);
    let record = data_dir.join(RECORD);
    let before: Option<Started> = std::fs::read_to_string(&record)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    if before.as_ref() == Some(&now) {
        return Ok(());
    }
    if let Some(before) = before {
        if before.url != now.url {
            remove(&data_dir.join(LAST_URL))?;
        }
        let state_file = config_dir.join(WINDOW_STATE);
        if let Ok(text) = std::fs::read_to_string(&state_file) {
            let resized = before.width != now.width || before.height != now.height || before.maximize != now.maximize;
            let decorated = (before.decorated != now.decorated).then_some(now.decorated);
            if let Some(fixed) = fix_window_state(&text, resized, decorated) {
                std::fs::write(&state_file, fixed)?;
            }
        }
    }
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(&record, serde_json::to_string_pretty(&now).unwrap_or_default())
}

fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The window-state file with the main window's entry dropped (`resized`)
/// and every window's `decorated` set (`decorated`); `None` when nothing
/// changes or the file isn't one.
fn fix_window_state(text: &str, resized: bool, decorated: Option<bool>) -> Option<String> {
    let mut state: serde_json::Value = serde_json::from_str(text).ok()?;
    let windows = state.as_object_mut()?;
    let mut changed = resized && windows.remove(MAIN_WINDOW).is_some();
    if let Some(decorated) = decorated {
        for window in windows.values_mut() {
            if let Some(value) = window.get_mut("decorated") {
                if value.as_bool() != Some(decorated) {
                    *value = serde_json::Value::Bool(decorated);
                    changed = true;
                }
            }
        }
    }
    changed.then(|| serde_json::to_string(&state).ok()).flatten()
}

/// A document-start script that applies the Zoom setting once per site when
/// it changed, over the zoom the page remembers (`htmlZoom`, which
/// `event.js` restores). Zooming with Ctrl + and − is still remembered
/// until the setting changes again. Nativy's pake-cli builds used the same
/// `nativyZoomSetting` key from a late script, so their record carries over.
pub fn zoom_setting_script(zoom: u32) -> String {
    format!(
        r#"(() => {{
  if (window.top !== window) return;
  try {{
    const setting = "{zoom}";
    if (localStorage.getItem("nativyZoomSetting") === setting) return;
    localStorage.setItem("nativyZoomSetting", setting);
    localStorage.setItem("htmlZoom", setting + "%");
  }} catch (_) {{}}
}})();
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::config::PakeConfig;

    fn window() -> WindowConfig {
        let config: PakeConfig = serde_json::from_str(include_str!("../../pake.json")).unwrap();
        let mut window = config.windows[0].clone();
        window.url = "https://example.com/".into();
        window
    }

    fn folders(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("nativy-saved-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (config, data) = (root.join("config"), root.join("data"));
        std::fs::create_dir_all(&config).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        (config, data)
    }

    const STATE: &str = r#"{"pake":{"width":900,"height":600,"x":10,"y":20,"decorated":true},"pake_2":{"width":800,"height":500,"decorated":true}}"#;

    #[test]
    fn the_first_start_only_records() {
        let (config, data) = folders("first");
        std::fs::write(data.join(LAST_URL), "https://example.com/deep").unwrap();
        std::fs::write(config.join(WINDOW_STATE), STATE).unwrap();
        reconcile_in(&config, &data, &window()).unwrap();
        assert!(data.join(LAST_URL).exists());
        assert_eq!(std::fs::read_to_string(config.join(WINDOW_STATE)).unwrap(), STATE);
        assert!(data.join(RECORD).exists());
    }

    #[test]
    fn unchanged_settings_keep_everything() {
        let (config, data) = folders("same");
        reconcile_in(&config, &data, &window()).unwrap();
        std::fs::write(data.join(LAST_URL), "https://example.com/deep").unwrap();
        std::fs::write(config.join(WINDOW_STATE), STATE).unwrap();
        reconcile_in(&config, &data, &window()).unwrap();
        assert!(data.join(LAST_URL).exists());
        assert_eq!(std::fs::read_to_string(config.join(WINDOW_STATE)).unwrap(), STATE);
    }

    #[test]
    fn a_new_address_forgets_the_last_page_only() {
        let (config, data) = folders("url");
        reconcile_in(&config, &data, &window()).unwrap();
        std::fs::write(data.join(LAST_URL), "https://example.com/deep").unwrap();
        std::fs::write(config.join(WINDOW_STATE), STATE).unwrap();
        let mut moved = window();
        moved.url = "https://other.example/".into();
        reconcile_in(&config, &data, &moved).unwrap();
        assert!(!data.join(LAST_URL).exists());
        assert_eq!(std::fs::read_to_string(config.join(WINDOW_STATE)).unwrap(), STATE);
    }

    #[test]
    fn a_new_size_forgets_the_main_window_only() {
        let (config, data) = folders("size");
        reconcile_in(&config, &data, &window()).unwrap();
        std::fs::write(config.join(WINDOW_STATE), STATE).unwrap();
        let mut bigger = window();
        bigger.width += 100.0;
        reconcile_in(&config, &data, &bigger).unwrap();
        let state: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(config.join(WINDOW_STATE)).unwrap()).unwrap();
        assert!(state.get("pake").is_none());
        assert_eq!(state["pake_2"]["width"], 800);
        // The next start with the same size keeps what was saved since.
        std::fs::write(config.join(WINDOW_STATE), STATE).unwrap();
        reconcile_in(&config, &data, &bigger).unwrap();
        assert_eq!(std::fs::read_to_string(config.join(WINDOW_STATE)).unwrap(), STATE);
    }

    #[test]
    #[cfg_attr(target_os = "macos", ignore = "macOS keeps its title bar")]
    fn frameless_sets_every_saved_window() {
        let (config, data) = folders("frame");
        reconcile_in(&config, &data, &window()).unwrap();
        std::fs::write(config.join(WINDOW_STATE), STATE).unwrap();
        let mut frameless = window();
        frameless.hide_window_decorations = true;
        reconcile_in(&config, &data, &frameless).unwrap();
        let state: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(config.join(WINDOW_STATE)).unwrap()).unwrap();
        assert_eq!(state["pake"]["decorated"], false);
        assert_eq!(state["pake_2"]["decorated"], false);
        assert_eq!(state["pake"]["width"], 900);
    }

    #[test]
    fn zoom_script_names_the_setting() {
        let script = zoom_setting_script(120);
        assert!(script.contains(r#"const setting = "120";"#));
        assert!(script.contains("htmlZoom"));
    }
}
