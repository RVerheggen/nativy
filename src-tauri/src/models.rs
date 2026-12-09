//! Data model shared with the frontend (`src/lib/types.ts` mirrors these).
//! All structs serialise as camelCase.
//!
//! `AppOptions` field names are Pake's config-file keys (the camelCase CLI
//! option names in `schema/pake.schema.json` of pake-cli 3.21). Every row of
//! the FEATURES.md §11 checklist marked **Expose** has a field here; rows
//! marked **Pinned** are set by Nativy when it writes the config
//! (`identifier`, `icon`, `keepBinary`), see `pake::config`.

use serde::{Deserialize, Serialize};

/// Per-app options forwarded to pake-cli.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppOptions {
    // Input and identity (R-IN-*)
    /// For a local HTML *file*: also package the file's folder, so relative
    /// assets load (Pake `--use-local-file`).
    pub use_local_file: bool,
    pub app_version: String,
    pub title: String,

    // Window (R-WIN-*)
    pub width: u32,
    pub height: u32,
    pub min_width: u32,
    pub min_height: u32,
    pub fullscreen: bool,
    pub maximize: bool,
    pub always_on_top: bool,
    /// macOS only.
    pub hide_title_bar: bool,
    /// Windows and Linux only.
    pub hide_window_decorations: bool,
    /// macOS only, runtime apps only: the title bar takes the page's colour.
    pub title_bar_follows_page: bool,
    /// macOS only, runtime apps only: Back and Forward in the title bar.
    pub navigation_buttons: bool,
    pub dark_mode: bool,
    pub zoom: u32,

    // Behaviour (R-BEH-*)
    pub show_system_tray: bool,
    pub start_to_tray: bool,
    /// macOS only, runtime apps only: no Dock icon while the menu bar icon is on.
    pub hide_dock_icon: bool,
    /// Unpacked browser extension folders, copied into the app when it is
    /// made. Windows and macOS 15.4+, runtime apps only (`extensions.rs`).
    pub extensions: Vec<String>,
    /// Open when the user signs in. Apps made from the runtime only: the app
    /// keeps its own login item in step each time it starts.
    pub launch_at_login: bool,
    /// `None` keeps Pake's platform default (true on macOS, false elsewhere).
    pub hide_on_close: Option<bool>,
    pub activation_shortcut: String,
    pub multi_window: bool,
    pub multi_instance: bool,
    pub new_window: bool,
    pub enable_find: bool,
    pub disabled_web_shortcuts: bool,
    pub restore_last_url: bool,

    // Navigation (R-NAV-*)
    pub safe_domain: String,
    pub internal_url_regex: String,
    pub force_internal_navigation: bool,

    // Content (R-CON-1): extra CSS/JS files, in addition to the inline
    // `custom_css` / `custom_js` kept on the entry.
    pub inject: Vec<String>,
    /// Run the custom JavaScript as the page starts, before its own scripts,
    /// instead of at DOMContentLoaded. Apps made from the runtime only.
    pub run_scripts_early: bool,

    // Downloads (R-DL-1)
    pub download_dir: String,

    // Sessions and privacy (R-SES-*)
    pub incognito: bool,
    /// Windows only.
    pub password_autosave: bool,
    /// macOS only.
    pub basic_auth: bool,
    /// macOS only.
    pub camera: bool,
    /// macOS only.
    pub microphone: bool,

    // Content blocking (apps made from the runtime; REWRITE_PLAN.md §6)
    pub block_ads: bool,
    pub block_trackers: bool,
    pub block_cookie_notices: bool,
    /// EasyList China.
    pub block_china: bool,
    /// Sites where nothing is blocked, one per line or separated by commas.
    pub blocking_allow: String,

    // Network (R-NET-*)
    pub proxy_url: String,
    pub user_agent: String,
    pub ignore_certificate_errors: bool,
    pub wasm: bool,

    // Packaging (R-PKG-*)
    /// Empty = the platform's default installer format.
    pub targets: String,
    /// macOS universal binary.
    pub multi_arch: bool,
    /// `false` = binary only (Linux).
    pub bundle: bool,
    /// macOS: install into /Applications.
    pub install: bool,
    /// Windows: `msvc` or `gnu`; empty = Pake default (msvc).
    pub windows_toolchain: String,
    /// Windows MSI language.
    pub installer_language: String,
    pub debug: bool,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            use_local_file: false,
            app_version: "1.0.0".into(),
            title: String::new(),
            width: 1200,
            height: 780,
            min_width: 0,
            min_height: 0,
            fullscreen: false,
            maximize: false,
            always_on_top: false,
            hide_title_bar: false,
            hide_window_decorations: false,
            title_bar_follows_page: false,
            navigation_buttons: false,
            dark_mode: false,
            zoom: 100,
            show_system_tray: false,
            start_to_tray: false,
            hide_dock_icon: false,
            extensions: Vec::new(),
            launch_at_login: false,
            hide_on_close: None,
            activation_shortcut: String::new(),
            multi_window: false,
            multi_instance: false,
            new_window: false,
            enable_find: false,
            disabled_web_shortcuts: false,
            restore_last_url: true,
            safe_domain: String::new(),
            internal_url_regex: String::new(),
            force_internal_navigation: false,
            inject: Vec::new(),
            run_scripts_early: false,
            download_dir: String::new(),
            incognito: false,
            password_autosave: false,
            basic_auth: false,
            camera: false,
            microphone: false,
            block_ads: false,
            block_trackers: false,
            block_cookie_notices: false,
            block_china: false,
            blocking_allow: String::new(),
            proxy_url: String::new(),
            user_agent: String::new(),
            ignore_certificate_errors: false,
            wasm: false,
            targets: String::new(),
            multi_arch: false,
            bundle: true,
            install: false,
            windows_toolchain: String::new(),
            installer_language: "en-US".into(),
            debug: false,
        }
    }
}

