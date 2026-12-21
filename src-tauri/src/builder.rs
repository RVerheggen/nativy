//! Making apps: validate, queue, fetch the site's icon, make the app from
//! Nativy's runtime, record the result, notify.

use crate::error::{AppError, AppResult};
use crate::models::{
    AppEntry, AppInput, AppStatus, Artifact, BuildFailure, BuildFinishedEvent, BuildLogEvent, BuildQueueEvent, BuildRecord,
    BuildStartedEvent, IconOrigin, SourceKind,
};
use crate::runtimeapp;
use crate::siteicon;
use crate::store;
use crate::state::{ActiveBuild, AppState};
use crate::util;
use crate::validate;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub const EVENT_LOG: &str = "build://log";
pub const EVENT_FINISHED: &str = "build://finished";
pub const EVENT_STARTED: &str = "build://started";
pub const EVENT_QUEUE: &str = "build://queue";

pub fn input_from_entry(app: &AppEntry) -> AppInput {
    AppInput {
        name: app.name.clone(),
        source: app.source,
        url: app.url.clone(),
        icon: app.icon.clone(),
        icon_origin: app.icon_origin,
        options: app.options.clone(),
        custom_css: app.custom_css.clone(),
        custom_js: app.custom_js.clone(),
    }
}

fn append_log(path: &Path, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// Validate everything, including checks that need Node (the JS regex).
pub fn validate_for_build(state: &AppState, app: &AppEntry, os: &str) -> AppResult<()> {
    let others = state.lib().apps.clone();
    let mut issues = validate::check_input(&input_from_entry(app), os, &others, Some(&app.id));
    let regex = app.options.internal_url_regex.trim();
    if !regex.is_empty() {
        if let Some(node) = util::which("node") {
            if let Some(msg) = validate::check_js_regex(&node, regex) {
                issues.0.push(crate::models::FieldIssue {
                    field: "internalUrlRegex".into(),
                    message: msg,
                    severity: crate::models::Severity::Error,
                });
            }
        }
    }
    if issues.has_errors() {
        return Err(AppError::from_issues(issues.0));
    }
    Ok(())
}

/// `landing` is what the app's address does (see `siteicon::Landing`): an
/// address to open instead of the one saved, a site to trust too.
/// `notes` are lines of Nativy's own for the log, shown once it starts.
pub fn start(handle: &AppHandle, app_id: &str, landing: &siteicon::Landing, notes: &[String]) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    let os = std::env::consts::OS;
    if state.active().is_some() {
        return Err(AppError::busy());
    }
    let app = state.app(app_id)?;
    validate_for_build(&state, &app, os)?;
    let runtime = runtime_for(handle).map_err(|m| AppError::new("NO_RUNTIME", m))?;
    make_from_runtime(handle, &app, landing, &runtime, notes)
}

/// Tell the user a build ended, when Nativy is in the background.
fn notify_done(handle: &AppHandle, app: &AppEntry, ok: bool, error: Option<String>) {
    let notify = handle.state::<AppState>().lib().settings.notify_on_complete;
    let focused = handle
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    if notify && !focused {
        let (title, body) = if ok {
            (format!("{} is ready", app.name), "The build finished. Open Nativy to launch it.".to_string())
        } else {
            (
                format!("{} failed to build", app.name),
                error.unwrap_or_else(|| "See the build log in Nativy.".into()),
            )
        };
        let _ = handle.notification().builder().title(title).body(body).show();
    }
}

/// The runtime apps are made from, or why there is none.
pub fn runtime_for(handle: &AppHandle) -> Result<PathBuf, &'static str> {
    if !matches!(std::env::consts::OS, "windows" | "macos" | "linux") {
        return Err("Nativy makes apps on Windows, macOS and Linux only.");
    }
    runtimeapp::runtime_binary(handle.path().resource_dir().ok().as_deref())
        .ok_or("Nativy's runtime is not bundled with this build.")
}

