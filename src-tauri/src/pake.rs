//! Driving pake-cli as a separate process (FEATURE_AUDIT §12.2).
//!
//! - One `--config <file> --json` invocation per build; keys are Pake's
//!   camelCase option names and every path is absolute.
//! - Nativy always passes its own `icon`, a stable `identifier` and
//!   `keepBinary: true`.
//! - Each build runs in a fresh output folder (Pake writes `<name>.<ext>` into
//!   the cwd and overwrites silently) with `CARGO_TARGET_DIR` set to Nativy's
//!   cache.
//! - stdout carries exactly one JSON line; stderr is streamed as the log.
//! - Cancelling kills the whole process tree, then clears the stale
//!   `.pake-build.lock` and Pake's orphaned temp workspaces.

use crate::error::{AppError, AppResult};
use crate::models::{AppEntry, Artifact, BuildFailure, CliSource, Settings, SourceKind};
use crate::store::Paths;
use crate::util;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};

/// The pake-cli release Nativy is tested against. Its option set changes
/// often, so a global install is used only if it is on the same minor line.
pub const PAKE_CLI_VERSION: &str = "3.21.0";
pub const PAKE_CLI_MINOR: &str = "3.21.";

/// How pake-cli is started.
#[derive(Debug, Clone)]
pub struct CliCommand {
    pub program: PathBuf,
    pub prefix_args: Vec<String>,
    /// Human-readable form for logs and the environment report.
    pub display: String,
}

pub fn global_pake() -> Option<(PathBuf, String)> {
    let path = util::which("pake")?;
    let version = util::run_capture(&path, &["--version"]).unwrap_or_default();
    Some((path, version.lines().last().unwrap_or("").trim().to_string()))
}

fn npx_command() -> AppResult<CliCommand> {
    let npx = util::which("npx").ok_or_else(|| {
        AppError::new("ENV_MISSING", "npx was not found.")
            .with_hint("Install Node.js 22.12 or newer, which includes npx.")
    })?;
    let spec = format!("pake-cli@{PAKE_CLI_VERSION}");
    Ok(CliCommand {
        display: format!("npx --yes {spec}"),
        program: npx,
        prefix_args: vec!["--yes".into(), spec],
    })
}

/// Pick the pake-cli to run according to the settings.
pub fn resolve_cli(settings: &Settings) -> AppResult<CliCommand> {
    match settings.cli_source {
        CliSource::Npx => npx_command(),
        CliSource::Custom => {
            let path = PathBuf::from(settings.cli_custom_path.trim());
            if !path.is_file() {
                return Err(AppError::new("ENV_MISSING", "The custom pake-cli path does not exist.")
                    .with_hint("Choose the pake executable in Settings, or switch to Automatic."));
            }
            Ok(CliCommand { display: path.display().to_string(), program: path, prefix_args: vec![] })
        }
        CliSource::Global => match global_pake() {
            Some((path, version)) if version.starts_with(PAKE_CLI_MINOR) => {
                Ok(CliCommand { display: format!("pake {version}"), program: path, prefix_args: vec![] })
            }
            Some((_, version)) => Err(AppError::new(
                "ENV_MISSING",
                format!("The global pake is version {version}; Nativy is tested with {PAKE_CLI_VERSION}."),
            )
            .with_hint(format!("Run npm i -g pake-cli@{PAKE_CLI_VERSION}, or switch to Automatic in Settings."))),
            None => Err(AppError::new("ENV_MISSING", "No global pake command was found.")
                .with_hint("Switch to Automatic in Settings to use npx.")),
        },
        CliSource::Auto => match global_pake() {
            Some((path, version)) if version.starts_with(PAKE_CLI_MINOR) => {
                Ok(CliCommand { display: format!("pake {version}"), program: path, prefix_args: vec![] })
            }
            _ => npx_command(),
        },
    }
}

/// Generated per-build inputs, kept in Nativy's work folder.
pub struct PreparedBuild {
    pub build_dir: PathBuf,
    pub config_file: PathBuf,
}

