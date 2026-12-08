//! Making an app from Nativy's runtime instead of compiling it with pake-cli
//! (REWRITE_PLAN.md, phase 1): copy the runtime, give the copy the app's
//! name, icon and version, and write the app's settings next to it in
//! `nativy/app.json`, which the runtime reads at launch. Seconds become
//! milliseconds, and no Node, Rust or build tools are needed.
//!
//! Windows only for now. macOS and Linux, and apps with options only a
//! compiled build has (WebAssembly headers, debug builds), still go through
//! pake-cli; so does every app when the "Build with pake-cli" setting is on.
//! An app that opens local files gets a copy of them in `nativy/site`, which
//! the runtime serves (upstream's `local_site.rs`).

use crate::models::{AppEntry, Artifact, Settings, SourceKind};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Points Nativy at a runtime binary of your own (development).
pub const RUNTIME_ENV: &str = "NATIVY_RUNTIME";
/// The `app.json` layout this Nativy writes (`util.rs` in the runtime).
const SCHEMA_VERSION: u32 = 1;
/// Remembers what was installed, so a renamed app leaves no stale copy.
const RECORD_FILE: &str = "install.json";

/// The runtime bundled with Nativy, or the one `NATIVY_RUNTIME` names.
pub fn runtime_binary(resource_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os(RUNTIME_ENV) {
        let custom = PathBuf::from(custom);
        return custom.is_file().then_some(custom);
    }
    let name = if cfg!(windows) { "nativy-runtime.exe" } else { "nativy-runtime" };
    resource_dir.map(|dir| plain_path(&dir.join("runtime").join(name))).filter(|p| p.is_file())
}

/// Tauri's resource folder on Windows is a `\\?\` path; it works, but reads
/// badly in logs. Network paths (`\\?\UNC\`) keep the prefix.
fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with(r"UNC\") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// Why this app is still built with pake-cli; `None` when the runtime
/// makes it.
pub fn pake_cli_reason(app: &AppEntry, settings: &Settings, os: &str) -> Option<&'static str> {
    if settings.build_with_pake_cli {
        Some("the setting to build with pake-cli is on")
    } else if os != "windows" {
        Some("apps are made from the runtime on Windows only so far")
    } else if app.options.wasm {
        Some("WebAssembly apps need headers only a compiled build sets")
    } else if app.options.debug {
        Some("debug builds need a compiled build")
    } else {
        None
    }
}

/// Where apps and their shortcuts go, per user: no administrator rights.
pub struct Places {
    /// `%LOCALAPPDATA%\Programs\Nativy Apps`; one folder per app inside.
    pub programs: PathBuf,
    /// The user's Start menu `Programs` folder.
    pub start_menu: PathBuf,
}

impl Places {
    pub fn new(local_data: &Path, roaming_data: &Path) -> Places {
        Places {
            programs: local_data.join("Programs").join("Nativy Apps"),
            start_menu: roaming_data.join("Microsoft").join("Windows").join("Start Menu").join("Programs"),
        }
    }

    pub fn app_dir(&self, app: &AppEntry) -> PathBuf {
        self.programs.join(&app.identifier)
    }
}

