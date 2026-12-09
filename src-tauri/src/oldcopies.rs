//! Copies of an app still installed from an earlier pake-cli build
//! (REWRITE_PLAN.md §9; §13 items 19 and 25).
//!
//! Once an app is made from the runtime, its pake-cli copy (an MSI or NSIS
//! install on Windows, a bundle in `/Applications` on macOS, a deb or rpm
//! package on Linux) is a second app with the same name. Nativy lists the
//! ones that are surely this app: a candidate found by its name or publisher
//! counts only when the app's identifier is inside its program, which Tauri
//! keeps as plain text. So a real "Slack" is never offered because a web app
//! is called Slack, and the app made from the runtime (its identifier lives
//! in `nativy/app.json`, not in the program) never is either.
//!
//! Removing one asks first, in Nativy's page: Windows runs the copy's own
//! uninstaller without its screens (an MSI still shows its admin prompt),
//! macOS moves the bundle to the Trash, and on Linux Nativy shows the
//! package manager's command, since that needs the user's password.

use crate::models::AppEntry;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// One old copy, as the app's page shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OldCopy {
    /// What [`remove`] takes: the uninstall key, the bundle's path or the
    /// package's name.
    pub id: String,
    pub kind: Kind,
    /// The name it is installed under.
    pub name: String,
    /// Its folder, bundle or package, for the page.
    pub location: String,
    /// Linux: the command that removes it, to run in a terminal.
    pub command: Option<String>,
    /// Removing it asks for administrator rights.
    pub needs_admin: bool,
}

/// Each system finds its own kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub enum Kind {
    Msi,
    Nsis,
    MacApp,
    Deb,
    Rpm,
}

/// The old copies of `app`. None for an app that is not made from the
/// runtime yet: its pake-cli install is then the app itself.
pub fn find(app: &AppEntry) -> Vec<OldCopy> {
    if !crate::runtimeapp::is_made_from_runtime(app) {
        return Vec::new();
    }
    find_on_this_system(app)
}

/// Removes the old copy `id` of `app`, found again first, so the page can
/// name only a copy Nativy found itself.
pub fn remove(app: &AppEntry, id: &str) -> Result<(), String> {
    let copy = find(app).into_iter().find(|c| c.id == id).ok_or("That copy is no longer installed.")?;
    if let Some(command) = &copy.command {
        return Err(format!("Run this in a terminal to remove it: {command}"));
    }
    remove_copy(&copy)?;
    if find(app).iter().any(|c| c.id == id) {
        return Err("The uninstaller finished, but the old copy is still installed.".into());
    }
    Ok(())
}

/// Whether `file` holds `needle`. Programs over 512 MB are not read.
fn contains(file: &Path, needle: &[u8]) -> bool {
    if needle.is_empty() || std::fs::metadata(file).map_or(true, |m| !m.is_file() || m.len() > 512 * 1024 * 1024) {
        return false;
    }
    std::fs::read(file).is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle))
}

/// A folder or bundle the runtime made: it has a `nativy/app.json`.
fn made_from_runtime(installed: &Path) -> bool {
    crate::runtimeapp::config_dir_of(installed).join("app.json").is_file()
}

// ----- Windows -------------------------------------------------------------

/// One entry of Windows' list of installed programs (an Uninstall key).
#[derive(Debug, Clone, Default)]
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
struct Entry {
    key: String,
    /// In HKEY_LOCAL_MACHINE: installed for every user.
    machine: bool,
    display_name: String,
    publisher: String,
    install_location: String,
    display_icon: String,
    uninstall: String,
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
impl Entry {
    /// An MSI's entry is keyed by its product code and uninstalls through
    /// msiexec; Tauri's NSIS entry is keyed by the product name.
    fn is_msi(&self) -> bool {
        self.key.starts_with('{') && self.uninstall.to_ascii_lowercase().contains("msiexec")
    }

