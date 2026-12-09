use crate::app::config::PakeConfig;
use crate::app::window::MultiWindowState;
use std::env;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Config, Manager, WebviewWindow};

/// Nativy: where this runtime's source is, as GPL-3.0 asks, and the credit
/// shown in an app's About window (the macOS app menu).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const SOURCE_URL: &str = "https://github.com/RVerheggen/nativy";
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const CREDITS: &str =
    "Made with Nativy. Based on Pake by tw93 and contributors (GPL-3.0); not endorsed by them.";

pub fn get_pake_config() -> (PakeConfig, Config) {
    #[cfg(feature = "cli-build")]
    let pake_config: PakeConfig = serde_json::from_str(include_str!("../.pake/pake.json"))
        .expect("Failed to parse pake config");

    #[cfg(not(feature = "cli-build"))]
    let pake_config: PakeConfig =
        serde_json::from_str(include_str!("../pake.json")).expect("Failed to parse pake config");

    #[cfg(feature = "cli-build")]
    let tauri_config: Config = serde_json::from_str(include_str!("../.pake/tauri.conf.json"))
        .expect("Failed to parse tauri config");

    #[cfg(not(feature = "cli-build"))]
    let tauri_config: Config = serde_json::from_str(include_str!("../tauri.conf.json"))
        .expect("Failed to parse tauri config");

    // Only the prebuilt template reads a runtime folder; CLI-built apps keep
    // their compiled configuration even if a nativy folder appears.
    #[cfg(feature = "runtime-template")]
    let runtime_dir = env::current_exe()
        .ok()
        .and_then(|exe| runtime_dir_for_exe(&exe));
    #[cfg(not(feature = "runtime-template"))]
    let runtime_dir: Option<PathBuf> = None;
    match apply_runtime_override(pake_config, tauri_config, runtime_dir.as_deref()) {
        Ok(configs) => {
            // A new start, so last start's error and warnings no longer apply.
            if let Some(dir) = runtime_dir.as_deref().map(report_dir) {
                let _ = std::fs::remove_file(dir.join(WARNINGS_FILE));
                let _ = std::fs::remove_file(dir.join(ERROR_FILE));
            }
            configs
        }
        Err(error) => {
            report_fatal(&error, runtime_dir.as_deref());
            std::process::exit(1);
        }
    }
}

/// Nativy: an app's settings live in `nativy/app.json` (see `RuntimeApp`).
const RUNTIME_DIR: &str = "nativy";
const APP_FILE: &str = "app.json";
/// The newest `app.json` layout this runtime reads. Nativy writes the
/// version it targets; an app from a newer Nativy is refused, not misread.
const SCHEMA_VERSION: u64 = 1;
/// Written next to `app.json` when the app cannot start, for Nativy to show.
const ERROR_FILE: &str = "last-error.txt";
/// Problems that did not stop the app, from its last start, for Nativy to
/// show (see `report_warning`).
const WARNINGS_FILE: &str = "last-warnings.txt";

/// Nativy: `nativy/app.json`, the app's identity and the settings that differ
/// from the runtime's defaults. Defaults are the compiled `pake.json`, so an
/// app lists only what it changes. `config` uses `pake.json`'s keys; each
/// entry of `config.windows` is merged over the default window.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeApp {
    schema_version: u64,
    identifier: String,
    name: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    config: serde_json::Map<String, serde_json::Value>,
}

