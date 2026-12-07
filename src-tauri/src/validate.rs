//! Validation of everything Nativy hands to pake-cli. Pake leaves several
//! fields unchecked (FEATURE_AUDIT §10.12), so mistakes would otherwise
//! surface late or silently. `src/lib/validation.ts` mirrors these rules for
//! instant feedback in the form; this module is authoritative.

use crate::models::{AppEntry, AppInput, AppOptions, FieldIssue, Severity, SourceKind};
use std::path::Path;
use tauri::Url;

pub const INSTALLER_LANGUAGES: [&str; 20] = [
    "en-US", "zh-CN", "zh-TW", "ja-JP", "ko-KR", "de-DE", "fr-FR", "es-ES", "it-IT", "nl-NL",
    "pt-BR", "pt-PT", "ru-RU", "pl-PL", "sv-SE", "da-DK", "nb-NO", "fi-FI", "cs-CZ", "tr-TR",
];

#[derive(Default)]
pub struct Issues(pub Vec<FieldIssue>);

impl Issues {
    fn error(&mut self, field: &str, message: impl Into<String>) {
        self.0.push(FieldIssue { field: field.into(), message: message.into(), severity: Severity::Error });
    }
    fn warn(&mut self, field: &str, message: impl Into<String>) {
        self.0.push(FieldIssue { field: field.into(), message: message.into(), severity: Severity::Warning });
    }
    pub fn has_errors(&self) -> bool {
        self.0.iter().any(|i| i.severity == Severity::Error)
    }
}

fn is_cjk(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

/// Pake's `isValidName` for Windows/macOS (bin/options/index.ts).
fn pake_name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() || is_cjk(c) => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || is_cjk(c) || matches!(c, ' ' | '.' | '-'))
}

/// Pake's `generateLinuxPackageName`: on Linux the app name is rewritten to
/// lowercase words joined by dashes before it is validated.
pub fn linux_package_name(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || is_cjk(c) {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    out
}

/// The key Pake's WebView profile folder is derived from. Two apps with the
/// same key share cookies and logins on Windows/Linux (FEATURE_AUDIT §5.8),
/// so Nativy keeps them unique. Windows paths are case-insensitive, and Linux
/// rewrites names, so both forms are compared.
pub fn profile_keys(name: &str) -> [String; 2] {
    [name.trim().to_lowercase(), linux_package_name(name)]
}

const WINDOWS_RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

pub fn check_name(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return Some("Enter a name for the application.".into());
    }
    if name != name.trim() {
        return Some("The name cannot start or end with a space.".into());
    }
    if name.chars().count() > 64 {
        return Some("Use at most 64 characters.".into());
    }
    if !pake_name_ok(name) {
        return Some(
            "Use letters, numbers, spaces, dots and dashes only, starting with a letter or number. \
             Accented letters, &, ' and _ are not accepted by pake-cli."
                .into(),
        );
    }
    if name.ends_with('.') {
        return Some("The name cannot end with a dot.".into());
    }
    if WINDOWS_RESERVED.contains(&name.to_lowercase().as_str()) {
        return Some("This name is reserved by Windows.".into());
    }
    if linux_package_name(name).is_empty() {
        return Some("The name needs at least one letter or number.".into());
    }
    None
}

/// Normalise a web URL like Pake does (adds `https://`), but only accept
/// http(s): Pake itself has no scheme allowlist.
pub fn normalize_web_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("Enter the website address.".into());
    }
    let with_scheme = if raw.contains("://") { raw.to_string() } else { format!("https://{raw}") };
    let url = Url::parse(&with_scheme).map_err(|_| "This is not a valid web address.".to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Only http:// and https:// addresses can be packaged.".into());
    }
    match url.host_str() {
        Some(h) if !h.is_empty() => Ok(url.to_string()),
        _ => Err("The address needs a host name, for example example.com.".into()),
    }
}