/// Write the custom CSS/JS files and the Pake config for one build.
pub fn prepare(paths: &Paths, app: &AppEntry, os: &str, build_dir: &Path) -> AppResult<PreparedBuild> {
    let work = paths.app_work_dir(&app.id);
    std::fs::create_dir_all(&work)?;
    std::fs::create_dir_all(build_dir)?;

    let mut inject: Vec<String> = Vec::new();
    if app.source == SourceKind::Web {
        let path = work.join("nativy-zoom.js");
        util::atomic_write(&path, zoom_script(app.options.zoom).as_bytes())?;
        inject.push(path.to_string_lossy().into_owned());
    }
    for (body, file) in [(&app.custom_css, "custom.css"), (&app.custom_js, "custom.js")] {
        let path = work.join(file);
        if body.trim().is_empty() {
            let _ = std::fs::remove_file(&path);
        } else {
            util::atomic_write(&path, body.as_bytes())?;
            inject.push(path.to_string_lossy().into_owned());
        }
    }
    // The extra files come after the inline code, as the editor says, so
    // their rules win ties.
    inject.extend(app.options.inject.iter().cloned());

    let icon = icon_for(paths, app);
    let config = config_json(app, os, &icon, &inject);
    let config_file = work.join("pake.config.json");
    util::atomic_write(&config_file, serde_json::to_string_pretty(&config)?.as_bytes())?;
    Ok(PreparedBuild { build_dir: build_dir.to_path_buf(), config_file })
}

/// The image an app is built with. No icon of its own: the monogram Nativy
/// shows for the app (drawn by the UI, see `monogram_path`), else the
/// neutral default.
pub fn icon_for(paths: &Paths, app: &AppEntry) -> String {
    let monogram = monogram_path(paths, &app.id);
    app.icon.clone().unwrap_or_else(|| {
        if monogram.is_file() { monogram } else { paths.default_icon.clone() }.to_string_lossy().into_owned()
    })
}

/// Pake keeps the page zoom in the page's storage (`htmlZoom`), including
/// the zoom from the setting, and that saved value wins on every start. So a
/// changed Zoom setting would never apply. pake-cli runs injected files on
/// `DOMContentLoaded`, after Pake has already applied the saved zoom, so when
/// the setting changed this applies the new zoom itself and saves it in Pake's
/// place. Zooming with Ctrl/⌘ + and − is still remembered until then.
pub fn zoom_script(zoom: u32) -> String {
    format!(
        r#"// Nativy: apply the Zoom setting when it changed, over the remembered zoom.
(() => {{
  if (window.top !== window) return;
  try {{
    const setting = "{zoom}";
    if (localStorage.getItem("nativyZoomSetting") === setting) return;
    localStorage.setItem("nativyZoomSetting", setting);
    localStorage.setItem("htmlZoom", setting + "%");
    const invoke = window.__PAKE_NATIVE__?.core?.invoke;
    if (invoke) invoke("set_zoom", {{ percent: Number(setting) }}).catch(() => {{}});
  }} catch (_) {{}}
}})();
"#
    )
}

/// Where the UI's monogram for an app without an icon is written before a
/// build, so the built app looks like it does in Nativy.
pub fn monogram_path(paths: &Paths, app_id: &str) -> PathBuf {
    paths.app_work_dir(app_id).join("monogram.png")
}