/// macOS keeps the app's folder in `Contents/Resources/nativy`; other
/// platforms use `nativy` next to the executable.
#[cfg_attr(not(feature = "runtime-template"), allow(dead_code))]
fn runtime_dir_for_exe(exe: &Path) -> Option<PathBuf> {
    let exe_dir = exe.parent()?;
    #[cfg(target_os = "macos")]
    let base = exe_dir.parent()?.join("Resources");
    #[cfg(not(target_os = "macos"))]
    let base = exe_dir.to_path_buf();
    Some(base.join(RUNTIME_DIR))
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// Merge `patch` into `base`: objects key by key, everything else replaced.
fn merge(base: &mut serde_json::Value, patch: serde_json::Value) {
    match (base, patch) {
        (serde_json::Value::Object(base), serde_json::Value::Object(patch)) => {
            for (key, value) in patch {
                match base.get_mut(&key) {
                    Some(slot) => merge(slot, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, patch) => *base = patch,
    }
}

/// Without a runtime folder (a build without `runtime-template`) the compiled
/// configuration is returned unchanged. With one, `nativy/app.json` is
/// required: the runtime on its own is not an app.
fn apply_runtime_override(
    pake_config: PakeConfig,
    mut tauri_config: Config,
    runtime_dir: Option<&Path>,
) -> Result<(PakeConfig, Config), String> {
    let Some(dir) = runtime_dir else {
        return Ok((pake_config, tauri_config));
    };
    let app_path = dir.join(APP_FILE);
    let app_json =
        read_optional(&app_path)?.ok_or_else(|| format!("{} is missing", app_path.display()))?;
    let mut app: RuntimeApp = serde_json::from_str(&app_json)
        .map_err(|error| format!("cannot read {}: {error}", app_path.display()))?;
    if app.schema_version == 0 || app.schema_version > SCHEMA_VERSION {
        return Err(format!(
            "{} has settings version {}, and this runtime reads up to {SCHEMA_VERSION}. Update Nativy, then update the app",
            app_path.display(),
            app.schema_version
        ));
    }
    if app.identifier.trim().is_empty() || app.name.trim().is_empty() {
        return Err(format!("{} needs an identifier and a name", app_path.display()));
    }
    // The identifier names per-app folders and the Windows AppUserModelID.
    if !is_valid_identifier(&app.identifier) {
        return Err(format!(
            "{} has an invalid identifier {:?}",
            app_path.display(),
            app.identifier
        ));
    }

    // Defaults first, then the app's settings over them. Windows merge one
    // by one over the default window, so an app lists only what differs.
    let mut config = serde_json::to_value(&pake_config).map_err(|error| error.to_string())?;
    let default_window = config["windows"][0].clone();
    if let Some(windows) = app.config.remove("windows") {
        let serde_json::Value::Array(windows) = windows else {
            return Err(format!("{}: config.windows must be a list", app_path.display()));
        };
        config["windows"] = windows
            .into_iter()
            .map(|window| {
                let mut merged = default_window.clone();
                merge(&mut merged, window);
                merged
            })
            .collect();
    }
    merge(&mut config, serde_json::Value::Object(app.config));
    let mut pake_config: PakeConfig =
        serde_json::from_value(config).map_err(|error| format!("{}: {error}", app_path.display()))?;
    if pake_config.windows.is_empty() {
        return Err(format!("{} defines no windows", app_path.display()));
    }
    if pake_config.windows.iter().any(|window| window.url.trim().is_empty()) {
        return Err(format!("{} has no address to open", app_path.display()));
    }

    pake_config.runtime_custom_js = read_optional(&dir.join("custom.js"))?;
    pake_config.runtime_custom_css = read_optional(&dir.join("custom.css"))?
        .filter(|css| !css.trim().is_empty());
    if !pake_config.system_tray_path.is_empty()
        && Path::new(&pake_config.system_tray_path).is_relative()
    {
        pake_config.system_tray_path = dir
            .join(&pake_config.system_tray_path)
            .to_string_lossy()
            .into_owned();
    }
    pake_config.runtime_extensions = runtime_extensions(dir);
    pake_config.runtime_site = runtime_site(dir, &pake_config.windows[0])?;
    pake_config.runtime_icon = Some(dir.join("icon.png")).filter(|icon| icon.is_file());
    pake_config.runtime_app = true;
    tauri_config.identifier = app.identifier;
    tauri_config.product_name = Some(app.name);
    if let Some(version) = app.version.filter(|v| !v.trim().is_empty()) {
        tauri_config.version = Some(version);
    }
    Ok((pake_config, tauri_config))
}

/// Nativy: a problem that does not stop the app, such as an activation
/// shortcut another program already holds. Pake only printed these, and a
/// Windows app has no console. They go to `nativy/last-warnings.txt`, one
/// per line, which Nativy shows on the app's page.
pub fn report_warning(message: &str) {
    eprintln!("[Nativy] {message}");
    #[cfg(feature = "runtime-template")]
    if let Some(dir) = env::current_exe().ok().and_then(|exe| runtime_dir_for_exe(&exe)) {
        if dir.is_dir() {
            append_warning(&report_dir(&dir), message);
        }
    }
}

/// Where `last-error.txt` and `last-warnings.txt` go: next to `app.json`,
/// except on macOS, where Nativy signs the bundle and a file written into it
/// would break the signature. There they go to `nativy` in the app's data
/// folder (`~/Library/Application Support/<identifier>`), when `app.json`
/// names the app.
#[cfg_attr(not(feature = "runtime-template"), allow(dead_code))]
fn report_dir(runtime_dir: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let identifier = std::fs::read_to_string(runtime_dir.join(APP_FILE))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|app| app["identifier"].as_str().map(String::from))
            .filter(|id| is_valid_identifier(id));
        if let Some(data) = identifier.and_then(|id| dirs::data_dir().map(|dir| dir.join(id))) {
            return data.join(RUNTIME_DIR);
        }
    }
    runtime_dir.to_path_buf()
}

#[cfg_attr(not(feature = "runtime-template"), allow(dead_code))]
fn append_warning(dir: &Path, message: &str) {
    use std::io::Write;
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let line = message.replace(['\r', '\n'], " ");
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(WARNINGS_FILE)) {
        let _ = writeln!(file, "{line}");
    }
}

/// Nativy: an app that cannot start says why, instead of exiting silently
/// (a Windows app has no console). The reason also goes to
/// `last-error.txt` (see `report_dir`) for Nativy to show.
fn report_fatal(error: &str, runtime_dir: Option<&Path>) {
    eprintln!("[Nativy] This app cannot start: {error}");
    if let Some(dir) = runtime_dir.filter(|dir| dir.is_dir()).map(report_dir) {
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join(ERROR_FILE), format!("{error}\n"));
        }
    }
    // Never in tests: a dialog would wait for a click that never comes.
    #[cfg(all(not(windows), not(test)))]
    {
        // The first dialog tool the system has; it waits for the user, as
        // the Windows message box does. Without one, the file above and
        // Nativy's card still say why.
        for (program, args) in fatal_dialogs(std::env::consts::OS, error) {
            if std::process::Command::new(program).args(&args).status().is_ok() {
                break;
            }
        }
    }
    #[cfg(all(windows, not(test)))]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let wide =
            |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let text = wide(&format!(
            "This app cannot start.\n\n{error}.\n\nOpen Nativy to update or re-create it."
        ));
        let caption = wide("Nativy app");
        // SAFETY: both buffers are NUL-terminated UTF-16 and outlive the call.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
}

/// The commands that show a start-up error on macOS and Linux, in the order
/// to try them. The text goes in as plain arguments: AppleScript reads it from
/// `argv`, and zenity is told it is not markup.
#[cfg_attr(windows, allow(dead_code))]
fn fatal_dialogs(os: &str, error: &str) -> Vec<(&'static str, Vec<String>)> {
    let title = "This app cannot start.".to_string();
    let detail = format!("{error}.\n\nOpen Nativy to update or re-create it.");
    match os {
        "macos" => vec![(
            "osascript",
            vec![
                "-e".into(),
                "on run argv".into(),
                "-e".into(),
                "display alert (item 1 of argv) message (item 2 of argv) as critical buttons {\"OK\"} default button 1".into(),
                "-e".into(),
                "end run".into(),
                title,
                detail,
            ],
        )],
        "windows" => Vec::new(),
        _ => {
            let text = format!("{title}\n\n{detail}");
            vec![
                ("zenity", vec!["--error".into(), "--no-markup".into(), "--title=Nativy app".into(), format!("--text={text}")]),
                ("kdialog", vec!["--title".into(), "Nativy app".into(), "--error".into(), text]),
            ]
        }
    }
}

/// `nativy/extensions` when at least one folder in it has a manifest.
/// Linux has no browser extensions in WebKitGTK, so it never reports one.
fn runtime_extensions(dir: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        return None;
    }
    let directory = dir.join("extensions");
    std::fs::read_dir(&directory)
        .ok()?
        .filter_map(Result::ok)
        .any(|entry| entry.path().join("manifest.json").is_file())
        .then_some(directory)
}

/// `nativy/site` for a window whose `url_type` is `local`, None for a
/// web page. A local window's `url` names its entry file inside that folder, a
/// plain relative path, and the folder must hold it.
fn runtime_site(
    dir: &Path,
    window: &crate::app::config::WindowConfig,
) -> Result<Option<PathBuf>, String> {
    if window.url_type != "local" {
        return Ok(None);
    }
    let site = dir.join("site");
    let entry = crate::app::local_site::relative_path(&window.url).ok_or_else(|| {
        format!(
            "local url {:?} is not a path inside the site folder",
            window.url
        )
    })?;
    if !site.join(&entry).is_file() {
        return Err(format!("{} has no {}", site.display(), entry.display()));
    }
    Ok(Some(site))
}

/// Same rule as the CLI's --identifier check, capped at the 128 characters an
/// AppUserModelID allows.
fn is_valid_identifier(id: &str) -> bool {
    let bytes = id.as_bytes();
    id.len() <= 128
        && bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'-')
}

/// Folder under the config dir that holds the WebView profile (WebView2's
/// EBWebView on Windows). CLI apps keep their product-name folder; a runtime
/// app uses its identifier so a rename keeps its logins and a generated name
/// cannot land in another program's folder.
pub fn data_dir_name(pake_config: &PakeConfig, tauri_config: &Config) -> String {
    if pake_config.runtime_app {
        tauri_config.identifier.clone()
    } else {
        tauri_config
            .product_name
            .clone()
            .unwrap_or_else(|| "pake".to_string())
    }
}