/// A local source must be an absolute path to an `.html` file or a folder
/// that contains `index.html` (Pake's rules, merge.ts).
pub fn check_local_source(raw: &str) -> Option<String> {
    let path = Path::new(raw.trim());
    if raw.trim().is_empty() {
        return Some("Choose an HTML file or a folder.".into());
    }
    if !path.is_absolute() {
        return Some("Use an absolute path.".into());
    }
    if path.is_dir() {
        if path.join("index.html").is_file() {
            return None;
        }
        return Some("The folder must contain an index.html file.".into());
    }
    if path.is_file() {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "html" || ext == "htm" {
            return None;
        }
        return Some("Choose an .html file.".into());
    }
    Some("This file or folder does not exist.".into())
}

/// MSI accepts `major.minor.build` with major/minor ≤ 255 and build ≤ 65535.
/// The same rule is applied on every platform so a version that builds on
/// one machine also builds on Windows.
pub fn check_app_version(v: &str) -> Option<String> {
    let parts: Vec<&str> = v.split('.').collect();
    let limits = [255u32, 255, 65535];
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()) || p.len() > 5) {
        return Some("Use three numbers, for example 1.0.0.".into());
    }
    for (part, limit) in parts.iter().zip(limits) {
        if part.parse::<u32>().map(|n| n > limit).unwrap_or(true) {
            return Some("Windows installers need major and minor ≤ 255 and patch ≤ 65535.".into());
        }
    }
    None
}

/// Pake's runtime only handles http and socks5 proxies (FEATURE_AUDIT §5.9)
/// and drops anything else silently.
pub fn check_proxy(v: &str) -> Option<String> {
    let Ok(url) = Url::parse(v.trim()) else {
        return Some("Use a full proxy address, for example http://127.0.0.1:7890.".into());
    };
    if !matches!(url.scheme(), "http" | "socks5") {
        return Some("Only http:// and socks5:// proxies are supported by the packaged app.".into());
    }
    if url.host_str().map(str::is_empty).unwrap_or(true) {
        return Some("The proxy address needs a host.".into());
    }
    if url.port().is_none() {
        return Some("Include the proxy port, for example :7890.".into());
    }
    None
}

// Exactly what the packaged app's shortcut parser (global-hotkey 0.8)
// accepts; anything else is ignored at run time without a word.
const MODIFIERS: [&str; 12] = [
    "cmdorctrl", "cmdorcontrol", "commandorctrl", "commandorcontrol", "cmd", "command", "super", "ctrl",
    "control", "alt", "option", "shift",
];

const NAMED_KEYS: [&str; 39] = [
    "space", "enter", "tab", "escape", "esc", "backspace", "delete", "insert", "home",
    "end", "pageup", "pagedown", "up", "down", "left", "right", "arrowup", "arrowdown",
    "arrowleft", "arrowright", "minus", "equal", "comma", "period", "slash", "backslash",
    "semicolon", "quote", "backquote", "bracketleft", "bracketright", "printscreen", "scrolllock",
    "pause", "capslock", "numlock", "audiovolumeup", "audiovolumedown", "audiovolumemute",
];