    /// The programs this entry may have installed.
    fn programs(&self, program_files: &[PathBuf]) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let icon = unquote(self.display_icon.split(',').next().unwrap_or_default());
        if icon.to_ascii_lowercase().ends_with(".exe") {
            found.push(PathBuf::from(icon));
        }
        let mut folders = Vec::new();
        let location = unquote(&self.install_location);
        if !location.is_empty() {
            folders.push(PathBuf::from(location));
        }
        // Tauri's MSI records no folder: it installs to Program Files\<name>
        // unless the user picked another, which is then not found.
        if self.is_msi() && !self.display_name.is_empty() {
            folders.extend(program_files.iter().map(|p| p.join(&self.display_name)));
        }
        for folder in folders {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.ends_with(".exe") && !name.starts_with("uninstall") && !found.contains(&path) {
                    found.push(path);
                }
            }
        }
        found
    }
}

fn unquote(text: &str) -> &str {
    text.trim().trim_matches('"').trim()
}

/// The entries that are old copies of `app`.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn windows_copies(app: &AppEntry, entries: &[Entry], program_files: &[PathBuf]) -> Vec<OldCopy> {
    let mut copies: Vec<OldCopy> = Vec::new();
    for entry in entries {
        // Tauri's publisher is the identifier's second part ("nativy").
        let candidate = entry.publisher.eq_ignore_ascii_case("nativy") || entry.display_name == app.name;
        if !candidate || copies.iter().any(|c| c.id == entry.key) {
            continue;
        }
        let program = entry.programs(program_files).into_iter().find(|exe| {
            !exe.parent().is_some_and(made_from_runtime) && contains(exe, app.identifier.as_bytes())
        });
        if let Some(program) = program {
            copies.push(OldCopy {
                id: entry.key.clone(),
                kind: if entry.is_msi() { Kind::Msi } else { Kind::Nsis },
                name: if entry.display_name.is_empty() { app.name.clone() } else { entry.display_name.clone() },
                location: program.parent().unwrap_or(&program).display().to_string(),
                command: None,
                needs_admin: entry.machine || entry.is_msi(),
            });
        }
    }
    copies
}

/// The NSIS uninstaller in an entry's uninstall command.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn uninstaller_of(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            let end = command.to_ascii_lowercase().find(".exe")? + 4;
            &command[..end]
        }
    };
    Some(PathBuf::from(program))
}

#[cfg(windows)]
fn find_on_this_system(app: &AppEntry) -> Vec<OldCopy> {
    let program_files: Vec<PathBuf> = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    windows_copies(app, &registry::entries(), &program_files)
}

#[cfg(windows)]
fn remove_copy(copy: &OldCopy) -> Result<(), String> {
    match copy.kind {
        Kind::Msi => {
            // Basic UI: a progress bar, and the admin prompt a per-machine
            // MSI needs.
            let status = std::process::Command::new("msiexec")
                .args(["/x", &copy.id, "/qb", "/norestart"])
                .status()
                .map_err(|e| format!("Could not start Windows Installer: {e}"))?;
            match status.code() {
                Some(0 | 3010) => Ok(()),
                Some(1602) => Err("The uninstall was cancelled.".into()),
                Some(code) => Err(format!("The uninstaller failed (code {code}).")),
                None => Err("The uninstaller stopped.".into()),
            }
        }
        Kind::Nsis => {
            let entry = registry::entries().into_iter().find(|e| e.key == copy.id).ok_or("That copy is no longer installed.")?;
            let uninstaller = uninstaller_of(&entry.uninstall).ok_or("Its uninstall command could not be read.")?;
            let folder = uninstaller.parent().ok_or("Its uninstall command could not be read.")?.to_path_buf();
            // `_?=` runs the uninstaller in place, so it can be waited for;
            // it then leaves itself behind, removed below.
            let code = registry::run_and_wait(&uninstaller, &format!("/S _?={}", folder.display()))?;
            if code != 0 {
                return Err(format!("The uninstaller failed (code {code})."));
            }
            let _ = std::fs::remove_file(&uninstaller);
            let _ = std::fs::remove_dir(&folder);
            Ok(())
        }
        _ => Err("This kind of copy is not removed on Windows.".into()),
    }
}

