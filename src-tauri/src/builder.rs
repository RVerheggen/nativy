//! Build orchestration: validate, prepare, run pake-cli, stream the log,
//! record the result, notify.

use crate::error::{AppError, AppResult};
use crate::models::{
    AppEntry, AppInput, AppStatus, Artifact, BuildFailure, BuildFinishedEvent, BuildLogEvent, BuildQueueEvent, BuildRecord,
    BuildStartedEvent, IconOrigin, Settings, SourceKind,
};
use crate::pake;
use crate::runtimeapp;
use crate::siteicon;
use crate::store;
use crate::state::{ActiveBuild, AppState};
use crate::util;
use crate::validate;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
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

/// Folder holding every build of one app: `<output root>/<slug>-<id6>`.
pub fn app_output_root(settings: &Settings, default_root: &Path, app: &AppEntry) -> PathBuf {
    let root = settings.output_dir.as_ref().map(PathBuf::from).unwrap_or_else(|| default_root.to_path_buf());
    root.join(format!("{}-{}", util::slug(&app.name), &app.id[..6.min(app.id.len())]))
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

/// `address`, when given, is the address the app is built to open instead
/// of the one saved (see `siteicon::landing_address`).
/// `notes` are lines of Nativy's own for the log, shown once it starts.
pub fn start(handle: &AppHandle, app_id: &str, address: Option<&str>, notes: &[String]) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    let os = std::env::consts::OS;
    if state.active().is_some() {
        return Err(AppError::busy());
    }
    let app = state.app(app_id)?;
    let settings = state.lib().settings.clone();
    validate_for_build(&state, &app, os)?;
    let fallback = match runtime_for(handle, &app, &settings, os) {
        Ok(runtime) => return make_from_runtime(handle, &app, address, &runtime, notes),
        // Elsewhere every app is built with pake-cli; no need to say so.
        Err(reason) => (os == "windows").then_some(reason),
    };
    let cli = pake::resolve_cli(&settings)?;

    let started_at = util::now_ms();
    let app_root = app_output_root(&settings, &state.paths.default_output_dir, &app);
    let build_dir = app_root.join(format!("build-{started_at}"));
    let prepared = match address {
        Some(address) => pake::prepare(&state.paths, &AppEntry { url: address.to_string(), ..app.clone() }, os, &build_dir)?,
        None => pake::prepare(&state.paths, &app, os, &build_dir)?,
    };

    let log_path = state.paths.log_file(&app.id);
    let command = format!("{} --config \"{}\" --json", cli.display, prepared.config_file.display());
    let _ = std::fs::write(
        &log_path,
        format!(
            "Nativy build log for {}\nStarted: {} (unix ms)\nCommand: {command}\nOutput folder: {}\nCARGO_TARGET_DIR: {}\n\n",
            app.name,
            started_at,
            build_dir.display(),
            state.paths.cargo_target_dir.display()
        ),
    );

    if let Some(reason) = fallback {
        append_log(&log_path, &format!("[nativy] Building with pake-cli: {reason}."));
    }

    let signing = if os == "macos" { signing_identity(&state.paths.data_dir, &log_path) } else { None };

    let mut child = {
        // Hold the slot while spawning so two clicks cannot start two builds.
        let mut active = state.active();
        if active.is_some() {
            return Err(AppError::busy());
        }
        let child = pake::spawn(&cli, &prepared, &state.paths, &settings, signing.as_deref())?;
        *active = Some(ActiveBuild {
            app_id: app.id.clone(),
            pid: child.id(),
            started_at,
            cancelled: Arc::new(AtomicBool::new(false)),
        });
        child
    };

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
            runtime: false,
            runtime_version: None,
        });
    })?;

    let _ = handle.emit(EVENT_STARTED, BuildStartedEvent { app: updated.clone(), started_at });
    for note in notes {
        log_note(handle, &app.id, note);
    }

    let stderr = child.stderr.take();
    let stdout = child.stdout.take();
    let handle = handle.clone();
    let app_id = app.id.clone();
    std::thread::spawn(move || {
        let log_reader = {
            let handle = handle.clone();
            let app_id = app_id.clone();
            let log_path = log_path.clone();
            std::thread::spawn(move || {
                if let Some(err) = stderr {
                    pake::stream_lines(err, |line| {
                        append_log(&log_path, &line);
                        let _ = handle.emit(EVENT_LOG, BuildLogEvent { app_id: app_id.clone(), line });
                    });
                }
            })
        };
        let out_reader = std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut out) = stdout {
                let _ = out.read_to_string(&mut text);
            }
            text
        });
        let status = child.wait();
        let _ = log_reader.join();
        let stdout_text = out_reader.join().unwrap_or_default();
        let exit_code = status.ok().and_then(|s| s.code());
        finish(&handle, &app_id, &build_dir, &log_path, previous_status, &stdout_text, exit_code);
    });

    Ok(updated)
}

