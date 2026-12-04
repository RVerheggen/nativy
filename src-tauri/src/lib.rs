//! Nativy: turns websites into desktop apps by driving pake-cli.

mod appdata;
mod builder;
mod commands;
#[cfg(test)]
mod e2e;
mod envcheck;
mod error;
mod models;
mod pake;
mod state;
mod store;
mod util;
mod validate;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let paths = store::Paths::resolve(app.handle())?;
            let state = state::AppState::load(paths).map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            app.manage(state);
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
            commands::check_environment,
            commands::clear_build_lock,
            commands::get_cache_size,
            commands::clear_build_cache,
            commands::app_data_paths,
            commands::reset_app_data,
            commands::read_icon_preview,
            commands::app_changelog,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Nativy");
}
