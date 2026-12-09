//! An app's login item (Open at sign-in), written by Nativy when it makes the
//! app and kept in step by the app itself each time it starts (the runtime's
//! `app/autostart.rs`). Nativy writes it too because a remade or renamed app
//! has a new path and may not be opened before the next sign-in. The forms
//! are the runtime's, byte for byte, so the app finds nothing to change: a
//! LaunchAgent on macOS, an XDG autostart entry on Linux, a value of the
//! user's Run key on Windows, each named by the app's identifier.

use std::path::Path;

use crate::runtimeapp::Places;

/// Writes the login item for `executable`, or removes it when `enabled` is
/// false. A path an autostart entry cannot carry gets none, as in the app.
pub fn sync(places: &Places, identifier: &str, name: &str, executable: &Path, enabled: bool) -> Result<(), String> {
    if !enabled {
        places.remove_login_item(identifier);
        return Ok(());
    }
    let file = |file_name: String, content: Option<String>| -> Result<(), String> {
        let path = places.login_items.join(file_name);
        let Some(content) = content else {
            places.remove_login_item(identifier);
            return Ok(());
        };
        std::fs::create_dir_all(&places.login_items).map_err(|e| e.to_string())?;
        crate::util::atomic_write(&path, content.as_bytes()).map_err(|e| format!("cannot write {}: {e}", path.display()))
    };
    match places.os {
        "macos" => file(format!("{identifier}.plist"), Some(launch_agent(identifier, executable))),
        "linux" => file(format!("{identifier}.desktop"), autostart_entry(name, executable)),
        _ => {
            #[cfg(windows)]
            if places.login_items.as_os_str().is_empty() {
                return crate::winbrand::set_login_item(identifier, executable);
            }
            Ok(())
        }
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A LaunchAgent that starts the app's own executable once at login.
pub fn launch_agent(identifier: &str, executable: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#,
        xml_escape(identifier),
        xml_escape(&executable.to_string_lossy())
    )
}

/// A desktop-entry string value: the format unescapes backslash sequences first.
fn entry_value(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

/// An XDG autostart entry, or None for a path the Exec key cannot carry (`=`,
/// a control character). See the runtime's `autostart_entry` for the quoting.
pub fn autostart_entry(name: &str, executable: &Path) -> Option<String> {
    let path = executable.to_string_lossy();
    if path.contains('=') || path.chars().any(char::is_control) {
        return None;
    }
    let mut quoted = String::with_capacity(path.len() + 2);
    quoted.push('"');
    for character in path.chars() {
        match character {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(character);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    let command = if path.contains('%') { format!("/usr/bin/env -- {}", entry_value(&quoted)) } else { entry_value(&quoted) };
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    Some(format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={command}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        entry_value(&name)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The runtime writes the same forms when the app starts; were they to
    /// differ, every start would rewrite the item. Its source must still
    /// hold the templates used here.
    #[test]
    fn the_forms_are_the_runtimes() {
        let runtime = include_str!("../../runtime/src-tauri/src/app/autostart.rs").replace("\r\n", "\n");
        let plist = launch_agent("{}", Path::new("{}"));
        assert!(runtime.contains(&format!("r#\"{plist}\"#")), "the runtime's LaunchAgent changed");
        for part in [
            "\"[Desktop Entry]\\nType=Application\\nName={}\\nExec={command}\\nTerminal=false\\nX-GNOME-Autostart-enabled=true\\n\"",
            "'\"' | '`' | '$' | '\\\\' => {",
            "'%' => quoted.push_str(\"%%\")",
            "format!(\"/usr/bin/env -- {}\", entry_value(&quoted))",
            "path.contains('=') || path.chars().any(char::is_control)",
        ] {
            assert!(runtime.contains(part), "the runtime's autostart entry changed: {part}");
        }
    }

    /// Sets and removes a throwaway value in the real Run key.
    #[cfg(windows)]
    #[test]
    #[ignore = "writes the user's Run key"]
    fn the_run_value_is_the_quoted_path_and_goes_again() {
        let identifier = format!("app.nativy.test.p{}", std::process::id());
        let places = Places::new(Path::new("unused"), Path::new("unused"));
        let read = || {
            let out = std::process::Command::new("reg")
                .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", &identifier])
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        sync(&places, &identifier, "A", Path::new(r"C:\Apps\A B\A.exe"), true).unwrap();
        let set = read();
        sync(&places, &identifier, "A", Path::new(r"C:\Apps\A B\A.exe"), false).unwrap();
        assert!(set.contains(r#"REG_SZ    "C:\Apps\A B\A.exe""#), "{set}");
        assert!(!read().contains(&identifier));
    }

    #[test]
    fn items_are_written_for_the_app_and_removed_when_off() {
        let root = std::env::temp_dir().join(format!("nativy-loginitem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for os in ["macos", "linux"] {
            let places = Places::in_folder(os, &root.join(os));
            let file = places.login_items.join(if os == "macos" { "app.nativy.x.plist" } else { "app.nativy.x.desktop" });
            sync(&places, "app.nativy.x", "Q&A", Path::new("/apps/Q&A"), true).unwrap();
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.contains(if os == "macos" { "<string>/apps/Q&amp;A</string>" } else { "Exec=\"/apps/Q&A\"" }), "{text}");
            sync(&places, "app.nativy.x", "Q&A", Path::new("/apps/Q&A"), false).unwrap();
            assert!(!file.exists());
        }
        // A path an entry cannot carry leaves none, not a broken one.
        let places = Places::in_folder("linux", &root.join("odd"));
        sync(&places, "app.nativy.x", "A", Path::new("/apps/a=b"), true).unwrap();
        assert!(!places.login_items.join("app.nativy.x.desktop").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
