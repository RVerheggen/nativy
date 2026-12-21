//! Making an app from Nativy's runtime instead of compiling it with pake-cli
//! (REWRITE_PLAN.md, phase 1): copy the runtime, give the copy the app's
//! name, icon and version, and write the app's settings next to it in
//! `nativy/app.json`, which the runtime reads at launch. Seconds become
//! milliseconds, and no Node, Rust or build tools are needed.
//!
//! Windows, macOS and Linux each have their own layout (`Places`). Before
//! 0.3.0 apps could still be compiled with pake-cli; such an app is made
//! from the runtime the next time it is made, keeping its sign-ins.
//! An app that opens local files gets a copy of them in `nativy/site`, which
//! the runtime serves (upstream's `local_site.rs`).

use crate::models::{AppEntry, Artifact, SourceKind};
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

/// Where apps and their menu entries go, per user: no administrator rights
/// (REWRITE_PLAN.md section 5).
pub struct Places {
    /// `windows`, `macos` or `linux`: which layout below.
    pub os: &'static str,
    /// Windows: `%LOCALAPPDATA%\Programs\Nativy Apps`, one folder per app.
    /// macOS: `~/Applications`, one `.app` per app. Linux:
    /// `~/.local/share/nativy/apps`, one folder per app.
    pub programs: PathBuf,
    /// Windows: the Start menu's `Programs` folder. Linux:
    /// `~/.local/share/applications`. macOS: not used.
    pub start_menu: PathBuf,
    /// Linux: `~/.local/share/icons`, for the menu's icon.
    pub icons: PathBuf,
    /// macOS: Nativy's signing folder (`macsign`). None signs ad hoc.
    pub signing: Option<PathBuf>,
    /// Nativy's shared cache of filter lists (`filterlists`). None leaves
    /// blocking apps with the lists built into the runtime.
    pub filters: Option<PathBuf>,
    /// Where an app's login item is, named by its identifier: macOS
    /// `~/Library/LaunchAgents`, Linux `~/.config/autostart`. Windows keeps
    /// it as a value of the user's Run key instead.
    pub login_items: PathBuf,
}

impl Places {
    pub fn new(local_data: &Path, roaming_data: &Path) -> Places {
        Places {
            os: "windows",
            programs: local_data.join("Programs").join("Nativy Apps"),
            start_menu: roaming_data.join("Microsoft").join("Windows").join("Start Menu").join("Programs"),
            icons: PathBuf::new(),
            signing: None,
            filters: None,
            login_items: PathBuf::new(),
        }
    }

    pub fn macos(home: &Path, signing: Option<PathBuf>) -> Places {
        Places {
            os: "macos",
            programs: home.join("Applications"),
            start_menu: PathBuf::new(),
            icons: PathBuf::new(),
            signing,
            filters: None,
            login_items: home.join("Library").join("LaunchAgents"),
        }
    }

    /// `data_home` is `$XDG_DATA_HOME`, usually `~/.local/share`, and
    /// `config_home` `$XDG_CONFIG_HOME`, usually `~/.config`.
    pub fn linux(data_home: &Path, config_home: &Path) -> Places {
        Places {
            os: "linux",
            programs: data_home.join("nativy").join("apps"),
            start_menu: data_home.join("applications"),
            icons: data_home.join("icons"),
            signing: None,
            filters: None,
            login_items: config_home.join("autostart"),
        }
    }

    /// Removes the app's login item, which the app itself writes when it
    /// starts with Open at sign-in on. Nothing there is fine.
    pub fn remove_login_item(&self, identifier: &str) {
        match self.os {
            "macos" => drop(std::fs::remove_file(self.login_items.join(format!("{identifier}.plist")))),
            "linux" => drop(std::fs::remove_file(self.login_items.join(format!("{identifier}.desktop")))),
            _ => {
                #[cfg(windows)]
                if self.login_items.as_os_str().is_empty() {
                    crate::winbrand::remove_login_item(identifier);
                }
            }
        }
    }

    /// Every folder under `root`, for tests and the e2e check.
    #[cfg(test)]
    pub fn in_folder(os: &'static str, root: &Path) -> Places {
        Places {
            os,
            programs: root.join("Programs"),
            start_menu: root.join("Start Menu"),
            icons: root.join("icons"),
            signing: None,
            filters: None,
            login_items: root.join("login items"),
        }
    }

    /// Where the app is installed: its folder, or its bundle on macOS.
    pub fn app_dir(&self, app: &AppEntry) -> PathBuf {
        match self.os {
            "macos" => find_bundle(&self.programs, &app.identifier)
                .unwrap_or_else(|| self.programs.join(format!("{}.app", exe_stem(&app.name)))),
            _ => self.programs.join(&app.identifier),
        }
    }
}

/// The runtime's version: its package version and a hash of its source
/// (`build.rs`), written into each app's settings and its build record.
/// Nativy offers **Update apps** for apps made from another.
pub const RUNTIME_VERSION: &str = env!("NATIVY_RUNTIME_VERSION");