/// Map an app onto Pake's config-file keys. Values equal to Pake's defaults
/// and options for other platforms are left out, so Pake does not print
/// "ignored on this platform" warnings.
pub fn config_json(app: &AppEntry, os: &str, icon: &str, inject: &[String]) -> Value {
    let o = &app.options;
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| {
        m.insert(k.to_string(), v);
    };
    let url = match app.source {
        SourceKind::Web => crate::validate::normalize_web_url(&app.url).unwrap_or_else(|_| app.url.clone()),
        SourceKind::Local => app.url.trim().to_string(),
    };
    put("url", json!(url));
    put("name", json!(app.name));
    // Pinned (FEATURES §11: R-IN-4, R-IN-5, R-PKG-2).
    put("identifier", json!(app.identifier));
    put("icon", json!(icon));
    put("keepBinary", json!(true));

    if app.source == SourceKind::Local && o.use_local_file {
        put("useLocalFile", json!(true));
    }
    put("appVersion", json!(o.app_version));
    if !o.title.trim().is_empty() {
        put("title", json!(o.title.trim()));
    }

    put("width", json!(o.width));
    put("height", json!(o.height));
    // Pake makes the unset minimum equal to the full size when only one is
    // given (FEATURE_AUDIT §5.1), so Nativy always sends both.
    let (mut min_w, mut min_h) = (o.min_width, o.min_height);
    if (min_w > 0) != (min_h > 0) {
        if min_w == 0 {
            min_w = o.width.min(320);
        }
        if min_h == 0 {
            min_h = o.height.min(240);
        }
    }
    if min_w > 0 {
        put("minWidth", json!(min_w));
        put("minHeight", json!(min_h));
    }
    let flags: [(&str, bool); 15] = [
        ("fullscreen", o.fullscreen),
        ("maximize", o.maximize),
        ("alwaysOnTop", o.always_on_top),
        ("darkMode", o.dark_mode),
        ("showSystemTray", o.show_system_tray),
        ("startToTray", o.start_to_tray && o.show_system_tray),
        ("multiWindow", o.multi_window),
        ("multiInstance", o.multi_instance),
        ("newWindow", o.new_window),
        ("enableFind", o.enable_find),
        ("disabledWebShortcuts", o.disabled_web_shortcuts),
        ("forceInternalNavigation", o.force_internal_navigation),
        ("incognito", o.incognito),
        ("ignoreCertificateErrors", o.ignore_certificate_errors),
        ("debug", o.debug),
    ];
    for (key, value) in flags {
        if value {
            put(key, json!(true));
        }
    }
    if o.zoom != 100 {
        put("zoom", json!(o.zoom));
    }
    if !o.restore_last_url {
        put("restoreLastUrl", json!(false));
    }
    if let Some(hide) = o.hide_on_close {
        put("hideOnClose", json!(hide));
    }
    for (key, value) in [
        ("activationShortcut", &o.activation_shortcut),
        ("safeDomain", &o.safe_domain),
        ("internalUrlRegex", &o.internal_url_regex),
        ("downloadDir", &o.download_dir),
        ("proxyUrl", &o.proxy_url),
        ("userAgent", &o.user_agent),
        ("targets", &o.targets),
    ] {
        let v = value.trim();
        if !v.is_empty() {
            put(key, json!(v));
        }
    }
    if !inject.is_empty() {
        put("inject", json!(inject));
    }

    match os {
        "macos" => {
            for (key, value) in [
                ("hideTitleBar", o.hide_title_bar),
                ("basicAuth", o.basic_auth),
                ("camera", o.camera),
                ("microphone", o.microphone),
                ("multiArch", o.multi_arch),
                ("install", o.install),
            ] {
                if value {
                    put(key, json!(true));
                }
            }
        }
        "windows" => {
            if o.hide_window_decorations {
                put("hideWindowDecorations", json!(true));
            }
            if o.password_autosave {
                put("passwordAutosave", json!(true));
            }
            if o.wasm {
                put("wasm", json!(true));
            }
            if !o.windows_toolchain.is_empty() {
                put("windowsToolchain", json!(o.windows_toolchain));
            }
            if o.installer_language != "en-US" {
                put("installerLanguage", json!(o.installer_language));
            }
        }
        _ => {
            if o.hide_window_decorations {
                put("hideWindowDecorations", json!(true));
            }
            if !o.bundle {
                put("bundle", json!(false));
            }
        }
    }
    Value::Object(m)
}

