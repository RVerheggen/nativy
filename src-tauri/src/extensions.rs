//! Browser extensions for apps made from the runtime (REWRITE_PLAN.md phase 6),
//! on Windows and on macOS 15.4 or later. The owner adds unpacked extension
//! folders; Nativy reads each manifest and shows, before it is added, what the
//! extension may do (`read`), since the runtime grants an extension every
//! permission it asks for. Making the app copies the folders into its
//! `nativy/extensions` (`install`), which the runtime loads.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

/// What the editor shows about an extension before it is added.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub path: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// The sites it can read and change, in plain words ("Every site").
    pub sites: Vec<String>,
    /// What else it may do, in plain words; unknown permissions as named.
    pub permissions: Vec<String>,
}

const MANIFEST: &str = "manifest.json";

/// Reads the unpacked extension in `folder`.
pub fn read(folder: &Path) -> Result<ExtensionInfo, String> {
    let text = std::fs::read_to_string(folder.join(MANIFEST))
        .map_err(|_| format!("{} has no {MANIFEST}: choose the folder of an unpacked extension.", folder.display()))?;
    let manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("The extension's {MANIFEST} cannot be read: {e}"))?;
    let message = |key: &str| localized(folder, &manifest, manifest[key].as_str().unwrap_or_default());
    let name = message("name");
    if name.trim().is_empty() {
        return Err(format!("The extension's {MANIFEST} gives no name."));
    }
    let strings = |value: &Value| -> Vec<String> {
        value.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
    };
    // MV2 lists sites among its permissions; MV3 has host_permissions.
    let mut asked = strings(&manifest["permissions"]);
    let mut patterns: Vec<String> = asked.iter().filter(|p| is_site_pattern(p)).cloned().collect();
    asked.retain(|p| !is_site_pattern(p));
    patterns.extend(strings(&manifest["host_permissions"]));
    for script in manifest["content_scripts"].as_array().into_iter().flatten() {
        patterns.extend(strings(&script["matches"]));
    }
    let mut sites: Vec<String> = Vec::new();
    for pattern in patterns {
        let site = site_words(&pattern);
        if !sites.contains(&site) {
            sites.push(site);
        }
    }
    if sites.iter().any(|s| s == EVERY_SITE) {
        sites = vec![EVERY_SITE.into()];
    }
    let mut permissions: Vec<String> = Vec::new();
    for permission in asked {
        if let Some(words) = permission_words(&permission) {
            if !words.is_empty() && !permissions.iter().any(|p| p == words) {
                permissions.push(words.into());
            }
        }
    }
    Ok(ExtensionInfo {
        path: folder.to_string_lossy().into_owned(),
        name,
        version: manifest["version"].as_str().unwrap_or_default().into(),
        description: message("description"),
        sites,
        permissions,
    })
}

const EVERY_SITE: &str = "Every site";

fn is_site_pattern(permission: &str) -> bool {
    permission == "<all_urls>" || permission.contains("://")
}

/// `*://*.example.com/*` as `example.com and its subdomains`.
fn site_words(pattern: &str) -> String {
    if pattern == "<all_urls>" {
        return EVERY_SITE.into();
    }
    let host = pattern.split("://").nth(1).unwrap_or(pattern).split('/').next().unwrap_or_default();
    match host {
        "*" | "" => EVERY_SITE.into(),
        _ => match host.strip_prefix("*.") {
            Some(domain) => format!("{domain} and its subdomains"),
            None => host.to_string(),
        },
    }
}

/// A permission in plain words; `Some("")` for one that needs no mention,
/// the permission's own name for one not listed here.
fn permission_words(permission: &str) -> Option<&str> {
    Some(match permission {
        "activeTab" => "Act on the page you are on when you use it",
        "alarms" | "idle" | "storage" | "unlimitedStorage" | "i18n" | "runtime" => "",
        "background" => "Keep running in the background",
        "bookmarks" => "Read and change bookmarks",
        "browsingData" => "Clear browsing data",
        "clipboardRead" => "Read what you copy",
        "clipboardWrite" => "Put things on the clipboard",
        "contentSettings" => "Change which sites may use cookies, the camera and more",
        "contextMenus" | "menus" => "Add items to the right-click menu",
        "cookies" => "Read and change cookies, which keep you signed in",
        "debugger" => "Take full control of pages through the debugger",
        "declarativeNetRequest" | "declarativeNetRequestWithHostAccess" | "webRequestBlocking" => {
            "Block or change what pages load"
        }
        "declarativeNetRequestFeedback" | "webRequest" => "See every request pages make",
        "downloads" => "Start and manage downloads",
        "geolocation" => "Know your location",
        "history" => "Read and change your browsing history",
        "identity" => "Sign you in with an account through the browser",
        "management" => "Manage other extensions",
        "nativeMessaging" => "Talk to programs on your computer",
        "notifications" => "Show notifications",
        "offscreen" => "Open hidden pages of its own",
        "privacy" => "Change privacy settings",
        "proxy" => "Send the app's traffic through a proxy",
        "scripting" => "Run scripts on pages",
        "sidePanel" => "Show a side panel",
        "tabs" => "See the address and title of every page",
        "webNavigation" => "See every page you go to",
        other => other,
    })
}

