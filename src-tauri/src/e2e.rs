//! End-to-end build through the real pake-cli, on the same path the app
//! takes: validation, CLI resolution, config file, spawn, log streaming and
//! the machine result. Slow (it compiles a Tauri app) and needs the build
//! tools and network access, so it only runs when asked:
//!
//!   cargo test e2e -- --ignored --nocapture
//!
//! The Cargo cache stays in the temp folder between runs.

use std::path::{Path, PathBuf};

use crate::models::{AppEntry, AppOptions, AppStatus, Settings, SourceKind};
use crate::store::Paths;
use crate::{builder, pake, util, validate};

fn temp_paths(root: &Path) -> Paths {
    let data_dir = root.join("data");
    Paths {
        library_file: data_dir.join("library.json"),
        icons_dir: data_dir.join("icons"),
        logs_dir: data_dir.join("logs"),
        work_dir: data_dir.join("work"),
        default_icon: data_dir.join("icons").join("default-icon.svg"),
        fetched_icons_dir: root.join("fetched-icons"),
        default_output_dir: root.join("out"),
        cargo_target_dir: std::env::temp_dir().join("nativy-e2e-cargo-target"),
        data_dir,
    }
}

#[test]
#[ignore = "runs a real pake-cli build; cargo test e2e -- --ignored"]
fn e2e_build_with_pake_cli() {
    let os = std::env::consts::OS;
    let root: PathBuf = std::env::temp_dir().join(format!("nativy-e2e-{}", util::now_ms()));
    let paths = temp_paths(&root);
    paths.ensure().expect("create data folders");

    let app = AppEntry {
        id: "e2etest01".into(),
        identifier: util::new_identifier(),
        name: "Nativy E2E".into(),
        source: SourceKind::Web,
        url: "https://example.com/".into(),
        icon: None,
        icon_origin: None,
        options: AppOptions { width: 1000, height: 700, ..AppOptions::default() },
        custom_css: "body { outline: 0; }".into(),
        custom_js: String::new(),
        status: AppStatus::Draft,
        last_build: None,
        artifacts: vec![],
        output_dir: None,
        created_at: util::now_ms(),
        updated_at: util::now_ms(),
    };

    let issues = validate::check_input(&builder::input_from_entry(&app), os, &[], None);
    assert!(!issues.has_errors(), "validation failed: {:?}", issues.0);

    let settings = Settings::default();
    let cli = pake::resolve_cli(&settings).expect("resolve pake-cli");
    println!("pake-cli: {} {:?}", cli.program.display(), cli.prefix_args);

    let build_dir = root.join("out").join("build");
    let prepared = pake::prepare(&paths, &app, os, &build_dir).expect("prepare build");
    println!("config: {}", std::fs::read_to_string(&prepared.config_file).unwrap());

    let started = std::time::Instant::now();
    let mut child = pake::spawn(&cli, &prepared, &paths, &settings, None).expect("spawn pake-cli");
    let stderr = child.stderr.take().unwrap();
    let log = std::thread::spawn(move || {
        let mut lines = 0usize;
        pake::stream_lines(stderr, |l| {
            lines += 1;
            println!("  | {l}");
        });
        lines
    });
    let mut stdout = String::new();
    std::io::Read::read_to_string(child.stdout.as_mut().unwrap(), &mut stdout).unwrap();
    let status = child.wait().unwrap();
    let log_lines = log.join().unwrap();

    let outcome = pake::interpret(&stdout, status.code(), &build_dir);
    println!(
        "exit {:?} after {:.0}s, {log_lines} log lines, warnings {:?}",
        status.code(),
        started.elapsed().as_secs_f64(),
        outcome.warnings
    );
    assert!(outcome.ok, "build failed: {:?}\nstdout: {stdout}", outcome.error);
    assert!(!outcome.artifacts.is_empty(), "no outputs reported");
    for a in &outcome.artifacts {
        let meta = std::fs::metadata(&a.path).unwrap_or_else(|e| panic!("{} missing: {e}", a.path));
        println!("output: {} ({}, {} bytes)", a.path, a.format, meta.len());
        assert!(meta.len() > 0);
    }
    // keepBinary: the raw executable must be there so Nativy can launch it.
    assert!(outcome.artifacts.iter().any(|a| a.format == "binary"), "no binary output");
    // The lock is released after a clean build.
    assert!(!paths.build_lock().exists(), "stale .pake-build.lock left behind");

    let _ = std::fs::remove_dir_all(&root);
}

