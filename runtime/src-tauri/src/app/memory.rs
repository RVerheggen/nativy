//! While an app's window is minimized or hidden (tray, hide on close), WebView2
//! is asked to use less memory: its MemoryUsageTargetLevel goes to Low, so it
//! drops caches and lets Windows page the rest out. The page keeps running
//! (music, video, notifications). The level goes back to Normal as soon as the
//! window is on screen again. Windows only: WebKit has no such setting.
//!
//! Every window event that can change this (resize, which is also minimize and
//! restore; focus; hide) calls `window_changed`, which reads the window's state
//! rather than trusting the event, so a show path nobody listed still ends up
//! back at Normal through the focus or resize it causes.

/// Looks at the window again and sets the level it needs.
#[cfg(not(target_os = "windows"))]
pub fn window_changed(_app: &tauri::AppHandle, _label: &str) {}

/// Forget a closed window.
#[cfg(not(target_os = "windows"))]
pub fn window_closed(_label: &str) {}

#[cfg(target_os = "windows")]
pub use imp::{window_changed, window_closed};

#[cfg(target_os = "windows")]
mod imp {
    use std::collections::HashSet;
    use std::sync::{LazyLock, Mutex};
    use std::time::Duration;
    use tauri::{AppHandle, Manager, WebviewWindow};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;

    /// Going to Low waits this long, so a quick minimize and back, or a hide on
    /// the way to a show, leaves the page alone.
    const SETTLE: Duration = Duration::from_secs(2);

    #[derive(Default)]
    struct State {
        /// Windows whose webview is at Low.
        low: HashSet<String>,
        /// Windows with a look scheduled after SETTLE.
        pending: HashSet<String>,
    }

    static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

    fn state() -> std::sync::MutexGuard<'static, State> {
        STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn out_of_sight(window: &WebviewWindow) -> bool {
        !window.is_visible().unwrap_or(true) || window.is_minimized().unwrap_or(false)
    }

    pub fn window_changed(app: &AppHandle, label: &str) {
        let Some(window) = app.get_webview_window(label) else { return };
        if !out_of_sight(&window) {
            // Back on screen: Normal at once, before the page is used.
            set_low(&window, false);
            return;
        }
        if !state().pending.insert(label.to_string()) {
            return;
        }
        let label = label.to_string();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SETTLE).await;
            state().pending.remove(&label);
            if out_of_sight(&window) {
                set_low(&window, true);
            }
        });
    }

    pub fn window_closed(label: &str) {
        let mut state = state();
        state.low.remove(label);
        state.pending.remove(label);
    }

    fn set_low(window: &WebviewWindow, low: bool) {
        {
            let mut state = state();
            let label = window.label().to_string();
            let changed = if low { state.low.insert(label) } else { state.low.remove(&label) };
            if !changed {
                return;
            }
        }
        let level = if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let _ = window.with_webview(move |webview| {
            // WebView2 older than 114 has no ICoreWebView2_19: nothing to do there.
            let result = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.cast::<ICoreWebView2_19>())
                    .and_then(|core| core.SetMemoryUsageTargetLevel(level))
            };
            if let Err(error) = result {
                eprintln!("[Nativy] Could not set the webview's memory level: {error}");
            }
        });
    }
}