/// Start pake-cli. stdout/stderr are piped; on Unix the child leads its own
/// process group so cancellation can signal the whole tree. `signing` is the
/// macOS identity for the Tauri bundler (see `macsign`); without it, Pake
/// signs ad hoc.
pub fn spawn(
    cli: &CliCommand,
    prepared: &PreparedBuild,
    paths: &Paths,
    settings: &Settings,
    signing: Option<&str>,
) -> AppResult<Child> {
    std::fs::create_dir_all(&paths.cargo_target_dir)?;
    let mut cmd = util::command(&cli.program);
    cmd.args(&cli.prefix_args)
        .arg("--config")
        .arg(&prepared.config_file)
        .arg("--json")
        .current_dir(&prepared.build_dir)
        .env("CARGO_TARGET_DIR", &paths.cargo_target_dir)
        .env("FORCE_COLOR", "0")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if settings.use_cn_mirror {
        cmd.env("PAKE_USE_CN_MIRROR", "1");
    } else {
        cmd.env_remove("PAKE_USE_CN_MIRROR");
    }
    if let Some(identity) = signing {
        cmd.env("APPLE_SIGNING_IDENTITY", identity);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn().map_err(|e| {
        AppError::new("ENV_MISSING", format!("Could not start pake-cli: {e}"))
            .with_hint("Check the build tools under pake-cli in Settings.")
    })
}

/// Read a stream line by line (splitting on `\n` and `\r`, since progress
/// output rewrites lines with carriage returns) and pass each non-empty line
/// on.
pub fn stream_lines<R: Read>(reader: R, mut on_line: impl FnMut(String)) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&buf);
                for part in text.split('\r') {
                    let line = strip_ansi(part.trim_end_matches(['\n', '\r']));
                    if !line.trim().is_empty() {
                        on_line(line);
                    }
                }
            }
        }
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonError {
    code: String,
    message: String,
    hint: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonResult {
    ok: bool,
    #[serde(default)]
    outputs: Vec<Artifact>,
    #[serde(default)]
    warnings: Vec<String>,
    error: Option<JsonError>,
}

pub struct Outcome {
    pub ok: bool,
    pub artifacts: Vec<Artifact>,
    pub warnings: Vec<String>,
    pub error: Option<BuildFailure>,
}

/// Interpret pake-cli's machine result. The last line of stdout that parses
/// as an object is the result; without one, fall back to the exit code
/// contract (0 ok, 2 invalid input, 3 build failed, 4 environment missing,
/// 1 unexpected).
pub fn interpret(stdout: &str, exit_code: Option<i32>, build_dir: &Path) -> Outcome {
    let parsed = stdout
        .lines()
        .rev()
        .map(str::trim)
        .filter(|l| l.starts_with('{'))
        .find_map(|l| serde_json::from_str::<JsonResult>(l).ok());
    match parsed {
        Some(result) => {
            let artifacts = result
                .outputs
                .into_iter()
                .map(|mut a| {
                    let p = Path::new(&a.path);
                    if !p.is_absolute() {
                        a.path = build_dir.join(p).to_string_lossy().into_owned();
                    }
                    a
                })
                .collect();
            Outcome {
                ok: result.ok && exit_code == Some(0),
                artifacts,
                warnings: result.warnings,
                error: result.error.map(|e| BuildFailure { code: e.code, message: e.message, hint: e.hint }),
            }
        }
        None => {
            let (code, message, hint) = match exit_code {
                Some(0) => ("UNEXPECTED", "pake-cli finished without a result.", None),
                Some(2) => ("INVALID_INPUT", "pake-cli rejected the configuration.", Some("See the build log for the field it rejected.")),
                Some(3) => ("BUILD_FAILED", "The build failed.", Some("See the build log for the compiler output.")),
                Some(4) => ("ENV_MISSING", "A build tool is missing.", Some("Check the build tools under pake-cli in Settings.")),
                None => ("CANCELLED", "The build was stopped.", None),
                _ => ("UNEXPECTED", "pake-cli stopped unexpectedly.", Some("See the build log for details.")),
            };
            Outcome {
                ok: false,
                artifacts: vec![],
                warnings: vec![],
                error: Some(BuildFailure { code: code.into(), message: message.into(), hint: hint.map(Into::into) }),
            }
        }
    }
}

/// After a cancelled or crashed build: remove a lock whose owner is gone and
/// Pake's temporary workspaces created since `since_ms`.
pub fn cleanup_after_kill(paths: &Paths, since_ms: u64) -> Vec<String> {
    let mut removed = Vec::new();
    let lock = paths.build_lock();
    if lock_is_stale(&lock) && std::fs::remove_file(&lock).is_ok() {
        removed.push(lock.display().to_string());
    }
    let since = std::time::UNIX_EPOCH + std::time::Duration::from_millis(since_ms.saturating_sub(5_000));
    if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let fresh = entry.metadata().and_then(|m| m.modified()).map(|t| t >= since).unwrap_or(false);
            if name.starts_with("pake-build-") && fresh && std::fs::remove_dir_all(entry.path()).is_ok() {
                removed.push(entry.path().display().to_string());
            }
        }
    }
    removed
}

