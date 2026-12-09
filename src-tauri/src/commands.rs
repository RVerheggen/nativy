//! Tauri commands. Each is listed in `build.rs` and granted explicitly in
//! `capabilities/main.json`.

use crate::appdata;
use crate::builder;
use crate::envcheck;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActiveBuildInfo, AppEntry, AppInput, AppStatus, EnvReport, FieldIssue, IconOrigin, PlatformInfo, Settings, Snapshot,
};
use crate::siteicon;
use crate::pake;
use crate::state::AppState;
use crate::store;
use crate::util;
use crate::validate;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

const OS: &str = std::env::consts::OS;

fn snapshot(state: &AppState, handle: &AppHandle) -> Snapshot {
    let lib = state.lib();
    Snapshot {
        apps: lib.apps.clone(),
        settings: lib.settings.clone(),
        platform: PlatformInfo::current(),
        default_output_dir: state.paths.default_output_dir.display().to_string(),
        cache_dir: state.paths.cargo_target_dir.display().to_string(),
        data_dir: state.paths.data_dir.display().to_string(),
        version: handle.package_info().version.to_string(),
        pake_version: pake::PAKE_CLI_VERSION.into(),
        runtime_version: crate::runtimeapp::RUNTIME_VERSION.into(),
        building: state.active().as_ref().map(|b| ActiveBuildInfo { app_id: b.app_id.clone(), started_at: b.started_at }),
        queue: state.queued_ids(),
    }
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>, handle: AppHandle) -> Snapshot {
    snapshot(&state, &handle)
}

/// Validation for the create/edit form: field errors and warnings.
#[tauri::command]
pub fn validate_app(state: State<'_, AppState>, input: AppInput, id: Option<String>) -> Vec<FieldIssue> {
    let others = state.lib().apps.clone();
    validate::check_input(&input, OS, &others, id.as_deref()).0
}

fn check_or_fail(state: &AppState, input: &AppInput, id: Option<&str>) -> AppResult<()> {
    let others = state.lib().apps.clone();
    let issues = validate::check_input(input, OS, &others, id);
    if issues.has_errors() {
        return Err(AppError::from_issues(issues.0));
    }
    Ok(())
}

fn normalized_url(input: &AppInput) -> String {
    match input.source {
        crate::models::SourceKind::Web => validate::normalize_web_url(&input.url).unwrap_or_else(|_| input.url.clone()),
        crate::models::SourceKind::Local => input.url.trim().to_string(),
    }
}

/// What an app's icon is, from the icon and the origin the editor sent.
fn icon_origin(icon: &Option<String>, requested: Option<IconOrigin>) -> Option<IconOrigin> {
    match (icon, requested) {
        (Some(_), Some(IconOrigin::Site)) => Some(IconOrigin::Site),
        (Some(_), _) => Some(IconOrigin::File),
        (None, Some(IconOrigin::Monogram)) => Some(IconOrigin::Monogram),
        (None, _) => None,
    }
}

#[tauri::command]
pub fn create_app(state: State<'_, AppState>, input: AppInput) -> AppResult<AppEntry> {
    check_or_fail(&state, &input, None)?;
    let id = util::new_id();
    let icon = match &input.icon {
        Some(path) => Some(store::import_icon(&state.paths, &id, path)?),
        None => None,
    };
    let now = util::now_ms();
    let entry = AppEntry {
        identifier: util::new_identifier(),
        name: input.name.trim().to_string(),
        source: input.source,
        url: normalized_url(&input),
        icon_origin: icon_origin(&icon, input.icon_origin),
        icon,
        options: input.options,
        custom_css: input.custom_css,
        custom_js: input.custom_js,
        status: AppStatus::Draft,
        last_build: None,
        artifacts: vec![],
        output_dir: None,
        created_at: now,
        updated_at: now,
        id,
    };
    let mut lib = state.lib();
    lib.apps.push(entry.clone());
    store::save(&state.paths, &lib)?;
    Ok(entry)
}