fn key_ok(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    if k.chars().count() == 1 {
        return k.chars().all(|c| c.is_ascii_alphanumeric() || ",./-=;'`[]\\".contains(c));
    }
    if NAMED_KEYS.contains(&k.as_str()) {
        return true;
    }
    let numbered = |prefix: &str, max: u32| {
        k.strip_prefix(prefix).and_then(|n| n.parse::<u32>().ok()).map(|n| n <= max).unwrap_or(false)
    };
    if numbered("f", 24) && k != "f0" {
        return true;
    }
    if numbered("digit", 9) || numbered("numpad", 9) {
        return true;
    }
    k.strip_prefix("key").map(|r| r.len() == 1 && r.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or(false)
}

/// Pake ignores an invalid global shortcut silently (FEATURE_AUDIT §5.2).
/// Accept the Tauri accelerator format and require at least one modifier, so
/// a plain key is never captured system-wide.
pub fn check_shortcut(v: &str) -> Option<String> {
    let tokens: Vec<&str> = v.split('+').map(str::trim).collect();
    if tokens.iter().any(|t| t.is_empty()) {
        return Some("Write the shortcut as modifiers and a key joined by +, e.g. CmdOrCtrl+Shift+K.".into());
    }
    let (mods, keys): (Vec<&str>, Vec<&str>) =
        tokens.iter().partition(|t| MODIFIERS.contains(&t.to_ascii_lowercase().as_str()));
    if mods.is_empty() {
        return Some("Add at least one modifier (CmdOrCtrl, Alt, Shift or Super).".into());
    }
    if keys.len() != 1 {
        return Some("Use exactly one key after the modifiers.".into());
    }
    if !key_ok(keys[0]) {
        return Some(format!("\"{}\" is not a key name the packaged app understands.", keys[0]));
    }
    None
}

pub fn check_safe_domains(v: &str) -> Option<String> {
    for domain in v.split(',').map(str::trim) {
        let ok = !domain.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && domain.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        if !ok {
            return Some(format!("\"{domain}\" is not a domain name. Separate domains with commas."));
        }
    }
    None
}

fn targets_issue(targets: &str, os: &str, opts: &AppOptions) -> Option<String> {
    let list: Vec<&str> = targets.split(',').map(str::trim).filter(|t| !t.is_empty()).collect();
    if list.is_empty() {
        return None;
    }
    match os {
        "windows" => {
            if list.len() != 1 || !matches!(list[0], "x64" | "arm64") {
                return Some("Choose x64 or arm64.".into());
            }
            if list[0] == "arm64" && opts.windows_toolchain == "gnu" {
                return Some("The GNU toolchain only builds x64.".into());
            }
            None
        }
        "macos" => {
            if list.len() != 1 || !matches!(list[0], "intel" | "apple" | "universal" | "app" | "dmg") {
                return Some("Choose one of intel, apple, universal, app or dmg.".into());
            }
            None
        }
        _ => {
            let base = |t: &str| t.strip_suffix("-arm64").unwrap_or(t).to_string();
            if list.iter().any(|t| !matches!(base(t).as_str(), "deb" | "appimage" | "rpm" | "zst")) {
                return Some("Linux formats are deb, appimage, rpm and zst.".into());
            }
            let arm = list.iter().filter(|t| t.ends_with("-arm64")).count();
            // pake-cli loses the suffix of every arm64 target after the first
            // (FEATURE_AUDIT §4), so Nativy builds one architecture at a time.
            if arm > 0 && list.len() > 1 {
                return Some("Build arm64 packages one format at a time.".into());
            }
            None
        }
    }
}

/// Validate a create/update request against the current platform and the
/// other apps in the library.
pub fn check_input(input: &AppInput, os: &str, others: &[AppEntry], self_id: Option<&str>) -> Issues {
    let mut issues = Issues::default();
    let o = &input.options;
    let not_mac = os != "macos";

    if let Some(msg) = check_name(&input.name) {
        issues.error("name", msg);
    } else {
        let keys = profile_keys(&input.name);
        if let Some(clash) = others.iter().find(|a| {
            Some(a.id.as_str()) != self_id && profile_keys(&a.name).iter().any(|k| keys.contains(k))
        }) {
            issues.error(
                "name",
                format!("\"{}\" already uses this name. Apps with the same name would share logins and cookies.", clash.name),
            );
        }
        if os == "linux" && linux_package_name(&input.name) != input.name {
            issues.warn("name", format!("On Linux pake-cli names the app \"{}\".", linux_package_name(&input.name)));
        }
    }

    match input.source {
        SourceKind::Web => {
            if let Err(msg) = normalize_web_url(&input.url) {
                issues.error("url", msg);
            }
        }
        SourceKind::Local => {
            if let Some(msg) = check_local_source(&input.url) {
                issues.error("url", msg);
            }
        }
    }

    if let Some(icon) = &input.icon {
        let p = Path::new(icon);
        if !p.is_file() {
            issues.error("icon", "The icon file does not exist.");
        } else if !crate::store::icon_extension_ok(p) {
            issues.error("icon", "Icons must be PNG, JPG, WebP, SVG, ICO or ICNS files.");
        }
    }

    if let Some(msg) = check_app_version(&o.app_version) {
        issues.error("appVersion", msg);
    }
    if o.title.chars().any(char::is_control) {
        issues.error("title", "The window title cannot contain line breaks.");
    }

    for (field, value) in [("width", o.width), ("height", o.height)] {
        if !(200..=10000).contains(&value) {
            issues.error(field, "Use a size between 200 and 10000 pixels.");
        }
    }
    if o.min_width > o.width {
        issues.error("minWidth", "The minimum width cannot exceed the width.");
    }
    if o.min_height > o.height {
        issues.error("minHeight", "The minimum height cannot exceed the height.");
    }
    if !(50..=200).contains(&o.zoom) {
        issues.error("zoom", "Zoom must be between 50 and 200 %.");
    }
    if o.fullscreen && o.maximize {
        issues.warn("maximize", "Fullscreen takes precedence over maximize.");
    }

    if o.start_to_tray && !o.show_system_tray {
        issues.error("startToTray", "Starting in the tray needs the system tray icon.");
    }
    // FEATURE_AUDIT §10.10: hide-on-close without a way back leaves an
    // invisible process on Windows/Linux.
    if not_mac && o.hide_on_close == Some(true) && !o.show_system_tray && o.activation_shortcut.trim().is_empty() {
        issues.error(
            "hideOnClose",
            "Turn on the system tray or set an activation shortcut, otherwise a closed app keeps running invisibly.",
        );
    }
    if !o.activation_shortcut.trim().is_empty() {
        if let Some(msg) = check_shortcut(&o.activation_shortcut) {
            issues.error("activationShortcut", msg);
        } else if os == "linux" {
            issues.warn("activationShortcut", "Global shortcuts are unreliable on Wayland.");
        }
    }

    if !o.safe_domain.trim().is_empty() {
        if let Some(msg) = check_safe_domains(&o.safe_domain) {
            issues.error("safeDomain", msg);
        }
    }
    if o.force_internal_navigation {
        issues.warn("forceInternalNavigation", "Every link, on any site, opens inside the app without an address bar.");
    }

    for path in &o.inject {
        let p = Path::new(path);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if !p.is_absolute() || !p.is_file() {
            issues.error("inject", format!("\"{path}\" does not exist."));
        } else if ext != "css" && ext != "js" {
            issues.error("inject", format!("\"{path}\" is not a .css or .js file."));
        } else if ext == "js" && std::fs::read_to_string(p).map(|s| s.contains("__TAURI__")).unwrap_or(false) {
            issues.warn("inject", format!("\"{path}\" mentions __TAURI__, which exposes the native bridge to every page."));
        }
    }
    if input.custom_js.contains("__TAURI__") {
        issues.warn("customJs", "This script mentions __TAURI__, which exposes the native bridge to every page the app opens.");
    }

    let dl = o.download_dir.trim();
    if !dl.is_empty() && !(Path::new(dl).is_absolute() || dl.starts_with("~/")) {
        issues.error("downloadDir", "Use an absolute path or a path starting with ~/.");
    }

    if !o.proxy_url.trim().is_empty() {
        if let Some(msg) = check_proxy(&o.proxy_url) {
            issues.error("proxyUrl", msg);
        } else if os == "macos" {
            issues.warn("proxyUrl", "The proxy only works when the app is built on macOS 14 or later.");
        }
    }
    if o.user_agent.chars().any(char::is_control) {
        issues.error("userAgent", "The user agent cannot contain line breaks.");
    }
    if o.ignore_certificate_errors {
        let msg = match os {
            "windows" => "TLS validation is turned off for every site this app loads.",
            "macos" => "Certificate errors are ignored for the app's main host.",
            _ => "This option has no effect on Linux.",
        };
        issues.warn("ignoreCertificateErrors", msg);
    }
    if (o.camera || o.microphone) && os == "macos" {
        issues.warn("camera", "WebKit grants camera/microphone to every site the app opens once this is on.");
    }

    if let Some(msg) = targets_issue(&o.targets, os, o) {
        issues.error("targets", msg);
    }
    if !o.windows_toolchain.is_empty() && !matches!(o.windows_toolchain.as_str(), "msvc" | "gnu") {
        issues.error("windowsToolchain", "Choose msvc or gnu.");
    }
    if !INSTALLER_LANGUAGES.contains(&o.installer_language.as_str()) {
        issues.error("installerLanguage", "Choose a language from the list.");
    }
    if o.install && os == "macos" {
        issues.warn("install", "An existing copy in /Applications is replaced without asking.");
    }

    issues
}

/// Pake evaluates `internalUrlRegex` as a JavaScript RegExp in the packaged
/// app. Rust's regex syntax differs, so the pattern is compiled with Node.
pub fn check_js_regex(node: &Path, pattern: &str) -> Option<String> {
    let output = crate::util::command(node)
        .args(["-e", "try{new RegExp(process.argv[1])}catch(e){console.log(e.message);process.exit(1)}", "--", pattern])
        .output();
    match output {
        Ok(o) if o.status.success() => None,
        Ok(o) => Some(format!(
            "Not a valid JavaScript regular expression: {}",
            String::from_utf8_lossy(&o.stdout).trim()
        )),
        Err(_) => None, // Node missing is reported by the environment check.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(check_name("We Read").is_none());
        assert!(check_name("Vectorizer.AI").is_none());
        assert!(check_name("-lead").is_some());
        assert!(check_name("café").is_some());
        assert!(check_name("a_b").is_some());
        assert!(check_name("CON").is_some());
        assert_eq!(linux_package_name("We Read.AI"), "we-read-ai");
    }

    #[test]
    fn versions() {
        assert!(check_app_version("1.0.0").is_none());
        assert!(check_app_version("1.0").is_some());
        assert!(check_app_version("256.0.0").is_some());
        assert!(check_app_version("1.2.65536").is_some());
    }

    #[test]
    fn proxies() {
        assert!(check_proxy("http://127.0.0.1:7890").is_none());
        assert!(check_proxy("socks5://localhost:1080").is_none());
        assert!(check_proxy("https://127.0.0.1:7890").is_some());
        assert!(check_proxy("socks5://localhost").is_some());
    }

    #[test]
    fn shortcuts() {
        assert!(check_shortcut("CmdOrCtrl+Shift+K").is_none());
        assert!(check_shortcut("Alt+F12").is_none());
        assert!(check_shortcut("K").is_some());
        assert!(check_shortcut("Ctrl+Shift").is_some());
        assert!(check_shortcut("Ctrl++").is_some());
        // Only what the packaged app can use.
        assert!(check_shortcut("CmdOrControl+Shift+F9").is_none());
        assert!(check_shortcut("CommandOrCtrl+Space").is_none());
        assert!(check_shortcut("Meta+K").is_some());
        assert!(check_shortcut("AltGr+K").is_some());
        assert!(check_shortcut("Ctrl+Return").is_some());
    }

    #[test]
    fn urls() {
        assert!(normalize_web_url("example.com").unwrap().starts_with("https://example.com"));
        assert!(normalize_web_url("file:///etc/passwd").is_err());
        assert!(normalize_web_url("javascript:alert(1)").is_err());
    }
}
