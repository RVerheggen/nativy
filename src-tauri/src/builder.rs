//! Build orchestration: validate, prepare, run pake-cli, stream the log,
//! record the result, notify.

use crate::error::{AppError, AppResult};
use crate::models::{AppEntry, AppInput, AppStatus, BuildFinishedEvent, BuildLogEvent, BuildRecord, Settings};
use crate::pake;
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

pub fn start(handle: &AppHandle, app_id: &str) -> AppResult<AppEntry> {
    let state = handle.state::<AppState>();
    let os = std::env::consts::OS;
    if state.active().is_some() {
        return Err(AppError::busy());
    }
    let app = state.app(app_id)?;
    let settings = state.lib().settings.clone();
    validate_for_build(&state, &app, os)?;
    let cli = pake::resolve_cli(&settings)?;

    let started_at = util::now_ms();
    let app_root = app_output_root(&settings, &state.paths.default_output_dir, &app);
    let build_dir = app_root.join(format!("build-{started_at}"));
    let prepared = pake::prepare(&state.paths, &app, os, &build_dir)?;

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

    let mut child = {
        // Hold the slot while spawning so two clicks cannot start two builds.
        let mut active = state.active();
        if active.is_some() {
            return Err(AppError::busy());
        }
        let child = pake::spawn(&cli, &prepared, &state.paths, &settings)?;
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
        });
    })?;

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

    state.end_build();
    let Ok(app) = result else { return };
    let _ = handle.emit(EVENT_FINISHED, BuildFinishedEvent { app: app.clone(), ok: outcome.ok, cancelled });

    let notify = state.lib().settings.notify_on_complete;
    let focused = handle
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    if notify && !focused && !cancelled {
        let (title, body) = if outcome.ok {
            (format!("{} is ready", app.name), "The build finished. Open Nativy to launch it.".to_string())
        } else {
            (
                format!("{} failed to build", app.name),
                outcome.error.map(|e| e.message).unwrap_or_else(|| "See the build log in Nativy.".into()),
            )
        };
        let _ = handle.notification().builder().title(title).body(body).show();
    }
}

pub fn cancel(handle: &AppHandle) -> AppResult<()> {
    let state = handle.state::<AppState>();
    let pid = {
        let active = state.active();
        let Some(build) = active.as_ref() else {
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