#[tauri::command]
pub fn update_app(state: State<'_, AppState>, id: String, input: AppInput) -> AppResult<AppEntry> {
    if state.is_building(&id) {
        return Err(AppError::new("BUSY", "This app is building. Wait for the build or cancel it first."));
    }
    check_or_fail(&state, &input, Some(&id))?;
    let current = state.app(&id)?;
    let icon = match &input.icon {
        Some(path) if Some(path) == current.icon.as_ref() => Some(path.clone()),
        Some(path) => Some(store::import_icon(&state.paths, &id, path)?),
        None => {
            store::remove_icons(&state.paths, &id);
            None
        }
    };
    let url = normalized_url(&input);
    let origin = icon_origin(&icon, input.icon_origin);
    state.update_app(&id, move |a| {
        let changed = a.name != input.name.trim()
            || a.url != url
            || a.source != input.source
            || a.icon != icon
            || a.icon_origin != origin
            || a.options != input.options
            || a.custom_css != input.custom_css
            || a.custom_js != input.custom_js;
        // Identifier is deliberately untouched: a rename keeps the app's data.
        a.name = input.name.trim().to_string();
        a.source = input.source;
        a.url = url;
        a.icon = icon;
        a.icon_origin = origin;
        a.options = input.options;
        a.custom_css = input.custom_css;
        a.custom_js = input.custom_js;
        if changed {
            a.updated_at = util::now_ms();
            if a.status == AppStatus::Ready {
                a.status = AppStatus::Outdated;
            }
        }
    })
}

#[tauri::command]
pub fn delete_app(
    state: State<'_, AppState>,
    handle: AppHandle,
    id: String,
    remove_outputs: bool,
    reset_data: bool,
) -> AppResult<()> {
    if state.is_building(&id) {
        return Err(AppError::new("BUSY", "This app is building. Cancel the build first."));
    }
    builder::dequeue(&handle, &id);
    let app = state.app(&id)?;
    if reset_data {
        appdata::reset(&handle, &app).map_err(|m| AppError::new("IO", m))?;
    }
    if remove_outputs {
        let places = builder::runtime_places(&handle)?;
        crate::runtimeapp::remove(&app, &places).map_err(|m| AppError::new("IO", m))?;
        let settings = state.lib().settings.clone();
        let root = builder::app_output_root(&settings, &state.paths.default_output_dir, &app);
        let mut roots = vec![root];
        // The output folder may have moved since (a settings change).
        if let Some(parent) = app.output_dir.as_ref().and_then(|d| Path::new(d).parent().map(Path::to_path_buf)) {
            roots.push(parent);
        }
        for root in roots {
            let ours = root.file_name().map(|n| n.to_string_lossy().ends_with(&app.id[..6.min(app.id.len())])).unwrap_or(false);
            if ours && root.is_dir() {
                std::fs::remove_dir_all(&root)
                    .map_err(|e| AppError::new("IO", format!("Could not remove {}: {e}", root.display())))?;
            }
        }
    }
    let _ = std::fs::remove_dir_all(state.paths.app_work_dir(&id));
    let _ = std::fs::remove_file(state.paths.log_file(&id));
    store::remove_icons(&state.paths, &id);
    let mut lib = state.lib();
    lib.apps.retain(|a| a.id != id);
    store::save(&state.paths, &lib)
}

/// Start a build. An app without an icon first gets the site's own icon
/// (unless turned off); failing that, `monogram` (a PNG, base64, drawn by
/// the UI) so the built app looks like it does in Nativy.
#[tauri::command]
pub async fn build_app(handle: AppHandle, id: String, monogram: Option<String>) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    let app = state.app(&id)?;
    if state.is_building(&id) || state.is_queued(&id) {
        return Ok(app);
    }
    // Problems show now, not when the app's turn comes.
    builder::validate_for_build(&state, &app, OS)?;
    let settings = state.lib().settings.clone();
    // Apps made from the runtime need no pake-cli, Node or Rust.
    if builder::runtime_for(&handle, &app, &settings, OS).is_err() {
        pake::resolve_cli(&settings)?;
    }
    let monogram_file = pake::monogram_path(&state.paths, &id);
    match monogram.as_deref().and_then(util::base64_decode) {
        Some(png) if png.starts_with(b"\x89PNG") => {
            std::fs::create_dir_all(state.paths.app_work_dir(&id))?;
            util::atomic_write(&monogram_file, &png)?;
        }
        _ => {
            let _ = std::fs::remove_file(&monogram_file);
        }
    }
    // It starts right away when nothing else builds.
    builder::enqueue(&handle, &id);
    state.app(&id)
}

/// Fetch a site's own icon for the editor's preview. It is kept in a
/// separate folder until the app is saved.
#[tauri::command]
pub async fn fetch_site_icon(state: State<'_, AppState>, url: String) -> AppResult<siteicon::SiteIcon> {
    let url = validate::normalize_web_url(&url).map_err(AppError::invalid)?;
    let dir = state.paths.fetched_icons_dir.clone();
    siteicon::fetch(&url, &dir).await
}

#[tauri::command]
pub fn cancel_build(handle: AppHandle, id: Option<String>) -> AppResult<()> {
    builder::cancel(&handle, id.as_deref())
}