/// A lock is stale when the pid written in it no longer runs (or it is empty).
pub fn lock_is_stale(lock: &Path) -> bool {
    match std::fs::read_to_string(lock) {
        Ok(text) => match text.trim().parse::<u32>() {
            Ok(pid) if pid > 0 => !util::pid_alive(pid),
            _ => true,
        },
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppOptions, AppStatus};

    fn app() -> AppEntry {
        AppEntry {
            id: "abc".into(),
            identifier: "app.nativy.a123".into(),
            name: "Example".into(),
            source: SourceKind::Web,
            url: "example.com".into(),
            icon: None,
            icon_origin: None,
            options: AppOptions::default(),
            custom_css: String::new(),
            custom_js: String::new(),
            status: AppStatus::Draft,
            last_build: None,
            artifacts: vec![],
            output_dir: None,
            created_at: 0,
            updated_at: 0,
        }
    }

    /// Every key Nativy may write must exist in pake-cli 3.21's schema, which
    /// rejects unknown keys.
    #[test]
    fn config_keys_are_in_schema() {
        const SCHEMA_KEYS: &[&str] = &[
            "url", "name", "identifier", "title", "icon", "width", "height", "useLocalFile",
            "fullscreen", "hideTitleBar", "hideWindowDecorations", "multiArch", "inject", "debug",
            "downloadDir", "proxyUrl", "basicAuth", "userAgent", "targets", "windowsToolchain",
            "appVersion", "alwaysOnTop", "maximize", "darkMode", "disabledWebShortcuts",
            "activationShortcut", "showSystemTray", "systemTrayIcon", "hideOnClose",
            "restoreLastUrl", "incognito", "passwordAutosave", "wasm", "keepBinary", "bundle",
            "multiInstance", "multiWindow", "startToTray", "forceInternalNavigation",
            "internalUrlRegex", "safeDomain", "enableFind", "installerLanguage", "zoom",
            "minWidth", "minHeight", "ignoreCertificateErrors", "newWindow", "install", "camera",
            "microphone",
        ];
        let mut a = app();
        let o = &mut a.options;
        o.title = "T".into();
        o.min_width = 400;
        for b in [
            &mut o.fullscreen, &mut o.maximize, &mut o.always_on_top, &mut o.dark_mode,
            &mut o.show_system_tray, &mut o.start_to_tray, &mut o.multi_window, &mut o.multi_instance,
            &mut o.new_window, &mut o.enable_find, &mut o.disabled_web_shortcuts,
            &mut o.force_internal_navigation, &mut o.incognito, &mut o.ignore_certificate_errors,
            &mut o.debug, &mut o.hide_title_bar, &mut o.basic_auth, &mut o.camera, &mut o.microphone,
            &mut o.multi_arch, &mut o.install, &mut o.hide_window_decorations, &mut o.password_autosave,
            &mut o.wasm,
        ] {
            *b = true;
        }
        o.bundle = false;
        o.restore_last_url = false;
        o.hide_on_close = Some(true);
        o.zoom = 120;
        o.windows_toolchain = "msvc".into();
        o.installer_language = "de-DE".into();
        o.targets = "x64".into();
        o.activation_shortcut = "Ctrl+K".into();
        o.safe_domain = "a.com".into();
        o.internal_url_regex = ".*".into();
        o.download_dir = "~/D".into();
        o.proxy_url = "http://h:1".into();
        o.user_agent = "UA".into();
        for os in ["windows", "macos", "linux"] {
            let v = config_json(&a, os, "/i.png", &["/x.css".into()]);
            for key in v.as_object().unwrap().keys() {
                assert!(SCHEMA_KEYS.contains(&key.as_str()), "{key} not in schema");
                assert!(!matches!(key.as_str(), "config" | "json" | "version"));
            }
            assert_eq!(v["keepBinary"], json!(true));
            assert_eq!(v["identifier"], json!("app.nativy.a123"));
            assert_eq!(v["minHeight"], json!(240));
        }
    }

    #[test]
    fn parses_machine_result() {
        let out = "noise\n{\"ok\":true,\"name\":\"X\",\"platform\":\"win32\",\"arch\":\"x64\",\"outputs\":[{\"path\":\"X.msi\",\"sizeBytes\":10,\"format\":\"msi\"}],\"warnings\":[\"w\"],\"error\":null}\n";
        let o = interpret(out, Some(0), Path::new("/b"));
        assert!(o.ok);
        assert_eq!(o.artifacts.len(), 1);
        assert!(Path::new(&o.artifacts[0].path).is_absolute() || cfg!(windows));
        let failed = interpret("", Some(4), Path::new("/b"));
        assert_eq!(failed.error.unwrap().code, "ENV_MISSING");
    }

    #[test]
    fn strips_ansi() {
        assert_eq!(strip_ansi("\u{1b}[32mok\u{1b}[0m"), "ok");
    }
}
