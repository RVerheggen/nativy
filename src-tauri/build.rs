// Every app command gets its own `allow-<command>` permission, so the
// capability in `capabilities/main.json` grants exactly what the UI uses.
const COMMANDS: &[&str] = &[
    "get_snapshot",
    "validate_app",
    "create_app",
    "update_app",
    "delete_app",
    "build_app",
    "cancel_build",
    "launch_app",
    "reveal_app",
    "reveal_path",
    "read_build_log",
    "update_settings",
    "check_environment",
    "clear_build_lock",
    "get_cache_size",
    "clear_build_cache",
    "app_data_paths",
    "reset_app_data",
    "read_icon_preview",
    "app_changelog",
    "quit_app",
    "fetch_site_icon",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