/// `__MSG_key__` from the extension's default locale, else the text as is.
fn localized(folder: &Path, manifest: &Value, text: &str) -> String {
    let Some(key) = text.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")) else {
        return text.to_string();
    };
    let locale = manifest["default_locale"].as_str().unwrap_or("en");
    let messages = std::fs::read_to_string(folder.join("_locales").join(locale).join("messages.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok());
    let found = messages.as_ref().and_then(|m| {
        m.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v["message"].as_str().map(str::to_string))
    });
    found.unwrap_or_else(|| text.to_string())
}

/// A folder name for each extension inside the app, from its own folder's
/// name, made unique.
fn folder_names(sources: &[PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for source in sources {
        let base: String = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' })
            .collect();
        let base = if base.trim_matches(['-', '.']).is_empty() { "extension".to_string() } else { base };
        let mut name = base.clone();
        let mut n = 2;
        while names.iter().any(|taken| taken.eq_ignore_ascii_case(&name)) {
            name = format!("{base}-{n}");
            n += 1;
        }
        names.push(name);
    }
    names
}

/// Replaces `<config>/extensions` with copies of `sources`. Returns the
/// names of those copied; a folder that is gone or has no manifest is left
/// out and reported in the log.
pub fn install(sources: &[String], config_dir: &Path, log: &mut impl FnMut(String)) -> Result<Vec<String>, String> {
    let target = config_dir.join("extensions");
    if target.exists() {
        std::fs::remove_dir_all(&target).map_err(|e| format!("cannot replace {}: {e}", target.display()))?;
    }
    let sources: Vec<PathBuf> = sources.iter().map(PathBuf::from).collect();
    let mut copied = Vec::new();
    for (source, folder) in sources.iter().zip(folder_names(&sources)) {
        let info = match read(source) {
            Ok(info) => info,
            Err(e) => {
                log(format!("[nativy] Extensions: could not add {} ({e})", source.display()));
                continue;
            }
        };
        copy_dir(source, &target.join(&folder)).map_err(|e| format!("cannot copy the extension {}: {e}", source.display()))?;
        copied.push(info.name);
    }
    Ok(copied)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        // Version control and the system's own files are not the extension's.
        if name == ".git" || name == ".DS_Store" {
            continue;
        }
        if kind.is_dir() {
            copy_dir(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, manifest: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nativy-ext-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST), manifest).unwrap();
        dir
    }

    #[test]
    fn a_manifest_says_what_the_extension_may_do() {
        let dir = folder(
            "mv3",
            r#"{ "manifest_version": 3, "name": "__MSG_appName__", "version": "1.2", "default_locale": "en",
                 "permissions": ["storage", "tabs", "cookies", "declarativeNetRequest", "somethingNew"],
                 "host_permissions": ["*://*.example.com/*", "https://news.example/*"],
                 "content_scripts": [{ "matches": ["https://news.example/*"], "js": ["a.js"] }] }"#,
        );
        std::fs::create_dir_all(dir.join("_locales/en")).unwrap();
        std::fs::write(dir.join("_locales/en/messages.json"), r#"{ "appname": { "message": "Reader" } }"#).unwrap();
        let info = read(&dir).unwrap();
        assert_eq!((info.name.as_str(), info.version.as_str()), ("Reader", "1.2"));
        assert_eq!(info.sites, ["example.com and its subdomains", "news.example"]);
        assert_eq!(
            info.permissions,
            ["See the address and title of every page", "Read and change cookies, which keep you signed in", "Block or change what pages load", "somethingNew"]
        );
        let _ = std::fs::remove_dir_all(&dir);

        // MV2 lists sites among its permissions; any site at all is every site.
        let dir = folder("mv2", r#"{ "manifest_version": 2, "name": "Old", "version": "1", "permissions": ["<all_urls>", "https://a.example/*"] }"#);
        let info = read(&dir).unwrap();
        assert_eq!(info.sites, [EVERY_SITE]);
        assert!(info.permissions.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_without_a_manifest_is_refused() {
        let dir = std::env::temp_dir().join(format!("nativy-ext-{}-none", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read(&dir).unwrap_err().contains("no manifest.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_copies_each_folder_under_a_unique_name() {
        let a = folder("a", r#"{ "name": "A", "version": "1" }"#);
        std::fs::create_dir_all(a.join(".git")).unwrap();
        std::fs::create_dir_all(a.join("icons")).unwrap();
        std::fs::write(a.join("icons/i.png"), b"png").unwrap();
        let gone = a.with_file_name("nativy-ext-gone");
        let config = std::env::temp_dir().join(format!("nativy-ext-{}-config", std::process::id()));
        std::fs::create_dir_all(config.join("extensions/stale")).unwrap();
        let mut lines = Vec::new();
        let sources = [a.to_string_lossy().into_owned(), a.to_string_lossy().into_owned(), gone.to_string_lossy().into_owned()];
        let names = install(&sources, &config, &mut |l| lines.push(l)).unwrap();
        assert_eq!(names, ["A", "A"]);
        let base = a.file_name().unwrap().to_string_lossy().into_owned();
        assert!(config.join("extensions").join(&base).join("icons/i.png").is_file());
        assert!(config.join("extensions").join(format!("{base}-2")).join(MANIFEST).is_file());
        assert!(!config.join("extensions").join(&base).join(".git").exists());
        assert!(!config.join("extensions/stale").exists());
        assert!(lines.len() == 1 && lines[0].starts_with("[nativy] Extensions: could not add"), "{lines:?}");
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&config);
    }
}