/// The app's settings for the runtime: what pake-cli would compile into
/// `pake.json` (its `buildWindowConfigOverrides` and `injectCustomCode`),
/// as an override of the runtime's defaults, for `os`.
pub fn app_json(app: &AppEntry, tray_icon: Option<&str>, os: &str) -> Value {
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
    // Each platform has its own way to drop the title bar.
    put("hide_title_bar", json!(os == "macos" && o.hide_title_bar));
    put("hide_window_decorations", json!(os != "macos" && o.hide_window_decorations));
    // macOS extras of the runtime; the hidden title bar wins over the colour.
    put("transparent_title_bar", json!(os == "macos" && o.title_bar_follows_page && !o.hide_title_bar));
    put("navigation_buttons", json!(os == "macos" && o.navigation_buttons));
    put("hide_dock_icon", json!(os == "macos" && o.hide_dock_icon && o.show_system_tray));
    put("always_on_top", json!(o.always_on_top));
    put("dark_mode", json!(o.dark_mode));
    put("activation_shortcut", json!(o.activation_shortcut.trim()));
    put("disabled_web_shortcuts", json!(o.disabled_web_shortcuts));
    // pake-cli's default: on for macOS, off elsewhere.
    put("hide_on_close", json!(o.hide_on_close.unwrap_or(os == "macos")));
    put("incognito", json!(o.incognito));
    put("restore_last_url", json!(o.restore_last_url));
    put("password_autosave", json!(os == "windows" && o.password_autosave));
    let title = o.title.trim();
    put("title", if title.is_empty() { Value::Null } else { json!(title) });
    // WebView2 starts with SharedArrayBuffer on, without the COOP/COEP
    // headers pake-cli set at compile time. WebKit has no such switch.
    put("enable_wasm", json!(os == "windows" && o.wasm));
    put("devtools", json!(o.devtools));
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
        config.insert("user_agent".into(), json!({ os: user_agent }));
    }
    config.insert("system_tray".into(), json!({ os: o.show_system_tray }));
    if os == "macos" {
        config.insert("basic_auth".into(), json!(o.basic_auth));
    }
    if let (true, Some(tray)) = (o.show_system_tray, tray_icon) {
        config.insert("system_tray_path".into(), json!(tray));
    }
    config.insert("proxy_url".into(), json!(o.proxy_url.trim()));
    config.insert("download_dir".into(), json!(o.download_dir.trim()));
    config.insert("multi_instance".into(), json!(o.multi_instance));
    config.insert("multi_window".into(), json!(o.multi_window));
    // The app keeps its own login item in step when it starts (the runtime's
    // autostart.rs); Nativy removes it when the option is off or the app goes.
    config.insert("launch_at_login".into(), json!(o.launch_at_login));
    let groups = blocking_groups(o);
    if !groups.is_empty() {
        config.insert("content_blocking".into(), json!(groups));
        config.insert("content_blocking_allow".into(), json!(allow_list(&o.blocking_allow)));
    }

    let version = o.app_version.trim();
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "identifier": app.identifier,
        "name": app.name,
        "version": if version.is_empty() { Value::Null } else { json!(version) },
        "runtimeVersion": RUNTIME_VERSION,
        "config": Value::Object(config),
    })
}

/// The filter-list groups the app blocks with, as the runtime names them.
pub fn blocking_groups(o: &crate::models::AppOptions) -> Vec<&'static str> {
    [(o.block_ads, "ads"), (o.block_trackers, "trackers"), (o.block_cookie_notices, "cookies"), (o.block_china, "china")]
        .into_iter()
        .filter_map(|(on, group)| on.then_some(group))
        .collect()
}

/// The Allow list's sites: one per line, or separated by commas or spaces.
/// The runtime takes each one's host and skips what is not a site.
fn allow_list(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).filter(|s| !s.is_empty()).map(str::to_string).collect()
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
    app.output_dir.as_ref().is_some_and(|dir| config_dir_of(Path::new(dir)).join("app.json").is_file())
}

/// The `nativy` folder of an installed app: in `Contents/Resources` of a
/// macOS bundle, else in the app's folder.
pub fn config_dir_of(installed: &Path) -> PathBuf {
    if installed.extension().is_some_and(|ext| ext == "app") {
        installed.join("Contents").join("Resources").join("nativy")
    } else {
        installed.join("nativy")
    }
}