/// The app's settings for the runtime: what pake-cli would compile into
/// `pake.json` (its `buildWindowConfigOverrides` and `injectCustomCode`),
/// as an override of the runtime's defaults. Windows values only.
pub fn app_json(app: &AppEntry, tray_icon: Option<&str>) -> Value {
    let o = &app.options;
    let (url, url_type) = match app.source {
        SourceKind::Web => {
            (crate::validate::normalize_web_url(&app.url).unwrap_or_else(|_| app.url.trim().to_string()), "web")
        }
        SourceKind::Local => (local_entry(Path::new(app.url.trim())), "local"),
    };
    let mut window = Map::new();
    let mut put = |key: &str, value: Value| {
        window.insert(key.to_string(), value);
    };
    put("url", json!(url));
    put("url_type", json!(url_type));
    put("width", json!(o.width));
    put("height", json!(o.height));
    // The runtime leaves an unset minimum unset (pake-cli builds need the
    // pairing in `pake::config_json`).
    put("min_width", json!(o.min_width));
    put("min_height", json!(o.min_height));
    put("fullscreen", json!(o.fullscreen));
    put("maximize", json!(o.maximize));
    put("resizable", json!(true));
    put("hide_title_bar", json!(false));
    put("hide_window_decorations", json!(o.hide_window_decorations));
    put("always_on_top", json!(o.always_on_top));
    put("dark_mode", json!(o.dark_mode));
    put("activation_shortcut", json!(o.activation_shortcut.trim()));
    put("disabled_web_shortcuts", json!(o.disabled_web_shortcuts));
    // pake-cli's default off macOS; the runtime's own default is true.
    put("hide_on_close", json!(o.hide_on_close.unwrap_or(false)));
    put("incognito", json!(o.incognito));
    put("restore_last_url", json!(o.restore_last_url));
    put("password_autosave", json!(o.password_autosave));
    let title = o.title.trim();
    put("title", if title.is_empty() { Value::Null } else { json!(title) });
    put("enable_wasm", json!(false));
    put("start_to_tray", json!(o.start_to_tray && o.show_system_tray));
    put("force_internal_navigation", json!(o.force_internal_navigation));
    let regex = match o.internal_url_regex.trim() {
        "" => safe_domains_to_regex(&o.safe_domain),
        set => set.to_string(),
    };
    put("internal_url_regex", json!(regex));
    put("enable_find", json!(o.enable_find));
    put("zoom", json!(o.zoom));
    put("ignore_certificate_errors", json!(o.ignore_certificate_errors));
    put("new_window", json!(o.new_window));

    let mut config = Map::new();
    config.insert("windows".into(), json!([Value::Object(window)]));
    let user_agent = o.user_agent.trim();
    if !user_agent.is_empty() {
        config.insert("user_agent".into(), json!({ "windows": user_agent }));
    }
    config.insert("system_tray".into(), json!({ "windows": o.show_system_tray }));
    if let (true, Some(tray)) = (o.show_system_tray, tray_icon) {
        config.insert("system_tray_path".into(), json!(tray));
    }
    config.insert("proxy_url".into(), json!(o.proxy_url.trim()));
    config.insert("download_dir".into(), json!(o.download_dir.trim()));
    config.insert("multi_instance".into(), json!(o.multi_instance));
    config.insert("multi_window".into(), json!(o.multi_window));

    let version = o.app_version.trim();
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "identifier": app.identifier,
        "name": app.name,
        "version": if version.is_empty() { Value::Null } else { json!(version) },
        "config": Value::Object(config),
    })
}

/// The page a local app opens, inside `nativy/site`: `index.html` for a
/// folder, else the file's name.
fn local_entry(source: &Path) -> String {
    if source.is_dir() {
        return "index.html".into();
    }
    source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What a local app copies into `nativy/site`: a folder whole, a file with
/// its folder when "Include the file's folder" is on, else the file alone.
fn site_source(app: &AppEntry) -> (PathBuf, bool) {
    let source = PathBuf::from(app.url.trim());
    match source.parent() {
        Some(parent) if source.is_file() && app.options.use_local_file => (parent.to_path_buf(), true),
        _ => {
            let is_dir = source.is_dir();
            (source, is_dir)
        }
    }
}

/// Copy `from` (a file or a folder) to `to`, a folder. Links are skipped:
/// the runtime would refuse to serve what they point to outside the site.
/// Returns the number of files and their size.
fn copy_tree(from: &Path, is_dir: bool, to: &Path) -> std::io::Result<(u64, u64)> {
    std::fs::create_dir_all(to)?;
    if !is_dir {
        let name = from.file_name().ok_or_else(|| std::io::Error::other("no file name"))?;
        return Ok((1, std::fs::copy(from, to.join(name))?));
    }
    let (mut files, mut bytes) = (0, 0);
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            let (f, b) = copy_tree(&entry.path(), true, &target)?;
            files += f;
            bytes += b;
        } else if kind.is_file() {
            bytes += std::fs::copy(entry.path(), &target)?;
            files += 1;
        }
    }
    Ok((files, bytes))
}

