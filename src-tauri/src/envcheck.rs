//! Build-environment pre-flight. pake-cli only checks for Rust, so missing
//! Node, MSVC, WebView2, Xcode tools or WebKitGTK otherwise surface as an
//! opaque build failure (FEATURE_AUDIT §4).

use crate::models::{CheckStatus, EnvCheck, EnvReport, Settings};
use crate::pake;
use crate::store::Paths;
use crate::util;

fn check(id: &str, label: &str, status: CheckStatus, detail: impl Into<String>, hint: Option<&str>) -> EnvCheck {
    EnvCheck { id: id.into(), label: label.into(), status, detail: detail.into(), hint: hint.map(Into::into), fix: None }
}

fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let mut parts = text[start..].split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty());
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next().and_then(|p| p.parse().ok()).unwrap_or(0)))
}

fn node() -> EnvCheck {
    let label = "Node.js 22.12 or newer";
    let hint = Some("Install the current Node.js LTS from nodejs.org.");
    let Some(path) = util::which("node") else {
        return check("node", label, CheckStatus::Missing, "Not found on PATH.", hint);
    };
    let version = util::run_capture(&path, &["--version"]).unwrap_or_default();
    match parse_version(&version) {
        Some(v) if v >= (22, 12, 0) => check("node", label, CheckStatus::Ok, version, None),
        Some(_) => check("node", label, CheckStatus::Missing, format!("{version} is too old."), hint),
        None => check("node", label, CheckStatus::Warning, "Could not read the version.", hint),
    }
}

fn tool(id: &str, label: &str, program: &str, hint: &str) -> EnvCheck {
    match util::which(program) {
        Some(path) => {
            let version = util::run_capture(&path, &["--version"]).unwrap_or_else(|| "found".into());
            check(id, label, CheckStatus::Ok, version, None)
        }
        None => check(id, label, CheckStatus::Missing, "Not found on PATH.", Some(hint)),
    }
}

fn pake_cli(settings: &Settings) -> (EnvCheck, String) {
    let label = format!("pake-cli {}", pake::PAKE_CLI_VERSION);
    match pake::resolve_cli(settings) {
        Ok(cli) => {
            let detail = if cli.display.starts_with("npx") {
                format!("Runs through {}; the first build downloads it.", cli.display)
            } else {
                format!("Uses {}.", cli.display)
            };
            (check("pake", &label, CheckStatus::Ok, detail, None), cli.display)
        }
        Err(err) => (
            check("pake", &label, CheckStatus::Missing, err.message, err.hint.as_deref()),
            String::new(),
        ),
    }
}

fn build_lock(paths: &Paths) -> EnvCheck {
    let lock = paths.build_lock();
    let label = "Build cache lock";
    if !lock.exists() {
        return check("lock", label, CheckStatus::Ok, "No lock held.", None);
    }
    if pake::lock_is_stale(&lock) {
        let mut c = check(
            "lock",
            label,
            CheckStatus::Missing,
            format!("A stopped build left {} behind; every build would fail.", lock.display()),
            Some("Clear it; no build is using it."),
        );
        c.fix = Some("clear-lock".into());
        return c;
    }
    check("lock", label, CheckStatus::Warning, "Another pake build is using the cache.", None)
}

#[cfg(windows)]
fn platform_checks() -> Vec<EnvCheck> {
    let mut checks = Vec::new();
    // MSVC: vswhere ships with every Visual Studio / Build Tools installer.
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
    let vswhere = std::path::PathBuf::from(pf86).join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let msvc = vswhere.is_file()
        && util::run_capture(
            &vswhere,
            &["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "displayName"],
        )
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    checks.push(if msvc {
        check("msvc", "MSVC C++ build tools", CheckStatus::Ok, "Visual Studio C++ tools found.", None)
    } else {
        check(
            "msvc",
            "MSVC C++ build tools",
            CheckStatus::Missing,
            "Not found.",
            Some("Install Visual Studio Build Tools with \"Desktop development with C++\"."),
        )
    });

    // WebView2 Evergreen runtime registers its version under EdgeUpdate.
    const KEY: &str = r"\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let reg = std::path::Path::new("reg");
    let version = [
        format!(r"HKLM\SOFTWARE\WOW6432Node{KEY}"),
        format!(r"HKLM\SOFTWARE{KEY}"),
        format!(r"HKCU\SOFTWARE{KEY}"),
    ]
    .iter()
    .find_map(|k| {
        util::run_capture(reg, &["query", k, "/v", "pv"])
            .and_then(|out| out.split_whitespace().last().map(str::to_string))
            .filter(|v| v != "0.0.0.0")
    });
    checks.push(match version {
        Some(v) => check("webview2", "WebView2 runtime", CheckStatus::Ok, v, None),
        None => check(
            "webview2",
            "WebView2 runtime",
            CheckStatus::Warning,
            "Not detected. Built apps need it to run.",
            Some("Install the Evergreen WebView2 runtime from Microsoft."),
        ),
    });
    checks
}

#[cfg(target_os = "macos")]
fn platform_checks() -> Vec<EnvCheck> {
    let ok = util::run_capture(std::path::Path::new("xcode-select"), &["-p"]).filter(|s| !s.is_empty());
    vec![match ok {
        Some(path) => check("xcode", "Xcode command line tools", CheckStatus::Ok, path, None),
        None => check(
            "xcode",
            "Xcode command line tools",
            CheckStatus::Missing,
            "Not installed.",
            Some("Run xcode-select --install."),
        ),
    }]
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_checks() -> Vec<EnvCheck> {
    let pkg = util::which("pkg-config");
    let has = |lib: &str| {
        pkg.as_ref()
            .map(|p| util::command(p).args(["--exists", lib]).status().map(|s| s.success()).unwrap_or(false))
            .unwrap_or(false)
    };
    let mut checks = vec![if has("webkit2gtk-4.1") {
        check("webkit", "WebKitGTK 4.1 development files", CheckStatus::Ok, "webkit2gtk-4.1 found.", None)
    } else {
        check(
            "webkit",
            "WebKitGTK 4.1 development files",
            CheckStatus::Missing,
            if pkg.is_some() { "webkit2gtk-4.1 not found." } else { "pkg-config is missing." },
            Some("Debian/Ubuntu: sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev librsvg2-dev pkg-config"),
        )
    }];
    if !has("ayatana-appindicator3-0.1") && !has("appindicator3-0.1") {
        checks.push(check(
            "appindicator",
            "App indicator library",
            CheckStatus::Warning,
            "Not found. Apps with a tray icon will not build.",
            Some("Debian/Ubuntu: sudo apt install libayatana-appindicator3-dev"),
        ));
    }
    checks
}

pub fn run(paths: &Paths, settings: &Settings) -> EnvReport {
    let mut checks = vec![
        node(),
        tool("cargo", "Rust and cargo", "cargo", "Install Rust with rustup (rustup.rs)."),
    ];
    checks.extend(platform_checks());
    let (pake_check, cli) = pake_cli(settings);
    checks.push(pake_check);
    checks.push(build_lock(paths));
    let ready = checks.iter().all(|c| c.status != CheckStatus::Missing);
    EnvReport { checks, ready, cli }
}
