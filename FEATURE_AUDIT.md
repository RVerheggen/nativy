# Pake feature audit

A functional audit of [Pake](https://github.com/tw93/pake), the open-source tool Nativy builds on. It lists every feature the code implements, including ones the README doesn't mention. Each feature records:
- where it lives;
- what it depends on;
- which platforms it runs on;
- whether it works;
- whether Nativy should keep it.

| | |
| --- | --- |
| **Audited version** | Pake **V3.21.0**, commit `705f738`, the same source as the npm package `pake-cli@3.21.0` |
| **Audited on** | 2026-12-03 |
| **Source of truth** | The code. A claim that appears only in the docs is listed under [Docs-only claims](#9-docs-only-claims), not as a feature. |
| **Audit rules** | Read-only. Nothing in Pake was modified. |

## Contents

1. [How Pake is built, and what that means for Nativy](#1-how-pake-is-built-and-what-that-means-for-nativy)
2. [Evidence](#2-evidence)
3. [Legend](#3-legend)
4. [Packaging and the CLI](#4-packaging-and-the-cli)
5. [Runtime: the packaged app](#5-runtime-the-packaged-app)
   - [5.1 Window management](#51-window-management)
   - [5.2 Tray, close behaviour, global shortcut](#52-tray-close-behaviour-global-shortcut)
   - [5.3 Multi-window, popups and sign-in](#53-multi-window-popups-and-sign-in)
   - [5.4 Keyboard shortcuts and menus](#54-keyboard-shortcuts-and-menus)
   - [5.5 Web content: injection, styling, ad removal, navigation](#55-web-content-injection-styling-ad-removal-navigation)
   - [5.6 Downloads](#56-downloads)
   - [5.7 Notifications and badges](#57-notifications-and-badges)
   - [5.8 Authentication, cookies, sessions, credentials](#58-authentication-cookies-sessions-credentials)
   - [5.9 Network: proxy, user agent, TLS, WASM](#59-network-proxy-user-agent-tls-wasm)
   - [5.10 Native bridge and IPC](#510-native-bridge-and-ipc)
   - [5.11 Platform integration and resilience](#511-platform-integration-and-resilience)
6. [Features only in the runtime template (not reachable from the CLI)](#6-features-only-in-the-runtime-template-not-reachable-from-the-cli)
7. [Repository tooling](#7-repository-tooling)
8. [Ad removal: what actually exists](#8-ad-removal-what-actually-exists)
9. [Docs-only claims](#9-docs-only-claims)
10. [Security and robustness findings](#10-security-and-robustness-findings)
11. [Licensing and trademark](#11-licensing-and-trademark)
12. [Conclusions for Nativy](#12-conclusions-for-nativy)
13. [Found in use: saved state and quirks that override settings](#13-found-in-use-saved-state-and-quirks-that-override-settings)

---

## 1. How Pake is built, and what that means for Nativy

Pake has two parts. All paths are relative to the Pake repository root.

| Part | What it is | Where |
| --- | --- | --- |
| **CLI (`pake-cli`)** | Node/TypeScript. It validates the options and writes a Tauri config plus a `pake.json` runtime config. It optionally concatenates user CSS/JS, then compiles a Rust/Tauri app and bundles it into installers. | `bin/`, `schema/`, `dist/cli.js` |
| **Runtime shell** | The Rust/Tauri app that every packaged app *is*. It reads the compiled `pake.json`, builds windows, and injects about 15 scripts into every page (link routing, shortcuts, downloads, notifications, styles and more). | `src-tauri/src/**`, `src-tauri/src/inject/*.js` |

The Rust shell can be compiled in two ways:

- **CLI build** (`--features cli-build`). This is what `pake-cli` always produces. The config is baked into the binary.
- **Runtime template** (`--features runtime-template`, which also turns on `content-blocking`). This is a prebuilt binary that reads a `pake-runtime/` folder next to the executable when it starts. It is meant for a separate builder that makes apps without a compiler, the closed-source [Pake desktop app](https://pake.run/). The CLI never enables this feature (Cargo.toml:125-130). The npm package does not ship the `filters/` lists it needs.

**What this means for Nativy.** Nativy is a desktop GUI that drives `pake-cli` as a separate process. Every *runtime* feature in section 5 therefore comes to Nativy-built apps unchanged: the app Nativy produces *is* Pake's runtime shell. What Nativy must do to keep a runtime feature is **expose its CLI option**, not reimplement it. The features in section 6 are the exception, because the CLI cannot reach them at all.

## 2. Evidence

| Kind | Result |
| --- | --- |
| Code reading | Four parallel reviews (web content, window/shell, OS integration and IPC, CLI and packaging). Every claim is traced to file and line. I re-checked the high-impact claims against the source, including the content-blocking gates, the SmartScreen arguments, the iframe link relay, the tray-icon path, the activation-shortcut handler, the Cargo features the CLI passes, the arm64 target parsing and the absence of Mark-of-the-Web code. |
| Pake's own test suite | `pnpm install` succeeded. `vitest` across 74 files: **965 passed, 2 failed, 3 skipped**. Both failures are `EPERM` symlink creation in `tests/unit/local-staging.test.ts`; Windows without Developer Mode doesn't allow it. That is an environment issue, not a Pake bug. The Rust unit tests (`cargo test --lib`) were not run. |
| Real build (Windows 11, x64) | `node dist/cli.js https://example.com --name PakeAuditTest --icon <ico> --keep-binary --json` succeeded in about 2 minutes. Machine JSON: `ok: true`, outputs `PakeAuditTest.msi` (3.7 MB) and the raw binary `PakeAuditTest.exe` (9.2 MB). The one warning was a pnpm version mismatch (it fell back to npm). |
| Real launch | The exe started and was still running after 8 seconds, with window title "PakeAuditTest", about 36 MB of memory, and a WebView2 profile created at `%APPDATA%\PakeAuditTest\EBWebView` (cookies and storage). The test profile was removed afterwards. |
| Not exercised | macOS and Linux builds, tray interaction, downloads and notifications at runtime. Their status comes from the code and Pake's own tests. |

## 3. Legend

**Platforms:** W = Windows, M = macOS, L = Linux. ✓ = works · ~ = partial (see notes) · ✗ = not available or no-op.

**Works?**
- **Verified**: exercised in the real Windows build above.
- **Tested**: implemented and covered by Pake's unit, Rust or browser tests.
- **Code**: implemented, but no test covers it.
- **Partial**: works with gaps, listed in the notes.
- **No-op**: the code path exists but has no effect.
- **Likely broken**: the code shows it fails silently. Not runtime-verified.
- **Dead**: registered but unused.
- **Template only**: implemented, but only reachable from runtime-template builds.

**In Nativy?**
- **Expose**: offer it as an option in Nativy's create/edit form or config.
- **Default**: always on in Pake. Nativy keeps it by construction; there is nothing to configure.
- **Pin**: Nativy should always pass its own value (for example its own icon and identifier).
- **Fix**: keep it, but Nativy works around a known defect.
- **Later**: worth having, but not reachable through the CLI today (see section 6).
- **No**: don't expose it.

Throughout the tables, "JS" means scripts injected from `src-tauri/src/inject/`, and Rust paths are relative to `src-tauri/src/`.

---

## 4. Packaging and the CLI

These are the capabilities Nativy drives directly.

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| URL / local input | An existing path is used as is. Otherwise `https://` is added and the result must parse as a URL. There is no scheme allowlist. | `bin/utils/validate.ts:24-46`, `bin/utils/url.ts` | psl | ✓ | ✓ | ✓ | Tested | Expose (with Nativy-side validation) |
| Local file / folder packaging | A folder needs an `index.html` and is staged into `dist/`. A single file is staged alone, or with its parent folder when `--use-local-file` is set. Opens with `url_type: local`. | `bin/helpers/merge.ts:121-256` | fs-extra | ✓ | ✓ | ✓ | Tested | Expose |
| App name | Defaults to the registrable domain label. Validated with `[a-zA-Z0-9一-鿿 .-]`; Linux uses a stricter lowercase-hyphen form. Accented letters, `&`, `'` and `_` are rejected. | `bin/options/index.ts:17-86`, `bin/utils/name.ts` | psl, prompts | ✓ | ✓ | ✓ | Tested | Expose (validate before calling) |
| Identifier / bundle ID | `--identifier`, or `com.pake.a<md5[0:6]>` of url+name. Renaming the app changes the default identifier, which breaks the app's data folder and the upgrade path. | `bin/utils/info.ts:11-38` | crypto | ✓ | ✓ | ✓ | Tested | **Pin**: Nativy generates and stores a stable ID |
| Icon from file or URL | PNG, JPG, WebP, SVG, ICO, ICNS, or a URL. Converted with sharp to a multi-size ICO (Windows), a 512 px PNG (Linux), or a squircle-masked ICNS (macOS). A failed conversion falls back to the Pake icon with only a warning. | `bin/options/icon.ts`, `bin/utils/ico.ts`, `merge.ts:381-484` | sharp, file-type, macOS `iconutil` | ✓ | ✓ | ✓ | Tested | Expose |
| Icon auto-fetch | Without `--icon`, the full hostname and app name go to up to 7 third-party services (logo.dev and Brandfetch with embedded keys, Clearbit, Google favicons, favicon.is, the site's `/favicon.ico`, jsDelivr). There is no opt-out flag. | `bin/options/icon.ts:497-710`, `bin/utils/icon-source.ts` | fetch | ✓ | ✓ | ✓ | Tested | **No**: Nativy always passes `--icon` (privacy) and can offer an explicit "fetch favicon" action |
| Bundled-icon reuse by name | Naming an app `notion`, `chatgpt`, `youtube` and so on silently uses that brand's bundled logo. | `bin/options/icon.ts:95-113` | none | ✓ | ✓ | ✓ | Code | No (passing `--icon` bypasses it) |
| Default icon | Pake-branded artwork. | `src-tauri/png/icon_*` | none | ✓ | ✓ | ✓ | Code | **Pin**: Nativy supplies its own default |
| macOS `.icon` (Icon Composer) | Copies a Liquid Glass `.icon` package and precompiles `Assets.car` with `actool` (needs Xcode 26+). | `bin/helpers/icon-composer.ts` | xcrun | ✗ | ✓ | ✗ | Tested | Later |
| Window size and min size | `--width`/`--height` (1200×780) and `--min-width`/`--min-height`. 0 and fractions are accepted. | `cli-program.ts:34-45, 297-308` | none | ✓ | ✓ | ✓ | Tested | Expose |
| Window-behaviour flags | `--fullscreen`, `--maximize`, `--always-on-top`, `--hide-title-bar` (macOS), `--hide-window-decorations` (W/L), `--dark-mode`, `--zoom 50-200`, `--title`. A flag for the wrong platform warns and is ignored. | `cli-program.ts`, `merge.ts:40-77` | none | ✓ | ✓ | ✓ | Tested | Expose (per-platform UI) |
| Behaviour flags | `--show-system-tray`, `--system-tray-icon`, `--start-to-tray`, `--hide-on-close [bool]`, `--activation-shortcut`, `--multi-window`, `--multi-instance`, `--new-window`, `--enable-find`, `--disabled-web-shortcuts`, `--incognito`, `--no-restore-last-url`, `--password-autosave`, `--force-internal-navigation`, `--internal-url-regex`, `--safe-domain`, `--download-dir`, `--user-agent`, `--proxy-url`, `--wasm`, `--ignore-certificate-errors`, `--basic-auth`, `--camera`, `--microphone`. Several are hidden from the docs but shown in `--help`. | `bin/helpers/cli-program.ts:7-368` | commander | ✓ | ✓ | ✓ | Tested (forwarding) | Expose (grouped; risky ones under Advanced with warnings) |
| CSS/JS injection (`--inject`) | Concatenates `.css`/`.js` files into `custom.js`, each wrapped in `DOMContentLoaded`. Paths must point to existing local files; URLs are not accepted. | `bin/utils/combine.ts`, `merge.ts:499-522` | none | ✓ | ✓ | ✓ | Tested | Expose |
| Config file (`--config`) | A JSON file whose keys are the camelCase option names, checked against a schema with `additionalProperties: false`. Precedence is CLI > config > default. Relative paths resolve against the **cwd**, not the config file's folder. | `bin/helpers/config-file.ts`, `schema/pake.schema.json` | fs-extra | ✓ | ✓ | ✓ | Tested | **Core**: Nativy writes one config per app (absolute paths only) |
| Machine output (`--json`) | Exactly one JSON line on stdout (`ok`, `name`, `platform`, `arch`, `outputs[]`, `warnings[]`, `error{code,message,hint}`); logs go to stderr. Exit codes: 0 ok, 2 invalid input, 3 build failed, 4 environment missing, 1 unexpected. `NETWORK` is documented but never emitted. | `bin/utils/output.ts`, `bin/cli.ts` | loglevel | ✓ | ✓ | ✓ | **Verified** | **Core** |
| Environment check / Rust install | Checks only `rustc`; interactive runs offer to install Rust (winget or rustup). It does **not** check Node, MSVC, WebView2, WiX, Xcode CLT or the Linux webkit packages, so those surface later as an opaque build failure. | `bin/helpers/rust.ts` | winget, curl | ~ | ~ | ~ | Tested | **Fix**: Nativy runs its own fuller pre-flight check |
| Toolchain pin | `rust-toolchain.toml` pins 1.95.0, so the first build downloads it. | `rust-toolchain.toml` | rustup | ✓ | ✓ | ✓ | Code | Default (tell the user the first build is slower) |
| Isolated workspace and cache lock | Each build gets a temporary workspace. The shared cargo target sits in `CARGO_TARGET_DIR`, or by default **inside the installed npm package**. A `.pake-build.lock` allows one build at a time; a stale lock fails every later build until deleted by hand. | `bin/utils/build-workspace.ts` | fs-extra | ✓ | ✓ | ✓ | Tested | **Fix**: set `CARGO_TARGET_DIR` to a Nativy folder; detect and clear stale locks |
| Cancellation | SIGINT/SIGTERM kill the process tree and clean up. On Windows a GUI cannot send SIGINT, so a hard kill skips cleanup and leaves orphaned cargo processes plus a stale lock. | `bin/utils/shell.ts`, `build-workspace.ts:10-41` | taskkill / ps | ~ | ✓ | ✓ | Tested | **Fix**: tree-kill, then clean up the lock and workspace |
| Build timeout | 900 s per build step; 10–15 min for the dependency install. | `bin/builders/env.ts:91-97` | none | ✓ | ✓ | ✓ | Code | Default |
| Windows installer | **MSI only** (WiX), per-machine (UAC prompt), bootstraps WebView2. x64 or arm64. No NSIS, no code signing. The WiX template is an older copy of Tauri's and does not enforce a minimum WebView2 version. | `bin/builders/WinBuilder.ts`, `src-tauri/assets/main.wxs` | WiX via Tauri, MSVC | ✓ | ✗ | ✗ | **Verified** | Expose |
| Windows toolchain | `--windows-toolchain msvc\|gnu`. gnu is x64-only and ships `WebView2Loader.dll` alongside. | `WinBuilder.ts:17-46` | MinGW | ✓ | ✗ | ✗ | Tested | Later (Advanced) |
| Installer language | `--installer-language` (default en-US), not validated. | `merge.ts:644-652` | WiX | ✓ | ✗ | ✗ | Code | Expose (pick from a list) |
| macOS packages | `dmg` (default) or `app`; arch intel, apple or universal (`--multi-arch`). Ad-hoc signed with hardened runtime, not notarised (Nativy signs with a stable local certificate instead, §13.2). Targets macOS 14+. | `bin/builders/MacBuilder.ts` | Xcode CLT, hdiutil | ✗ | ✓ | ✗ | Tested | Expose |
| Install to /Applications | `--install` builds `.app` and moves it, silently replacing an existing copy. | `BaseBuilder.ts:388-428` | none | ✗ | ✓ | ✗ | Code | Expose (with an overwrite warning) |
| Iterative build | `--iterative-build`: only switches macOS to `.app`. The help text overstates it (Windows and Linux still bundle). | `MacBuilder.ts:21` | none | ✗ | ✓ | ✗ | Partial | No (`--targets app` covers it) |
| Linux packages | deb, appimage, rpm, or zst (Arch, packed with bsdtar). Defaults depend on the distro. Several targets compile once, then bundle each format; a failing format becomes a warning. AppImage retries once with `NO_STRIP`. **Bug:** `deb-arm64,appimage-arm64` loses the second arm64 suffix (`String.replace` replaces only the first match). | `bin/builders/LinuxBuilder.ts` | linuxdeploy, ar, bsdtar | ✗ | ✗ | ✓ | Tested | Expose (**Fix**: one arch per build) |
| Linux desktop entry | Generates `com.pake.<name>.desktop`. | `merge.ts:258-322` | none | ✗ | ✗ | ✓ | Tested | Default (ID prefix is Pake's) |
| Raw binary | `--keep-binary` copies the exe/binary next to the installer; `--no-bundle` (Linux only) produces just the binary. | `BaseBuilder.ts:370-386, 585-650` | none | ✓ | ✓ | ✓ | **Verified** | **Core** (Nativy launches the binary) |
| Output location | Artifacts are written to the **process cwd** as `<name>.<ext>`, silently overwriting. There is no output-dir flag. | `BaseBuilder.ts:345-391` | none | ✓ | ✓ | ✓ | **Verified** | **Core** (one folder per app) |
| App version | `--app-version` (default 1.0.0), not validated against MSI version rules. | `merge.ts:636` | none | ✓ | ✓ | ✓ | Code | Expose (validate) |
| Debug build | `--debug`: debug profile and verbose logs. | `BaseBuilder.ts:486-498` | none | ✓ | ✓ | ✓ | Tested | Expose (Advanced) |
| Update notifier | Contacts npm on interactive runs; skipped with `--json`. | `bin/cli.ts:83-108` | update-notifier | ✓ | ✓ | ✓ | Code | No (Nativy always uses `--json`) |
| CN mirrors | `PAKE_USE_CN_MIRROR=1` switches npm and cargo to Chinese mirrors. | `bin/builders/env.ts:222-259` | none | ✓ | ✓ | ✓ | Tested | Later (setting) |
| Dead options | `--enable-drag-drop` is parsed but never read. `resizable` has no input path, so it is always true. | `cli-program.ts:213-220`, `merge.ts:54` | none | | | | Dead | No |

---

## 5. Runtime: the packaged app

Everything in this section ships inside every app Nativy builds.

### 5.1 Window management

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Window creation and sizing | Size is clamped to the monitor's work area; min size, maximize, always-on-top, title. On Windows the size is read as physical pixels, so windows come out smaller on high-DPI screens. Setting only one of min-width/min-height makes the other minimum the full configured size. | Rust `app/window.rs:640-917`, `util.rs:255-271` | tauri | ✓ | ✓ | ✓ | **Verified** (Windows launch) | Expose (**Fix**: always set both min values) |
| Start fullscreen | Windows builds fullscreen. macOS enters fullscreen on first show only. Linux enters it after reveal; Linux secondary windows miss it. | Rust `window.rs:897-903`, `lib.rs:65-96` | tauri | ✓ | ✓ | ~ | Tested | Expose |
| Window-state persistence | Size, position and maximized state saved per window label to `.window-state.json`; popups excluded. With `--fullscreen` only the fullscreen flag is saved. | Rust `lib.rs:339-350`, `setup.rs:100-108` | tauri-plugin-window-state | ✓ | ✓ | ✓ | Tested | Default |
| Startup reveal (no white flash) | Windows are built hidden and shown on the first page load, or after 3 s. An offline page shows blank after 3 s. | Rust `lib.rs:46-96, 387-423` | tokio | ✓ | ✓ | ✓ | Tested | Default |
| macOS hidden title bar | Overlay title bar plus an injected 20 px drag strip. Double-click toggles fullscreen. The strip only works on the configured origin (it uses IPC) and covers the top 20 px of the page. | JS `event.js:252-256, 787-810`, `style.js:9-28`; Rust `window.rs:1062-1074` | tauri | ✗ | ✓ | ✗ | Code | Expose (macOS) |
| Frameless window (Windows/Linux) | `decorations(false)` plus the same drag strip and F11. There is no resize border. | JS `event.js:220-256, 787-816`; Rust `window.rs:1114-1116` | tauri | ✓ | ✗ | ✓ | Tested | Expose (W/L) |
| Wayland header bar | A GTK HeaderBar on compositors that draw no decorations (for example Hyprland). | Rust `app/header_bar.rs` | gtk 0.18 | ✗ | ✗ | ~ (Wayland) | Code | Default |
| Theme / dark mode | `--dark-mode` forces dark; otherwise follows the system. The page's own light/dark markers can switch the native theme of all windows. Linux follows the freedesktop portal. | JS `theme_refresh.js`; Rust `invoke.rs:463-473`, `color_scheme.rs` | zbus, gtk (Linux) | ✓ | ✓ | ✓ | Tested (Rust) | Expose |
| Zoom | Native zoom 30–200% in 10% steps, saved per origin in the site's localStorage. `--zoom` sets the initial level. Silently does nothing off the configured origin. | JS `event.js:44-87`; Rust `invoke.rs:520-530` | tauri | ✓ | ✓ | ✓ | Tested | Expose (initial zoom) |
| Restore last URL | Reopens the last http(s) page (`last-url.txt`, plain text). Off for incognito and local apps. | Rust `window.rs:717-750, 1610-1625`, `util.rs:204-222` | std | ✓ | ✓ | ✓ | Tested | Expose (on by default) |
| Drag and drop | Tauri's file-drop handler is disabled so the site's own HTML5 drag and drop works. There is no native file-drop feature. | Rust `window.rs:919-921` | tauri | ✓ | ✓ | ✓ | Code | Default |

### 5.2 Tray, close behaviour, global shortcut

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| System tray | Menu: New Window (multi-window only), Hide, Show, Quit, in English and Chinese. Left-click toggles all windows. Linux gets no click events (appindicator), so menu only. The macOS icon is not a template image. | Rust `app/setup.rs:17-147`, `window.rs:546-599` | tauri `tray-icon` | ✓ | ✓ | ~ | Tested | Expose |
| Custom tray icon | The CLI writes a relative path `png/<name>.png`, and the app resolves it against the process working directory. The file is not added to the bundle's resources, so installed apps very likely fall back silently to the app icon. | `merge.ts:342-379, 495`; Rust `setup.rs:129-135` | none | ~ | ~ | ~ | **Likely broken** | Expose later (**Fix**: needs an upstream fix; default to the app icon meanwhile) |
| Hide on close | Closing hides the main window instead of quitting (default on for macOS, off elsewhere). On Windows/Linux **without a tray**, the process keeps running with no UI. | Rust `lib.rs:540-576` | tauri | ✓ | ✓ | ✓ | Tested | Expose (**Fix**: Nativy requires the tray or a shortcut when it is on, on W/L) |
| Start to tray | Never auto-shows the window. Needs the tray. | Rust `lib.rs:329-333` | tauri | ✓ | ✓ | ✓ | Tested | Expose (only with the tray) |
| Dock reopen (macOS) | Clicking the Dock icon with no visible window shows the main window. | Rust `lib.rs:586-603` | tauri | ✗ | ✓ | ✗ | Code | Default |
| Global activation shortcut | One global hotkey toggles all windows, with a 300 ms debounce. The handler ignores press vs release, so holding it longer than 300 ms toggles twice. An invalid shortcut is ignored silently. Global shortcuts generally don't work on Wayland. | Rust `setup.rs:149-202` | tauri-plugin-global-shortcut | ✓ | ✓ | ~ | Tested (routing) | Expose (**Fix**: validate the shortcut in Nativy) |
| Single instance | A second launch focuses the running app (or opens a new window with multi-window). URLs and arguments are not forwarded. | Rust `lib.rs:361-385` | tauri-plugin-single-instance | ✓ | ✓ | ✓ | Code | Default |
| Multi-instance | `--multi-instance` allows several processes. They share one profile and one window-state file. | same | same | ✓ | ✓ | ✓ | Code | Expose (Advanced) |

### 5.3 Multi-window, popups and sign-in

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Multi-window | `--multi-window`: extra windows are clones of the home page. Opened from Cmd+N (macOS), the tray item or a second launch; macOS also groups them as native tabs with a "+" button. Windows/Linux have no keyboard shortcut for it. | Rust `window.rs:82-156, 475-504`, `tab_bar.rs`, `menu.rs:69-80` | objc2 (macOS) | ~ | ✓ | ~ | Tested | Expose |
| Page popups / `window.open` | Real windows (`pake-popup-N`) for sized sign-in popups, `about:blank`, or everything with `--new-window`; `window.opener` is kept. Linux reports no popup size, so sign-in popups navigate in place. | JS `link_policy.js`, `event.js:657-735, 1175-1266`; Rust `window.rs:236-287, 923-952` | tauri `on_new_window` | ✓ | ✓ | ~ | Tested | Expose (`--new-window`) |
| Popup self-close | `window.close()` in a popup closes its native window. | Rust `popup_close.rs` (macOS), `window.rs:1410-1454` (Windows) | objc2, webview2-com | ✓ | ✓ | ✗ | Tested | Default |
| SSO / OAuth detection | URL and popup-name heuristics (Google, Microsoft, Apple, Facebook, Okta, OneLogin, OAuth/SAML/WS-Fed parameters) keep sign-in flows inside the app instead of sending them to the browser. | JS `auth.js` | none | ✓ | ✓ | ✓ | Tested | Default |
| External-link routing | External links open in the system browser. Internal means the same host or "root domain" (a hand-made suffix list, not the public suffix list), or `--internal-url-regex` / `--safe-domain` when given. `--force-internal-navigation` keeps everything in-app. Cmd/Ctrl-click and middle-click open in the browser. **JS only:** Rust allows every navigation. | JS `link_policy.js`, `event.js:902-1173`; Rust `window.rs:1266` | tauri-plugin-shell | ✓ | ✓ | ✓ | Tested | Expose |
| mailto: / tel: | Handed to the OS unless the site handles the click. | JS `link_policy.js:112-133` | shell | ✓ | ✓ | ✓ | Tested | Default |
| iframe link relay | Subframes forward external links to the top page with `postMessage`, which opens them in the browser. **No user gesture is required**, so any embedded iframe (ads included) can open browser tabs. | JS `frame_links.js`, `event.js:737-775` | shell | ✓ | ✓ | ✓ | Tested | Default (security risk to flag; see [section 10](#10-security-and-robustness-findings)) |

### 5.4 Keyboard shortcuts and menus

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| macOS app menu | A native menu with accelerators for the focused window:<br>• Reload ⌘R<br>• Zoom ⌘= / ⌘- / ⌘0<br>• Back / forward ⌘[ / ⌘]<br>• Home ⌘⇧H<br>• Copy URL ⌘L<br>• Paste and match style ⌘⇧⌥V<br>• Find ⌘F / ⌘G / ⌘⇧G (with `--enable-find`)<br>• New window ⌘N (with multi-window)<br>• Clear cache and restart ⌘⇧⌫ (wipes all logins, with no confirmation)<br>• Toggle always on top<br>• Developer tools ⌥⌘I (debug builds only)<br>• Standard Edit, Window and Fullscreen items<br>**Hard-coded "Pake" branding:** the About item, and the Help item "Built with Pake", which links to GitHub. | Rust `app/menu.rs` | tauri menu | ✗ | ✓ | ✗ | Tested | Default (branding issue; see [section 11](#11-licensing-and-trademark)) |
| Windows/Linux shortcuts | Injected JS:<br>• **Navigation:** Ctrl+[ / Ctrl+] back and forward, Alt+← / Alt+→, Ctrl+Shift+H home<br>• **Zoom:** Ctrl+- / Ctrl+= / Ctrl+0<br>• **Page:** Ctrl+R reload, Ctrl+↑ / Ctrl+↓ scroll to top or bottom, F11 fullscreen<br>• **App and window:** Ctrl+W close window, Ctrl+Q quit, Ctrl+L copy URL<br>There is **no native menu** on Windows or Linux. The shortcuts need page JS, and the IPC-backed ones fail on other origins. Most fire on keyup, after the page has already seen the keydown. | JS `event.js:1-250, 812-816` | IPC | ✓ | ~ (⌘↑/↓ only) | ✓ | Tested | Default |
| Disable web shortcuts | `--disabled-web-shortcuts` turns off all of the above except the clipboard keys. | JS `event.js:812-820` | none | ✓ | ✓ | ✓ | Tested | Expose |
| Native navigation | Back, forward and reload use the engine's own history, so they work on error pages. | Rust `navigation.rs` | objc2, webkit2gtk, webview2-com | ✓ | ✓ | ✓ | Tested | Default |
| macOS swipe navigation | Two-finger swipe for back and forward. | Rust `navigation.rs:112-129` | objc2 | ✗ | ✓ | ✗ | Tested | Default |
| Find in page | `--enable-find`: an in-page find bar (Ctrl/⌘+F, G, Shift+G) with highlights, capped at 1,000 matches. It doesn't search iframes, shadow DOM or inputs. | JS `find.js`; Rust `menu.rs:110-132` | none | ✓ | ✓ | ✓ | Tested | Expose |
| Clipboard | Copy, cut, paste and select-all helpers, plus a paste fallback via the Async Clipboard API. Paste-as-plain-text is macOS menu only. | JS `event.js:89-466` | none | ✓ | ~ | ✓ | Tested | Default |
| IME Enter guard | Stops the Enter that confirms an IME candidate from submitting forms. | JS `event.js:1292-1305` | none | ✓ | ✓ | ✓ | Tested | Default |

### 5.5 Web content: injection, styling, ad removal, navigation

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Script injection pipeline | About 15 built-in scripts are injected into every webview in a fixed order (window.rs:954-1011). All run in the page's own JS world, so the page can read or override them. The full window config is exposed to every frame as `window.pakeConfig`. | Rust `window.rs:831-1011` | tauri init scripts | ✓ | ✓ | ✓ | Tested | Default |
| User CSS/JS | `--inject` code runs in the main frame of **every origin** the app visits, including sign-in pages, not only the packaged site. If the JS contains the text `__TAURI__`, the native bridge is exposed to all pages. | JS `custom.js`; Rust `window.rs:267-281, 1004-1011` | none | ✓ | ✓ | ✓ | Tested | Expose (**Fix**: warn about the `__TAURI__` rule; Nativy may wrap code in a host check) |
| CSS injection with CSP fallback | Falls back to `adoptedStyleSheets` when the site's Content Security Policy blocks `<style>`. | JS `styles.js` | none | ✓ | ✓ | ✓ | Tested | Default |
| Built-in site CSS | Hides the root scrollbar on every site. Per-site tweaks for X, YouTube, Xiaohongshu, WeChat, flomo and others; macOS immersive padding for AI sites. **Includes the only ad hiding in CLI builds:** X promoted tweets and YouTube `#masthead-ad`. | JS `style.js` | none | ✓ | ✓ | ✓ | Tested | Default |
| Content blocking (ads, trackers, cookie banners) | Brave's `adblock` engine with EasyList, EasyPrivacy, AdGuard Cookie Notices and EasyList China. Uses WebKit content rules on macOS/Linux and a WebView2 request filter plus hiding CSS on Windows. | Rust `app/content_blocking.rs`; `filters/` | adblock (MPL-2.0), flate2 | ✓ | ✓ | ✓ | **Template only** | Later; see [section 8](#8-ad-removal-what-actually-exists) |
| Custom context menu | On images, videos and links: Download, Copy Address, Open in Browser. Replaces the native menu on those elements. | JS `event.js:1307-1629` | shell, clipboard | ✓ | ✓ | ✓ | Code (no tests) | Default |
| Fullscreen API | F11 on W/L; a `requestFullscreen` polyfill on Linux, and on macOS as a fallback. | JS `fullscreen.js`, `event.js:206-238` | IPC | ✓ | ~ | ✓ | Tested | Default |
| In-page toasts | Download start, success and failure messages, with a "reveal" action. Uses `innerHTML`; safe only while every message stays a fixed string. | JS `toast.js`; Rust `util.rs:322-358` | none | ✓ | ✓ | ✓ | Code | Default |
| macOS script dialogs | Native sheets for `alert`, `confirm` and `prompt`, which WKWebView otherwise drops. | Rust `app/script_dialogs.rs` | objc2 | ✗ (engine) | ✓ | ✗ (engine) | Tested | Default |
| File pickers | `<input type=file>` handled by the engine. | none | engine | ✓ | ✓ | ✓ | Code | Default |

### 5.6 Downloads

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Download detection | Recognises a `download` attribute, `?download` / `?attachment`, about 70 file extensions, or a `/download/` path; previewable media is excluded. | JS `event.js:468-640` | none | ✓ | ✓ | ✓ | Tested | Default |
| IPC download (`download_file`) | Rust fetches the file with the session cookies (manual redirects, at most 10; non-2xx rejected; referrer policy), saves a sanitised, de-duplicated file, and shows toasts. There is no size limit and no prompt, and no **Mark-of-the-Web / quarantine** tag is applied. | Rust `invoke.rs:76-417` | reqwest (via tauri-plugin-http) | ~ (cross-origin only) | ✓ | ✓ | Tested | Default (risk; see [section 10](#10-security-and-robustness-findings)) |
| Native downloads (macOS/Linux) | Engine downloads are redirected into the download folder; finish toast with reveal. | Rust `window.rs:1183-1264` | tauri DownloadEvent | ✗ | ✓ | ✓ | Code | Default |
| Native downloads (Windows) | WebView2 downloads are re-pointed to the configured folder; WebView2's own download flyout remains. No Pake toast. | Rust `app/download.rs` | webview2-com | ✓ | ✗ | ✗ | Tested (manual probe) | Default |
| Download directory | `--download-dir`: an absolute path or `~/…`. Default is the OS Downloads folder. | Rust `util.rs:273-358` | none | ✓ | ✓ | ✓ | Tested | Expose |
| Reveal in folder | The toast action reveals the last download. | Rust `invoke.rs:560-568` | tauri-plugin-opener | ✓ | ✓ | ✓ | Code | Default |

### 5.7 Notifications and badges

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Web Notifications bridge | `window.Notification` is replaced and permission is **always "granted"**; the user is never asked. Delivered as OS notifications. macOS routes clicks back natively (deprecated NSUserNotification). Windows/Linux treat a window focus within 60 s as a "click". `close()` works on macOS only. | JS `event.js:1632-1897`; Rust `app/notification.rs`, `invoke.rs:419-433` | tauri-plugin-notification | ~ | ✓ | ~ | Tested | Default (Nativy can surface a per-app "allow notifications" toggle later via injection) |
| Badging API | `navigator.setAppBadge`; badge count goes up while the app is unfocused. | JS `event.js:1898-1932`; Rust `invoke.rs:20-74, 435-461` | NSDockTile; tauri `set_badge_count` | **✗** (Tauri: unsupported) | ✓ | ~ (Unity launchers) | Code | Default |

### 5.8 Authentication, cookies, sessions, credentials

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Persistent sessions and cookies | Each app has its own WebView profile: `%APPDATA%\<productName>` (Windows), `~/.config/<productName>` (Linux), or WebKit's per-bundle store (macOS). **Two apps with the same name share logins** on Windows/Linux. | Rust `util.rs:153-202`, `window.rs:893-895` | wry | ✓ | ✓ | ✓ | **Verified** (Windows profile created) | Default (**Fix**: Nativy enforces unique names) |
| Incognito | `--incognito`: non-persistent storage. Also turns off last-URL restore, passkeys and password autosave. | Rust `window.rs:1109-1112` | wry | ✓ | ✓ | ✓ | Tested | Expose |
| Clear cache and restart | Wipes cookies and storage, then restarts. **macOS menu only**; Windows and Linux have no in-app way to clear session data. | Rust `menu.rs:83-89, 372-378` | tauri | ✗ | ✓ | ✗ | Code | Default; Nativy can offer "Reset app data" for any platform by deleting the profile folder |
| Password autosave | `--password-autosave`: WebView2's built-in password saving. | Rust `navigation.rs:89-110` | webview2-com | ✓ | ✗ | ✗ | Tested | Expose (Windows) |
| Passkeys (WebAuthn) | macOS: Pake's own Secure Enclave passkeys behind Touch ID, **bound to the app and the Mac** (no iCloud, no phone or QR sign-in). Windows uses WebView2's native WebAuthn (Windows Hello). Linux: none. | JS `passkey.js`; Rust `app/passkey/` | Security.framework, LocalAuthentication | ✓ (engine) | ✓ | ✗ | Tested | Default |
| HTTP Basic auth | `--basic-auth`: a native username/password sheet. Main window and configured host only; credentials last for the session only. | Rust `app/auth.rs` | objc2 | ✓ (engine) | ✓ | ✓ (engine) | Tested | Expose (macOS) |
| Camera / microphone | macOS: `--camera` / `--microphone` add entitlements, and WebKit then **auto-grants** every origin. Linux: Pake asks per site with a dialog. Windows: WebView2 asks per site. | Rust `app/media_permission.rs` (Linux); `merge.ts:540-569` | gtk (Linux) | ✓ | ~ | ✓ | Tested | Expose (macOS) |

### 5.9 Network: proxy, user agent, TLS, WASM

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Proxy | `--proxy-url` (http or socks5; https isn't accepted despite the docs). macOS needs the build machine to run macOS 14+, otherwise it is silently ignored. An invalid URL is silently dropped. | Rust `window.rs:66-80, 1118-1153` | tauri `macos-proxy` | ✓ | ~ | ✓ | Tested | Expose (**Fix**: validate the scheme) |
| User agent | A built-in per-platform UA that impersonates Safari 26 or Chrome 147 and goes stale over time; `--user-agent` overrides the current platform's. | Rust `window.rs:829, 856`; `src-tauri/pake.json:28-32` | none | ✓ | ✓ | ✓ | Tested | Expose |
| Ignore certificate errors | Windows: **disables TLS validation for every host**. macOS: main window and one host only (that host follows the last visited URL). Linux: no effect. | Rust `window.rs:1016-1029, 1136-1139`, `auth.rs:59-80` | WebView2 args, objc2 | ✓ (global) | ~ | ✗ (no-op) | Partial | Expose only with a strong warning |
| WASM / SharedArrayBuffer | `--wasm`: Chromium flags on Windows only. The COOP/COEP headers only cover Tauri-served local files, so on macOS/Linux it does nothing for remote sites. | Rust `window.rs:1031-1050`; `merge.ts:530-537` | none | ✓ | ✗ | ✗ | Partial | Expose (Windows; local apps) |
| WebView2 hardening flags | Every Windows app starts WebView2 with **SmartScreen turned off** (`msSmartScreenProtection`) and `AutomationControlled` disabled (to avoid bot detection). | Rust `window.rs:1013-1050` | WebView2 | ✓ | ✗ | ✗ | Code | Default (cannot change via the CLI; documented risk) |

### 5.10 Native bridge and IPC

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Remote IPC gate | A runtime capability grants Pake's commands to the exact `scheme://host:port` of the configured URL only. Subdomains, other ports, http↔https and redirected-to origins get nothing. That is why IPC-backed features (drag strip, zoom, shortcuts, notifications) stop working after navigating away. | Rust `config.rs:184-235`, `lib.rs:447-451`; `capabilities/default.json` | tauri ACL | ✓ | ✓ | ✓ | Tested | Default |
| `__PAKE_NATIVE__` bridge | A frozen object with invoke, window controls and `shell.open`. `withGlobalTauri` is off. | JS `bridge.js` | tauri | ✓ | ✓ | ✓ | Tested | Default |
| Commands available to the site | <ul><li>**Commands:** `download_file`, notifications, badges, `update_theme_mode`, `set_title_bar_color`, `set_zoom`, `webview_navigate`, `reveal_download`, `quit_app`</li><li>**Plugin permissions:** shell open, window controls, print, path resolution (which reveals the user name)</li></ul>Any script on the configured origin can call these, third-party scripts and XSS included. | Rust `invoke.rs`, `lib.rs:352-445` | various | ✓ | ✓ | ✓ | Tested | Default (risk) |
| Unused plugins | `tauri-plugin-oauth` is registered but never used. Only `tauri-plugin-http`'s reqwest library is used, not its plugin commands. | Rust `lib.rs:355-356` | | | | | Dead | No effect on Nativy |

### 5.11 Platform integration and resilience

| Feature | What it does | Files | Deps | W | M | L | Works? | In Nativy? |
| --- | --- | --- | --- | :-: | :-: | :-: | --- | --- |
| Crash recovery | Reloads the page after a web-process crash, at most 2 times per minute. Linux also shows a localised "Try again" error page when a load fails. | Rust `app/recovery.rs` | webkit2gtk, webview2-com | ~ (crash only) | ~ (crash only) | ✓ | Tested | Default |
| Linux WebKitGTK workarounds | Sets DMA-BUF / compositing environment variables per WebKitGTK version, and `GDK_BACKEND=wayland` when there is no X display. `PAKE_LINUX_WEBKIT_SAFE_MODE` overrides. | Rust `lib.rs:19-28, 98-295` | webkit2gtk FFI | ✗ | ✗ | ✓ | Tested | Default |
| Windows icon reapply | Re-sends the window icon on every show (fixes stale icons at logon). | Rust `window.rs:158-234` | windows-sys | ✓ | ✗ | ✗ | Tested | Default |
| UI language | Native strings in English or Chinese, picked from the OS locale. | Rust `util.rs:423-487` | windows-sys | ✓ | ✓ | ✓ | Tested | Default |
| macOS bundle settings | App Transport Security off (`NSAllowsArbitraryLoads`), camera and microphone usage strings, hardened runtime, ad-hoc signing. | `src-tauri/Info.plist`, `tauri.macos.conf.json` | none | ✗ | ✓ | ✗ | Code | Default |

---

## 6. Features only in the runtime template (not reachable from the CLI)

These are fully implemented in Rust, but only a `runtime-template` build reads them: the prebuilt binary used by the separate Pake desktop app. The CLI that Nativy drives cannot switch any of them on. Values in `pake.json` are ignored unless the binary was compiled with the feature.

| Feature | What it does | Files | W | M | L | Tests |
| --- | --- | --- | :-: | :-: | :-: | --- |
| **Content blocking** | Filter-list ad, tracker and cookie-banner blocking; see [section 8](#8-ad-removal-what-actually-exists). | `content_blocking.rs`, `filters/` | ✓ | ✓ | ✓ | Rust tests plus a macOS real-page harness |
| Runtime override folder | `pake-runtime/{pake.json, app.json, custom.js, tray.png, extensions/}` next to the exe replaces the config, identity and injected JS without recompiling. | `util.rs:7-151`, `lib.rs:297-321` | ✓ | ✓ | ✓ | Rust tests |
| Launch at login | LaunchAgent (macOS), Run registry key (Windows) or XDG autostart entry (Linux). | `app/autostart.rs` | ✓ | ✓ | ✓ | Rust tests |
| Browser extensions | Unpacked WebExtensions, with all permissions **auto-granted**, plus settings carry-over between versions. | `app/extensions/` | ✓ | ~ (15.4+) | ✗ | Rust tests |
| macOS title-bar back/forward buttons | Native chevron buttons next to the traffic lights. | `nav_buttons.rs` | ✗ | ✓ | ✗ | Tested |
| macOS transparent title bar | The title bar takes the page's top colour, remembered between launches. | `inject/title_bar.js`, `invoke.rs:475-518` | ✗ | ✓ | ✗ | Tested |
| macOS hide Dock icon | Accessory activation policy (tray-only app). | `lib.rs:452-456` | ✗ | ✓ | ✗ | Tested |
| Site-style toggle | `site_styles: false` turns off the built-in per-site CSS. | `config.rs:54-59` | ✓ | ✓ | ✓ | Tested |
| Windows AppUserModelID | Groups taskbar buttons and toasts by identifier. | `util.rs:168-178` | ✓ | ✗ | ✗ | Tested |

**In Nativy?** Later. Section 12 lists the routes to reach them.

---

## 7. Repository tooling

None of these ship in the apps.

| Item | What it is | In Nativy? |
| --- | --- | --- |
| GitHub Action (`action.yml`) | Exposes 6 options. Its scripts run in the caller's workspace, so it probably only works inside a Pake checkout (inferred, not tested). | No (Nativy's own CI builds Nativy) |
| Docker image | Linux x86_64 build environment. | No |
| CI workflows | Build any URL on demand; release popular apps; quality gates. | Reference only |
| Popular-apps list | A list used only by CI (`default_app_list.json`). | No |
| Gallery (`gallery/apps/*.json`) | 35 site recipes in a schema that differs from `--config`. The CLI never reads them; they exist for the Pake desktop app. | Later (would need translating; third-party logos) |
| AI-agent plugin (`plugins/pake`) | Skill documentation for running the CLI. | No |
| Maintainer scripts | Filter-list updater, release checks, `icns2png.py` (runs `pip install` itself). | No |

---

## 8. Ad removal: what actually exists

Pake's README advertises "ad removal". In code there are two different mechanisms with very different reach:

| | Built-in site CSS (`style.js`) | Content blocking (`content_blocking.rs`) |
| --- | --- | --- |
| What it blocks | Hides X promoted tweets and YouTube `#masthead-ad` with CSS. Nothing on any other site. | Network requests to ad and tracker hosts, plus element hiding, from EasyList, EasyPrivacy, AdGuard Cookie Notices and EasyList China (about 180,000 rules), with uBO Unbreak always added. |
| How | Injected CSS. | macOS/Linux: compiled WebKit content rules. Windows: an in-process adblock engine answers blocked requests with 403, plus generic and per-site hiding CSS. |
| Reachable from the CLI | **Yes, always on.** | **No.** It needs the `content-blocking` Cargo feature (only `runtime-template` enables it) and the `filters/` folder, which is not in the npm package. The CLI only ever passes `cli-build` (`BaseBuilder.ts:508-520`). |
| Limits | Brittle hashed class names. | Lists are frozen at build time and go stale within days. No scriptlets, so **YouTube video ads are not blocked**. Cookie banners are only partly covered. Windows never blocks top-level or iframe document loads and needs WebView2 with `ICoreWebView2_22`. It fails open silently. |
| Who gets it today | Every Pake app. | Apps made by the closed-source Pake desktop app (pake.run). This is inferred: that app uses the runtime template, and the template enables blocking. The desktop app itself is not in this repo, so this could not be verified. |

So a Nativy app built through `pake-cli` today gets two CSS rules, plus any blocking CSS/JS the user injects. Section 12 sets out the options for real blocking.

---

## 9. Docs-only claims

These are claimed in Pake's README or docs but not backed by the code as described.

| Claim | Reality |
| --- | --- |
| "Ad removal" (README) | Two CSS rules in CLI builds; real blocking is template-only (section 8). |
| Ctrl+Shift+V paste-as-plain on Windows/Linux (README:167) | macOS menu only. |
| Ctrl+Shift+Del clear cache on Windows/Linux (README:169) | macOS menu only. |
| Ctrl+Shift+I devtools on Windows/Linux | No Pake handler. Only the engine's own debug-build behaviour. |
| Double-click the title bar for fullscreen | Only on the injected drag strip, which exists only with a hidden title bar or frameless window. |
| Call `Notification.requestPermission()` (advanced-usage.md) | Permission is always "granted", so the snippet never runs. |
| Toasts for download start and finish | Windows native downloads show WebView2's flyout, not Pake's toast. |
| "No camera or microphone access by default" | Linux prompts per site and Windows uses WebView2's prompt; on macOS, WebKit auto-grants once the entitlements are present. |
| Taskbar badge on Windows | Tauri doesn't support it on Windows; errors are swallowed. |
| HTTPS proxy | Only http and socks5 are handled. |
| `--ignore-certificate-errors` cross-platform | No-op on Linux; one host only on macOS; every host on Windows. |
| `--wasm` adds COOP/COEP for the app | The headers only apply to Tauri-served local files; the flags only reach Windows. |
| `--system-tray-icon` | Likely falls back to the app icon in installed apps (section 5.2). |
| `--iterative-build` "no dmg/deb/msi" | macOS only. |
| `--new-window`: "otherwise opens in the current window" | `about:blank` and sized popups still get real windows. |
| Rust ≥ 1.85 | The toolchain pin forces 1.95.0. |
| Drag and drop | Only the site's own HTML5 drag and drop works, because Tauri's handler is disabled. |
| "Pake desktop app: gallery, updates, separate accounts" | Not in this repo (closed source). |

---

## 10. Security and robustness findings

These are things Nativy inherits by using Pake's runtime. Unless stated otherwise, none can be changed through CLI options.

**High**

1. **Broad native access for the configured site.** Any script on the configured origin can call every Pake command. That includes the site's third-party analytics, ad scripts, or an XSS payload. They can:
   - make cookie-bearing GET requests to any URL (intranet and localhost included) and save the response to Downloads without a prompt;
   - open URLs in the system browser without a user gesture;
   - post unlimited notifications;
   - quit the app or control its windows;
   - read OS paths, which reveal the user name.

   The CSP is null.
2. **Any iframe can open browser tabs.** An embedded frame, an ad included, can `postMessage` the top page and have any http(s)/mailto/tel URL opened in the default browser, with no user gesture.
3. **Windows: SmartScreen is disabled, and downloads carry no Mark-of-the-Web.** Executables downloaded through the app bypass the OS reputation checks.
4. **`--ignore-certificate-errors` on Windows turns off TLS validation for every site** the app loads.

**Medium**

5. **URL routing is not a security boundary.** Routing is JS only and Rust allows every navigation. A page can keep any URL in an address-bar-less window, for example by naming a popup `login` (a phishing surface).
6. **User-injected JS runs on every origin**, sign-in providers included. JS that mentions `__TAURI__` exposes the bridge everywhere.
7. **No isolated JS world.** Pake's helpers are page globals that the page can override, and `window.pakeConfig` makes Pake apps fingerprintable.
8. **Shared profiles by name.** On Windows and Linux, apps with the same product name share cookies and logins. The last URL is stored in plain text.
9. **macOS:** ATS is off app-wide, and camera/microphone are auto-granted at the WebKit level once the entitlements are present.
10. **Hide-on-close without a tray** (Windows/Linux) leaves an invisible running process.

**Packaging**

11. **Windows cancellation.** A hard kill leaves orphaned cargo processes and a stale build lock that blocks every later build.
12. **Weak validation.** `--app-version`, `--installer-language`, `--proxy-url`, `--activation-shortcut` and `--internal-url-regex` are not validated, so mistakes surface late or silently.
13. **Signing.** Builds are unsigned on Windows (SmartScreen warning) and ad-hoc signed, not notarised, on macOS (Gatekeeper friction).
14. **Fragile platform patching.** Objective-C runtime patches of tao/wry classes and exact crate pins make Tauri upgrades risky. Nativy should therefore pin the pake-cli version.

---

## 11. Licensing and trademark

- **Pake is GPL-3.0**, with a §7 **"Pake Output Exception"** (`LICENSE-EXCEPTION`). Apps produced by Pake through *the standard build process* may be licensed however their authors choose. That permission **does not apply to modified versions of Pake's own source**.
- **Nativy can stay MIT.** It runs `pake-cli` as a separate program and talks to it only through arguments, a config file, JSON output and exit codes. That is arm's-length use, not a derived work (the FSF's position on separate programs; this is not legal advice). If Nativy ever *bundles* pake-cli or a Pake binary, it must ship the GPL text and offer the corresponding source.
- **Patching Pake has consequences.** Nativy-built apps keep the output exception only while Nativy uses an unmodified Pake. Patching the CLI or the Rust/JS template, for example to enable content blocking through a source change, would arguably make the apps it produces GPL-3.0. Some routes in section 12 avoid this.
- **Trademark (`TRADEMARK.md`):**
  - Nativy must not use the Pake name or logo as its own, or imply endorsement.
  - It must not use "Pake" to market a competing product. Limit references to factual attribution, for example "built on the open-source pake-cli (GPL-3.0)".
- **Pake marks inside generated apps:**
  - the default icon;
  - `com.pake.*` identifiers;
  - the `pake-<name>` binary;
  - `com.pake.<name>.desktop`;
  - the macOS menu items "About Pake" and "Built with Pake".

  Nativy avoids the icon and identifier by always passing `--icon` and `--identifier`. The binary prefix, desktop-file prefix and macOS menu text are fixed by Pake.
- The filter lists used by content blocking are GPL-3.0 or CC BY-SA, and the adblock engine is MPL-2.0. Any binary that embeds them carries those obligations.

---

## 12. Conclusions for Nativy

1. **Runtime features are preserved by construction.** Every app Nativy builds is Pake's runtime shell, so the work is to expose the options in sections 4 and 5 well, not to rewrite them. `FEATURES.md` lists them as Nativy requirements.
2. **Nativy has to handle these CLI gaps itself:**
   - pass its own icon and identifier, and keep identifiers stable across renames;
   - one output folder per app, and `CARGO_TARGET_DIR` in a Nativy-owned cache;
   - a full environment pre-flight check;
   - process-tree cancellation that also clears the stale lock;
   - validation of the fields Pake doesn't check;
   - unique app names, because profiles are shared by name.
3. **Template-only features (section 6), content blocking above all, have three possible routes:**

   | Route | How | Cost | Licence impact |
   | --- | --- | --- | --- |
   | **A. Runtime template** (what the Pake desktop app does) | Build Pake's `runtime-template` binary per platform in Nativy's CI from **unmodified** upstream source. Nativy then creates each app by copying it and writing `pake-runtime/` (config, identity, custom.js, tray icon). | Large: Nativy must re-brand each copy without a compiler (Windows exe icon and version resources, a macOS `.app` Info.plist plus re-signing, a Linux `.desktop` entry) and produce its own installers or portable folders. | Distributing the template binary means distributing Pake (GPL-3.0: ship the source or a link). It is unmodified, so the output exception arguably still covers the apps. |
   | ~~**B. Upstream contribution**~~ | Propose a `--content-blocking ads,trackers,…` option to Pake. **Declined on 2026-12-04:** not pursued. Excluding it from the CLI looks deliberate, and blocking is a feature of the separate Pake desktop app. | — | — |
   | **C. Patched Pake checkout** | Nativy builds from a pinned Pake git checkout (which has `filters/`) with the feature enabled. | Medium: Nativy maintains a patch and a source download. | Modified Pake: generated apps arguably lose the output exception and become GPL-3.0. |

   Until one of these lands, Nativy should describe ad removal honestly: the two built-in CSS rules plus user CSS/JS injection. `FEATURES.md` already forbids claiming network-level blocking that isn't implemented and verified.
4. **Report upstream.** The likely-broken tray icon, the arm64 target bug, the activation-shortcut double toggle, and the iframe relay with no gesture check are worth reporting to Pake.

## 13. Found in use: saved state and quirks that override settings

Found on 2026-12-07 by building one app with every setting on (`e2e_settings_app` in `src-tauri/src/e2e.rs`) and checking each setting in the running app on Windows, through the DevTools protocol and Win32. Pake **V3.21.0**. Anyone who builds a runtime into Nativy instead of driving pake-cli must handle each item here, or the same bugs come back.

### 13.1 Saved state that wins over the app's settings

A packaged app saves state and puts it back on the next start, over the config it was built with. So a changed setting did nothing for an app that had already run.

| State | Where | What it overrides | What Nativy does |
| --- | --- | --- | --- |
| Window state (tauri-plugin-window-state 2.5, `StateFlags::all()` minus `VISIBLE` and `FULLSCREEN`) | `<config dir>/<identifier>/.window-state.json` | **Frameless window** (`decorated`), **Width** and **Height**, position, and maximized (only when the saved value is true). | `appdata::sync_saved_state` sets `decorated` to match the setting after a build and before Nativy launches the app. Size and position are left as the user made them, and the Width help says so. |
| Last page | `<data dir>/<identifier>/last-url.txt` | The app's **address**, with **Reopen the last page** on. Pake never checks that the page is on the configured site, so a changed address reopened the old site. | `sync_saved_state` deletes the file when the page is on another site (`siteicon::same_site`). |
| Page zoom | the page's `localStorage` key `htmlZoom` | **Initial zoom**. `setDefaultZoom` prefers the saved value, and `setZoom` also saves the zoom that came from the setting, so a changed setting never applied. | `pake::zoom_script` is injected first. When `nativyZoomSetting` differs from the setting, it saves the setting as `htmlZoom` and applies it with `set_zoom`. Clearing `htmlZoom` alone is not enough: pake-cli wraps injected files in a `DOMContentLoaded` listener that runs after Pake's own, so Pake has already applied the old zoom. Zooming with Ctrl/⌘ + and − is still remembered until the setting changes. |

A built-in runtime can avoid all three by design: store the settings the state was saved under (or a hash of them) next to the state, and drop any saved value whose setting changed.

### 13.2 Quirks

- **The app's functions work only on the exact origin of its address.** `PakeConfig::remote_capability` grants the page's IPC (closing with Ctrl+W, quitting with Ctrl+Q, `set_zoom`, dragging a frameless window, downloads, notifications, the title bar colour) to `scheme://host:port/*` of the configured URL alone. A site that redirects, such as `twitch.tv` to `www.twitch.tv` or http to https, gets "not allowed by ACL" for every call, and the shortcuts silently do nothing. Nativy follows the redirect when a build starts (`siteicon::landing`) and builds with the address the site lands on, when only `www.` or the scheme differs. Nativy's runtime also grants every subdomain of the address's site (`site_origins`), never its parent or siblings. An address that moves for good to another site (a 301 or 308 at the start of the chain, such as a company address that moved to its vendor's portal) is written as `moved_to`, and its whole registrable domain gets the grant (`portal.example.net` grants `example.net` and every name under it, never past a public suffix), because such an app's pages spread over that domain; temporary redirects (sign-in, consent, a session's address) are not followed. The address itself keeps the narrower grant.
- **Width and Height are physical pixels on Windows.** `window.rs` reads the config size as physical pixels on Windows only ("as before") and fits it to the work area. The minimum size is logical. On a display scaled to 125 %, 900 × 650 opens at 720 × 520, while a 600 × 400 minimum stays 600 × 400, so the minimum can exceed the start size. macOS and Linux use logical pixels for both.
- **The activation shortcut fails silently.** It is parsed by `global-hotkey` 0.8 (`Shortcut::from_str`), and a shortcut that fails to parse is ignored at run time with no message. Modifiers: `Option`, `Alt`, `Control`, `Ctrl`, `Command`, `Cmd`, `Super`, `Shift`, `CommandOrControl`, `CommandOrCtrl`, `CmdOrCtrl`, `CmdOrControl`. There is no `Meta` or `AltGr`, and no `Return` or `Plus` key. `validate.rs` and `src/lib/validation.ts` mirror this list; keep them in step with whatever parser the runtime uses.
- **Injected files run late.** pake-cli wraps each injected JS and CSS file in a `DOMContentLoaded` listener, after all of Pake's own start-up code. An injected file cannot run before Pake.
- **macOS: a new ad-hoc signature with every build.** Pake signs with `signingIdentity: "-"`, and macOS ties camera, microphone and keychain access to the signature, so a rebuilt app asked for them again. Nativy makes one self-signed certificate per Mac in a keychain of its own (`macsign.rs`, `<data dir>/signing/`) and passes its hash to the Tauri bundler in `APPLE_SIGNING_IDENTITY`, which wins over the config. No Apple account is needed, and apps built on the Mac are not quarantined, so Gatekeeper does not warn. A built-in runtime has to re-sign each copied `.app` after writing its Info.plist and icon; it should use the same identity.
- **The config file is strict.** Unknown keys and wrong types are rejected, so Nativy writes only keys Pake knows.
- **Start-up waits for the page.** The window stays hidden until `PageLoadEvent::Finished`, or for at most 3 s. A slow site makes the app look slow to start.
- **Frameless on Windows** has no resize border; the window is dragged by a 20 px strip at the top. Close with Ctrl+W or Alt+F4, quit with Ctrl+Q. macOS uses a hidden title bar instead.
- When testing with real key presses, don't tap Alt to get permission to bring the window forward: Windows then enters menu mode and swallows the next key.
- When testing, note that `SetWindowPos` bypasses the minimum size (Windows behaviour). Check `WM_GETMINMAXINFO` instead. For a frameless window, compare `GetWindowRect` with `GetClientRect`, because the `WS_CAPTION` style bit is unreliable for undecorated Tauri windows.

### 13.3 Verified working on Windows (2026-12-07)

The real Ctrl+W, Ctrl+Q and Ctrl+L (keyboard input, not only DevTools) on `www.twitch.tv` after the redirect fix. Title, always on top (`WS_EX_TOPMOST`), start size, minimum size (`WM_GETMINMAXINFO`), frameless, dark mode (`prefers-color-scheme`), user agent, custom CSS and JS, initial zoom, zoom remembered across restarts and reset by a changed setting, a safe domain staying in the app, find in page (Ctrl+F), hide on close (the process keeps running), the activation shortcut bringing a hidden window back, the app version, and the installer language (a `nl-NL` MSI). After a change to the runtime, run `e2e_settings_app` again and repeat these checks.

### 13.4 In Nativy's own runtime (2026-12-09)

Apps made from `runtime/` (Windows, REWRITE_PLAN.md phase 2) handle 13.1 and 13.2 by design; `scripts/e2e-runtime.mjs` checks them in a running app:

- **Saved state:** `saved_state.rs` records the settings in `nativy-settings.json` and, at start, drops the last page, the main window's size and the `decorated` flag when their setting changed. A changed Zoom setting resets `htmlZoom` once; a zoom chosen since is kept. Nativy's `sync_saved_state` and `zoom_script` are skipped for these apps.
- **IPC:** the site without `www.` and its subdomains, and https for an http address, never across a public suffix.
- **Size:** logical pixels on every platform; an unset minimum stays unset.
- **Custom CSS:** applied at document start as an adopted stylesheet, so a strict Content-Security-Policy doesn't block it. `@import` rules become `<link>` elements, which the site's policy may block.
- **Activation shortcut:** a shortcut that fails is written to `nativy/last-warnings.txt`, and Nativy shows it on the app's page.
- **Element hiding (content blocking) on Windows:** Pake put the hiding CSS in a `<style>` element, which a strict Content-Security-Policy blocks. The runtime now adopts it as a stylesheet, as it does custom CSS.
- **Extension settings page:** Pake's runtime (V3.22.0, `extensions/settings.rs`) keeps a hidden `pake-settings.html` open in each extension that holds one, saves the extension's storage to `<app data>/extension-settings/`, and writes a carried `pake-settings.json` into a new install. No Pake release or branch writes that page (checked 2026-12-13: not in V3.22.0's `dist/cli.js`, not on main), so the code never runs; Pake's commit reports the carried copy applying on five of seven first launches on Windows. Nativy doesn't add the page either (NEXT_STEPS.md, Decided). The runtime code stays, unused, to keep merges with Pake small.
- **Window height on macOS:** Tauri's normal title bar (`TitleBarStyle::Visible`) turns on `FullSizeContentView` to fix a rendering issue with devtools open (tauri#3914). The configured size then covers the title bar too, and the page below it got 32 points less (602 for 634, 468 for 500 on macOS 26; seen in the Mac screenshots workflow). Pake has the same. The runtime adds AppKit's title bar height to the height and the minimum height for that style; the page-coloured title bar (`Transparent`) and the hidden one were right already. A size the app saved before keeps its old height until the size setting changes.
- **Window size on a small display:** the runtime shrinks a window taller than the work area to fit it (40 pixels left for the title bar), as Pake does. CI's macOS display is that small, so the e2e check expects the fitted height there.
- **Site-style toggle (§6):** `site_styles` switches only `style.js`'s per-site "content" CSS, of which none is left; the per-site rules that remain are "immersive" (room for macOS's hidden title bar) and always apply. Without extensions the runtime forces it on anyway. Not offered in Nativy.
- **Developer tools:** Pake enables them only in debug builds (`cfg!(debug_assertions)` on the View menu item and its handler), which pake-cli's `--debug` produced by compiling a debug binary. The runtime is one release binary, so it builds them in (Tauri's `devtools` feature) and turns them on per app (`devtools` in `app.json`, `WebviewWindowBuilder::devtools`). **WebAssembly:** Pake's `enable_wasm` adds `--enable-features=SharedArrayBuffer` to WebView2's arguments, so on Windows no COOP/COEP headers are needed; Nativy forced it off while pake-cli still built those apps, and passes the option since 0.3.0. WebKit ignores the Chromium flags.
- **Start-up:** Pake builds the main window hidden and shows it only when the first page has finished loading (`PageLoadEvent::Finished`, every image and script), or after 3 seconds, so a slow site keeps the app invisible for seconds. Apps made from the runtime show the window at once, in the page background colour remembered from the last start (dark grey or white on a first start, by theme); Pake's way stays for pake-cli builds, tray popovers and Start in tray.
- **Rebuilds:** Pake's `build.rs` watched `.pake/pake.json` and `.pake/tauri.conf.json`, which only its CLI writes. Cargo counts a watched file that is missing as changed, so the runtime was rebuilt from scratch on every build (80 s here); they are now watched only when present. Separately, `scripts/build-runtime.mjs` drops the `TAURI_*` variables `tauri build` sets, so Nativy's `TAURI_CONFIG` never merges into the runtime's config.
- **Testing on this PC:** AdGuard rewrites Content-Security-Policy headers and `<meta>` policies, even on localhost, to allow inline styles, so a header policy proves nothing here. The e2e page also adds its policy from script.