/// Where an app's content comes from (R-IN-1 / R-IN-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    #[default]
    Web,
    /// A local HTML file or a folder containing `index.html`.
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppStatus {
    /// Created, never built.
    #[default]
    Draft,
    Building,
    Ready,
    Failed,
    /// Built successfully, but edited since: needs a rebuild.
    Outdated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub path: String,
    pub size_bytes: u64,
    /// Pake's format label: msi, dmg, app, deb, appimage, rpm, zst, binary, …
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFailure {
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
}

/// The most recent build attempt, successful or not.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRecord {
    pub started_at: u64,
    pub finished_at: Option<u64>,
    pub ok: bool,
    pub cancelled: bool,
    pub exit_code: Option<i32>,
    pub warnings: Vec<String>,
    pub error: Option<BuildFailure>,
    /// The command line that ran (for the log header and bug reports).
    pub command: String,
    /// Made from Nativy's runtime rather than built with pake-cli.
    #[serde(default)]
    pub runtime: bool,
    /// The runtime's version, for an app made from it: Nativy offers
    /// **Update apps** when it bundles another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    pub id: String,
    /// Bundle identifier, generated once and kept across renames (R-IN-4).
    pub identifier: String,
    pub name: String,
    #[serde(default)]
    pub source: SourceKind,
    /// A web URL, or an absolute path when `source` is `Local`.
    pub url: String,
    /// Absolute path of Nativy's private copy of the icon. `None` uses the
    /// site's icon (fetched at build time) or the monogram.
    pub icon: Option<String>,
    /// Where `icon` came from. `None` with an icon means a file (libraries
    /// from before 0.1.3).
    #[serde(default)]
    pub icon_origin: Option<IconOrigin>,
    #[serde(default)]
    pub options: AppOptions,
    /// Inline CSS, written to a file and passed through `inject`.
    #[serde(default)]
    pub custom_css: String,
    /// Inline JS, written to a file and passed through `inject`.
    #[serde(default)]
    pub custom_js: String,
    #[serde(default)]
    pub status: AppStatus,
    pub last_build: Option<BuildRecord>,
    /// Outputs of the last *successful* build.
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
    /// Folder of the last successful build.
    pub output_dir: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}

