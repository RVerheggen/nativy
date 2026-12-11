//! A macOS app made from Nativy's runtime (REWRITE_PLAN.md section 5): the
//! bundle's `Info.plist` and entitlements, signing with Nativy's own
//! identity (`macsign`), and Launch Services. The text is built on every
//! platform, so every platform's tests cover it; the tools run on macOS only.
#![cfg_attr(not(target_os = "macos"), allow(unused_variables))]

use crate::models::AppEntry;
use std::path::Path;

/// The bundle's `Info.plist`: what Tauri's bundler writes for a pake-cli
/// build, with the keys of the runtime's own `Info.plist` (Pake's).
pub fn info_plist(app: &AppEntry, executable: &str, has_icon: bool) -> String {
    let version = match app.options.app_version.trim() {
        "" => "1.0.0",
        v => v,
    };
    let mut keys = vec![
        ("CFBundleDevelopmentRegion", string("en")),
        ("CFBundleDisplayName", string(&app.name)),
        ("CFBundleExecutable", string(executable)),
        ("CFBundleIdentifier", string(&app.identifier)),
        ("CFBundleInfoDictionaryVersion", string("6.0")),
        ("CFBundleName", string(&app.name)),
        ("CFBundlePackageType", string("APPL")),
        ("CFBundleShortVersionString", string(version)),
        ("CFBundleVersion", string(version)),
        ("LSApplicationCategoryType", string("public.app-category.productivity")),
        ("LSMinimumSystemVersion", string("10.13")),
        ("NSHighResolutionCapable", "<true/>".to_string()),
        ("NSRequiresAquaSystemAppearance", "<false/>".to_string()),
        ("NSSupportsAutomaticGraphicsSwitching", "<true/>".to_string()),
        ("NSLocationWhenInUseUsageDescription", string(&format!("{} asks for your location for a web page.", app.name))),
        // Pake's: pages load over plain http too.
        ("NSAppTransportSecurity", "<dict>\n\t\t<key>NSAllowsArbitraryLoads</key>\n\t\t<true/>\n\t</dict>".to_string()),
    ];
    if has_icon {
        keys.push(("CFBundleIconFile", string("AppIcon")));
    }
    if app.options.camera {
        keys.push(("NSCameraUsageDescription", string(&format!("{} asks to use the camera for a web page.", app.name))));
    }
    if app.options.microphone {
        keys.push(("NSMicrophoneUsageDescription", string(&format!("{} asks to use the microphone for a web page.", app.name))));
    }
    keys.sort_by_key(|(key, _)| *key);
    plist(&keys)
}

/// The entitlements the app is signed with. The hardened runtime blocks the
/// camera and microphone unless the app is entitled to them.
pub fn entitlements(app: &AppEntry) -> String {
    let mut keys = Vec::new();
    if app.options.camera {
        keys.push(("com.apple.security.device.camera", "<true/>".to_string()));
    }
    if app.options.microphone {
        keys.push(("com.apple.security.device.audio-input", "<true/>".to_string()));
    }
    plist(&keys)
}

fn plist(keys: &[(&str, String)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    for (key, value) in keys {
        out.push_str(&format!("\t<key>{}</key>\n\t{value}\n", escape(key)));
    }
    out.push_str("</dict>\n</plist>\n");
    out
}

fn string(text: &str) -> String {
    format!("<string>{}</string>", escape(text))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// Sign the bundle last, after every file is in place, with the hardened
/// runtime. With Nativy's identity (`macsign`, in `signing`) a rebuilt app
/// keeps its camera, microphone and keychain permissions; without one it is
/// signed ad hoc, as Pake does.
pub fn sign(bundle: &Path, entitlements: &Path, signing: Option<&Path>, log: &mut impl FnMut(String)) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let identity = match signing.map(crate::macsign::prepare) {
            Some(Ok(identity)) => Some(identity),
            Some(Err(e)) => {
                log(format!("[nativy] Signing: {e} The app is signed ad hoc instead."));
                None
            }
            None => None,
        };
        let mut cmd = std::process::Command::new("codesign");
        cmd.args(["--force", "--options", "runtime", "--entitlements"]).arg(entitlements);
        match &identity {
            Some(identity) => {
                cmd.arg("--sign").arg(&identity.hash).arg("--keychain").arg(&identity.keychain);
                let made = if identity.created { ", made on this Mac just now" } else { "" };
                log(format!("[nativy] Signing as \"{}\" ({}{made}).", crate::macsign::NAME, identity.hash));
            }
            None => {
                cmd.args(["--sign", "-"]);
            }
        }
        let out = cmd.arg(bundle).output().map_err(|e| format!("cannot run codesign: {e}"))?;
        if !out.status.success() {
            return Err(format!("codesign failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
const LSREGISTER: &str =
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

/// Show the app in Launchpad and Spotlight at once, not at the next scan.
pub fn register(bundle: &Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new(LSREGISTER).arg("-f").arg(bundle).output();
}

pub fn unregister(bundle: &Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new(LSREGISTER).arg("-u").arg(bundle).output();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> AppEntry {
        let mut a: AppEntry = serde_json::from_value(serde_json::json!({
            "id": "x", "name": "Tom & Jerry's <Notes>", "identifier": "app.nativy.notes", "url": "https://example.com",
            "source": "web", "status": "draft", "createdAt": 0, "updatedAt": 0, "options": {}
        }))
        .unwrap();
        a.options.app_version = "2.1.0".into();
        a
    }

    #[test]
    fn info_plist_names_the_app_and_escapes_its_text() {
        let plist = info_plist(&app(), "Tom & Jerry's _Notes_", true);
        assert!(plist.contains("<key>CFBundleIdentifier</key>\n\t<string>app.nativy.notes</string>"));
        assert!(plist.contains("<string>Tom &amp; Jerry&apos;s &lt;Notes&gt;</string>"));
        assert!(plist.contains("<key>CFBundleShortVersionString</key>\n\t<string>2.1.0</string>"));
        assert!(plist.contains("<key>CFBundleIconFile</key>\n\t<string>AppIcon</string>"));
        assert!(!plist.contains("NSCameraUsageDescription"));
        assert_eq!(plist.matches("<key>").count(), plist.matches("</key>").count());
    }

    #[test]
    fn camera_and_microphone_come_with_their_entitlements() {
        let mut a = app();
        assert!(!entitlements(&a).contains("<key>"));
        a.options.camera = true;
        a.options.microphone = true;
        assert!(info_plist(&a, "Notes", false).contains("NSCameraUsageDescription"));
        assert!(info_plist(&a, "Notes", false).contains("NSMicrophoneUsageDescription"));
        let e = entitlements(&a);
        assert!(e.contains("com.apple.security.device.camera") && e.contains("com.apple.security.device.audio-input"));
    }
}
