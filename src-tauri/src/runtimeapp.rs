//! Making an app from Nativy's runtime instead of compiling it with pake-cli
//! (REWRITE_PLAN.md, phase 1): copy the runtime, give the copy the app's
//! name, icon and version, and write the app's settings next to it in
//! `nativy/app.json`, which the runtime reads at launch. Seconds become
//! milliseconds, and no Node, Rust or build tools are needed.
//!
//! Windows only for now. macOS and Linux, apps that open a local file, and
//! apps with options only a compiled build has (WebAssembly headers, debug
//! builds) still go through pake-cli; so does every app when the
//! "Build with pake-cli" setting is on.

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
    } else if app.source != SourceKind::Web {
        Some("apps that open a local file are still built with pake-cli")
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
    let url = crate::validate::normalize_web_url(&app.url).unwrap_or_else(|_| app.url.trim().to_string());
    let mut window = Map::new();
    let mut put = |key: &str, value: Value| {
        window.insert(key.to_string(), value);
    };
    put("url", json!(url));
    put("url_type", json!("web"));
    put("width", json!(o.width));
    put("height", json!(o.height));
    // Pake makes the unset minimum equal to the full size when only one is
    // given (FEATURE_AUDIT §5.1); Nativy pairs them, as for pake-cli.
    let (mut min_w, mut min_h) = (o.min_width, o.min_height);
    if (min_w > 0) != (min_h > 0) {
        if min_w == 0 {
            min_w = o.width.min(320);
        }
        if min_h == 0 {
            min_h = o.height.min(240);
        }
    }
    put("min_width", json!(min_w));
    put("min_height", json!(min_h));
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

/// The page code pake-cli would compile into `custom.js`, in the same order
/// and wrapping (its `combineFiles`): each file runs on `DOMContentLoaded`,
/// CSS through the runtime's style injector.
pub fn custom_js(app: &AppEntry) -> Result<String, String> {
    let mut parts = Vec::new();
    let mut add = |name: &str, body: &str| {
        if name.to_ascii_lowercase().ends_with(".css") {
            let css = serde_json::to_string(body).unwrap_or_default();
            parts.push(format!(
                "window.addEventListener('DOMContentLoaded', (_event) => {{\n  const css = {css};\n  if (typeof window.__PAKE_INJECT_STYLE__ === 'function') {{\n    window.__PAKE_INJECT_STYLE__(css);\n  }} else {{\n    const style = document.createElement('style');\n    style.textContent = css;\n    document.head.appendChild(style);\n  }}\n}});"
            ));
        } else {
            parts.push(format!("window.addEventListener('DOMContentLoaded', (_event) => {{\n{body}\n}});"));
        }
    };
    for file in &app.options.inject {
        let body = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        add(file, &body);
    }
    if app.source == SourceKind::Web {
        add("nativy-zoom.js", &crate::pake::zoom_script(app.options.zoom));
    }
    for (body, name) in [(&app.custom_css, "custom.css"), (&app.custom_js, "custom.js")] {
        if !body.trim().is_empty() {
            add(name, body);
        }
    }
    Ok(parts.join("\n"))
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
    let settings = serde_json::to_string_pretty(&app_json(app, tray)).map_err(|e| e.to_string())?;
    crate::util::atomic_write(&config_dir.join("app.json"), settings.as_bytes()).map_err(|e| e.to_string())?;
    let script = custom_js(app)?;
    let script_path = config_dir.join("custom.js");
    if script.is_empty() {
        let _ = std::fs::remove_file(&script_path);
    } else {
        crate::util::atomic_write(&script_path, script.as_bytes()).map_err(|e| e.to_string())?;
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
        assert_eq!((w["min_width"].as_u64(), w["min_height"].as_u64()), (Some(500), Some(240)));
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
    fn custom_js_wraps_each_part_like_pake_cli() {
        let dir = std::env::temp_dir().join(format!("nativy-runtimeapp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("extra.css");
        std::fs::write(&file, "body { color: red }").unwrap();
        let mut a = app();
        a.options.inject = vec![file.to_string_lossy().into_owned()];
        a.custom_js = "console.log(1) // ends in a comment".into();
        let js = custom_js(&a).unwrap();
        let first_css = js.find("body { color: red }").unwrap();
        let zoom = js.find("nativyZoomSetting").unwrap();
        let script = js.find("console.log(1)").unwrap();
        assert!(first_css < zoom && zoom < script);
        assert!(js.contains("__PAKE_INJECT_STYLE__(css)"));
        // The closing line survives a trailing line comment.
        assert!(js.ends_with("// ends in a comment\n});"));
        a.options.inject = vec![dir.join("missing.js").to_string_lossy().into_owned()];
        assert!(custom_js(&a).is_err());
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
        assert!(pake_cli_reason(&a, &settings, "windows").is_some());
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
        assert!(dir.join("nativy/custom.js").is_file());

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