/// macOS: the identity every app is signed with, so a rebuilt app keeps its
/// permissions (see `macsign`). When it cannot be set up, the build goes on
/// and Pake signs ad hoc, as before. A signing identity set in Nativy's own
/// environment wins.
fn signing_identity(data_dir: &Path, log_path: &Path) -> Option<String> {
    if std::env::var_os("APPLE_SIGNING_IDENTITY").is_some() {
        append_log(log_path, "[nativy] Signing: using APPLE_SIGNING_IDENTITY from Nativy's environment.");
        return None;
    }
    match crate::macsign::prepare(&data_dir.join("signing")) {
        Ok(identity) => {
            let made = if identity.created { ", made on this Mac just now" } else { "" };
            append_log(log_path, &format!("[nativy] Signing as \"{}\" ({}{made}).", crate::macsign::NAME, identity.hash));
            Some(identity.hash)
        }
        Err(e) => {
            append_log(log_path, &format!("[nativy] Signing: {e} The app is signed ad hoc instead."));
            None
        }
    }
}

fn finish(
    handle: &AppHandle,
    app_id: &str,
    build_dir: &Path,
    log_path: &Path,
    previous_status: AppStatus,
    stdout: &str,
    exit_code: Option<i32>,
) {
    let state = handle.state::<AppState>();
    // The slot stays taken until the result is saved: quitting Nativy waits
    // for that (see `end_build` below).
    let (cancelled, started_at) = state
        .active()
        .as_ref()
        .map(|b| (b.cancelled.load(Ordering::SeqCst), b.started_at))
        .unwrap_or((false, 0));
    if cancelled {
        for path in pake::cleanup_after_kill(&state.paths, started_at) {
            append_log(log_path, &format!("[nativy] Removed {path}"));
        }
    }
    let mut outcome = pake::interpret(stdout, exit_code, build_dir);
    if cancelled {
        outcome.ok = false;
    }
    append_log(log_path, "");
    if cancelled {
        append_log(log_path, "[nativy] Build cancelled.");
    } else if outcome.ok {
        for a in &outcome.artifacts {
            append_log(log_path, &format!("[nativy] Output: {} ({}, {} bytes)", a.path, a.format, a.size_bytes));
        }
        append_log(log_path, "[nativy] Build finished.");
    } else if let Some(err) = &outcome.error {
        append_log(log_path, &format!("[nativy] Build failed: {} ({})", err.message, err.code));
        if let Some(hint) = &err.hint {
            append_log(log_path, &format!("[nativy] Hint: {hint}"));
        }
    }

    if outcome.ok {
        // Keep only the newest build of this app.
        if let Some(root) = build_dir.parent() {
            if let Ok(entries) = std::fs::read_dir(root) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with("build-") && e.path() != build_dir {
                        let _ = std::fs::remove_dir_all(e.path());
                    }
                }
            }
        }
    } else {
        let _ = std::fs::remove_dir_all(build_dir);
    }

    let result = state.update_app(app_id, |a| {
        let finished_at = util::now_ms();
        if let Some(r) = a.last_build.as_mut() {
            r.finished_at = Some(finished_at);
            r.ok = outcome.ok;
            r.cancelled = cancelled;
            r.exit_code = exit_code;
            r.warnings = outcome.warnings.clone();
            r.error = if cancelled { None } else { outcome.error.clone() };
        }
        if outcome.ok {
            a.status = AppStatus::Ready;
            a.artifacts = outcome.artifacts.clone();
            a.output_dir = Some(build_dir.to_string_lossy().into_owned());
        } else if cancelled {
            a.status = previous_status;
        } else {
            a.status = AppStatus::Failed;
        }
    });

    if let (true, Ok(app)) = (outcome.ok, &result) {
        crate::appdata::sync_saved_state(handle, app);
    }
    state.end_build();
    if let Ok(app) = &result {
        let _ = handle.emit(EVENT_FINISHED, BuildFinishedEvent { app: app.clone(), ok: outcome.ok, cancelled });
    }
    // Next in line, if any; after the event above, so the window sees this
    // build end before the next one starts.
    pump(handle);
    let Ok(app) = result else { return };
    if !cancelled {
        notify_done(handle, &app, outcome.ok, outcome.error.map(|e| e.message));
    }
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