/// Where apps made from the runtime are installed, for this user.
pub fn runtime_places(handle: &AppHandle) -> AppResult<runtimeapp::Places> {
    let resolver = handle.path();
    let io = |e: tauri::Error| AppError::new("IO", e.to_string());
    let mut places = match std::env::consts::OS {
        // Signed with Nativy's own identity, so an app keeps its permissions.
        "macos" => {
            let signing = handle.state::<AppState>().paths.data_dir.join("signing");
            runtimeapp::Places::macos(&resolver.home_dir().map_err(io)?, Some(signing))
        }
        // `data_dir` is $XDG_DATA_HOME, usually ~/.local/share.
        // `config_dir` is $XDG_CONFIG_HOME, usually ~/.config.
        "linux" => runtimeapp::Places::linux(&resolver.data_dir().map_err(io)?, &resolver.config_dir().map_err(io)?),
        _ => runtimeapp::Places::new(&resolver.local_data_dir().map_err(io)?, &resolver.data_dir().map_err(io)?),
    };
    places.filters = Some(crate::filterlists::dir(&handle.state::<AppState>().paths.data_dir));
    Ok(places)
}

/// Make the app from Nativy's runtime (see `runtimeapp`): no compiler, so it
/// takes a moment and runs here, with the same events as a build.
fn make_from_runtime(
    handle: &AppHandle,
    app: &AppEntry,
    landing: &siteicon::Landing,
    runtime: &Path,
    notes: &[String],
) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    let places = runtime_places(handle)?;
    let started_at = util::now_ms();
    {
        // Hold the slot while making it, so two clicks cannot make it twice.
        let mut active = state.active();
        if active.is_some() {
            return Err(AppError::busy());
        }
        *active = Some(ActiveBuild { app_id: app.id.clone(), started_at });
    }
    let made = make_in_slot(handle, app, landing, runtime, notes, &places, started_at);
    state.end_build();
    made
}

fn make_in_slot(
    handle: &AppHandle,
    app: &AppEntry,
    landing: &siteicon::Landing,
    runtime: &Path,
    notes: &[String],
    places: &runtimeapp::Places,
    started_at: u64,
) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    let log_path = state.paths.log_file(&app.id);
    let command = format!("Made from Nativy's runtime ({})", runtime.display());
    let _ = std::fs::write(
        &log_path,
        format!(
            "Nativy log for {}\nStarted: {started_at} (unix ms)\n{command}\nInstall folder: {}\n\n",
            app.name,
            places.app_dir(app).display()
        ),
    );
    let previous_status = app.status;
    let updated = state.update_app(&app.id, |a| {
        a.status = AppStatus::Building;
        a.last_build = Some(BuildRecord {
            started_at,
            finished_at: None,
            ok: false,
            cancelled: false,
            exit_code: None,
            warnings: vec![],
            error: None,
            command: command.clone(),
            runtime: true,
            runtime_version: Some(runtimeapp::RUNTIME_VERSION.into()),
        });
    })?;
    let _ = handle.emit(EVENT_STARTED, BuildStartedEvent { app: updated, started_at });
    for note in notes {
        log_note(handle, &app.id, note);
    }

    let target = match &landing.address {
        Some(address) => AppEntry { url: address.to_string(), ..app.clone() },
        None => app.clone(),
    };
    let icon = store::icon_for(&state.paths, app);
    let log = |line: String| {
        append_log(&log_path, &line);
        let _ = handle.emit(EVENT_LOG, BuildLogEvent { app_id: app.id.clone(), line });
    };
    let mut log = log;
    let made = runtimeapp::create(&target, landing.moved_to.as_deref(), runtime, Some(&icon), places, &mut log);
    // A pake-cli app moving to the runtime keeps its sign-ins.
    if made.is_ok() {
        crate::appdata::carry_over_profile(handle, app, &mut log);
    }
    let failure = made.as_ref().err().map(|message| {
        let running = message.contains("is open");
        BuildFailure {
            code: if running { "APP_RUNNING" } else { "RUNTIME_APP_FAILED" }.into(),
            message: message.clone(),
            hint: None,
        }
    });
    let elapsed = util::now_ms().saturating_sub(started_at);
    match &made {
        Ok(artifact) => {
            append_log(&log_path, &format!("[nativy] Output: {} (binary, {} bytes)", artifact.path, artifact.size_bytes));
            append_log(&log_path, &format!("[nativy] Made in {elapsed} ms."));
        }
        Err(message) => append_log(&log_path, &format!("[nativy] Could not make the app: {message}")),
    }

    let ok = made.is_ok();
    let artifacts: Vec<Artifact> = made.into_iter().collect();
    let result = state.update_app(&app.id, |a| {
        if let Some(r) = a.last_build.as_mut() {
            r.finished_at = Some(util::now_ms());
            r.ok = ok;
            r.exit_code = Some(if ok { 0 } else { 1 });
            r.error = failure.clone();
        }
        if ok {
            a.status = AppStatus::Ready;
            a.output_dir = Some(places.app_dir(a).to_string_lossy().into_owned());
            a.artifacts = artifacts.clone();
        } else if previous_status == AppStatus::Ready && failure.as_ref().is_some_and(|f| f.code == "APP_RUNNING") {
            // The installed app is untouched and still works.
            a.status = previous_status;
        } else {
            a.status = AppStatus::Failed;
        }
    })?;
    let _ = handle.emit(EVENT_FINISHED, BuildFinishedEvent { app: result.clone(), ok, cancelled: false });
    notify_done(handle, &result, ok, failure.map(|f| f.message));
    Ok(result)
}