/// Where the runtime writes `last-error.txt` and `last-warnings.txt`: next to
/// `app.json`, except in a macOS bundle, which is signed. There they go to
/// the app's data folder (the runtime's `util::report_dir`).
fn report_dir_of(installed: &Path, identifier: &str) -> PathBuf {
    match std::env::var_os("HOME") {
        Some(home) if installed.extension().is_some_and(|ext| ext == "app") => {
            Path::new(&home).join("Library").join("Application Support").join(identifier).join("nativy")
        }
        _ => config_dir_of(installed),
    }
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
    let dir = report_dir_of(Path::new(app.output_dir.as_deref().unwrap_or_default()), &app.identifier);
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

/// Make or update `app` from `runtime` in the layout of `places.os`
/// (REWRITE_PLAN.md section 5): on Windows one folder per app with a Start
/// menu shortcut and an uninstall entry; on macOS a signed `.app` in
/// `~/Applications`; on Linux one folder per app with a menu entry. `icon`
/// is the image the app shows, in any format Nativy accepts (`appicons`).
/// `log` receives a line for each step worth knowing.
pub fn create(
    app: &AppEntry,
    moved_to: Option<&str>,
    runtime: &Path,
    icon: Option<&Path>,
    places: &Places,
    mut log: impl FnMut(String),
) -> Result<Artifact, String> {
    let square = match icon.map(crate::appicons::load) {
        Some(Ok(square)) => Some(square),
        Some(Err(e)) => {
            log(format!("[nativy] Icon: {e}; the app keeps Nativy's icon."));
            None
        }
        None => None,
    };
    let made = match places.os {
        "windows" => create_windows(app, moved_to, runtime, icon, square.as_ref(), places, &mut log),
        "macos" => create_macos(app, moved_to, runtime, square.as_ref(), places, &mut log),
        _ => create_linux(app, moved_to, runtime, square.as_ref(), places, &mut log),
    }?;
    // Open at sign-in: the item names the new path, also of a renamed app.
    let executable = match places.os {
        "macos" => Path::new(&made.path).join("Contents").join("MacOS").join(exe_stem(&app.name)),
        _ => PathBuf::from(&made.path),
    };
    let enabled = app.options.launch_at_login;
    match crate::loginitem::sync(places, &app.identifier, &app.name, &executable, enabled) {
        Ok(()) if enabled => log("[nativy] At sign-in: the app opens when you sign in.".into()),
        Ok(()) => {}
        Err(e) => log(format!("[nativy] At sign-in: could not add the app ({e}); it adds itself when it next starts.")),
    }
    Ok(made)
}

/// What every platform puts in the app's `nativy` folder: its settings, page
/// code, icons and, for a local app, its pages. The folder above it receives
/// the runtime's licence and notice (GPL-3.0: they go with every copy).
fn write_config(
    app: &AppEntry,
    moved_to: Option<&str>,
    places: &Places,
    config_dir: &Path,
    square: Option<&crate::appicons::Square>,
    runtime: &Path,
    log: &mut impl FnMut(String),
) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| format!("cannot create {}: {e}", config_dir.display()))?;
    // The tray icon, and the window icon where the window shows it (Linux).
    let mut tray = None;
    for (file, size) in [("tray.png", 256), ("icon.png", 256)] {
        let path = config_dir.join(file);
        match square.map(|s| s.png(size)) {
            Some(Ok(png)) => {
                crate::util::atomic_write(&path, &png).map_err(|e| e.to_string())?;
                if file == "tray.png" {
                    tray = Some(file);
                }
            }
            Some(Err(e)) => log(format!("[nativy] Icon: {e}")),
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    write_site(app, config_dir, log)?;
    // Extensions, where the webview runs them: the runtime loads this folder.
    let extensions: &[String] = if places.os == "linux" { &[] } else { &app.options.extensions };
    let added = crate::extensions::install(extensions, config_dir, log)?;
    if !added.is_empty() {
        log(format!("[nativy] Extensions: {}", added.join(", ")));
    }
    let mut settings = app_json(app, tray, places.os);
    // Its address moved for good to another site (`siteicon::Landing`).
    if let (SourceKind::Web, Some(moved_to)) = (app.source, moved_to) {
        settings["config"]["windows"][0]["moved_to"] = json!(moved_to);
    }
    // Blocking reads the lists from Nativy's cache, kept fresh for every app.
    if let (false, Some(filters)) = (blocking_groups(&app.options).is_empty(), &places.filters) {
        settings["config"]["content_blocking_lists"] = json!(filters);
        crate::filterlists::refresh_soon(filters.clone());
    }
    let settings = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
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
    if let (Some(from), Some(licence_dir)) = (runtime.parent(), config_dir.parent()) {
        for file in ["LICENSE.txt", "NOTICE.md"] {
            if from.join(file).is_file() {
                let _ = std::fs::copy(from.join(file), licence_dir.join(file));
            }
        }
    }
    Ok(())
}

fn create_windows(
    app: &AppEntry,
    moved_to: Option<&str>,
    runtime: &Path,
    icon: Option<&Path>,
    square: Option<&crate::appicons::Square>,
    places: &Places,
    log: &mut impl FnMut(String),
) -> Result<Artifact, String> {
    let dir = places.app_dir(app);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let record = read_record(&dir);
    let stem = exe_stem(&app.name);
    let exe = dir.join(format!("{stem}.exe"));

    // Brand a copy first, so a failure leaves the installed app as it was.
    let staged = dir.join(format!("{stem}.exe.new"));
    std::fs::copy(runtime, &staged).map_err(|e| format!("cannot copy the runtime: {e}"))?;
    // The exe's icons: an ICO as it is, a PNG at the sizes Windows asks for.
    let icons = match (icon, square) {
        (Some(path), Some(_)) => crate::winbrand::icon_set(path).ok(),
        _ => None,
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
    #[cfg(not(windows))]
    let _ = icons;

    // The app cannot be replaced while it runs, under its old name or new.
    let old_exe = record.exe.as_ref().map(|n| dir.join(n)).filter(|p| *p != exe);
    for path in std::iter::once(&exe).chain(old_exe.as_ref()) {
        if let Err(e) = remove_unless_running(path, &app.name) {
            let _ = std::fs::remove_file(&staged);
            return Err(e);
        }
    }
    std::fs::rename(&staged, &exe).map_err(|e| format!("cannot install {}: {e}", exe.display()))?;
    write_config(app, moved_to, places, &dir.join("nativy"), square, runtime, log)?;

    let size_bytes = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    let shortcut = shortcut_path(places, &stem, &record);
    #[cfg(windows)]
    {
        if let Some(old) = record.shortcut.as_ref().map(PathBuf::from).filter(|old| *old != shortcut) {
            crate::winbrand::remove_shortcut(&old);
        }
        crate::winbrand::create_shortcut(&shortcut, &exe, &app.identifier, &app.name)?;
        crate::winbrand::refresh_icons(&[&exe, &shortcut]);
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

/// The `.app` in `programs` whose `nativy/app.json` names `identifier`.
fn find_bundle(programs: &Path, identifier: &str) -> Option<PathBuf> {
    std::fs::read_dir(programs).ok()?.filter_map(Result::ok).map(|entry| entry.path()).find(|path| {
        path.extension().is_some_and(|ext| ext == "app")
            && std::fs::read_to_string(config_dir_of(path).join("app.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_some_and(|value| value["identifier"] == identifier)
    })
}

/// `<name>.app`, unless another app already has that name: then
/// `<name> (Nativy).app`, as Windows does for shortcuts.
fn bundle_path(places: &Places, stem: &str, ours: Option<&Path>) -> PathBuf {
    let plain = places.programs.join(format!("{stem}.app"));
    if ours == Some(plain.as_path()) || !plain.exists() {
        plain
    } else {
        places.programs.join(format!("{stem} (Nativy).app"))
    }
}

/// Make a fixed copy of the runtime executable.
fn copy_executable(runtime: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(runtime, to).map_err(|e| format!("cannot copy the runtime: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn create_macos(
    app: &AppEntry,
    moved_to: Option<&str>,
    runtime: &Path,
    square: Option<&crate::appicons::Square>,
    places: &Places,
    log: &mut impl FnMut(String),
) -> Result<Artifact, String> {
    std::fs::create_dir_all(&places.programs).map_err(|e| format!("cannot create {}: {e}", places.programs.display()))?;
    let stem = exe_stem(&app.name);
    let existing = find_bundle(&places.programs, &app.identifier);
    let bundle = bundle_path(places, &stem, existing.as_deref());

    // Build the whole bundle aside and sign it, so a failure leaves the
    // installed app as it was. The folder has no .app name, so Launch
    // Services does not list it.
    let staging = places.programs.join(format!(".nativy-{}", app.identifier));
    let _ = std::fs::remove_dir_all(&staging);
    let staged = staging.join(format!("{stem}.app"));
    let built = (|| {
        let contents = staged.join("Contents");
        let resources = contents.join("Resources");
        std::fs::create_dir_all(contents.join("MacOS")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&resources).map_err(|e| e.to_string())?;
        copy_executable(runtime, &contents.join("MacOS").join(&stem))?;
        let icon = match square.map(|s| s.icns()) {
            Some(Ok(icns)) => {
                std::fs::write(resources.join("AppIcon.icns"), icns).map_err(|e| e.to_string())?;
                true
            }
            Some(Err(e)) => {
                log(format!("[nativy] Icon: {e}; the app keeps Nativy's icon."));
                false
            }
            None => false,
        };
        std::fs::write(contents.join("Info.plist"), crate::macapp::info_plist(app, &stem, icon)).map_err(|e| e.to_string())?;
        std::fs::write(contents.join("PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
        write_config(app, moved_to, places, &resources.join("nativy"), square, runtime, log)?;
        let entitlements = staging.join("entitlements.plist");
        std::fs::write(&entitlements, crate::macapp::entitlements(app)).map_err(|e| e.to_string())?;
        crate::macapp::sign(&staged, &entitlements, places.signing.as_deref(), log)
    })();
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }

    // Replace the installed bundle, unless the app is open.
    for old in existing.iter().chain(std::iter::once(&bundle)) {
        if !old.exists() {
            continue;
        }
        if is_running(&old.join("Contents").join("MacOS")) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(format!("{} is open. Close it, then try again.", app.name));
        }
        crate::macapp::unregister(old);
        std::fs::remove_dir_all(old).map_err(|e| format!("cannot replace {}: {e}", old.display()))?;
    }
    std::fs::rename(&staged, &bundle).map_err(|e| format!("cannot install {}: {e}", bundle.display()))?;
    let _ = std::fs::remove_dir_all(&staging);
    crate::macapp::register(&bundle);
    log(format!("[nativy] Installed: {}", bundle.display()));
    let size_bytes = std::fs::metadata(bundle.join("Contents").join("MacOS").join(&stem)).map(|m| m.len()).unwrap_or(0);
    Ok(Artifact { path: bundle.to_string_lossy().into_owned(), size_bytes, format: "app".into() })
}

/// Linux: the menu icon's sizes, in `hicolor`.
const LINUX_ICON_SIZES: [u32; 6] = [32, 48, 64, 128, 256, 512];

fn create_linux(
    app: &AppEntry,
    moved_to: Option<&str>,
    runtime: &Path,
    square: Option<&crate::appicons::Square>,
    places: &Places,
    log: &mut impl FnMut(String),
) -> Result<Artifact, String> {
    let dir = places.app_dir(app);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    // Named after the identifier: GTK takes the window's class from the
    // program's name, and the menu entry matches it (StartupWMClass).
    let exe = dir.join(&app.identifier);
    let staged = dir.join(format!("{}.new", app.identifier));
    copy_executable(runtime, &staged)?;
    if is_running(&exe) {
        let _ = std::fs::remove_file(&staged);
        return Err(format!("{} is open. Close it, then try again.", app.name));
    }
    std::fs::rename(&staged, &exe).map_err(|e| format!("cannot install {}: {e}", exe.display()))?;
    write_config(app, moved_to, places, &dir.join("nativy"), square, runtime, log)?;

    // The menu entry and its icon.
    for size in LINUX_ICON_SIZES {
        let path = linux_icon(places, size, &app.identifier);
        match square.map(|s| s.png(size)) {
            Some(Ok(png)) => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                crate::util::atomic_write(&path, &png).map_err(|e| e.to_string())?;
            }
            _ => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    let entry = linux_entry(places, &app.identifier);
    std::fs::create_dir_all(&places.start_menu).map_err(|e| e.to_string())?;
    let text = crate::linuxapp::desktop_entry(app, &exe, square.is_some());
    crate::util::atomic_write(&entry, text.as_bytes()).map_err(|e| e.to_string())?;
    crate::linuxapp::refresh_menu(&places.start_menu);
    log(format!("[nativy] Menu entry: {}", entry.display()));
    let size_bytes = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    Ok(Artifact { path: exe.to_string_lossy().into_owned(), size_bytes, format: "binary".into() })
}

fn linux_icon(places: &Places, size: u32, identifier: &str) -> PathBuf {
    places.icons.join("hicolor").join(format!("{size}x{size}")).join("apps").join(format!("{identifier}.png"))
}

fn linux_entry(places: &Places, identifier: &str) -> PathBuf {
    places.start_menu.join(format!("{identifier}.desktop"))
}

/// Whether a process runs a program from `path`: the program itself, or on
/// macOS any program in a bundle's `Contents/MacOS` folder.
fn is_running(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("pgrep")
            .arg("-f")
            .arg(regex_literal(&format!("{}/", path.display())))
            .output()
            .is_ok_and(|out| out.status.success())
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(target) = std::fs::canonicalize(path) else {
            return false;
        };
        std::fs::read_dir("/proc").into_iter().flatten().filter_map(Result::ok).any(|entry| {
            std::fs::read_link(entry.path().join("exe")).is_ok_and(|exe| exe == target)
        })
    }
    #[cfg(windows)]
    {
        // Windows refuses to remove a running exe; `remove_unless_running`
        // uses that instead.
        let _ = path;
        false
    }
}

/// `text` as a pattern that matches only itself (for `pgrep -f`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn regex_literal(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if ".^$*+?()[]{}|\\".contains(c) {
            out.push('\\');
        }
        out.push(c);
        out
    })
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

/// Remove an app made from the runtime: its folder or bundle, and its
/// shortcut, menu entry or uninstall entry. Its data (sign-ins, settings)
/// stays, as Settings > Apps leaves it; "Reset app data" removes that.
/// Nothing to do for an app built with pake-cli.
pub fn remove(app: &AppEntry, places: &Places) -> Result<(), String> {
    let running = || Err(format!("{} is open. Close it, then try again.", app.name));
    let removed = remove_installed(app, places, running);
    if removed.is_ok() {
        places.remove_login_item(&app.identifier);
    }
    removed
}

fn remove_installed(app: &AppEntry, places: &Places, running: impl Fn() -> Result<(), String>) -> Result<(), String> {
    match places.os {
        "macos" => {
            let Some(bundle) = find_bundle(&places.programs, &app.identifier) else {
                return Ok(());
            };
            if is_running(&bundle.join("Contents").join("MacOS")) {
                return running();
            }
            crate::macapp::unregister(&bundle);
            std::fs::remove_dir_all(&bundle).map_err(|e| format!("cannot remove {}: {e}", bundle.display()))
        }
        "linux" => {
            let dir = places.app_dir(app);
            if is_running(&dir.join(&app.identifier)) {
                return running();
            }
            match std::fs::remove_dir_all(&dir) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("cannot remove {}: {e}", dir.display()));
                }
                _ => {}
            }
            let _ = std::fs::remove_file(linux_entry(places, &app.identifier));
            for size in LINUX_ICON_SIZES {
                let _ = std::fs::remove_file(linux_icon(places, size, &app.identifier));
            }
            crate::linuxapp::refresh_menu(&places.start_menu);
            Ok(())
        }
        _ => {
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
    }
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
        let value = app_json(&app(), None, "windows");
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
            "ignore_certificate_errors", "new_window", "transparent_title_bar", "navigation_buttons", "hide_dock_icon", "devtools",
        ];
        for key in w.keys() {
            assert!(known.contains(&key.as_str()), "{key}");
        }
        assert!(value["config"].get("user_agent").is_none());
        assert_eq!(value["config"]["system_tray"]["windows"], false);
        assert!(value["config"].get("system_tray_path").is_none());
        assert!(value["config"].get("content_blocking").is_none());
    }

    #[test]
    fn blocking_names_its_groups_allowed_sites_and_the_shared_lists() {
        let mut a = app();
        a.options.block_ads = true;
        a.options.block_cookie_notices = true;
        a.options.blocking_allow = "shop.example, https://bank.example/login\n  news.example;".into();
        let config = &app_json(&a, None, "linux")["config"];
        assert_eq!(config["content_blocking"], json!(["ads", "cookies"]));
        assert_eq!(config["content_blocking_allow"], json!(["shop.example", "https://bank.example/login", "news.example"]));

        // Made, the app reads the lists from Nativy's cache.
        let root = temp("blocking");
        let (runtime, icon) = fake_runtime(&root);
        let places = Places { filters: Some(root.join("filters")), ..Places::in_folder("linux", &root) };
        // Already checked today: making the app asks no publisher.
        std::fs::create_dir_all(root.join("filters")).unwrap();
        for (group, _) in crate::filterlists::LISTS {
            std::fs::write(root.join("filters").join(format!("{group}.txt.gz")), b"").unwrap();
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        std::fs::write(root.join("filters/state.json"), format!("{{\"checked\":{now},\"lists\":{{}}}}")).unwrap();
        create(&a, None, &runtime, Some(&icon), &places, |_| {}).unwrap();
        let written: Value = serde_json::from_str(&std::fs::read_to_string(places.app_dir(&a).join("nativy/app.json")).unwrap()).unwrap();
        assert_eq!(PathBuf::from(written["config"]["content_blocking_lists"].as_str().unwrap()), root.join("filters"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_address_that_moved_for_good_writes_its_new_site() {
        let root = temp("moved-to");
        let (runtime, icon) = fake_runtime(&root);
        let places = Places::in_folder("linux", &root);
        let a = app();
        let written = |moved: Option<&str>| -> Value {
            create(&a, moved, &runtime, Some(&icon), &places, |_| {}).unwrap();
            serde_json::from_str(&std::fs::read_to_string(places.app_dir(&a).join("nativy/app.json")).unwrap()).unwrap()
        };
        let window = written(Some("https://portal.example.net/?t=1"))["config"]["windows"][0].clone();
        assert_eq!(window["moved_to"], "https://portal.example.net/?t=1");
        // The app still opens its own address.
        assert_eq!(window["url"], "https://twitch.tv/");
        // Made again after the site stopped redirecting: gone.
        assert!(written(None)["config"]["windows"][0].get("moved_to").is_none());
        let _ = std::fs::remove_dir_all(&root);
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
        let value = app_json(&a, Some("tray.png"), "windows");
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
        assert_eq!(window(&app_json(&a, None, "windows"))["internal_url_regex"], "^https://only/");
    }

    /// The macOS extras reach only macOS; the hidden title bar wins over
    /// the page's colour, and the Dock icon goes only with the menu bar icon.
    #[test]
    fn the_macos_extras_follow_their_limits() {
        let mut a = app();
        a.options.title_bar_follows_page = true;
        a.options.navigation_buttons = true;
        a.options.hide_dock_icon = true;
        let mac = |a: &AppEntry| window(&app_json(a, None, "macos")).clone();
        let w = mac(&a);
        assert_eq!((w["transparent_title_bar"].clone(), w["navigation_buttons"].clone(), w["hide_dock_icon"].clone()), (json!(true), json!(true), json!(false)));
        a.options.show_system_tray = true;
        a.options.hide_title_bar = true;
        let w = mac(&a);
        assert_eq!((w["transparent_title_bar"].clone(), w["hide_dock_icon"].clone()), (json!(false), json!(true)));
        let w = window(&app_json(&a, None, "windows")).clone();
        for key in ["transparent_title_bar", "navigation_buttons", "hide_dock_icon"] {
            assert_eq!(w[key], false, "{key}");
        }
        // Every one is a field the runtime's config reads.
        let config = include_str!("../../runtime/src-tauri/src/app/config.rs");
        for key in ["transparent_title_bar", "navigation_buttons", "hide_dock_icon", "launch_at_login"] {
            assert!(config.contains(&format!("pub {key}: bool")), "{key}");
        }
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

    /// A stand-in runtime with a licence next to it, and a PNG icon.
    fn fake_runtime(root: &Path) -> (PathBuf, PathBuf) {
        let dir = root.join("runtime");
        std::fs::create_dir_all(&dir).unwrap();
        // codesign takes only a real program as a bundle's executable.
        if cfg!(target_os = "macos") {
            std::fs::copy("/usr/bin/true", dir.join("nativy-runtime")).unwrap();
        } else {
            std::fs::write(dir.join("nativy-runtime"), b"runtime").unwrap();
        }
        std::fs::write(dir.join("LICENSE.txt"), b"GPL").unwrap();
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 64, 64);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[90; 64 * 64 * 4]).unwrap();
        writer.finish().unwrap();
        std::fs::write(root.join("icon.png"), png).unwrap();
        (dir.join("nativy-runtime"), root.join("icon.png"))
    }

    #[test]
    fn linux_layout_installs_a_menu_entry_and_removes_it() {
        let root = temp("layout-linux");
        let (runtime, icon) = fake_runtime(&root);
        let places = Places::in_folder("linux", &root);
        let mut a = app();
        let made = create(&a, None, &runtime, Some(&icon), &places, |_| {}).unwrap();
        let dir = places.app_dir(&a);
        assert_eq!(PathBuf::from(&made.path), dir.join(&a.identifier));
        assert_eq!(made.format, "binary");
        for file in ["nativy/app.json", "nativy/icon.png", "nativy/tray.png", "LICENSE.txt"] {
            assert!(dir.join(file).is_file(), "{file}");
        }
        let entry = places.start_menu.join(format!("{}.desktop", a.identifier));
        assert!(std::fs::read_to_string(&entry).unwrap().contains(&format!("StartupWMClass={}", a.identifier)));
        assert!(linux_icon(&places, 256, &a.identifier).is_file());
        let settings: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("nativy/app.json")).unwrap()).unwrap();
        assert_eq!(settings["config"]["system_tray"]["linux"], a.options.show_system_tray);

        a.output_dir = Some(dir.to_string_lossy().into_owned());
        assert!(is_made_from_runtime(&a));
        remove(&a, &places).unwrap();
        assert!(!dir.exists() && !entry.exists() && !linux_icon(&places, 256, &a.identifier).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn macos_layout_makes_a_bundle_that_follows_renames() {
        let root = temp("layout-macos");
        let (runtime, icon) = fake_runtime(&root);
        let places = Places::in_folder("macos", &root);
        // Another program already has the plain name.
        std::fs::create_dir_all(places.programs.join("Twitch.app")).unwrap();
        let mut a = app();
        let made = create(&a, None, &runtime, Some(&icon), &places, |_| {}).unwrap();
        let bundle = places.programs.join("Twitch (Nativy).app");
        assert_eq!(PathBuf::from(&made.path), bundle);
        assert_eq!(made.format, "app");
        assert_eq!(places.app_dir(&a), bundle);
        let contents = bundle.join("Contents");
        for file in ["MacOS/Twitch", "Info.plist", "PkgInfo", "Resources/AppIcon.icns", "Resources/nativy/app.json", "Resources/LICENSE.txt"] {
            assert!(contents.join(file).is_file(), "{file}");
        }
        assert!(std::fs::read_to_string(contents.join("Info.plist")).unwrap().contains("<string>Twitch</string>"));
        assert!(!places.programs.join(format!(".nativy-{}", a.identifier)).exists(), "the staging folder goes");

        // A rename moves the bundle; the other program's stays.
        a.name = "Twitch TV".into();
        create(&a, None, &runtime, Some(&icon), &places, |_| {}).unwrap();
        assert!(!bundle.exists());
        let renamed = places.programs.join("Twitch TV.app");
        assert!(renamed.join("Contents/MacOS/Twitch TV").is_file());
        assert!(places.programs.join("Twitch.app").is_dir());

        a.output_dir = Some(renamed.to_string_lossy().into_owned());
        assert!(is_made_from_runtime(&a));
        remove(&a, &places).unwrap();
        assert!(!renamed.exists() && places.programs.join("Twitch.app").is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_runtime_version_is_its_package_and_a_hash_of_its_source() {
        let (version, hash) = RUNTIME_VERSION.split_once('+').expect(RUNTIME_VERSION);
        let manifest = include_str!("../../runtime/src-tauri/Cargo.toml");
        assert!(manifest.contains(&format!("\nversion = \"{version}\"")), "{RUNTIME_VERSION}");
        assert!(hash.len() == 8 && hash.chars().all(|c| c.is_ascii_hexdigit()), "{RUNTIME_VERSION}");
        assert_eq!(app_json(&app(), None, "windows")["runtimeVersion"], RUNTIME_VERSION);
    }

    #[test]
    fn webassembly_and_developer_tools_reach_the_runtime() {
        let mut a = app();
        let window = |a: &AppEntry, os| app_json(a, None, os)["config"]["windows"][0].clone();
        assert_eq!(window(&a, "windows")["enable_wasm"], false);
        assert_eq!(window(&a, "windows")["devtools"], false);
        a.options.wasm = true;
        a.options.devtools = true;
        assert_eq!(window(&a, "windows")["enable_wasm"], true);
        // WebKit has no switch for it.
        assert_eq!(window(&a, "macos")["enable_wasm"], false);
        assert_eq!(window(&a, "macos")["devtools"], true);
        // Apps saved before 0.3.0 had pake-cli's debug build instead.
        let old: crate::models::AppOptions = serde_json::from_str(r#"{"debug": true}"#).unwrap();
        assert!(old.devtools);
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
        let folder = app_json(&local_app(&dir), None, "windows");
        assert_eq!(window(&folder)["url"], "index.html");
        assert_eq!(window(&folder)["url_type"], "local");
        let file = app_json(&local_app(&dir.join("chart #1.html")), None, "windows");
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
        let places = Places::in_folder(std::env::consts::OS, &root);
        let icon = std::env::var_os("NATIVY_TEST_ICON").map(PathBuf::from).unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/src-tauri/icons/icon.png")
        });
        let mut a = app();
        a.identifier = format!("app.nativy.test.p{}", std::process::id());
        a.options.app_version = "2.3.4".into();
        let mut lines = Vec::new();
        let os = std::env::consts::OS;
        // The exe on Windows, the bundle on macOS, the program on Linux.
        let file = |name: &str, id: &str| match os {
            "windows" => format!("{name}.exe"),
            "macos" => format!("{name}.app"),
            _ => id.to_string(),
        };
        let made = create(&a, None, &runtime, Some(&icon), &places, |l| lines.push(l)).unwrap();
        println!("made {} ({} bytes)", made.path, made.size_bytes);
        let dir = places.app_dir(&a);
        assert!(Path::new(&made.path).ends_with(file("Twitch", &a.identifier)), "{}", made.path);
        let config = config_dir_of(&dir);
        let settings: Value = serde_json::from_str(&std::fs::read_to_string(config.join("app.json")).unwrap()).unwrap();
        assert_eq!(settings["identifier"], a.identifier.as_str());
        // No custom code: no files for it.
        assert!(!config.join("custom.js").exists());
        assert!(!config.join("custom.css").exists());
        if os == "macos" {
            let verify = std::process::Command::new("codesign").args(["--verify", "--strict", "--verbose=2"]).arg(&dir).output().unwrap();
            assert!(verify.status.success(), "{}\n{lines:?}", String::from_utf8_lossy(&verify.stderr));
        }

        // A rename replaces the exe or bundle and the shortcut.
        a.name = "Twitch Live".into();
        let renamed = create(&a, None, &runtime, Some(&icon), &places, |l| lines.push(l)).unwrap();
        assert!(Path::new(&renamed.path).ends_with(file("Twitch Live", &a.identifier)), "{}", renamed.path);
        if os != "linux" {
            assert!(!Path::new(&made.path).exists());
        }
        if cfg!(windows) {
            assert!(!places.start_menu.join("Twitch.lnk").exists());
            assert!(places.start_menu.join("Twitch Live.lnk").is_file());
        }
        let dir = places.app_dir(&a);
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
        let mut places = Places::in_folder(std::env::consts::OS, &root);
        let mut a = app();
        // Blocking ads with the lists in this cache (NATIVY_E2E_FILTERS).
        if let Ok(filters) = std::env::var("NATIVY_E2E_FILTERS") {
            places.filters = Some(PathBuf::from(filters));
            a.options.block_ads = true;
        }
        a.name = "Nativy E2E".into();
        a.identifier = format!("app.nativy.e2e.p{}", std::process::id());
        a.url = std::env::var("NATIVY_E2E_URL").unwrap_or_default();
        // An unpacked extension to carry (NATIVY_E2E_EXTENSION).
        if let Ok(extension) = std::env::var("NATIVY_E2E_EXTENSION") {
            a.options.extensions = vec![extension];
        }
        // WebAssembly threads (NATIVY_E2E_WASM=1).
        a.options.wasm = std::env::var("NATIVY_E2E_WASM").is_ok_and(|v| v == "1");
        a.options.width = 900;
        a.options.height = 640;
        if let Ok(local) = std::env::var("NATIVY_E2E_LOCAL") {
            // An app that opens a local folder.
            a.source = SourceKind::Local;
            a.url = local;
            a.custom_css = ":root { --nativy-probe: 1; }".into();
        } else {
            let page = a.url.split("/start").next().unwrap().replace("://", "://www.");
            // The background is what the app remembers for its next start.
            a.custom_css = format!("@import url(\"{page}/extra.css\");\n:root {{ --nativy-probe: 1; }}\nhtml {{ background: rgb(18, 52, 86); }}");
        }
        let made = create(&a, None, &runtime, None, &places, |line| println!("{line}")).unwrap();
        let out = json!({ "exe": made.path, "identifier": a.identifier, "url": a.url });
        std::fs::write(root.join("app.json"), out.to_string()).unwrap();
        println!("{out}");
    }

    /// Two apps installed in `~/Applications` as Nativy makes them, signed
    /// with a certificate made on this Mac, for the Mac screenshots workflow
    /// (`.github/workflows/mac-screenshots.yml`): "Tasks" plain, and
    /// "Whiteboard" with the page-coloured title bar, Back and Forward buttons and
    /// developer tools. Each opens a local page that shows its own size.
    /// Needs `NATIVY_RUNTIME`; leaves the apps installed.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "part of the Mac screenshots workflow"]
    fn mac_screenshot_apps() {
        let runtime = runtime_binary(None).expect("set NATIVY_RUNTIME to a built nativy-runtime");
        let home = PathBuf::from(std::env::var("HOME").expect("HOME"));
        let work = std::env::temp_dir().join("nativy-mac-screenshots");
        let places = Places::macos(&home, Some(work.join("signing")));
        let apps = [
            ("Tasks", "#16a34a", "#ffffff", r#"<path d="M20 33l8 8 16-17"/>"#, false, 640),
            ("Whiteboard", "#0d9488", "#ccfbf1", r#"<path d="M17 40c5-9 9-13 13-7s8 3 17-9"/>"#, true, 640),
            // Short enough that the screen never shrinks it: the normal title
            // bar's own effect on the page's height.
            ("Notes", "#d97706", "#fffbeb", r#"<path d="M22 24h20M22 32h20M22 40h12"/>"#, false, 500),
        ];
        for (i, (name, fill, page, glyph, extras, height)) in apps.into_iter().enumerate() {
            let dir = work.join(name);
            std::fs::create_dir_all(dir.join("site")).unwrap();
            let icon = dir.join("icon.svg");
            std::fs::write(&icon, format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="4" y="4" width="56" height="56" rx="15" fill="{fill}"/><g fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round">{glyph}</g></svg>"##)).unwrap();
            std::fs::write(
                dir.join("site").join("index.html"),
                format!(
                    r#"<!doctype html><meta charset="utf-8"><title>{name}</title>
<style>html{{background:{page};font:28px -apple-system,sans-serif;color:#1c1917}}body{{margin:40px}}a{{color:{fill}}}</style>
<h1>{name}</h1><p id="size"></p><p><a href="second.html">Go to the second page</a> (for Back and Forward)</p>
<script>const s=()=>document.getElementById("size").textContent=`The page is ${{innerWidth}} x ${{innerHeight}} (asked for 900 x {height})`;s();addEventListener("resize",s)</script>"#
                ),
            )
            .unwrap();
            std::fs::write(dir.join("site").join("second.html"), format!(r#"<!doctype html><meta charset="utf-8"><title>{name}: second page</title><style>html{{background:{page};font:28px -apple-system,sans-serif}}body{{margin:40px}}</style><h1>Second page</h1><p>Use Back in the title bar.</p>"#)).unwrap();
            let mut a = app();
            a.name = name.into();
            a.identifier = format!("app.nativy.screenshots.{}", name.to_lowercase());
            a.id = format!("shot{i}00000000000");
            a.source = SourceKind::Local;
            a.url = dir.join("site").to_string_lossy().into_owned();
            a.options.width = 900;
            a.options.height = height;
            a.options.title_bar_follows_page = extras;
            a.options.navigation_buttons = extras;
            a.options.devtools = extras;
            // Tasks also gets the menu bar icon.
            a.options.show_system_tray = name == "Tasks";
            let made = create(&a, None, &runtime, Some(&icon), &places, |line| println!("{line}")).unwrap();
            println!("made {}", made.path);
        }
    }

    /// Removes what `e2e_runtime_app` made: folder, shortcut, uninstall entry.
    #[test]
    #[ignore = "part of scripts/e2e-runtime.mjs"]
    fn e2e_runtime_app_removed() {
        let root = PathBuf::from(std::env::var("NATIVY_E2E_DIR").expect("set NATIVY_E2E_DIR"));
        let made: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("app.json")).unwrap()).unwrap();
        let places = Places::in_folder(std::env::consts::OS, &root);
        let mut a = app();
        a.name = "Nativy E2E".into();
        a.identifier = made["identifier"].as_str().unwrap().into();
        remove(&a, &places).unwrap();
        assert!(!places.app_dir(&a).exists());
    }

    #[test]
    fn a_taken_shortcut_name_gets_a_suffix() {
        let dir = std::env::temp_dir().join(format!("nativy-shortcut-{}", std::process::id()));
        let places = Places { start_menu: dir.join("s"), ..Places::in_folder("windows", &dir) };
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