/// Put a local app's files in `nativy/site`, or remove the folder from a
/// web app. The copy is staged next to it, so a failure leaves the
/// installed site as it was.
fn write_site(app: &AppEntry, config_dir: &Path, log: &mut impl FnMut(String)) -> Result<(), String> {
    let site = config_dir.join("site");
    let remove = |path: &Path| match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("cannot remove {}: {e}", path.display())),
        _ => Ok(()),
    };
    if app.source != SourceKind::Local {
        return remove(&site);
    }
    let (from, is_dir) = site_source(app);
    // A folder that holds the app's own folder would copy itself forever.
    if is_dir && config_dir.starts_with(&from) {
        return Err(format!("{} holds the app itself. Choose a folder with only the app's pages.", from.display()));
    }
    let staged = config_dir.join("site.new");
    remove(&staged)?;
    let (files, bytes) = copy_tree(&from, is_dir, &staged).map_err(|e| {
        let _ = std::fs::remove_dir_all(&staged);
        format!("cannot copy {}: {e}", from.display())
    })?;
    remove(&site)?;
    std::fs::rename(&staged, &site).map_err(|e| format!("cannot install {}: {e}", site.display()))?;
    let size = bytes as f64 / 1_048_576.0;
    log(format!("[nativy] Pages: {files} file(s), {size:.1} MB, from {}", from.display()));
    Ok(())
}

/// pake-cli's `safeDomainsToRegex`: the listed domains and their
/// subdomains, matched on the host only.
pub fn safe_domains_to_regex(domains: &str) -> String {
    let escaped: Vec<String> = domains
        .split(',')
        .map(|d| d.trim().to_lowercase())
        .filter(|d| !d.is_empty())
        .map(|d| {
            let mut out = String::new();
            for c in d.chars() {
                if ".*+?^${}()|[]\\".contains(c) {
                    out.push('\\');
                }
                out.push(c);
            }
            out
        })
        .collect();
    if escaped.is_empty() {
        return String::new();
    }
    format!(r"^https?:\/\/(?:[^/?#@]+\.)*(?:{})(?::\d+)?(?:[/?#]|$)", escaped.join("|"))
}

/// The app's page code for the runtime: `custom.css`, applied before the
/// first paint (the runtime's `custom_css.js`), and `custom.js`. The inline
/// code comes first and the extra files after it, as the editor says. The
/// JavaScript waits for `DOMContentLoaded`, as pake-cli's `combineFiles`
/// has it, unless the app runs it early. The runtime applies a changed Zoom
/// setting itself (its `saved_state.rs`), so Nativy's zoom script is not
/// needed here.
pub struct PageCode {
    pub css: String,
    pub js: String,
}

pub fn page_code(app: &AppEntry) -> Result<PageCode, String> {
    let mut sheets: Vec<String> = Vec::new();
    let mut scripts: Vec<String> = Vec::new();
    let wait = |body: &str| format!("window.addEventListener('DOMContentLoaded', (_event) => {{\n{body}\n}});");
    let mut add = |name: &str, body: &str| {
        if body.trim().is_empty() {
        } else if name.to_ascii_lowercase().ends_with(".css") {
            sheets.push(body.to_string());
        } else if app.options.run_scripts_early {
            // Its own scope, so one file's names do not clash with the next.
            scripts.push(format!("(() => {{\n{body}\n}})();"));
        } else {
            scripts.push(wait(body));
        }
    };
    add("custom.css", &app.custom_css);
    add("custom.js", &app.custom_js);
    for file in &app.options.inject {
        let body = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        add(file, &body);
    }
    Ok(PageCode { css: sheets.join("\n"), js: scripts.join("\n") })
}

/// The app's file name: its name with what Windows forbids replaced.
pub fn exe_stem(name: &str) -> String {
    let mut stem: String =
        name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    stem = stem.trim().trim_end_matches(['.', ' ']).to_string();
    if stem.is_empty() {
        stem = "App".into();
    }
    let upper = stem.to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
        || ((upper.starts_with("COM") || upper.starts_with("LPT")) && upper.len() == 4 && upper.as_bytes()[3].is_ascii_digit());
    if reserved {
        stem.push('_');
    }
    stem.chars().take(100).collect()
}

/// Whether `app`'s current build was made from the runtime: its folder
/// holds the runtime's settings. Such an app keeps its saved state in step
/// with its settings itself.
pub fn is_made_from_runtime(app: &AppEntry) -> bool {
    app.output_dir.as_ref().is_some_and(|dir| Path::new(dir).join("nativy").join("app.json").is_file())
}

/// Why an app made from the runtime could not start, and the problems of
/// its last start that did not stop it (the runtime's `last-error.txt` and
/// `last-warnings.txt`).
#[derive(Debug, Default, serde::Serialize)]
pub struct Problems {
    pub error: Option<String>,
    pub warnings: Vec<String>,
}