/// Must run before any window exists; the shell reads the ID at window creation.
#[cfg(windows)]
pub fn set_app_user_model_id(id: &str) {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 buffer that outlives the call.
    let result = unsafe { SetCurrentProcessExplicitAppUserModelID(wide.as_ptr()) };
    if result < 0 {
        eprintln!("[Pake] Could not set the AppUserModelID {id}: HRESULT {result:#010x}");
    }
}

pub fn get_data_dir(app: &AppHandle, package_name: String) -> std::io::Result<PathBuf> {
    let data_dir = app
        .path()
        .config_dir()
        .map_err(|err| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Failed to resolve config dir: {err}"),
            )
        })?
        .join(package_name);

    if !data_dir.exists() {
        std::fs::create_dir_all(&data_dir).map_err(|err| {
            std::io::Error::new(
                err.kind(),
                format!("Can't create dir {}: {err}", data_dir.display()),
            )
        })?;
    }

    Ok(data_dir)
}

pub fn read_last_url(path: &Path) -> std::io::Result<Option<tauri::Url>> {
    match std::fs::read_to_string(path) {
        Ok(value) => Ok(tauri::Url::parse(&value)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn write_last_url(path: &Path, url: &tauri::Url) -> std::io::Result<()> {
    if matches!(url.scheme(), "http" | "https") {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, url.as_str())?;
    }
    Ok(())
}

/// The title bar color last painted on macOS, stored as `r,g,b`, so the next
/// launch opens in it instead of flashing the default bar first.
#[cfg(any(target_os = "macos", test))]
pub fn parse_title_bar_color(value: &str) -> Option<(u8, u8, u8)> {
    let mut parts = value
        .trim()
        .split(',')
        .map(|part| part.trim().parse::<u8>());
    let color = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    parts.next().is_none().then_some(color)
}

#[cfg(any(target_os = "macos", test))]
pub fn read_title_bar_color(path: &Path) -> Option<(u8, u8, u8)> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|value| parse_title_bar_color(&value))
}

#[cfg(any(target_os = "macos", test))]
pub fn write_title_bar_color(path: &Path, (red, green, blue): (u8, u8, u8)) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, format!("{red},{green},{blue}"))
}

/// Fits a configured window into the monitor's work area, leaving room for
/// the title bar, so a tall preset never opens past the bottom of the screen.
/// All values share one unit: logical points on macOS and Linux, physical
/// pixels on Windows, where the config size is read as physical.
pub fn fit_to_work_area(
    width: f64,
    height: f64,
    area: Option<(f64, f64)>,
    chrome: f64,
) -> (f64, f64) {
    match area {
        Some((area_width, area_height)) if area_width > 0.0 && area_height > chrome => {
            (width.min(area_width), height.min(area_height - chrome))
        }
        _ => (width, height),
    }
}

/// Both native and IPC downloads use the trusted, packaged configuration.
pub fn get_download_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let state = app
        .try_state::<MultiWindowState>()
        .ok_or("Missing app download configuration")?;
    let configured = &state.pake_config.download_dir;
    let directory = if configured.is_empty() {
        app.path().download_dir().map_err(|e| e.to_string())?
    } else {
        let home = if configured == "~" || configured.starts_with("~/") {
            Some(app.path().home_dir().map_err(|e| e.to_string())?)
        } else {
            None
        };
        expand_download_dir(configured, home.as_deref())?
    };
    std::fs::create_dir_all(&directory).map_err(|e| {
        format!(
            "Cannot create download directory {}: {e}",
            directory.display()
        )
    })?;
    Ok(directory)
}

fn expand_download_dir(configured: &str, home: Option<&Path>) -> Result<PathBuf, String> {
    let directory = if configured == "~" || configured.starts_with("~/") {
        let home = home.ok_or("Cannot resolve the app user's home directory")?;
        let relative = Path::new(configured.strip_prefix("~/").unwrap_or(""));
        if relative.has_root()
            || matches!(
                relative.components().next(),
                Some(std::path::Component::Prefix(_))
            )
        {
            return Err(
                "Download directory after ~/ must be relative to the home directory".into(),
            );
        }
        home.join(relative)
    } else {
        PathBuf::from(configured)
    };
    if !directory.is_absolute() || configured.contains('\0') {
        return Err("Download directory must be an absolute path or ~/path".into());
    }
    Ok(directory)
}

