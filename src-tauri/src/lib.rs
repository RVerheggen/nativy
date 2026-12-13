//! Nativy: turns websites into desktop apps, made from its own runtime.

mod appdata;
mod appfile;
mod appicons;
mod builder;
mod commands;
mod filterlists;
mod error;
mod extensions;
mod linuxapp;
mod loginitem;
mod macapp;
mod macsign;
mod mainwindow;
mod models;
mod oldcopies;
mod opened;
mod runtimeapp;
mod siteicon;
mod state;
mod store;
mod util;
mod validate;
mod winbrand;

use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First, as the plugin asks: a second launch only hands over its
        // arguments (a double-clicked .nativy file) and quits.
        .plugin(tauri_plugin_single_instance::init(|handle, args, cwd| {
            opened::bring_to_front(handle);
            opened::add(handle, opened::files_in(args, std::path::Path::new(&cwd)));
        }))
        // Here, not in setup: macOS hands over a file opened at launch
        // (RunEvent::Opened) before Ready, when setup runs.
        .manage(opened::Opened::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let paths = store::Paths::resolve(app.handle())?;
            let state = state::AppState::load(paths).map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            // Keep the filter lists of apps that block fresh (at most daily).
            let blocking = state.library.lock().map(|l| l.apps.iter().any(|a| !runtimeapp::blocking_groups(&a.options).is_empty())).unwrap_or(false);
            if blocking {
                filterlists::refresh_soon(filterlists::dir(&state.paths.data_dir));
            }
            app.manage(state);
            let cwd = std::env::current_dir().unwrap_or_default();
            opened::add(app.handle(), opened::files_in(std::env::args(), &cwd));
            // Created hidden: shrunk to a small screen first, then shown.
            mainwindow::fit_and_show(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::validate_app,
            commands::create_app,
            commands::update_app,
            commands::delete_app,
            commands::build_app,
            commands::cancel_build,
            commands::launch_app,
            commands::reveal_app,
            commands::reveal_path,
            commands::read_build_log,
            commands::update_settings,
            commands::get_cache_size,
            commands::clear_build_cache,
            commands::app_data_paths,
            commands::app_problems,
            commands::old_copies,
            commands::read_extension,
            commands::export_app,
            commands::import_app_file,
            opened::take_opened_file,
            commands::remove_old_copy,
            commands::reset_app_data,
            commands::read_icon_preview,
            commands::app_changelog,
            commands::quit_app,
            commands::fetch_site_icon,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if must_confirm_quit(window.app_handle()) {
                    api.prevent_close();
                    let _ = window.emit(builder::EVENT_QUIT_REQUESTED, ());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Nativy")
        .run(|handle, event| {
            // A .nativy file opened in Finder, at start or later.
            #[cfg(target_os = "macos")]
            if let RunEvent::Opened { urls } = &event {
                let files = urls.iter().filter_map(|u| u.to_file_path().ok()).map(|p| p.to_string_lossy().into_owned());
                let cwd = std::env::current_dir().unwrap_or_default();
                opened::add(handle, opened::files_in(std::iter::once(String::new()).chain(files), &cwd));
                opened::bring_to_front(handle);
            }
            // ⌘Q on macOS and other exits that don't close the window first.
            // `code` is set for Nativy's own exits (quit_app, update restart).
            if let RunEvent::ExitRequested { code: None, api, .. } = event {
                if must_confirm_quit(handle) {
                    api.prevent_exit();
                    if let Some(w) = handle.get_webview_window("main") {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                    let _ = handle.emit(builder::EVENT_QUIT_REQUESTED, ());
                }
            }
        });
}

/// Quitting during a build, or with apps waiting to build, needs the user's
/// confirmation, because it stops them. `quit_app` sets `quitting` once they confirmed.
fn must_confirm_quit(handle: &tauri::AppHandle) -> bool {
    let state = handle.state::<state::AppState>();
    !state.quitting.load(Ordering::SeqCst) && state.has_build_work()
}

#[cfg(test)]
mod tests {
    /// Every command the UI can call is in `build.rs`'s list and granted in
    /// the window's capability. Tauri refuses one that is not, and the UI
    /// often ignores the error: `app_problems` went unnoticed that way.
    #[test]
    fn every_command_is_permitted() {
        let lib = include_str!("lib.rs");
        let build = include_str!("../build.rs");
        let capability = include_str!("../capabilities/main.json");
        let handler = &lib[lib.find("generate_handler![").unwrap()..];
        let handler = &handler[..handler.find("])").unwrap()];
        let commands: Vec<&str> = handler.split("commands::").skip(1).map(|c| c.split(',').next().unwrap().trim()).collect();
        assert!(commands.len() > 20, "{commands:?}");
        for command in commands {
            assert!(build.contains(&format!("\"{command}\"")), "{command} is missing from build.rs");
            assert!(capability.contains(&format!("\"allow-{}\"", command.replace('_', "-"))), "{command} is not granted in capabilities/main.json");
        }
    }

    /// The details view lists a runtime build's steps from Nativy's own log
    /// lines (src/lib/buildSteps.ts). Each topic it reads is one this side
    /// still writes, so renaming a line cannot drop its step unnoticed.
    #[test]
    fn the_build_steps_read_lines_that_are_written() {
        let steps = include_str!("../../src/lib/buildSteps.ts");
        let sources = [
            include_str!("builder.rs"),
            include_str!("runtimeapp.rs"),
            include_str!("macapp.rs"),
            include_str!("appdata.rs"),
        ]
        .concat();
        let topics: Vec<&str> = steps
            .lines()
            .filter_map(|line| line.trim().strip_prefix("[/^"))
            .map(|rest| rest.split(['(', ':', '/']).next().unwrap().trim_end())
            .collect();
        assert!(topics.len() >= 10, "{topics:?}");
        for topic in topics {
            assert!(sources.contains(&format!("[nativy] {topic}")), "buildSteps.ts reads \"[nativy] {topic}\", which Nativy no longer writes");
        }
    }
}