/// Quit Nativy after the user confirmed it during a build: stop the build
/// properly (process tree, lock, temp workspaces, saved result), then exit.
#[tauri::command]
pub async fn quit_app(handle: AppHandle) -> AppResult<()> {
    handle.state::<AppState>().quitting.store(true, std::sync::atomic::Ordering::SeqCst);
    let h = handle.clone();
    let stopped = tauri::async_runtime::spawn_blocking(move || {
        builder::stop_and_wait(&h, std::time::Duration::from_secs(15))
    })
    .await
    .unwrap_or(false);
    if !stopped {
        // Exit anyway; the next start marks the build as interrupted and the
        // environment check offers to remove a stale lock.
        eprintln!("[nativy] The build did not stop in time; quitting anyway.");
    }
    handle.exit(0);
    Ok(())
}

/// The executable to launch: the `.app` bundle on macOS when there is one,
/// otherwise the raw binary Nativy always asks Pake to keep.
fn launch_target(app: &AppEntry) -> Option<PathBuf> {
    let find = |format: &str| app.artifacts.iter().find(|a| a.format == format).map(|a| PathBuf::from(&a.path));
    let target = if OS == "macos" { find("app").or_else(|| find("binary")) } else { find("binary") };
    target.filter(|p| p.exists())
}

#[tauri::command]
pub fn launch_app(state: State<'_, AppState>, handle: AppHandle, id: String) -> AppResult<()> {
    let app = state.app(&id)?;
    let target = launch_target(&app).ok_or_else(|| {
        AppError::new("NOT_BUILT", format!("{} has no build to launch.", app.name)).with_hint("Build the app first.")
    })?;
    // In case the app saved state since the build that overrides a setting.
    appdata::sync_saved_state(&handle, &app);
    let mut cmd = if OS == "macos" && target.extension().map(|e| e == "app").unwrap_or(false) {
        let mut c = std::process::Command::new("open");
        c.arg(&target);
        c
    } else {
        std::process::Command::new(&target)
    };
    if let Some(dir) = target.parent() {
        cmd.current_dir(dir);
    }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| AppError::new("LAUNCH_FAILED", format!("Could not start {}: {e}", app.name)))
}

#[tauri::command]
pub fn reveal_app(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let app = state.app(&id)?;
    let installer = app.artifacts.iter().find(|a| a.format != "binary").or(app.artifacts.first());
    let target = installer
        .map(|a| PathBuf::from(&a.path))
        .filter(|p| p.exists())
        .or_else(|| app.output_dir.as_ref().map(PathBuf::from).filter(|p| p.exists()))
        .ok_or_else(|| AppError::new("NOT_BUILT", "There is no build output to show yet."))?;
    tauri_plugin_opener::reveal_item_in_dir(&target).map_err(|e| AppError::new("IO", e.to_string()))
}

/// Reveal a folder Nativy manages (output root, data, cache).
#[tauri::command]
pub fn reveal_path(state: State<'_, AppState>, which: String) -> AppResult<()> {
    let settings = state.lib().settings.clone();
    let path = match which.as_str() {
        "output" => settings.output_dir.map(PathBuf::from).unwrap_or_else(|| state.paths.default_output_dir.clone()),
        "data" => state.paths.data_dir.clone(),
        "cache" => state.paths.cargo_target_dir.clone(),
        _ => return Err(AppError::invalid("Unknown folder.")),
    };
    std::fs::create_dir_all(&path)?;
    tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|e| AppError::new("IO", e.to_string()))
}

/// The newest build log, capped to its last 2 MB.
#[tauri::command]
pub fn read_build_log(state: State<'_, AppState>, id: String) -> AppResult<String> {
    let path = state.paths.log_file(&id);
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(String::new());
    };
    const CAP: usize = 2 * 1024 * 1024;
    let start = bytes.len().saturating_sub(CAP);
    Ok(String::from_utf8_lossy(&bytes[start..]).into_owned())
}

#[tauri::command]
pub fn update_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<Settings> {
    if let Some(dir) = &settings.output_dir {
        if !Path::new(dir).is_absolute() {
            return Err(AppError::invalid("The output folder must be an absolute path."));
        }
    }
    let mut lib = state.lib();
    lib.settings = settings;
    store::save(&state.paths, &lib)?;
    Ok(lib.settings.clone())
}

#[tauri::command]
pub async fn check_environment(state: State<'_, AppState>) -> AppResult<EnvReport> {
    let paths = state.paths.clone();
    let settings = state.lib().settings.clone();
    tauri::async_runtime::spawn_blocking(move || envcheck::run(&paths, &settings))
        .await
        .map_err(|e| AppError::new("UNEXPECTED", e.to_string()))
}

