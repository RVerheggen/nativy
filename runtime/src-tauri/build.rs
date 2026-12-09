fn main() {
    // Pake's CLI writes these for its own builds (`cli-build`). Nativy:
    // watched only when there, since cargo counts a watched file that is
    // missing as changed and rebuilt the runtime from scratch every time.
    for file in [".pake/pake.json", ".pake/tauri.conf.json"] {
        if std::path::Path::new(file).exists() {
            println!("cargo:rerun-if-changed={file}");
        }
    }
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "download_file",
            "send_notification",
            "close_notification",
            "increment_dock_badge",
            "set_dock_badge",
            "set_dock_badge_label",
            "clear_dock_badge",
            "update_theme_mode",
            "set_zoom",
            "webview_navigate",
            "set_title_bar_color",
            "titlebar_double_click",
            "quit_app",
            "reveal_download",
            "set_page_background",
        ]),
    ))
    .expect("Failed to build Pake permissions")
}