pub fn show_toast(window: &WebviewWindow, message: &str) {
    let script = format!(r#"pakeToast("{message}");"#);
    if let Err(error) = window.eval(&script) {
        eprintln!("[Pake] Failed to show toast: {error}");
    }
}

/// The file the last finished download wrote, so its toast can show it in the file manager.
/// The page only asks for "the last download"; it never names a path itself.
#[derive(Default)]
pub struct LastDownload(pub std::sync::Mutex<Option<PathBuf>>);

/// The success toast for a download that knows where its file went: a click on it shows the
/// file in the file manager. Without a known path it is the plain success toast.
pub fn show_download_finished(
    window: &WebviewWindow,
    path: Option<PathBuf>,
    language: Option<String>,
) {
    let Some(path) = path else {
        show_toast(
            window,
            &get_download_message_with_lang(MessageType::Success, language),
        );
        return;
    };
    if let Some(last) = window.app_handle().try_state::<LastDownload>() {
        if let Ok(mut slot) = last.0.lock() {
            *slot = Some(path);
        }
    }
    let message = get_download_message_with_lang(MessageType::SuccessReveal, language);
    let script = format!(r#"pakeToast("{message}", "reveal_download");"#);
    if let Err(error) = window.eval(&script) {
        eprintln!("[Pake] Failed to show toast: {error}");
    }
}

pub enum MessageType {
    Start,
    Success,
    SuccessReveal,
    Failure,
    DirectoryFailure,
}

pub fn get_download_message_with_lang(
    message_type: MessageType,
    language: Option<String>,
) -> String {
    let default_start_message = "Start downloading~";
    let chinese_start_message = "开始下载中~";

    let default_success_message = "Download successful, saved to download directory~";
    let chinese_success_message = "下载成功，已保存到下载目录~";

    let default_failure_message = "Download failed~";
    let chinese_failure_message = "下载失败~";

    let is_chinese = language
        .as_ref()
        .map(|lang| {
            lang.starts_with("zh")
                || lang.contains("CN")
                || lang.contains("TW")
                || lang.contains("HK")
        })
        .unwrap_or_else(|| {
            // Try multiple environment variables for better system detection
            ["LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE"]
                .iter()
                .find_map(|var| env::var(var).ok())
                .map(|lang| {
                    lang.starts_with("zh")
                        || lang.contains("CN")
                        || lang.contains("TW")
                        || lang.contains("HK")
                })
                .unwrap_or(false)
        });

    if is_chinese {
        match message_type {
            MessageType::Start => chinese_start_message,
            MessageType::Success => chinese_success_message,
            MessageType::SuccessReveal => "下载成功，点击在文件夹中显示~",
            MessageType::Failure => chinese_failure_message,
            MessageType::DirectoryFailure => "无法保存到下载目录~",
        }
    } else {
        match message_type {
            MessageType::Start => default_start_message,
            MessageType::Success => default_success_message,
            MessageType::SuccessReveal => "Download successful, click to show in folder~",
            MessageType::Failure => default_failure_message,
            MessageType::DirectoryFailure => "Cannot save to the download directory~",
        }
    }
    .to_string()
}

/// Language of the user's system interface, for native strings such as the
/// tray menu that the page's `navigator.language` cannot reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiLanguage {
    English,
    SimplifiedChinese,
    TraditionalChinese,
    German,
    French,
}

impl UiLanguage {
    /// Classifies a BCP 47 tag (`zh-Hant-TW`, `de-DE`, `fr-CA`) or a POSIX locale (`zh_TW.UTF-8`).
    #[cfg_attr(windows, allow(dead_code))]
    pub fn from_tag(tag: &str) -> Self {
        let tag = tag.to_ascii_lowercase();
        let mut parts = tag.split(['-', '_', '.', '@']);
        match parts.next() {
            Some("zh") => {
                if parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo")) {
                    UiLanguage::TraditionalChinese
                } else {
                    UiLanguage::SimplifiedChinese
                }
            }
            Some("de") => UiLanguage::German,
            Some("fr") => UiLanguage::French,
            _ => UiLanguage::English,
        }
    }

    /// Classifies a Windows LANGID from `GetUserDefaultUILanguage`.
    #[cfg(any(windows, test))]
    fn from_windows_langid(langid: u16) -> Self {
        const LANG_CHINESE: u16 = 0x04;
        const LANG_GERMAN: u16 = 0x07;
        const LANG_FRENCH: u16 = 0x0c;
        match langid & 0x3ff {
            LANG_CHINESE => {
                // Sublanguages 1, 3 and 5 are Taiwan, Hong Kong and Macao.
                match langid >> 10 {
                    0x01 | 0x03 | 0x05 => UiLanguage::TraditionalChinese,
                    _ => UiLanguage::SimplifiedChinese,
                }
            }
            LANG_GERMAN => UiLanguage::German,
            LANG_FRENCH => UiLanguage::French,
            _ => UiLanguage::English,
        }
    }

    /// Apps launched from Finder or Explorer carry no `LANG`, so macOS and
    /// Windows ask the system for the preferred interface language.
    pub fn system() -> Self {
        #[cfg(target_os = "macos")]
        {
            objc2_foundation::NSLocale::preferredLanguages()
                .firstObject()
                .map(|tag| UiLanguage::from_tag(&tag.to_string()))
                .unwrap_or(UiLanguage::English)
        }
        #[cfg(windows)]
        {
            use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
            UiLanguage::from_windows_langid(unsafe { GetUserDefaultUILanguage() })
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .filter_map(|var| env::var(var).ok())
                .find(|value| !value.is_empty())
                .map(|value| UiLanguage::from_tag(&value))
                .unwrap_or(UiLanguage::English)
        }
    }

    #[cfg(test)]
    pub fn all() -> [UiLanguage; 5] {
        [
            UiLanguage::English,
            UiLanguage::SimplifiedChinese,
            UiLanguage::TraditionalChinese,
            UiLanguage::German,
            UiLanguage::French,
        ]
    }
}

/// Resolves the generated app's display name (`productName`), falling back to
/// `"Pake"` only when neither the Tauri config nor package metadata supplies one.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn app_product_name(app: &AppHandle) -> String {
    app.config()
        .product_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            let pkg = app.package_info().name.trim();
            (!pkg.is_empty() && !pkg.eq_ignore_ascii_case("pake")).then(|| pkg.to_owned())
        })
        .unwrap_or_else(|| "Pake".to_string())
}

pub fn clear_cache_confirm_text(
    language: UiLanguage,
) -> (&'static str, &'static str, &'static str, &'static str) {
    match language {
        UiLanguage::English => (
            "Clear Cache & Restart?",
            "This will clear cached data, cookies, and active sign-in sessions, then restart the app.",
            "Clear & Restart",
            "Cancel",
        ),
        UiLanguage::SimplifiedChinese => (
            "清除缓存并重启？",
            "这将清除缓存数据、Cookie 和当前登录状态，并重新启动应用。",
            "清除并重启",
            "取消",
        ),
        UiLanguage::TraditionalChinese => (
            "清除快取並重新啟動？",
            "這將會清除快取資料、Cookie 與目前的登入狀態，並重新啟動應用程式。",
            "清除並重新啟動",
            "取消",
        ),
        UiLanguage::German => (
            "Cache leeren und neu starten?",
            "Dadurch werden zwischengespeicherte Daten, Cookies und Ihre aktiven Anmeldungen gelöscht und die App neu gestartet.",
            "Leeren und neu starten",
            "Abbrechen",
        ),
        UiLanguage::French => (
            "Vider le cache et redémarrer ?",
            "Cela effacera les données en cache, les cookies et vos sessions actives, puis redémarrera l'application.",
            "Vider et redémarrer",
            "Annuler",
        ),
    }
}

/// Asks the user to confirm before wiping cookies and browsing data, then
/// clears every open webview's store and restarts the app.
pub fn confirm_clear_cache_and_restart(app_handle: &AppHandle) {
    let (title, message, confirm, cancel) = clear_cache_confirm_text(UiLanguage::system());

    #[cfg(target_os = "macos")]
    let confirmed = {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn};
        use objc2_foundation::NSString;

        if let Some(mtm) = MainThreadMarker::new() {
            let alert = NSAlert::new(mtm);
            alert.setMessageText(&NSString::from_str(title));
            alert.setInformativeText(&NSString::from_str(message));
            alert.addButtonWithTitle(&NSString::from_str(confirm));
            let cancel_btn = alert.addButtonWithTitle(&NSString::from_str(cancel));
            cancel_btn.setKeyEquivalent(&NSString::from_str("\u{1b}"));
            alert.runModal() == NSAlertFirstButtonReturn
        } else {
            false
        }
    };

    #[cfg(target_os = "windows")]
    let confirmed = {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
        };
        let _ = (confirm, cancel);
        let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let wide_body: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let hwnd = app_handle
            .get_webview_window("pake")
            .and_then(|w| w.hwnd().ok())
            .map(|h| h.0)
            .unwrap_or(std::ptr::null_mut());
        let answer = unsafe {
            MessageBoxW(
                hwnd,
                wide_body.as_ptr(),
                wide_title.as_ptr(),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        answer == IDYES
    };

    #[cfg(target_os = "linux")]
    let confirmed = {
        use gtk::prelude::*;
        let dialog = gtk::MessageDialog::new(
            None::<&gtk::Window>,
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Warning,
            gtk::ButtonsType::None,
            title,
        );
        dialog.set_secondary_text(Some(message));
        dialog.add_button(cancel, gtk::ResponseType::Reject);
        dialog.add_button(confirm, gtk::ResponseType::Accept);
        let accepted = dialog.run() == gtk::ResponseType::Accept;
        unsafe { dialog.destroy() };
        accepted
    };

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let confirmed = {
        let _ = (title, message, confirm, cancel);
        false
    };

    if !confirmed {
        return;
    }

    let mut cleared = false;
    for window in app_handle.webview_windows().values() {
        if window.clear_all_browsing_data().is_ok() {
            cleared = true;
        }
    }
    if cleared {
        app_handle.restart();
    }
}