/// Take `app_id` out of the queue. Making an app takes a moment and is not
/// stopped once it has started.
pub fn cancel(handle: &AppHandle, app_id: &str) -> AppResult<()> {
    if dequeue(handle, app_id) {
        Ok(())
    } else {
        Err(AppError::new("NOT_RUNNING", "This app is not waiting to be made."))
    }
}

/// Empty the queue and wait for the app being made, if any. Blocking: call
/// it off the main thread. Returns false if that took longer than `timeout`.
pub fn stop_and_wait(handle: &AppHandle, timeout: std::time::Duration) -> bool {
    let state = handle.state::<AppState>();
    // Nothing waiting may start once this one ends.
    state.queue().clear();
    emit_queue(handle);
    state.wait_until_idle(timeout)
}

/// Add a line of Nativy's own to an app's build log, and show it live.
pub fn log_note(handle: &AppHandle, app_id: &str, line: &str) {
    let state = handle.state::<AppState>();
    append_log(&state.paths.log_file(app_id), line);
    let _ = handle.emit(EVENT_LOG, BuildLogEvent { app_id: app_id.to_string(), line: line.to_string() });
}

/// Event asking the window to confirm quitting while a build runs.
pub const EVENT_QUIT_REQUESTED: &str = "app://quit-requested";

/// Put an app in line to be made. Apps are made one at a time, after their
/// site icon is fetched. Returns false if it was already building or
/// waiting.
pub fn enqueue(handle: &AppHandle, app_id: &str) -> bool {
    let state = handle.state::<AppState>();
    {
        let mut queue = state.queue();
        if state.is_building(app_id) || queue.iter().any(|q| q == app_id) {
            return false;
        }
        queue.push_back(app_id.to_string());
    }
    emit_queue(handle);
    pump(handle);
    true
}

/// Take an app out of the queue. False if it wasn't waiting.
pub fn dequeue(handle: &AppHandle, app_id: &str) -> bool {
    let state = handle.state::<AppState>();
    let removed = {
        let mut queue = state.queue();
        let before = queue.len();
        queue.retain(|q| q != app_id);
        queue.len() != before
    };
    if removed {
        emit_queue(handle);
    }
    removed
}

pub fn emit_queue(handle: &AppHandle) {
    let queue = handle.state::<AppState>().queued_ids();
    let _ = handle.emit(EVENT_QUEUE, BuildQueueEvent { queue });
}

/// Start the next queued build when none runs. Safe to call any time; only
/// one task works the queue.
pub fn pump(handle: &AppHandle) {
    let state = handle.state::<AppState>();
    if state.pumping.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        let state = handle.state::<AppState>();
        loop {
            work_queue(&handle).await;
            state.pumping.store(false, Ordering::SeqCst);
            // A build may have ended between the last check and the flag
            // going down; its own pump call then found the flag still up.
            let more = !state.quitting.load(Ordering::SeqCst) && state.active().is_none() && !state.queue().is_empty();
            if !more || state.pumping.swap(true, Ordering::SeqCst) {
                break;
            }
        }
    });
}