/// Payload of create/update requests.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInput {
    pub name: String,
    #[serde(default)]
    pub source: SourceKind,
    pub url: String,
    /// Path to an icon file. A path outside Nativy's icon store is copied in;
    /// `None` uses the site's icon or the monogram.
    pub icon: Option<String>,
    #[serde(default)]
    pub icon_origin: Option<IconOrigin>,
    #[serde(default)]
    pub options: AppOptions,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default)]
    pub custom_js: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconOrigin {
    /// An image the user chose.
    File,
    /// The site's own icon, fetched by Nativy.
    Site,
    /// The user chose the monogram over the site's icon (no `icon`).
    Monogram,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CliSource {
    /// A global `pake` of the pinned version if installed, otherwise npx.
    #[default]
    Auto,
    Global,
    Npx,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: ThemePreference,
    /// `None` uses the default output folder.
    pub output_dir: Option<String>,
    pub cli_source: CliSource,
    /// Path to a `pake` executable when `cli_source` is `Custom`.
    pub cli_custom_path: String,
    pub notify_on_complete: bool,
    /// Sets `PAKE_USE_CN_MIRROR=1` (R-PKG-8).
    pub use_cn_mirror: bool,
    /// Give apps without an image the site's own icon, fetched from the site.
    pub site_icons: bool,
    /// Build every app with pake-cli, as before Nativy had its own runtime.
    pub build_with_pake_cli: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            output_dir: None,
            cli_source: CliSource::Auto,
            cli_custom_path: String::new(),
            notify_on_complete: true,
            use_cn_mirror: false,
            site_icons: true,
            build_with_pake_cli: false,
        }
    }
}

/// Persisted library file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Library {
    pub version: u32,
    pub apps: Vec<AppEntry>,
    pub settings: Settings,
}

impl Default for Library {
    fn default() -> Self {
        Self { version: 1, apps: Vec::new(), settings: Settings::default() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    /// windows | macos | linux
    pub os: String,
    pub arch: String,
}

impl PlatformInfo {
    pub fn current() -> Self {
        Self { os: std::env::consts::OS.to_string(), arch: std::env::consts::ARCH.to_string() }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveBuildInfo {
    pub app_id: String,
    pub started_at: u64,
}

/// Everything the frontend needs on start-up.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub apps: Vec<AppEntry>,
    pub settings: Settings,
    pub platform: PlatformInfo,
    pub default_output_dir: String,
    pub cache_dir: String,
    pub data_dir: String,
    pub version: String,
    pub pake_version: String,
    /// The runtime Nativy makes apps from.
    pub runtime_version: String,
    pub building: Option<ActiveBuildInfo>,
    /// Apps waiting to build, in order.
    pub queue: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLogEvent {
    pub app_id: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFinishedEvent {
    pub app: AppEntry,
    pub ok: bool,
    pub cancelled: bool,
}

/// A build began, also one that waited in the queue.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildStartedEvent {
    pub app: AppEntry,
    pub started_at: u64,
}

/// The apps waiting to build changed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildQueueEvent {
    pub queue: Vec<String>,
}

/// One problem found by validation. `field` names the input (`name`, `url`,
/// `icon`, `customJs` or an `options` key) so the form can show it in place.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldIssue {
    pub field: String,
    pub message: String,
    /// `error` blocks saving/building; `warning` is shown but allowed.
    pub severity: Severity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warning,
    Missing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvCheck {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    pub detail: String,
    pub hint: Option<String>,
    /// Set when Nativy can fix it itself (e.g. `clear-lock`).
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvReport {
    pub checks: Vec<EnvCheck>,
    /// True when nothing is `Missing`.
    pub ready: bool,
    /// How pake-cli will be run, e.g. `npx --yes pake-cli@3.21.0`.
    pub cli: String,
}