/// The runtime to make `app` from, or why it is built with pake-cli.
pub fn runtime_for(handle: &AppHandle, app: &AppEntry, settings: &Settings, os: &str) -> Result<PathBuf, &'static str> {
    if let Some(reason) = runtimeapp::pake_cli_reason(app, settings, os) {
        return Err(reason);
    }
    runtimeapp::runtime_binary(handle.path().resource_dir().ok().as_deref())
        .ok_or("Nativy's runtime is not bundled with this build")
}

/// Where apps made from the runtime are installed, for this user.
pub fn runtime_places(handle: &AppHandle) -> AppResult<runtimeapp::Places> {
    let resolver = handle.path();
    let io = |e: tauri::Error| AppError::new("IO", e.to_string());
    let mut places = match std::env::consts::OS {
        // Signed with Nativy's own identity, as pake-cli builds are.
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
    address: Option<&str>,
    runtime: &Path,
    notes: &[String],
) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    if state.active().is_some() {
        return Err(AppError::busy());
    }
    let places = runtime_places(handle)?;
    let started_at = util::now_ms();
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

    let target = match address {
        Some(address) => AppEntry { url: address.to_string(), ..app.clone() },
        None => app.clone(),
    };
    let icon = PathBuf::from(pake::icon_for(&state.paths, app));
    let log = |line: String| {
        append_log(&log_path, &line);
        let _ = handle.emit(EVENT_LOG, BuildLogEvent { app_id: app.id.clone(), line });
    };
    let mut log = log;
    let made = runtimeapp::create(&target, runtime, Some(&icon), &places, &mut log);
    // A pake-cli app moving to the runtime keeps its sign-ins.
    if made.is_ok() {
        crate::appdata::carry_over_profile(handle, app, &mut log);
    }
    let failure = made.as_ref().err().map(|message| {
        let running = message.contains("is open");
        BuildFailure {
            code: if running { "APP_RUNNING" } else { "RUNTIME_APP_FAILED" }.into(),
            message: message.clone(),
            hint: (!running).then(|| "Turn on \"Build with pake-cli\" in Settings to build it the old way.".into()),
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

/// Cancel `app_id`'s build: take it out of the queue, or stop it if it
/// runs. Without an id, stop whatever runs.
pub fn cancel(handle: &AppHandle, app_id: Option<&str>) -> AppResult<()> {
    let state = handle.state::<AppState>();
    if let Some(id) = app_id {
        if dequeue(handle, id) {
            return Ok(());
        }
    }
    let pid = {
        let active = state.active();
        let Some(build) = active.as_ref().filter(|b| app_id.map_or(true, |id| b.app_id == id)) else {
            return Err(AppError::new("NOT_RUNNING", "No build is running."));
        };
        build.cancelled.store(true, Ordering::SeqCst);
        build.pid
    };
    // The wait thread notices the exit and runs `finish`, which clears the
    // lock and temp workspaces.
    std::thread::spawn(move || util::kill_tree(pid));
    Ok(())
}

/// Stop the running build, if any, and wait until it has been cleaned up
/// (process tree gone, lock and temp workspaces removed, result saved).
/// Blocking: call it off the main thread. Returns false if that took longer
/// than `timeout`.
pub fn stop_and_wait(handle: &AppHandle, timeout: std::time::Duration) -> bool {
    let state = handle.state::<AppState>();
    // Nothing waiting may start once this one stops.
    state.queue().clear();
    emit_queue(handle);
    let pid = state.active().as_ref().map(|b| {
        b.cancelled.store(true, Ordering::SeqCst);
        b.pid
    });
    if let Some(pid) = pid {
        util::kill_tree(pid);
    }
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

/// Put an app in line to build. Builds run one at a time, since pake-cli
/// writes each app's settings into its own install folder and all builds
/// share one cargo cache. Returns false if it was already building or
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
    let mut note = None;
    if wants_site_icon {
        let fetched = siteicon::fetch(&app.url, &state.paths.fetched_icons_dir).await;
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
    let address = match app.source {
        SourceKind::Web => siteicon::landing_address(&app.url).await,
        SourceKind::Local => None,
    };
    // It runs now, so it no longer waits; unless it was taken out meanwhile.
    if !dequeue(handle, app_id) {
        return Err(AppError::new("DEQUEUED", "Taken out of the queue."));
    }
    let mut notes: Vec<String> = note.into_iter().collect();
    if let Some(address) = &address {
        notes.push(format!("[nativy] Address: {} goes to {address}, so the app opens there.", app.url));
    }
    start(handle, app_id, address.as_deref(), &notes)?;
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