pub fn sanitize_download_filename(filename: &str) -> String {
    let Some(candidate) = filename
        .rsplit(['/', '\\'])
        .find(|part| !part.trim().is_empty())
        .map(str::trim)
    else {
        return "download".to_string();
    };

    // A colon can retain a Windows drive prefix or alternate data stream even
    // after separators have been removed. Colons are ordinary names on Unix.
    if candidate == "."
        || candidate == ".."
        || (cfg!(target_os = "windows") && candidate.contains(':'))
    {
        "download".to_string()
    } else {
        candidate.to_string()
    }
}

/// Check if the file exists. If it does, append `-N` to the stem until a free
/// path is found.
///
/// Robustness notes:
/// - Files without an extension are handled (we keep them extensionless).
/// - If the numeric suffix would overflow `u32::MAX` we fall back to the
///   original file_path so the caller never enters an infinite loop on
///   pathologically large filenames (regression guard for #1183).
pub fn check_file_or_append(file_path: &str) -> String {
    let mut new_path = PathBuf::from(file_path);

    while new_path.exists() {
        let file_stem = new_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let extension = new_path
            .extension()
            .map(|e| e.to_string_lossy().to_string());
        let parent_dir = new_path.parent().unwrap_or(Path::new(""));

        let parsed_suffix = file_stem.rfind('-').and_then(|index| {
            file_stem[index + 1..]
                .parse::<u32>()
                .ok()
                .map(|n| (index, n))
        });

        let new_file_stem = match parsed_suffix {
            Some((index, current)) => {
                let Some(next) = current.checked_add(1) else {
                    // u32::MAX collisions are a sign of something pathological;
                    // bail with the original path instead of looping forever.
                    return file_path.to_string();
                };
                let base_name = &file_stem[..index];
                format!("{base_name}-{next}")
            }
            None => format!("{file_stem}-1"),
        };

        new_path = match &extension {
            Some(ext) => parent_dir.join(format!("{new_file_stem}.{ext}")),
            None => parent_dir.join(new_file_stem),
        };
    }

    new_path.to_string_lossy().into_owned()
}