/// A real build with most Windows/Linux settings changed from their
/// defaults, kept in `<temp>/nativy-settings-test` so the app can be started
/// and each setting checked in the running window. `NATIVY_E2E_ZOOM` sets
/// the zoom (to test a changed setting on a rebuild).
///
///   cargo test e2e_settings -- --ignored --nocapture
#[test]
#[ignore = "runs a real pake-cli build; cargo test e2e_settings -- --ignored"]
fn e2e_settings_app() {
    let os = std::env::consts::OS;
    let root: PathBuf = std::env::temp_dir().join("nativy-settings-test");
    let paths = temp_paths(&root);
    paths.ensure().expect("create data folders");
    let zoom = std::env::var("NATIVY_E2E_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(120);

    let app = AppEntry {
        id: "settings01".into(),
        identifier: "app.nativy.settingstest".into(),
        name: "Nativy Settings".into(),
        source: SourceKind::Web,
        url: std::env::var("NATIVY_E2E_URL").unwrap_or_else(|_| "https://example.com/".into()),
        icon: None,
        icon_origin: None,
        options: AppOptions {
            app_version: "2.3.4".into(),
            title: "Settings Test Window".into(),
            width: 900,
            height: 650,
            min_width: 600,
            min_height: 400,
            zoom,
            always_on_top: true,
            dark_mode: true,
            hide_window_decorations: true,
            show_system_tray: true,
            hide_on_close: Some(true),
            activation_shortcut: "CmdOrControl+Shift+F9".into(),
            enable_find: true,
            restore_last_url: false,
            safe_domain: "iana.org".into(),
            download_dir: root.join("downloads").to_string_lossy().into_owned(),
            password_autosave: true,
            user_agent: "NativySettingsTest/1.0".into(),
            installer_language: "nl-NL".into(),
            ..AppOptions::default()
        },
        custom_css: "html { outline: 3px solid rgb(255, 0, 0); }".into(),
        custom_js: "window.__nativyCustomJs = 42;".into(),
        status: AppStatus::Draft,
        last_build: None,
        artifacts: vec![],
        output_dir: None,
        created_at: util::now_ms(),
        updated_at: util::now_ms(),
    };

    let issues = validate::check_input(&builder::input_from_entry(&app), os, &[], None);
    assert!(!issues.has_errors(), "validation failed: {:?}", issues.0);
    let settings = Settings::default();
    let cli = pake::resolve_cli(&settings).expect("resolve pake-cli");
    let build_dir = root.join("out").join("build");
    let _ = std::fs::remove_dir_all(&build_dir);
    // As a real build does (builder::begin): open where the address lands.
    let built = match tauri::async_runtime::block_on(crate::siteicon::landing_address(&app.url)) {
        Some(address) => {
            println!("address: {} goes to {address}", app.url);
            AppEntry { url: address, ..app.clone() }
        }
        None => app.clone(),
    };
    let prepared = pake::prepare(&paths, &built, os, &build_dir).expect("prepare build");
    println!("config: {}", std::fs::read_to_string(&prepared.config_file).unwrap());

    let started = std::time::Instant::now();
    let mut child = pake::spawn(&cli, &prepared, &paths, &settings, None).expect("spawn pake-cli");
    let stderr = child.stderr.take().unwrap();
    let log = std::thread::spawn(move || pake::stream_lines(stderr, |l| println!("  | {l}")));
    let mut stdout = String::new();
    std::io::Read::read_to_string(child.stdout.as_mut().unwrap(), &mut stdout).unwrap();
    let status = child.wait().unwrap();
    let _ = log.join();
    let outcome = pake::interpret(&stdout, status.code(), &build_dir);
    println!("exit {:?} after {:.0}s, warnings {:?}", status.code(), started.elapsed().as_secs_f64(), outcome.warnings);
    assert!(outcome.ok, "build failed: {:?}\nstdout: {stdout}", outcome.error);
    for a in &outcome.artifacts {
        println!("output: {} ({})", a.path, a.format);
    }
}