#[tauri::command]
pub fn clear_build_lock(state: State<'_, AppState>) -> AppResult<()> {
    if state.active().is_some() {
        return Err(AppError::busy());
    }
    let lock = state.paths.build_lock();
    if lock.exists() {
        if !pake::lock_is_stale(&lock) {
            return Err(AppError::new("BUSY", "Another pake build is still using the cache."));
        }
        std::fs::remove_file(&lock)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_cache_size(state: State<'_, AppState>) -> AppResult<u64> {
    let dir = state.paths.cargo_target_dir.clone();
    tauri::async_runtime::spawn_blocking(move || util::path_size(&dir))
        .await
        .map_err(|e| AppError::new("UNEXPECTED", e.to_string()))
}

#[tauri::command]
pub async fn clear_build_cache(state: State<'_, AppState>) -> AppResult<()> {
    if state.active().is_some() {
        return Err(AppError::busy());
    }
    let dir = state.paths.cargo_target_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|e| AppError::new("UNEXPECTED", e.to_string()))??;
    Ok(())
}

#[tauri::command]
pub fn app_data_paths(state: State<'_, AppState>, handle: AppHandle, id: String) -> AppResult<Vec<String>> {
    Ok(appdata::existing_paths(&handle, &state.app(&id)?))
}

/// Problems from the last start of an app made from the runtime.
#[tauri::command]
pub fn app_problems(state: State<'_, AppState>, id: String) -> AppResult<crate::runtimeapp::Problems> {
    Ok(crate::runtimeapp::problems(&state.app(&id)?))
}

/// What an unpacked extension in `path` may do, before the editor adds it.
#[tauri::command]
pub async fn read_extension(path: String) -> AppResult<crate::extensions::ExtensionInfo> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::read(std::path::Path::new(&path)))
        .await
        .map_err(|e| AppError::new("IO", e.to_string()))?
        .map_err(|message| AppError::new("NOT_AN_EXTENSION", message))
}

/// Copies of the app still installed from an earlier pake-cli build.
#[tauri::command]
pub async fn old_copies(state: State<'_, AppState>, id: String) -> AppResult<Vec<crate::oldcopies::OldCopy>> {
    let app = state.app(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::oldcopies::find(&app))
        .await
        .map_err(|e| AppError::new("IO", e.to_string()))
}

/// Removes one of them, after the user confirmed it on the app's page.
#[tauri::command]
pub async fn remove_old_copy(state: State<'_, AppState>, id: String, copy: String) -> AppResult<()> {
    let app = state.app(&id)?;
    tauri::async_runtime::spawn_blocking(move || crate::oldcopies::remove(&app, &copy))
        .await
        .map_err(|e| AppError::new("IO", e.to_string()))?
        .map_err(|m| AppError::new("IO", m))
}

#[tauri::command]
pub fn reset_app_data(state: State<'_, AppState>, handle: AppHandle, id: String) -> AppResult<Vec<String>> {
    appdata::reset(&handle, &state.app(&id)?).map_err(|m| AppError::new("IO", m))
}

/// A data URL preview of an icon the user just picked (it is not in the
/// icon store yet, so the asset protocol scope does not cover it).
#[tauri::command]
pub fn read_icon_preview(path: String) -> AppResult<String> {
    let p = Path::new(&path);
    if !store::icon_extension_ok(p) {
        return Err(AppError::invalid("Icons must be PNG, JPG, WebP, SVG, ICO or ICNS files."));
    }
    let meta = std::fs::metadata(p)?;
    if meta.len() > 4 * 1024 * 1024 {
        return Err(AppError::invalid("Icons must be smaller than 4 MB."));
    }
    let mime = match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    };
    Ok(format!("data:{mime};base64,{}", util::base64(&std::fs::read(p)?)))
}

/// GitHub repository the app updates from (see `plugins.updater` in
/// tauri.conf.json).
const APP_REPO: &str = "RVerheggen/nativy";

/// CHANGELOG.md as tagged for `version`, so the "what's new" list matches the
/// update being installed. Fetched here rather than in the webview, so the
/// CSP stays closed to the network.
#[tauri::command]
pub async fn app_changelog(version: String) -> AppResult<String> {
    if version.is_empty() || version.len() > 32 || !version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return Err(AppError::new("INVALID_INPUT", format!("Invalid version: {version}")));
    }
    util::ensure_tls_provider();
    let url = format!("https://raw.githubusercontent.com/{APP_REPO}/v{version}/CHANGELOG.md");
    let fail = |e: reqwest::Error| AppError::new("NETWORK", format!("Could not load the changelog: {e}"));
    let client = reqwest::Client::builder()
        .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(fail)?;
    client.get(&url).send().await.and_then(|r| r.error_for_status()).map_err(fail)?.text().await.map_err(fail)
}
