//! `.nativy` files the system asks Nativy to open: double-clicked in
//! Explorer, Finder or a file manager (the installers register the type,
//! `bundle.fileAssociations`).
//!
//! They arrive three ways: as arguments when Nativy starts, from a second
//! launch that the single-instance plugin hands over to the running Nativy
//! (Windows and Linux), and as `RunEvent::Opened` on macOS. Each goes into
//! one queue, followed by `EVENT`; the UI takes them out with
//! `take_opened_file` when it starts and whenever the event comes, so a file
//! that arrives before the window is ready is not lost.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::appfile;

/// Tells the UI that a file is waiting.
pub const EVENT: &str = "app-file-opened";

/// Files waiting for the UI, oldest first.
#[derive(Default)]
pub struct Opened(Mutex<Vec<String>>);

/// The `.nativy` files among a launch's arguments (the first is the program),
/// relative ones taken from `cwd`.
pub fn files_in(args: impl IntoIterator<Item = String>, cwd: &Path) -> Vec<String> {
    args.into_iter()
        .skip(1)
        .filter(|arg| Path::new(arg).extension().is_some_and(|e| e.eq_ignore_ascii_case(appfile::EXTENSION)))
        .map(|arg| {
            let path = PathBuf::from(&arg);
            if path.is_absolute() { arg } else { cwd.join(path).to_string_lossy().into_owned() }
        })
        .collect()
}

/// Queue `files` for the UI and tell it.
pub fn add(handle: &AppHandle, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    if let Some(opened) = handle.try_state::<Opened>() {
        if let Ok(mut queue) = opened.0.lock() {
            queue.extend(files);
        }
    }
    let _ = handle.emit(EVENT, ());
}

/// Raise the main window: a second launch, with a file or without.
pub fn bring_to_front(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The oldest file waiting, if any.
#[tauri::command]
pub fn take_opened_file(opened: State<'_, Opened>) -> Option<String> {
    let mut queue = opened.0.lock().ok()?;
    (!queue.is_empty()).then(|| queue.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_settings_files_are_taken_from_the_arguments() {
        let cwd = std::env::temp_dir();
        let absolute = cwd.join("Twitch.nativy").to_string_lossy().into_owned();
        let args = ["nativy", "--flag", &absolute, "notes.txt", "Shared.NATIVY"].map(String::from);
        let files = files_in(args, &cwd);
        assert_eq!(files, vec![absolute, cwd.join("Shared.NATIVY").to_string_lossy().into_owned()]);
        // The program itself is never a file to open.
        assert!(files_in(["C:/x/app.nativy".to_string()], &cwd).is_empty());
    }
}