pub fn problems(app: &AppEntry) -> Problems {
    if !is_made_from_runtime(app) {
        return Problems::default();
    }
    let dir = Path::new(app.output_dir.as_deref().unwrap_or_default()).join("nativy");
    let read = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap_or_default();
    let error = read("last-error.txt").trim().to_string();
    Problems {
        error: (!error.is_empty()).then_some(error),
        warnings: read("last-warnings.txt").lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect(),
    }
}

/// What an earlier install left, from its record.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Record {
    exe: Option<String>,
    shortcut: Option<String>,
}

fn read_record(dir: &Path) -> Record {
    std::fs::read_to_string(dir.join(RECORD_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// A file that cannot be removed because the app runs from it.
fn remove_unless_running(path: &Path, name: &str) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            Err(format!("{name} is open. Close it, then try again."))
        }
        Err(e) => Err(format!("cannot replace {}: {e}", path.display())),
    }
}

/// Make or update `app` from `runtime`: one folder per app under
/// `places.programs`, a Start menu shortcut and an uninstall entry. `icon`
/// is the image the app shows (PNG or ICO; others keep the runtime's icon).
/// `log` receives a line for each step worth knowing.
pub fn create(
    app: &AppEntry,
    runtime: &Path,
    icon: Option<&Path>,
    places: &Places,
    mut log: impl FnMut(String),
) -> Result<Artifact, String> {
    let dir = places.app_dir(app);
    let config_dir = dir.join("nativy");
    std::fs::create_dir_all(&config_dir).map_err(|e| format!("cannot create {}: {e}", config_dir.display()))?;
    let record = read_record(&dir);
    let stem = exe_stem(&app.name);
    let exe = dir.join(format!("{stem}.exe"));

    // Brand a copy first, so a failure leaves the installed app as it was.
    let staged = dir.join(format!("{stem}.exe.new"));
    std::fs::copy(runtime, &staged).map_err(|e| format!("cannot copy the runtime: {e}"))?;
    let icons = match icon {
        Some(path) => match crate::winbrand::icon_set(path) {
            Ok(set) => Some(set),
            Err(e) => {
                log(format!("[nativy] Icon: {e}; the app keeps Nativy's icon."));
                None
            }
        },
        None => None,
    };
    #[cfg(windows)]
    {
        let version = crate::winbrand::version_info(&crate::winbrand::VersionText {
            description: &app.name,
            product: &app.name,
            version: app.options.app_version.trim(),
            company: "Made with Nativy",
            copyright: "",
            file_name: &format!("{stem}.exe"),
        });
        if let Err(e) = crate::winbrand::write_resources(&staged, icons.as_ref(), &version) {
            let _ = std::fs::remove_file(&staged);
            return Err(e);
        }
    }

    // The app cannot be replaced while it runs, under its old name or new.
    let old_exe = record.exe.as_ref().map(|n| dir.join(n)).filter(|p| *p != exe);
    for path in std::iter::once(&exe).chain(old_exe.as_ref()) {
        if let Err(e) = remove_unless_running(path, &app.name) {
            let _ = std::fs::remove_file(&staged);
            return Err(e);
        }
    }
    std::fs::rename(&staged, &exe).map_err(|e| format!("cannot install {}: {e}", exe.display()))?;

    // Settings and page code, read by the runtime at every launch.
    let tray = match &icons {
        Some(set) => {
            let tray = config_dir.join("tray.png");
            let biggest = set.entries().iter().max_by_key(|e| e.width()).and_then(|e| e.decode().ok());
            match biggest.map(|image| std::fs::File::create(&tray).map(|f| image.write_png(f))) {
                Some(Ok(Ok(()))) => Some("tray.png"),
                _ => None,
            }
        }
        None => None,
    };
    write_site(app, &config_dir, &mut log)?;
    let settings = serde_json::to_string_pretty(&app_json(app, tray)).map_err(|e| e.to_string())?;
    crate::util::atomic_write(&config_dir.join("app.json"), settings.as_bytes()).map_err(|e| e.to_string())?;
    let code = page_code(app)?;
    for (body, file) in [(&code.css, "custom.css"), (&code.js, "custom.js")] {
        let path = config_dir.join(file);
        if body.is_empty() {
            let _ = std::fs::remove_file(&path);
        } else {
            crate::util::atomic_write(&path, body.as_bytes()).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::remove_file(config_dir.join("last-error.txt"));
    // GPL-3.0: the licence and the notice of changes go with every copy.
    if let Some(from) = runtime.parent() {
        for file in ["LICENSE.txt", "NOTICE.md"] {
            if from.join(file).is_file() {
                let _ = std::fs::copy(from.join(file), dir.join(file));
            }
        }
    }

    let size_bytes = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    let shortcut = shortcut_path(places, &stem, &record);
    #[cfg(windows)]
    {
        if let Some(old) = record.shortcut.as_ref().map(PathBuf::from).filter(|old| *old != shortcut) {
            crate::winbrand::remove_shortcut(&old);
        }
        crate::winbrand::create_shortcut(&shortcut, &exe, &app.identifier, &app.name)?;
        log(format!("[nativy] Start menu: {}", shortcut.display()));
        let size_kb = (size_bytes / 1024) as u32;
        crate::winbrand::register_uninstall(
            &app.identifier,
            &app.name,
            app.options.app_version.trim(),
            &exe,
            &dir,
            &shortcut,
            size_kb,
        )?;
    }
    let record = Record {
        exe: Some(format!("{stem}.exe")),
        shortcut: Some(shortcut.to_string_lossy().into_owned()),
    };
    let record = serde_json::to_string_pretty(&record).map_err(|e| e.to_string())?;
    crate::util::atomic_write(&dir.join(RECORD_FILE), record.as_bytes()).map_err(|e| e.to_string())?;
    Ok(Artifact { path: exe.to_string_lossy().into_owned(), size_bytes, format: "binary".into() })
}

/// `<name>.lnk` in the Start menu, unless another program's shortcut has
/// that name: then `<name> (Nativy).lnk`.
fn shortcut_path(places: &Places, stem: &str, record: &Record) -> PathBuf {
    let plain = places.start_menu.join(format!("{stem}.lnk"));
    let ours = record.shortcut.as_deref().map(Path::new) == Some(plain.as_path());
    if ours || !plain.exists() {
        plain
    } else {
        places.start_menu.join(format!("{stem} (Nativy).lnk"))
    }
}

/// Remove an app made from the runtime: its folder, shortcut and uninstall
/// entry. Its data (sign-ins, settings) stays, as Settings > Apps leaves it;
/// "Reset app data" removes that. Nothing to do for an app built with
/// pake-cli.
pub fn remove(app: &AppEntry, places: &Places) -> Result<(), String> {
    let dir = places.app_dir(app);
    if !dir.is_dir() {
        return Ok(());
    }
    let record = read_record(&dir);
    if let Some(exe) = &record.exe {
        remove_unless_running(&dir.join(exe), &app.name)?;
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("cannot remove {}: {e}", dir.display()))?;
    #[cfg(windows)]
    {
        if let Some(shortcut) = &record.shortcut {
            crate::winbrand::remove_shortcut(Path::new(shortcut));
        }
        crate::winbrand::unregister_uninstall(&app.identifier);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppOptions;

    fn app() -> AppEntry {
        serde_json::from_value(json!({
            "id": "abcdef123456",
            "identifier": "app.nativy.twitch.abcdef",
            "name": "Twitch",
            "url": "twitch.tv",
            "icon": null,
            "lastBuild": null,
            "createdAt": 0,
            "updatedAt": 0,
        }))
        .unwrap()
    }

    fn window(value: &Value) -> &Map<String, Value> {
        value["config"]["windows"][0].as_object().unwrap()
    }

    #[test]
    fn app_json_names_the_app_and_every_window_setting() {
        let value = app_json(&app(), None);
        assert_eq!(value["schemaVersion"], 1);
        assert_eq!(value["identifier"], "app.nativy.twitch.abcdef");
        assert_eq!(value["name"], "Twitch");
        assert_eq!(value["version"], "1.0.0");
        let w = window(&value);
        assert_eq!(w["url"], "https://twitch.tv/");
        // Windows defaults that differ from the runtime's compiled ones.
        assert_eq!(w["hide_on_close"], false);
        assert_eq!(w["hide_title_bar"], false);
        assert_eq!(w["title"], Value::Null);
        // Every key is one the runtime's WindowConfig reads.
        let known = [
            "url", "url_type", "width", "height", "min_width", "min_height", "fullscreen", "maximize", "resizable",
            "hide_title_bar", "hide_window_decorations", "always_on_top", "dark_mode", "activation_shortcut",
            "disabled_web_shortcuts", "hide_on_close", "incognito", "restore_last_url", "password_autosave", "title",
            "enable_wasm", "start_to_tray", "force_internal_navigation", "internal_url_regex", "enable_find", "zoom",
            "ignore_certificate_errors", "new_window",
        ];
        for key in w.keys() {
            assert!(known.contains(&key.as_str()), "{key}");
        }
        assert!(value["config"].get("user_agent").is_none());
        assert_eq!(value["config"]["system_tray"]["windows"], false);
        assert!(value["config"].get("system_tray_path").is_none());
    }

    #[test]
    fn app_json_follows_the_options() {
        let mut a = app();
        a.options = AppOptions {
            title: "  Live  ".into(),
            hide_on_close: Some(true),
            show_system_tray: true,
            start_to_tray: true,
            min_width: 500,
            user_agent: "Custom UA".into(),
            safe_domain: "id.twitch.tv, Passport.example".into(),
            ..AppOptions::default()
        };
        let value = app_json(&a, Some("tray.png"));
        let w = window(&value);
        assert_eq!(w["title"], "Live");
        assert_eq!(w["hide_on_close"], true);
        assert_eq!(w["start_to_tray"], true);
        assert_eq!((w["min_width"].as_u64(), w["min_height"].as_u64()), (Some(500), Some(0)));
        assert_eq!(w["internal_url_regex"], safe_domains_to_regex("id.twitch.tv,passport.example"));
        assert_eq!(value["config"]["user_agent"], json!({ "windows": "Custom UA" }));
        assert_eq!(value["config"]["system_tray"]["windows"], true);
        assert_eq!(value["config"]["system_tray_path"], "tray.png");

        a.options.internal_url_regex = "^https://only/".into();
        assert_eq!(window(&app_json(&a, None))["internal_url_regex"], "^https://only/");
    }

    #[test]
    fn safe_domains_match_pake_cli() {
        assert_eq!(safe_domains_to_regex(" , "), "");
        assert_eq!(
            safe_domains_to_regex("a.com, B.io"),
            r"^https?:\/\/(?:[^/?#@]+\.)*(?:a\.com|b\.io)(?::\d+)?(?:[/?#]|$)"
        );
    }

    #[test]
    fn page_code_puts_css_apart_and_js_in_order() {
        let dir = std::env::temp_dir().join(format!("nativy-runtimeapp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let css_file = dir.join("extra.css");
        let js_file = dir.join("extra.js");
        std::fs::write(&css_file, "a { color: blue }").unwrap();
        std::fs::write(&js_file, "const x = 2;").unwrap();
        let mut a = app();
        a.options.inject = vec![css_file.to_string_lossy().into_owned(), js_file.to_string_lossy().into_owned()];
        a.custom_css = "body { color: red }".into();
        a.custom_js = "const x = 1; // ends in a comment".into();
        let code = page_code(&a).unwrap();
        // Inline CSS first, then the files: later rules win ties.
        assert_eq!(code.css, "body { color: red }\na { color: blue }");
        assert!(code.js.find("const x = 1").unwrap() < code.js.find("const x = 2").unwrap());
        assert_eq!(code.js.matches("DOMContentLoaded").count(), 2);
        // The closing line survives a trailing line comment.
        assert!(code.js.contains("// ends in a comment\n});"));

        a.options.run_scripts_early = true;
        let code = page_code(&a).unwrap();
        // Nothing waits; each file has its own scope.
        assert_eq!(code.js.matches("DOMContentLoaded").count(), 0);
        assert!(code.js.contains("(() => {\nconst x = 1; // ends in a comment\n})();"));

        a.options.inject = vec![dir.join("missing.js").to_string_lossy().into_owned()];
        assert!(page_code(&a).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verbatim_paths_read_plainly() {
        assert_eq!(plain_path(Path::new(r"\\?\C:\Apps\x.exe")), PathBuf::from(r"C:\Apps\x.exe"));
        assert_eq!(plain_path(Path::new(r"\\?\UNC\server\x.exe")), PathBuf::from(r"\\?\UNC\server\x.exe"));
        assert_eq!(plain_path(Path::new("/opt/x")), PathBuf::from("/opt/x"));
    }

    #[test]
    fn exe_names_are_safe_on_windows() {
        assert_eq!(exe_stem("Twitch"), "Twitch");
        assert_eq!(exe_stem("A/B: C?"), "A_B_ C_");
        assert_eq!(exe_stem("Notes..."), "Notes");
        assert_eq!(exe_stem("  "), "App");
        assert_eq!(exe_stem("con"), "con_");
        assert_eq!(exe_stem("COM1"), "COM1_");
        assert_eq!(exe_stem("Company"), "Company");
    }

    #[test]
    fn only_windows_web_apps_skip_pake_cli() {
        let settings = Settings::default();
        let mut a = app();
        assert_eq!(pake_cli_reason(&a, &settings, "windows"), None);
        assert!(pake_cli_reason(&a, &settings, "macos").is_some());
        assert!(pake_cli_reason(&a, &Settings { build_with_pake_cli: true, ..Settings::default() }, "windows").is_some());
        a.options.wasm = true;
        assert!(pake_cli_reason(&a, &settings, "windows").is_some());
        a.options.wasm = false;
        a.source = SourceKind::Local;
        assert_eq!(pake_cli_reason(&a, &settings, "windows"), None);
    }

    fn local_app(dir: &Path) -> AppEntry {
        let mut a = app();
        a.source = SourceKind::Local;
        a.url = dir.to_string_lossy().into_owned();
        a
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nativy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn local_apps_open_their_entry_page_from_the_site_folder() {
        let dir = temp("local-entry");
        std::fs::write(dir.join("index.html"), "<p>hi</p>").unwrap();
        std::fs::write(dir.join("chart #1.html"), "<p>chart</p>").unwrap();
        let folder = app_json(&local_app(&dir), None);
        assert_eq!(window(&folder)["url"], "index.html");
        assert_eq!(window(&folder)["url_type"], "local");
        let file = app_json(&local_app(&dir.join("chart #1.html")), None);
        assert_eq!(window(&file)["url"], "chart #1.html");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_site_folder_holds_what_the_source_names() {
        let source = temp("local-source");
        std::fs::create_dir_all(source.join("img")).unwrap();
        std::fs::write(source.join("page.html"), "<img src=img/a.png>").unwrap();
        std::fs::write(source.join("img/a.png"), "png").unwrap();
        let config = temp("local-config");
        let site = config.join("site");
        let mut lines = Vec::new();
        let mut log = |line: String| lines.push(line);

        // A file alone, then with its folder, then a folder.
        let mut a = local_app(&source.join("page.html"));
        write_site(&a, &config, &mut log).unwrap();
        assert!(site.join("page.html").is_file() && !site.join("img").exists());
        a.options.use_local_file = true;
        write_site(&a, &config, &mut log).unwrap();
        assert!(site.join("img/a.png").is_file());
        std::fs::write(source.join("index.html"), "<p>index</p>").unwrap();
        std::fs::remove_file(source.join("page.html")).unwrap();
        write_site(&local_app(&source), &config, &mut log).unwrap();
        assert!(site.join("index.html").is_file() && !site.join("page.html").exists(), "an update replaces the site");
        assert!(!config.join("site.new").exists());

        // A web app has no site folder.
        write_site(&app(), &config, &mut log).unwrap();
        assert!(!site.exists());

        // A folder that holds the app itself is refused.
        assert!(write_site(&local_app(&config), &config.join("nativy"), &mut log).is_err());
        assert!(lines.iter().all(|l| l.starts_with("[nativy] Pages: ")), "{lines:?}");
        for dir in [source, config] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Makes a real app from a built runtime, in a temporary folder. Run with
    /// `NATIVY_RUNTIME=<path to nativy-runtime.exe> cargo test -- --ignored`;
    /// set `NATIVY_KEEP_APP=1` to keep it for a look (it prints where).
    #[test]
    #[ignore = "needs a built runtime in NATIVY_RUNTIME"]
    fn makes_a_real_app_from_the_runtime() {
        let runtime = runtime_binary(None).expect("set NATIVY_RUNTIME to a built nativy-runtime");
        let root = std::env::temp_dir().join(format!("nativy-real-app-{}", std::process::id()));
        let places = Places { programs: root.join("Programs"), start_menu: root.join("Start Menu") };
        let icon = std::env::var_os("NATIVY_TEST_ICON").map(PathBuf::from).unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/src-tauri/icons/icon.png")
        });
        let mut a = app();
        a.identifier = format!("app.nativy.test.p{}", std::process::id());
        a.options.app_version = "2.3.4".into();
        let mut lines = Vec::new();
        let made = create(&a, &runtime, Some(&icon), &places, |l| lines.push(l)).unwrap();
        println!("made {} ({} bytes)", made.path, made.size_bytes);
        let dir = places.app_dir(&a);
        assert!(Path::new(&made.path).ends_with("Twitch.exe"));
        let settings: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("nativy/app.json")).unwrap()).unwrap();
        assert_eq!(settings["identifier"], a.identifier.as_str());
        // No custom code: no files for it.
        assert!(!dir.join("nativy/custom.js").exists());
        assert!(!dir.join("nativy/custom.css").exists());

        // A rename replaces the exe and the shortcut.
        a.name = "Twitch Live".into();
        let renamed = create(&a, &runtime, Some(&icon), &places, |l| lines.push(l)).unwrap();
        assert!(!Path::new(&made.path).exists());
        assert!(Path::new(&renamed.path).ends_with("Twitch Live.exe"));
        if cfg!(windows) {
            assert!(!places.start_menu.join("Twitch.lnk").exists());
            assert!(places.start_menu.join("Twitch Live.lnk").is_file());
        }
        if std::env::var_os("NATIVY_KEEP_APP").is_some() {
            println!("kept in {}", dir.display());
            return;
        }
        remove(&a, &places).unwrap();
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The app `scripts/e2e-runtime.mjs` checks (FEATURE_AUDIT 13.3), made
    /// as Nativy makes it. Needs `NATIVY_RUNTIME`, `NATIVY_E2E_URL` and
    /// `NATIVY_E2E_DIR`; writes `app.json` there with the exe and identifier.
    /// With `NATIVY_E2E_LOCAL` set to a folder, the app opens that folder.
    #[test]
    #[ignore = "part of scripts/e2e-runtime.mjs"]
    fn e2e_runtime_app() {
        let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
        let runtime = runtime_binary(None).expect("set NATIVY_RUNTIME to a built nativy-runtime");
        let root = PathBuf::from(var("NATIVY_E2E_DIR"));
        let places = Places { programs: root.join("Programs"), start_menu: root.join("Start Menu") };
        let mut a = app();
        a.name = "Nativy E2E".into();
        a.identifier = format!("app.nativy.e2e.p{}", std::process::id());
        a.url = std::env::var("NATIVY_E2E_URL").unwrap_or_default();
        a.options.width = 900;
        a.options.height = 640;
        if let Ok(local) = std::env::var("NATIVY_E2E_LOCAL") {
            // An app that opens a local folder.
            a.source = SourceKind::Local;
            a.url = local;
            a.custom_css = ":root { --nativy-probe: 1; }".into();
        } else {
            let page = a.url.split("/start").next().unwrap().replace("://", "://www.");
            a.custom_css = format!("@import url(\"{page}/extra.css\");\n:root {{ --nativy-probe: 1; }}");
        }
        let made = create(&a, &runtime, None, &places, |line| println!("{line}")).unwrap();
        let out = json!({ "exe": made.path, "identifier": a.identifier, "url": a.url });
        std::fs::write(root.join("app.json"), out.to_string()).unwrap();
        println!("{out}");
    }

    /// Removes what `e2e_runtime_app` made: folder, shortcut, uninstall entry.
    #[test]
    #[ignore = "part of scripts/e2e-runtime.mjs"]
    fn e2e_runtime_app_removed() {
        let root = PathBuf::from(std::env::var("NATIVY_E2E_DIR").expect("set NATIVY_E2E_DIR"));
        let made: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("app.json")).unwrap()).unwrap();
        let places = Places { programs: root.join("Programs"), start_menu: root.join("Start Menu") };
        let mut a = app();
        a.name = "Nativy E2E".into();
        a.identifier = made["identifier"].as_str().unwrap().into();
        remove(&a, &places).unwrap();
        assert!(!places.app_dir(&a).exists());
    }

    #[test]
    fn a_taken_shortcut_name_gets_a_suffix() {
        let dir = std::env::temp_dir().join(format!("nativy-shortcut-{}", std::process::id()));
        let places = Places { programs: dir.join("p"), start_menu: dir.join("s") };
        std::fs::create_dir_all(&places.start_menu).unwrap();
        let none = Record::default();
        assert_eq!(shortcut_path(&places, "Twitch", &none), places.start_menu.join("Twitch.lnk"));
        std::fs::write(places.start_menu.join("Twitch.lnk"), "someone else's").unwrap();
        assert_eq!(shortcut_path(&places, "Twitch", &none), places.start_menu.join("Twitch (Nativy).lnk"));
        let ours = Record { exe: None, shortcut: Some(places.start_menu.join("Twitch.lnk").to_string_lossy().into_owned()) };
        assert_eq!(shortcut_path(&places, "Twitch", &ours), places.start_menu.join("Twitch.lnk"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