async fn work_queue(handle: &AppHandle) {
    let state = handle.state::<AppState>();
    loop {
        if state.quitting.load(Ordering::SeqCst) || state.active().is_some() {
            return;
        }
        let Some(id) = state.queue().front().cloned() else { return };
        let result = begin(handle, &id).await;
        dequeue(handle, &id);
        match result {
            Ok(()) => return,
            // Removed or taken out of the queue while it was getting ready.
            Err(e) if e.code == "NOT_FOUND" || e.code == "DEQUEUED" => {}
            Err(e) => record_start_failure(handle, &id, e),
        }
    }
}

/// Start a queued app's build: first its site icon, if it should get one.
async fn begin(handle: &AppHandle, app_id: &str) -> AppResult<()> {
    let state = handle.state::<AppState>();
    let app = state.app(app_id)?;
    let wants_site_icon = app.icon.is_none()
        && app.icon_origin != Some(IconOrigin::Monogram)
        && app.source == SourceKind::Web
        && state.lib().settings.site_icons;
    let landing = match app.source {
        SourceKind::Web => siteicon::landing(&app.url).await,
        SourceKind::Local => siteicon::Landing::default(),
    };
    let mut note = None;
    if wants_site_icon {
        // An address that moved for good shows that site, and its icon.
        let page = landing.moved_to.as_deref().unwrap_or(&app.url);
        let fetched = siteicon::fetch(page, &state.paths.fetched_icons_dir).await;
        note = Some(match fetched {
            Ok(found) => {
                let stored = store::import_icon(&state.paths, app_id, &found.path)?;
                let _ = std::fs::remove_file(&found.path);
                state.update_app(app_id, |a| {
                    a.icon = Some(stored);
                    a.icon_origin = Some(IconOrigin::Site);
                })?;
                let size = found.size.map(|s| format!(", {s}x{s}")).unwrap_or_default();
                format!("[nativy] Icon: the site's own icon, from {}{size}.", found.host)
            }
            Err(e) => format!("[nativy] Icon: none found ({}), using the monogram.", e.message),
        });
    }
    // It runs now, so it no longer waits; unless it was taken out meanwhile.
    if !dequeue(handle, app_id) {
        return Err(AppError::new("DEQUEUED", "Taken out of the queue."));
    }
    let mut notes: Vec<String> = note.into_iter().collect();
    if let Some(address) = &landing.address {
        notes.push(format!("[nativy] Address: {} goes to {address}, so the app opens there.", app.url));
    }
    if let Some(moved_to) = &landing.moved_to {
        notes.push(format!("[nativy] Address: {} moved for good to {moved_to}; the app trusts that domain too.", app.url));
    }
    start(handle, app_id, &landing, &notes)?;
    Ok(())
}

/// A queued app whose build could not start: show it like a failed build,
/// since no button is waiting to show the error.
fn record_start_failure(handle: &AppHandle, app_id: &str, e: AppError) {
    let state = handle.state::<AppState>();
    let now = util::now_ms();
    let failure = BuildFailure { code: e.code.clone(), message: e.message.clone(), hint: e.hint.clone() };
    let result = state.update_app(app_id, |a| {
        a.status = AppStatus::Failed;
        a.last_build = Some(BuildRecord {
            started_at: now,
            finished_at: Some(now),
            ok: false,
            cancelled: false,
            exit_code: None,
            warnings: vec![],
            error: Some(failure),
            command: String::new(),
            runtime: false,
            runtime_version: None,
        });
    });
    let _ = std::fs::write(
        state.paths.log_file(app_id),
        format!("[nativy] The build could not start: {} ({})\n", e.message, e.code),
    );
    if let Ok(app) = result {
        let _ = handle.emit(EVENT_FINISHED, BuildFinishedEvent { app, ok: false, cancelled: false });
    }
}