/// Whether a window enters full screen as it is shown: only when the app is set to
/// start in full screen, only on the window's first show, and not when it already is.
#[cfg(any(target_os = "macos", test))]
pub fn enters_fullscreen_on_show(configured: bool, first_show: bool, fullscreen_now: bool) -> bool {
    configured && first_show && !fullscreen_now
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_PATH_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path(name: &str) -> PathBuf {
        let mut dir = env::temp_dir();
        let unique = TEMP_PATH_COUNTER.fetch_add(1, Ordering::Relaxed);
        dir.push(format!(
            "pake-util-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            unique
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.push(name);
        dir
    }

    #[test]
    fn title_bar_color_round_trips_and_rejects_anything_else() {
        let path = temp_path("state/title-bar-color.txt");
        assert_eq!(read_title_bar_color(&path), None);
        write_title_bar_color(&path, (17, 24, 39)).unwrap();
        assert_eq!(read_title_bar_color(&path), Some((17, 24, 39)));
        assert_eq!(parse_title_bar_color(" 255, 0 ,8\n"), Some((255, 0, 8)));
        for value in ["", "1,2", "1,2,3,4", "256,0,0", "-1,0,0", "a,b,c", "1,,3"] {
            assert_eq!(parse_title_bar_color(value), None, "{value:?}");
        }
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn a_window_enters_configured_full_screen_only_on_its_first_show() {
        assert!(enters_fullscreen_on_show(true, true, false));
        // Hidden and shown again after the user left full screen: stays out.
        assert!(!enters_fullscreen_on_show(true, false, false));
        // Restored full screen by the window state plugin: nothing to do.
        assert!(!enters_fullscreen_on_show(true, true, true));
        assert!(!enters_fullscreen_on_show(false, true, false));
    }

    #[test]
    fn a_window_taller_than_the_work_area_fits_inside_it() {
        // The tablet preset on a 1440x900 MacBook Air with the Dock shown.
        assert_eq!(
            fit_to_work_area(820.0, 1180.0, Some((1440.0, 875.0)), 32.0),
            (820.0, 843.0)
        );
        assert_eq!(
            fit_to_work_area(1200.0, 780.0, Some((1440.0, 875.0)), 32.0),
            (1200.0, 780.0)
        );
        assert_eq!(
            fit_to_work_area(3000.0, 780.0, Some((1440.0, 875.0)), 32.0),
            (1440.0, 780.0)
        );
        assert_eq!(fit_to_work_area(820.0, 1180.0, None, 32.0), (820.0, 1180.0));
        assert_eq!(
            fit_to_work_area(820.0, 1180.0, Some((0.0, 0.0)), 32.0),
            (820.0, 1180.0)
        );
    }

    #[test]
    fn last_url_round_trip_preserves_full_address() {
        let path = temp_path("state/last-url.txt");
        assert_eq!(read_last_url(&path).unwrap(), None);
        for address in [
            "https://acme.example/projects/42?view=board#activity",
            "https://login.example/callback?code=example#result",
        ] {
            let url = tauri::Url::parse(address).unwrap();
            write_last_url(&path, &url).unwrap();
            assert_eq!(read_last_url(&path).unwrap(), Some(url));
        }
        write_last_url(&path, &tauri::Url::parse("about:blank").unwrap()).unwrap();
        assert!(read_last_url(&path).unwrap().is_some());
        std::fs::write(&path, "invalid URL").unwrap();
        assert_eq!(read_last_url(&path).unwrap(), None);
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn expand_download_dir_preserves_absolute_paths_without_home() {
        let absolute = temp_path("My Downloads");
        assert_eq!(
            expand_download_dir(absolute.to_str().unwrap(), None).unwrap(),
            absolute
        );
        fs::remove_dir_all(absolute.parent().unwrap()).unwrap();
    }

    #[test]
    fn expand_download_dir_uses_runtime_home() {
        let home = temp_path("home");
        assert_eq!(
            expand_download_dir("~/Documents/My App", Some(&home)).unwrap(),
            home.join("Documents/My App")
        );
        assert_eq!(expand_download_dir("~", Some(&home)).unwrap(), home);
        assert!(expand_download_dir("~/Downloads", None).is_err());
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    #[test]
    fn expand_download_dir_rejects_home_replacement() {
        let home = temp_path("home");
        assert!(expand_download_dir("~//tmp", Some(&home)).is_err());
        #[cfg(target_os = "windows")]
        for value in ["~/C:\\other", "~/C:other", "~/\\other"] {
            assert!(
                expand_download_dir(value, Some(&home)).is_err(),
                "accepted {value}"
            );
        }
        fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    #[test]
    fn expand_download_dir_rejects_relative_and_nul_paths() {
        for value in [
            "downloads",
            "./downloads",
            "~alice/downloads",
            "~/bad\0path",
        ] {
            assert!(
                expand_download_dir(value, None).is_err(),
                "accepted {value}"
            );
        }
    }

    #[test]
    fn check_file_or_append_returns_input_when_missing() {
        let path = temp_path("ghost.txt");
        let resolved = check_file_or_append(path.to_str().unwrap());
        assert_eq!(resolved, path.to_string_lossy());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn check_file_or_append_increments_suffix() {
        let path = temp_path("dup.txt");
        fs::write(&path, b"existing").unwrap();
        let resolved = check_file_or_append(path.to_str().unwrap());
        assert!(resolved.ends_with("dup-1.txt"), "got {resolved}");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn check_file_or_append_handles_files_without_extension() {
        let path = temp_path("README");
        fs::write(&path, b"existing").unwrap();
        let resolved = check_file_or_append(path.to_str().unwrap());
        assert!(resolved.ends_with("README-1"), "got {resolved}");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn check_file_or_append_does_not_panic_on_huge_suffix() {
        let path = temp_path(&format!("huge-{}.txt", u32::MAX));
        fs::write(&path, b"existing").unwrap();
        let resolved = check_file_or_append(path.to_str().unwrap());
        assert!(resolved.contains("huge-"));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn sanitize_download_filename_keeps_plain_names() {
        assert_eq!(sanitize_download_filename("report.pdf"), "report.pdf");
        assert_eq!(sanitize_download_filename(" report.pdf "), "report.pdf");
    }

    #[test]
    fn sanitize_download_filename_takes_the_final_path_segment() {
        assert_eq!(
            sanitize_download_filename("../../private/report.pdf"),
            "report.pdf"
        );
        assert_eq!(
            sanitize_download_filename("..\\private\\report.pdf"),
            "report.pdf"
        );
        assert_eq!(
            sanitize_download_filename("nested/path/archive.tar.gz"),
            "archive.tar.gz"
        );
    }

    #[test]
    fn sanitize_download_filename_falls_back_for_empty_or_parent_segments() {
        for filename in ["", "   ", "/", "\\", ".", "..", "../..", "..\\.."] {
            assert_eq!(
                sanitize_download_filename(filename),
                "download",
                "{filename}"
            );
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn sanitize_download_filename_rejects_windows_drive_prefixes_and_streams() {
        for filename in [
            "C:payload.txt",
            "C:",
            "report.txt:payload",
            "..\\D:payload.txt",
        ] {
            assert_eq!(
                sanitize_download_filename(filename),
                "download",
                "{filename}"
            );
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn sanitize_download_filename_preserves_colons_on_unix() {
        assert_eq!(
            sanitize_download_filename("report-14:30.txt"),
            "report-14:30.txt"
        );
    }

    #[test]
    fn download_message_falls_back_to_english_for_unknown_locale() {
        let msg = get_download_message_with_lang(MessageType::Start, Some("fr-FR".to_string()));
        assert_eq!(msg, "Start downloading~");
    }

    #[test]
    fn download_message_picks_chinese_for_zh_locales() {
        for tag in ["zh", "zh-CN", "zh-TW", "en-CN", "en-HK"] {
            let msg = get_download_message_with_lang(MessageType::Success, Some(tag.to_string()));
            assert_eq!(
                msg, "下载成功，已保存到下载目录~",
                "expected Chinese for {tag}"
            );
        }
    }

    #[test]
    fn ui_language_reads_bcp47_and_posix_tags() {
        for tag in ["en", "en-US", "ja_JP.UTF-8", "es-ES", "zhx", ""] {
            assert_eq!(UiLanguage::from_tag(tag), UiLanguage::English, "{tag}");
        }
        for tag in ["zh", "zh-Hans", "zh-Hans-CN", "zh_CN.UTF-8", "zh-SG"] {
            assert_eq!(
                UiLanguage::from_tag(tag),
                UiLanguage::SimplifiedChinese,
                "{tag}"
            );
        }
        for tag in [
            "zh-Hant",
            "zh-Hant-HK",
            "zh-TW",
            "zh_TW.UTF-8",
            "zh_HK",
            "zh-MO",
        ] {
            assert_eq!(
                UiLanguage::from_tag(tag),
                UiLanguage::TraditionalChinese,
                "{tag}"
            );
        }
        for tag in ["de", "de-DE", "de_AT.UTF-8", "de-CH"] {
            assert_eq!(UiLanguage::from_tag(tag), UiLanguage::German, "{tag}");
        }
        for tag in ["fr", "fr-FR", "fr_CA.UTF-8", "fr-BE"] {
            assert_eq!(UiLanguage::from_tag(tag), UiLanguage::French, "{tag}");
        }
    }

    #[test]
    fn ui_language_reads_windows_langids() {
        assert_eq!(UiLanguage::from_windows_langid(0x0409), UiLanguage::English);
        assert_eq!(UiLanguage::from_windows_langid(0x0411), UiLanguage::English);
        assert_eq!(
            UiLanguage::from_windows_langid(0x0804),
            UiLanguage::SimplifiedChinese
        );
        assert_eq!(
            UiLanguage::from_windows_langid(0x1004),
            UiLanguage::SimplifiedChinese
        );
        for traditional in [0x0404, 0x0C04, 0x1404] {
            assert_eq!(
                UiLanguage::from_windows_langid(traditional),
                UiLanguage::TraditionalChinese
            );
        }
        for german in [0x0407, 0x0807, 0x0C07] {
            assert_eq!(UiLanguage::from_windows_langid(german), UiLanguage::German);
        }
        for french in [0x040C, 0x0C0C, 0x080C] {
            assert_eq!(UiLanguage::from_windows_langid(french), UiLanguage::French);
        }
    }

    #[test]
    fn clear_cache_confirmation_is_localized_in_all_five_languages() {
        for language in UiLanguage::all() {
            let (title, body, confirm, cancel) = clear_cache_confirm_text(language);
            assert!(!title.is_empty());
            assert!(!body.is_empty());
            assert!(!confirm.is_empty());
            assert!(!cancel.is_empty());
            assert_ne!(confirm, cancel);
        }
    }

    #[test]
    fn download_message_failure_localized() {
        let en = get_download_message_with_lang(MessageType::Failure, Some("en".into()));
        let zh = get_download_message_with_lang(MessageType::Failure, Some("zh".into()));
        assert!(en.contains("Download failed"));
        assert!(zh.contains("下载失败"));
    }

    fn compiled_configs() -> (PakeConfig, Config) {
        (
            serde_json::from_str(include_str!("../pake.json")).unwrap(),
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap(),
        )
    }

    fn snapshot(pake: &PakeConfig, tauri: &Config) -> (serde_json::Value, serde_json::Value) {
        (
            serde_json::to_value(pake).unwrap(),
            serde_json::to_value(tauri).unwrap(),
        )
    }

    fn runtime_dir(files: &[(&str, &str)]) -> PathBuf {
        let dir = temp_path(RUNTIME_DIR);
        fs::create_dir_all(&dir).unwrap();
        for (name, contents) in files {
            fs::write(dir.join(name), contents).unwrap();
        }
        dir
    }

    const RUNTIME_APP: &str = r#"{"schemaVersion":1,"identifier":"app.nativy.probe","name":"Runtime Probe","version":"2.3.4","config":{"windows":[{"url":"https://example.com/app"}]}}"#;

    #[cfg(target_os = "macos")]
    #[test]
    fn runtime_dir_lives_in_bundle_resources_on_macos() {
        assert_eq!(
            runtime_dir_for_exe(Path::new("/Applications/Probe.app/Contents/MacOS/probe")),
            Some(PathBuf::from("/Applications/Probe.app/Contents/Resources/nativy"))
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn runtime_dir_lives_next_to_executable() {
        let exe = temp_path("probe");
        assert_eq!(runtime_dir_for_exe(&exe), Some(exe.parent().unwrap().join("nativy")));
    }

    #[test]
    fn without_a_runtime_folder_the_compiled_configs_stay() {
        let (pake, tauri) = compiled_configs();
        let expected = snapshot(&pake, &tauri);
        let (pake, tauri) = apply_runtime_override(pake, tauri, None).unwrap();
        assert!(!pake.runtime_app);
        assert_eq!(snapshot(&pake, &tauri), expected);
    }

    #[test]
    fn the_runtime_alone_is_not_an_app() {
        // A folder without app.json, or no folder at all next to the exe.
        let dir = runtime_dir(&[("custom.js", "x")]);
        for path in [dir.clone(), dir.join("missing")] {
            let (pake, tauri) = compiled_configs();
            let error = apply_runtime_override(pake, tauri, Some(&path)).err().unwrap();
            assert!(error.contains("app.json is missing"), "{error}");
        }
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn start_up_errors_reach_a_dialog_as_plain_text() {
        let error = "app.json: \"x\" <b>is</b> & {broken}";
        let mac = fatal_dialogs("macos", error);
        assert_eq!(mac.len(), 1);
        let (program, args) = &mac[0];
        assert_eq!(*program, "osascript");
        // The error is an argument of its own, never part of the script.
        assert!(args.iter().filter(|a| a.contains(error)).count() == 1);
        assert!(args.last().unwrap().starts_with(error));
        assert!(!args[..6].iter().any(|a| a.contains("broken")));

        let linux = fatal_dialogs("linux", error);
        assert_eq!(linux.iter().map(|(p, _)| *p).collect::<Vec<_>>(), ["zenity", "kdialog"]);
        assert!(linux[0].1.contains(&"--no-markup".to_string()));
        assert!(linux.iter().all(|(_, args)| args.iter().any(|a| a.contains(error) && a.contains("Open Nativy"))));
        assert!(fatal_dialogs("windows", error).is_empty());
    }

    #[test]
    fn the_app_icon_is_read_from_the_runtime_folder() {
        let dir = runtime_dir(&[("app.json", RUNTIME_APP), ("icon.png", "png")]);
        let (pake, tauri) = compiled_configs();
        let (pake, _) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        assert_eq!(pake.runtime_icon, Some(dir.join("icon.png")));
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn runtime_override_serves_a_local_window_from_its_site_folder() {
        let app = |url_type: &str, url: &str| {
            format!(
                r#"{{"schemaVersion":1,"identifier":"app.nativy.probe","name":"Runtime Probe","config":{{"windows":[{{"url_type":"{url_type}","url":"{url}"}}]}}}}"#
            )
        };
        let dir = runtime_dir(&[("app.json", &app("local", "tool.html"))]);

        // No site folder, or one without the entry file, is an error rather
        // than a window showing the template's own assets.
        let (pake, tauri) = compiled_configs();
        let error = apply_runtime_override(pake, tauri, Some(&dir)).unwrap_err();
        assert!(error.contains("tool.html"), "{error}");
        fs::create_dir_all(dir.join("site")).unwrap();
        let (pake, tauri) = compiled_configs();
        assert!(apply_runtime_override(pake, tauri, Some(&dir)).is_err());

        fs::write(dir.join("site/tool.html"), "<p>tool</p>").unwrap();
        let (pake, tauri) = compiled_configs();
        let (pake, _) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        assert_eq!(pake.runtime_site, Some(dir.join("site")));
        assert!(pake.runtime_icon.is_none());
        assert!(!pake.windows[0].remembers_last_url());

        // The entry must stay inside the folder.
        fs::write(dir.join("app.json"), app("local", "../app.json")).unwrap();
        let (pake, tauri) = compiled_configs();
        assert!(apply_runtime_override(pake, tauri, Some(&dir)).is_err());

        // A web window ignores a site folder.
        fs::write(dir.join("app.json"), app("web", "https://example.com")).unwrap();
        let (pake, tauri) = compiled_configs();
        let (pake, _) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        assert!(pake.runtime_site.is_none());
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn app_settings_merge_over_the_defaults() {
        let dir = runtime_dir(&[
            ("app.json", RUNTIME_APP),
            ("custom.js", "document.documentElement.dataset.probe = '1';"),
            ("custom.css", "body { outline: 1px solid red; }"),
        ]);
        let (defaults, _) = compiled_configs();
        let (pake, tauri) = compiled_configs();
        let (pake, tauri) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        assert!(pake.runtime_app);
        assert_eq!(tauri.identifier, "app.nativy.probe");
        assert_eq!(tauri.product_name.as_deref(), Some("Runtime Probe"));
        assert_eq!(tauri.version.as_deref(), Some("2.3.4"));
        // Only the address was given; everything else is the default window.
        assert_eq!(pake.windows.len(), 1);
        assert_eq!(pake.windows[0].url, "https://example.com/app");
        assert_eq!(pake.windows[0].width, defaults.windows[0].width);
        assert_eq!(pake.windows[0].hide_on_close, defaults.windows[0].hide_on_close);
        assert_eq!(pake.user_agent.get(), defaults.user_agent.get());
        assert_eq!(
            pake.runtime_custom_js.as_deref(),
            Some("document.documentElement.dataset.probe = '1';")
        );
        assert_eq!(pake.runtime_custom_css.as_deref(), Some("body { outline: 1px solid red; }"));
        assert!(pake.system_tray_path.is_empty());
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn nested_settings_merge_key_by_key() {
        let app = r#"{"schemaVersion":1,"identifier":"app.nativy.probe","name":"Probe","config":{
            "windows":[{"url":"https://a.example/","width":900,"zoom":120}],
            "user_agent":{"windows":"Probe/1.0"},
            "system_tray":{"windows":false},
            "system_tray_path":"tray.png",
            "content_blocking":["ads"],
            "launch_at_login":true}}"#;
        let dir = runtime_dir(&[("app.json", app)]);
        let (defaults, _) = compiled_configs();
        let (pake, tauri) = compiled_configs();
        let (pake, tauri) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        assert_eq!(pake.windows[0].width, 900.0);
        assert_eq!(pake.windows[0].zoom, 120);
        assert_eq!(pake.user_agent.windows, "Probe/1.0");
        assert_eq!(pake.user_agent.macos, defaults.user_agent.macos);
        assert!(!pake.system_tray.windows);
        assert_eq!(pake.system_tray.linux, defaults.system_tray.linux);
        assert_eq!(PathBuf::from(&pake.system_tray_path), dir.join("tray.png"));
        assert_eq!(pake.content_blocking, vec!["ads".to_string()]);
        assert!(pake.launch_at_login);
        // No version given: the runtime's own stays.
        assert_eq!(tauri.version.as_deref(), Some("0.1.0"));
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn extensions_need_a_manifest() {
        let dir = runtime_dir(&[("app.json", RUNTIME_APP)]);
        fs::create_dir_all(dir.join("extensions/empty")).unwrap();
        assert!(runtime_extensions(&dir).is_none());
        fs::create_dir_all(dir.join("extensions/dark-reader")).unwrap();
        fs::write(dir.join("extensions/dark-reader/manifest.json"), "{}").unwrap();
        let (pake, tauri) = compiled_configs();
        let (pake, _) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        if cfg!(target_os = "linux") {
            assert!(pake.runtime_extensions.is_none());
        } else {
            assert_eq!(pake.runtime_extensions, Some(dir.join("extensions")));
        }
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn invalid_app_settings_are_errors() {
        let with = |body: &str| format!(r#"{{"schemaVersion":1,"identifier":"app.nativy.probe","name":"Probe",{body}}}"#);
        for (app, expected) in [
            ("{".to_string(), "cannot read"),
            (r#"{"identifier":"app.nativy.probe","name":"Probe"}"#.to_string(), "schemaVersion"),
            (RUNTIME_APP.replace(r#""schemaVersion":1"#, r#""schemaVersion":2"#), "Update Nativy"),
            (RUNTIME_APP.replace(r#""schemaVersion":1"#, r#""schemaVersion":0"#), "settings version 0"),
            (RUNTIME_APP.replace("app.nativy.probe", " "), "identifier and a name"),
            (RUNTIME_APP.replace("app.nativy.probe", "app/../x"), "invalid identifier"),
            (RUNTIME_APP.replace("Runtime Probe", ""), "identifier and a name"),
            (with(r#""config":{}"#), "no address"),
            (with(r#""config":{"windows":[]}"#), "no windows"),
            (with(r#""config":{"windows":{"url":"x"}}"#), "must be a list"),
            (with(r#""config":{"windows":[{"url":"https://a.example/","width":"wide"}]}"#), "invalid type"),
        ] {
            let dir = runtime_dir(&[("app.json", &app)]);
            let (pake, tauri) = compiled_configs();
            let error = apply_runtime_override(pake, tauri, Some(&dir)).err();
            assert!(
                error.as_deref().is_some_and(|e| e.contains(expected)),
                "{app}: expected {expected:?}, got {error:?}"
            );
            fs::remove_dir_all(dir.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_failed_start_leaves_its_reason() {
        let dir = runtime_dir(&[]);
        let error = "the probe failed";
        // Tests show no dialog (`report_fatal`), so this runs everywhere.
        report_fatal(error, Some(&dir));
        assert_eq!(fs::read_to_string(dir.join(ERROR_FILE)).unwrap(), "the probe failed\n");
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn data_dir_follows_product_name_for_cli_and_identifier_for_runtime() {
        let (pake, tauri) = compiled_configs();
        let cli_name = tauri.product_name.clone().unwrap();
        let (pake, tauri) = apply_runtime_override(pake, tauri, None).unwrap();
        assert_eq!(data_dir_name(&pake, &tauri), cli_name);

        let mut nameless = tauri.clone();
        nameless.product_name = None;
        assert_eq!(data_dir_name(&pake, &nameless), "pake");

        let dir = runtime_dir(&[("app.json", RUNTIME_APP)]);
        let (pake, tauri) = apply_runtime_override(pake, tauri, Some(&dir)).unwrap();
        assert_eq!(data_dir_name(&pake, &tauri), "app.nativy.probe");
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn warnings_add_up_one_per_line() {
        let dir = runtime_dir(&[]);
        append_warning(&dir, "first");
        append_warning(&dir, "second\nline");
        assert_eq!(fs::read_to_string(dir.join(WARNINGS_FILE)).unwrap(), "first\nsecond line\n");
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn identifiers_follow_the_cli_rule() {
        for id in ["com.pake.a1b2c3", "com.example.app-2", "a1"] {
            assert!(is_valid_identifier(id), "{id}");
        }
        let too_long = format!("a{}", "b".repeat(128));
        for id in [
            "",
            "1abc",
            "com.pake.",
            "com pake",
            "com/pake",
            "..x",
            too_long.as_str(),
        ] {
            assert!(!is_valid_identifier(id), "{id}");
        }
    }

    #[test]
    fn macos_keeps_webkits_own_fullscreen_instead_of_the_polyfill() {
        // Under the polyfill YouTube's button made the window full screen and
        // left the video a small box. The script must read the engine's answer
        // and leave before it marks itself installed or replaces anything. It
        // is read here, not in window.rs, which a source test holds to naming
        // the script once, where it is injected.
        let script = include_str!("inject/fullscreen.js").replace("\r\n", "\n");
        let asks = script
            .find("function engineHasFullscreen() {")
            .expect("the script asks the engine first");
        let mac_only = script[asks..]
            .find("if (!/^Mac/.test(navigator.platform || \"\")) return false;")
            .expect("only a Mac's engine is trusted with it");
        let leaves = script
            .find("if (engineHasFullscreen()) return;")
            .expect("the polyfill stays out where the engine has fullscreen");
        let installs = script
            .find("window.__PAKE_FULLSCREEN_POLYFILL__ = true;")
            .expect("the polyfill marks itself installed");
        assert!(mac_only < 200);
        assert!(asks < leaves && leaves < installs);
    }
}
