//! A Linux app made from Nativy's runtime (REWRITE_PLAN.md section 5): its
//! menu entry, a `.desktop` file in `~/.local/share/applications`. The text
//! is built on every platform, so every platform's tests cover it.
#![cfg_attr(not(target_os = "linux"), allow(unused_variables))]

use crate::models::AppEntry;
use std::path::Path;

/// The app's `.desktop` entry. The icon is named after the identifier (in
/// `hicolor`), and so is the program, which GTK takes the window's class
/// from: `StartupWMClass` ties the window to this entry.
pub fn desktop_entry(app: &AppEntry, exe: &Path, has_icon: bool) -> String {
    let mut out = String::from("[Desktop Entry]\nType=Application\n");
    out.push_str(&format!("Name={}\n", value(&app.name)));
    out.push_str("Comment=Made with Nativy\n");
    out.push_str(&format!("Exec={}\n", exec_argument(&exe.to_string_lossy())));
    if has_icon {
        out.push_str(&format!("Icon={}\n", app.identifier));
    }
    out.push_str("Terminal=false\nCategories=Network;WebBrowser;\n");
    out.push_str(&format!("StartupWMClass={}\n", app.identifier));
    out.push_str(&format!("X-Nativy-Identifier={}\n", app.identifier));
    out
}

/// A value of a `.desktop` key: one line, with `\` written as `\\`.
fn value(text: &str) -> String {
    text.replace('\\', "\\\\").replace(['\n', '\r'], " ")
}

/// A program path for `Exec`: quoted, with the characters the spec reserves
/// inside quotes escaped, and `%` (a field code) doubled.
fn exec_argument(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    // The file is read as a string value first, which unescapes `\\`.
    value(&quoted)
}

/// Make desktops notice a new or removed entry at once, where the tool is
/// installed; most watch the folder anyway.
pub fn refresh_menu(applications: &Path) {
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("update-desktop-database").arg(applications).output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_quotes_its_program_and_matches_the_window_class() {
        let app: AppEntry = serde_json::from_value(serde_json::json!({
            "id": "x", "name": "Notes\nPlus", "identifier": "app.nativy.notes", "url": "https://example.com",
            "source": "web", "status": "draft", "createdAt": 0, "updatedAt": 0, "options": {}
        }))
        .unwrap();
        let entry = desktop_entry(&app, Path::new("/home/me/50% \"off\"/app.nativy.notes"), true);
        assert!(entry.contains("Name=Notes Plus\n"));
        assert!(entry.contains("Exec=\"/home/me/50%% \\\\\"off\\\\\"/app.nativy.notes\"\n"), "{entry}");
        assert!(entry.contains("Icon=app.nativy.notes\n"));
        assert!(entry.contains("StartupWMClass=app.nativy.notes\n"));
        assert!(!desktop_entry(&app, Path::new("/a"), false).contains("Icon="));
    }
}