#[cfg(windows)]
mod registry {
    use super::Entry;
    use std::path::Path;
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
        KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_SAM_FLAGS, RRF_RT_REG_SZ,
    };
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

    /// Every Uninstall entry: the user's, and the machine's 64- and 32-bit
    /// lists.
    pub fn entries() -> Vec<Entry> {
        let mut found = Vec::new();
        let lists = [
            (HKEY_CURRENT_USER, false, REG_SAM_FLAGS(0)),
            (HKEY_LOCAL_MACHINE, true, KEY_WOW64_64KEY),
            (HKEY_LOCAL_MACHINE, true, KEY_WOW64_32KEY),
        ];
        for (root, machine, view) in lists {
            let mut key = HKEY::default();
            // SAFETY: a valid root and an out pointer to a key handle.
            if unsafe { RegOpenKeyExW(root, &HSTRING::from(UNINSTALL), None, KEY_READ | view, &mut key) } != ERROR_SUCCESS {
                continue;
            }
            for index in 0.. {
                let mut name = [0u16; 256];
                let mut length = name.len() as u32;
                // SAFETY: `name` holds `length` characters.
                let status = unsafe {
                    RegEnumKeyExW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None)
                };
                if status != ERROR_SUCCESS {
                    break;
                }
                let sub = String::from_utf16_lossy(&name[..length as usize]);
                let value = |name: &str| text(key, &sub, name);
                found.push(Entry {
                    machine,
                    display_name: value("DisplayName"),
                    publisher: value("Publisher"),
                    install_location: value("InstallLocation"),
                    display_icon: value("DisplayIcon"),
                    uninstall: value("UninstallString"),
                    key: sub,
                });
            }
            // SAFETY: opened above.
            let _ = unsafe { RegCloseKey(key) };
        }
        found
    }

    /// A string value, or "" when there is none.
    fn text(key: HKEY, sub: &str, name: &str) -> String {
        let (sub, name) = (HSTRING::from(sub), HSTRING::from(name));
        let mut size = 0u32;
        // SAFETY: asks only for the size.
        if unsafe { RegGetValueW(key, &sub, &name, RRF_RT_REG_SZ, None, None, Some(&mut size)) } != ERROR_SUCCESS {
            return String::new();
        }
        let mut buffer = vec![0u16; size as usize / 2 + 1];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: `buffer` holds `size` bytes.
        let status = unsafe {
            RegGetValueW(key, &sub, &name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size))
        };
        if status != ERROR_SUCCESS {
            return String::new();
        }
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    }

    /// Runs `program` hidden and waits for its exit code. Through the shell,
    /// so an uninstaller that needs administrator rights gets its prompt.
    pub fn run_and_wait(program: &Path, parameters: &str) -> Result<u32, String> {
        let file = HSTRING::from(program.as_os_str());
        let parameters = HSTRING::from(parameters);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpFile: windows::core::PCWSTR(file.as_ptr()),
            lpParameters: windows::core::PCWSTR(parameters.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: `info` and the strings it points to outlive the call.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| format!("Could not start the uninstaller: {}", e.message()))?;
        if info.hProcess.is_invalid() {
            return Err("Could not start the uninstaller.".into());
        }
        let mut code = 0u32;
        // SAFETY: a process handle ShellExecuteExW returned; closed after.
        unsafe {
            WaitForSingleObject(info.hProcess, INFINITE);
            let read = GetExitCodeProcess(info.hProcess, &mut code);
            let _ = CloseHandle(info.hProcess);
            read.map_err(|e| format!("The uninstaller's result could not be read: {}", e.message()))?;
        }
        Ok(code)
    }
}

// ----- macOS ---------------------------------------------------------------

/// The string value of `key` in an XML property list.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn plist_string(plist: &str, key: &str) -> Option<String> {
    let after = &plist[plist.find(&format!("<key>{key}</key>"))?..];
    let start = after.find("<string>")? + "<string>".len();
    let end = after[start..].find("</string>")?;
    Some(after[start..start + end].trim().to_string())
}

/// The bundles in `folders` with `app`'s identifier.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn mac_copies(app: &AppEntry, folders: &[PathBuf]) -> Vec<OldCopy> {
    let mut copies = Vec::new();
    for folder in folders {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let bundle = entry.path();
            if bundle.extension() != Some("app".as_ref()) || made_from_runtime(&bundle) {
                continue;
            }
            let plist = std::fs::read_to_string(bundle.join("Contents").join("Info.plist")).unwrap_or_default();
            if plist_string(&plist, "CFBundleIdentifier").as_deref() == Some(app.identifier.as_str()) {
                copies.push(OldCopy {
                    id: bundle.display().to_string(),
                    kind: Kind::MacApp,
                    name: bundle.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
                    location: bundle.display().to_string(),
                    command: None,
                    needs_admin: false,
                });
            }
        }
    }
    copies
}

#[cfg(target_os = "macos")]
fn find_on_this_system(app: &AppEntry) -> Vec<OldCopy> {
    let mut folders = vec![PathBuf::from("/Applications")];
    if let Some(home) = std::env::var_os("HOME") {
        folders.push(PathBuf::from(home).join("Applications"));
    }
    mac_copies(app, &folders)
}

#[cfg(target_os = "macos")]
fn remove_copy(copy: &OldCopy) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&copy.id));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| format!("Could not move it to the Trash: {}", e.localizedDescription()))
}

// ----- Linux ---------------------------------------------------------------

/// The package names a pake-cli build of `name` may have.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn package_names(name: &str) -> Vec<String> {
    let base = crate::validate::linux_package_name(name);
    if base.is_empty() {
        return Vec::new();
    }
    vec![format!("pake-{base}"), base]
}

/// A package with these `files` is an old copy when a program it puts in a
/// `bin` folder holds the app's identifier.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn linux_copy(app: &AppEntry, kind: Kind, package: &str, files: &[PathBuf]) -> Option<OldCopy> {
    let program = files.iter().find(|f| {
        f.parent().and_then(Path::file_name).is_some_and(|d| d == "bin") && contains(f, app.identifier.as_bytes())
    })?;
    let command = match kind {
        Kind::Deb => format!("sudo apt remove {package}"),
        _ => format!("sudo dnf remove {package}"),
    };
    Some(OldCopy {
        id: package.to_string(),
        kind,
        name: package.to_string(),
        location: program.display().to_string(),
        command: Some(command),
        needs_admin: true,
    })
}

#[cfg(target_os = "linux")]
fn find_on_this_system(app: &AppEntry) -> Vec<OldCopy> {
    let output = |program: &str, args: &[&str]| {
        std::process::Command::new(program)
            .args(args)
            .stderr(std::process::Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let lines = |text: String| text.lines().map(PathBuf::from).collect::<Vec<_>>();
    let mut copies = Vec::new();
    for package in package_names(&app.name) {
        let deb = output("dpkg-query", &["-W", "-f=${Status}", &package]).is_some_and(|s| s.contains("install ok installed"));
        if deb {
            if let Some(copy) = output("dpkg", &["-L", &package]).map(lines).and_then(|f| linux_copy(app, Kind::Deb, &package, &f)) {
                copies.push(copy);
                continue;
            }
        }
        if output("rpm", &["-q", &package]).is_some() {
            if let Some(copy) = output("rpm", &["-ql", &package]).map(lines).and_then(|f| linux_copy(app, Kind::Rpm, &package, &f)) {
                copies.push(copy);
            }
        }
    }
    copies
}

#[cfg(target_os = "linux")]
fn remove_copy(copy: &OldCopy) -> Result<(), String> {
    Err(format!("Run this in a terminal to remove it: {}", copy.command.as_deref().unwrap_or_default()))
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn find_on_this_system(_app: &AppEntry) -> Vec<OldCopy> {
    Vec::new()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn remove_copy(_copy: &OldCopy) -> Result<(), String> {
    Err("Old copies are not removed on this system.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> AppEntry {
        serde_json::from_value(serde_json::json!({
            "id": "x", "name": "Twitch", "identifier": "app.nativy.a16f853d64816", "url": "https://twitch.tv",
            "source": "web", "status": "ready", "createdAt": 0, "updatedAt": 0, "options": {}
        }))
        .unwrap()
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nativy-oldcopies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A program as Tauri builds it: the identifier among other config text.
    fn program(path: &Path, identifier: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("MZ\0\0Twitchpake-twitch1.0.0{identifier}pake-tray\0")).unwrap();
    }

    #[test]
    fn a_windows_copy_counts_only_with_the_apps_identifier_inside() {
        let root = temp("windows");
        let program_files = root.join("Program Files");
        // Tauri's MSI: keyed by product code, folder not recorded.
        program(&program_files.join("Twitch").join("pake-twitch.exe"), "app.nativy.a16f853d64816");
        // NSIS, per user, with its folder and uninstaller.
        let nsis = root.join("Local").join("Twitch Old");
        program(&nsis.join("pake-twitch.exe"), "app.nativy.a16f853d64816");
        std::fs::write(nsis.join("uninstall.exe"), "app.nativy.a16f853d64816").unwrap();
        // Another program called Twitch, and another Nativy app.
        program(&root.join("Real").join("Twitch.exe"), "tv.twitch.desktop");
        program(&root.join("Other").join("pake-mail.exe"), "app.nativy.mail");
        // The app made from the runtime: its identifier is in nativy/app.json.
        let runtime = root.join("Nativy Apps").join("Twitch");
        program(&runtime.join("Twitch.exe"), "app.nativy.a16f853d64816");
        std::fs::create_dir_all(runtime.join("nativy")).unwrap();
        std::fs::write(runtime.join("nativy").join("app.json"), "{}").unwrap();

        let entry = |key: &str, name: &str, publisher: &str, location: &Path, uninstall: &str, machine: bool| Entry {
            key: key.into(),
            machine,
            display_name: name.into(),
            publisher: publisher.into(),
            install_location: if location.as_os_str().is_empty() { String::new() } else { format!("\"{}\"", location.display()) },
            display_icon: String::new(),
            uninstall: uninstall.into(),
        };
        let msi_key = "{8EE9DD23-9EE8-41E8-B15E-FE219D5339DB}";
        let entries = [
            entry(msi_key, "Twitch", "nativy", Path::new(""), &format!("MsiExec.exe /X{msi_key}"), true),
            entry("Twitch Old", "Twitch Old", "nativy", &nsis, &format!("\"{}\"", nsis.join("uninstall.exe").display()), false),
            entry("Twitch", "Twitch", "Twitch Interactive", &root.join("Real"), "x", false),
            entry("Mail", "Mail", "nativy", &root.join("Other"), "x", false),
            entry("Twitch Runtime", "Twitch", "Made with Nativy", &runtime, "x", false),
        ];
        let copies = windows_copies(&app(), &entries, std::slice::from_ref(&program_files));
        assert_eq!(copies.len(), 2, "{copies:?}");
        assert_eq!((copies[0].id.as_str(), copies[0].kind, copies[0].needs_admin), (msi_key, Kind::Msi, true));
        assert_eq!(copies[0].location, program_files.join("Twitch").display().to_string());
        assert_eq!((copies[1].id.as_str(), copies[1].kind, copies[1].needs_admin), ("Twitch Old", Kind::Nsis, false));
        assert_eq!(copies[1].name, "Twitch Old");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn windows_list_of_installed_programs_is_read() {
        let entries = registry::entries();
        assert!(entries.iter().any(|e| !e.display_name.is_empty() && !e.uninstall.is_empty()), "{} entries", entries.len());
        assert!(entries.iter().any(|e| e.machine) && entries.iter().any(|e| e.is_msi()), "no machine-wide MSI entries");
    }

    #[test]
    fn the_uninstaller_is_read_from_its_command() {
        assert_eq!(uninstaller_of(r#""C:\Apps\Twitch\uninstall.exe""#), Some(PathBuf::from(r"C:\Apps\Twitch\uninstall.exe")));
        assert_eq!(uninstaller_of(r"C:\Apps\Twitch\uninstall.exe /S"), Some(PathBuf::from(r"C:\Apps\Twitch\uninstall.exe")));
        assert_eq!(uninstaller_of("msiexec"), None);
    }

    #[test]
    fn a_mac_copy_is_a_bundle_with_the_apps_identifier() {
        let root = temp("mac");
        let bundle = |name: &str, identifier: &str| {
            let contents = root.join(name).join("Contents");
            std::fs::create_dir_all(&contents).unwrap();
            let plist = format!(
                "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n  <key>CFBundleName</key>\n  <string>Twitch</string>\n  <key>CFBundleIdentifier</key>\n  <string>{identifier}</string>\n</dict>\n</plist>\n"
            );
            std::fs::write(contents.join("Info.plist"), plist).unwrap();
            root.join(name)
        };
        let old = bundle("Twitch.app", "app.nativy.a16f853d64816");
        bundle("Twitch Desktop.app", "tv.twitch.desktop");
        let made = bundle("Twitch 2.app", "app.nativy.a16f853d64816");
        std::fs::create_dir_all(made.join("Contents").join("Resources").join("nativy")).unwrap();
        std::fs::write(made.join("Contents").join("Resources").join("nativy").join("app.json"), "{}").unwrap();

        let copies = mac_copies(&app(), &[root.clone(), root.join("missing")]);
        assert_eq!(copies.len(), 1, "{copies:?}");
        assert_eq!((copies[0].id.clone(), copies[0].kind, copies[0].name.as_str()), (old.display().to_string(), Kind::MacApp, "Twitch"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_linux_package_counts_when_its_program_holds_the_identifier() {
        let root = temp("linux");
        let ours = root.join("usr").join("bin").join("pake-twitch");
        program(&ours, "app.nativy.a16f853d64816");
        let theirs = root.join("usr").join("bin").join("twitch");
        program(&theirs, "tv.twitch.desktop");
        let desktop = root.join("usr").join("share").join("applications").join("twitch.desktop");
        program(&desktop, "app.nativy.a16f853d64816");

        let copy = linux_copy(&app(), Kind::Deb, "twitch", &[desktop.clone(), ours.clone()]).unwrap();
        assert_eq!(copy.command.as_deref(), Some("sudo apt remove twitch"));
        assert_eq!(copy.location, ours.display().to_string());
        assert_eq!(linux_copy(&app(), Kind::Rpm, "twitch", &[ours]).unwrap().command.as_deref(), Some("sudo dnf remove twitch"));
        assert!(linux_copy(&app(), Kind::Deb, "twitch", &[theirs, desktop]).is_none());
        assert_eq!(package_names("My Mail"), ["pake-my-mail", "my-mail"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_app_not_made_from_the_runtime_has_no_old_copies() {
        // Its pake-cli install is the app itself.
        assert!(find(&app()).is_empty());
    }

    #[test]
    fn the_plist_reader_takes_the_value_after_its_key() {
        let plist = "<key>CFBundleName</key><string>A</string><key>CFBundleIdentifier</key>\n\t<string> b.c </string>";
        assert_eq!(plist_string(plist, "CFBundleIdentifier").as_deref(), Some("b.c"));
        assert_eq!(plist_string(plist, "Missing"), None);
    }
}
