# Plan: Nativy's own runtime

Status: **proposal**, not started. Written 2026-12-08 on the `rewrite-plan` branch.

Today Nativy runs pake-cli, which compiles a new Rust/Tauri app for every app the user makes. This plan replaces that with **one runtime, compiled once per platform in Nativy's CI**. Nativy creates each app by copying the runtime and writing a config file next to it.

The runtime is a fork of Pake's Rust/JS runtime (`src-tauri/` in Pake 3.21.0). Nativy changes it where Pake's design causes the problems listed in [FEATURE_AUDIT.md §13](FEATURE_AUDIT.md#13-found-in-use-saved-state-and-quirks-that-override-settings).

Naming: this is route **B** from the conversation of 2026-12-07 ("Nativy's own runtime"). In [FEATURE_AUDIT.md §12](FEATURE_AUDIT.md#12-conclusions-for-nativy) terms, it combines route A (a prebuilt template) with route C (modified Pake source).

## Contents

1. [Goals and non-goals](#1-goals-and-non-goals)
2. [What Pake's runtime template already gives us](#2-what-pakes-runtime-template-already-gives-us)
3. [Architecture](#3-architecture)
4. [Runtime changes](#4-runtime-changes)
5. [Creating an app, per platform](#5-creating-an-app-per-platform)
6. [Content blocking](#6-content-blocking)
7. [Licensing and trademark](#7-licensing-and-trademark)
8. [CI and releases](#8-ci-and-releases)
9. [Migrating existing apps](#9-migrating-existing-apps)
10. [Phases](#10-phases)
11. [Keeping up with Pake](#11-keeping-up-with-pake)
12. [Risks](#12-risks)
13. [Decisions needed](#13-decisions-needed)

---

## 1. Goals and non-goals

**Goals**
- **Creating an app takes seconds, not minutes.** There is no Rust compile, so the user's machine needs none of the build tools Pake's docs list: Node 22, Rust, Visual Studio Build Tools with the Windows SDK, Xcode tools, or the Linux `-dev` packages. The environment check and most build failures go away.
- **Real ad and tracker blocking** (Pake's content blocking), with filter lists that stay current.
- **The runtime-template features** the CLI can't reach (FEATURE_AUDIT §6): launch at login, AppUserModelID, the site-style toggle, the macOS back/forward buttons, the transparent title bar, hiding the Dock icon, and later browser extensions.
- **Fix §13 by design**, instead of working around it from outside:
  - the whole site gets the app's functions (IPC);
  - settings win over saved state;
  - one pixel unit;
  - scripts and styles go in early;
  - shortcut errors are reported;
  - start-up doesn't wait for the page.
- **Runtime updates without rebuilding.** When Nativy updates, it can refresh the runtime of every app it made, including security fixes.

**Non-goals**
- Installers as the default output. Apps are installed per user straight from Nativy (section 5). Exporting an installer to share an app can come later.
- Changing Nativy's UI beyond what the new flow needs.
- Supporting pake-cli builds forever. They stay available during the transition only (section 9).

## 2. What Pake's runtime template already gives us

Pake 3.21.0 already has a `runtime-template` Cargo feature. It is used by the closed-source Pake desktop app and never by the CLI. With it, the binary reads a `pake-runtime/` folder when it starts: `Contents/Resources/pake-runtime` on macOS, next to the executable elsewhere.

| File | What it does | Notes |
| --- | --- | --- |
| `pake.json` | The whole `PakeConfig`. It replaces the compiled one; nothing is merged. | Many fields have no default, so a partial file is rejected. |
| `app.json` | `{ identifier, productName }` | The identifier drives the data dirs, window state, single instance, AUMID and autostart. |
| `custom.js` | Injected as is, last of the page scripts. | There is no CSS file, and no `DOMContentLoaded` wrapping (the CLI adds that). |
| tray image | `system_tray_path`, relative to the folder. | Falls back to the compiled icon. |
| `extensions/*/manifest.json` | Unpacked WebExtensions. | Windows and macOS 15.4+. Every permission is auto-granted. |

**What it does not cover.** These are still decided at compile time or by the bundle, so Nativy must handle them per app or change them in the fork:

- **macOS identity.**
  - Bundle id, Dock and menu name, the WebKit data store (`~/Library/WebKit/<CFBundleIdentifier>`), notifications and privacy permissions all follow **Info.plist**, not `app.json`.
  - The app menu says "Pake" and "About Pake" (`menu.rs:51-57`).
- **Windows exe resources.** The icon and VERSIONINFO (name, version) are in the exe. Pake re-applies the exe's own icon to the window.
- **Linux window icon.** It is the compiled template icon.
- **Version, CSP and headers.** Including the `--wasm` COOP/COEP headers.
- **Local-file apps** (`SourceKind::Local`). Pake embeds the files at compile time (`frontendDist`), so a prebuilt runtime can't show a local folder.
- **Content blocking.** The filter lists are compiled in with `include_bytes!` from `../filters/*.txt.gz`. They are not in the npm package, so the feature doesn't build from it.
- **Errors.** A bad config makes the runtime `eprintln` and exit. On Windows (GUI subsystem) the user sees nothing.

## 3. Architecture

```
nativy (MIT)                         nativy-runtime (GPL-3.0, fork of Pake's src-tauri)
├─ UI: library, editor, settings     ├─ reads <app>/nativy/app.json at start
├─ creates apps:                     ├─ windows, tray, shortcuts, downloads, ...
│   copy runtime → write config      ├─ content blocking (lists from Nativy's cache)
│   → brand → sign → register        └─ reports config errors in a native dialog
├─ updates filter lists
└─ refreshes app runtimes on update
```

**Two parts, two licences.**
- Nativy stays MIT.
- The runtime is GPL-3.0, because it is modified Pake.

They talk only through files: the app config and the filter-list cache. That is the same arm's-length boundary Nativy has with pake-cli today.

**Where the runtime code lives.** The recommendation is a `runtime/` folder in this repo, with its own `LICENSE` (GPL-3.0) and `Cargo.toml`, as a separate crate and not part of Nativy's crate. One repo keeps CI, versions and releases simple for a one-person project, and the folder makes the licence boundary clear. The alternative is a separate `nativy-runtime` repo (see section 13).

**Shipping the runtime.** Each Nativy installer carries the runtime for its own platform and architecture, as a Tauri resource. Size per platform:

| Platform | Runtime size |
| --- | --- |
| Windows | about 8–12 MB |
| macOS (universal) | about 20 MB |
| Linux | about 10 MB |

**Versioning.**
- The runtime has its own version, written into every app's config.
- Nativy knows which runtime each app has, and offers **Update apps** after a Nativy update brings a newer runtime.
- An update copies the new binary over the old one and re-signs. The data dirs stay, because the identifier does not change.

## 4. Runtime changes

What the fork changes relative to Pake, in order of value.

### 4.1 Configuration at launch
- One file, `nativy/app.json`, with a `schemaVersion`. Every field has a default, so Nativy writes only what differs from the defaults.
- It replaces `pake.json` and `app.json`. Unknown keys are ignored, with a warning in a log file, so an older runtime can read a newer config.
- Identity comes from the config:
  - identifier
  - name
  - version
  - window and tray icon file (Linux and macOS read it from the folder; Windows also patches the exe, section 5)
  - the macOS menu name
- **Errors are shown, not swallowed.** A missing or broken config opens a native message box ("This app's settings are damaged. Open Nativy to repair it.") and writes `nativy/last-error.txt`, which Nativy reads.

### 4.2 Fixes for §13, by design

| §13 problem | Fix in the runtime |
| --- | --- |
| IPC is granted only to the exact origin of the address (twitch.tv vs www.twitch.tv). Pake does this on purpose: its docs say login redirects and other origins must not get native permissions. | Grant the **registrable domain** (`*.twitch.tv`), worked out with the Public Suffix List so that, for example, two `github.io` sites stay separate. Add any extra domains the user lists in the config. Login and other sites on different domains still get nothing. Then `siteicon::landing_address` is no longer needed for this. See 4.4 for the limits. |
| Window state, the last page and `htmlZoom` win over a changed setting. | Store a hash of the settings next to each saved value. Drop the saved value when its setting changed. Remove `sync_saved_state` and `zoom_script` from Nativy. |
| Width and Height are physical pixels on Windows only. | Logical pixels everywhere. |
| Injected files run late (`DOMContentLoaded`, after Pake's own code). | Load custom CSS natively (`nativy/custom.css`, inserted at document start and kept across navigations). Custom JS gets a `runAt` choice: `start` or `ready`. |
| A bad activation shortcut fails silently. | Validate at start, log it and show it in Nativy. One shared parser list (the runtime's) replaces the copies in `validate.rs` and `validation.ts`. |
| Start-up waits for the page (up to 3 s). | Show the window at once with the site's colour or the last title-bar colour, then load. |
| A new ad-hoc signature with every build (macOS). | Already fixed in Nativy (`macsign.rs`); the runtime copy is signed the same way (section 5). |

### 4.3 Other changes
- **Local-file apps.** Serve the app's folder (`<app>/nativy/site/`) through a custom protocol at runtime, instead of embedding it at compile time. Keep Pake's two forms: a folder with `index.html` at its root, or a single HTML file, optionally with the files next to it. Pake doesn't support history-mode routing for local apps; the protocol handler can, by serving `index.html` for paths that aren't files.
- **Feature flags become config.** `content-blocking` is always compiled in, and turned on per app.
  - `macos-proxy` is compiled in; the runtime requires macOS 14 or later, as Pake apps already do.
  - The `--wasm` headers are applied by the protocol handler for local apps. For web apps, check what WebView2 and WebKit allow, because they can't set response headers on remote pages.
- **Extensions: don't auto-grant permissions.** Pake grants every permission an extension asks for. Show them in Nativy when the user adds an extension, and grant only what the user accepted.
- **Pake marks removed** (trademark, section 7):
  - "About Pake" and "Built with Pake" in the menu;
  - the `pake-` binary prefix;
  - the `com.pake.` defaults;
  - the default icon.

  The About window states the factual attribution instead.
- **Keep the rest as Pake has it:**
  - link policy
  - downloads
  - notifications
  - find
  - fullscreen
  - auth popups
  - passkeys
  - tray
  - multi-window
  - proxy
  - user agent

### 4.4 Keep Pake's safety rules for the page bridge

Pake's [advanced-usage docs](https://github.com/tw93/Pake/blob/main/docs/advanced-usage.md#container-communication) set rules the fork keeps (read on 2026-12-08, last changed upstream on 2026-11-30):

- **`window.__TAURI__` stays hidden from websites.** It exists only for bundled local pages and for injected scripts that name it, because some sites (DeepSeek among them) treat it as an unofficial client and show a warning. Pake reaches its own commands through a private bridge. The fork keeps that, and keeps the `__TAURI__` alias that Nativy's validation already warns about.
- **The wider grant in 4.2 covers only what a page needs:** closing and minimising, zoom, fullscreen, dragging a frameless window, downloads, notifications, and opening links in the browser. Nothing that reads files or runs programs. Each command is checked again in Rust.
- **Commands are fixed at compile time.** Custom commands need `generate_handler!`, the command manifest in `build.rs` and `capabilities/default.json`. A prebuilt runtime can't take new Rust commands per app, so Nativy offers none. Custom JS can still call the commands above.

## 5. Creating an app, per platform

Nativy does this in Rust, with no compiler. The target time is under 5 s, most of it copying and signing.

**Common steps**
1. Copy the runtime for this platform into the app's folder.
2. Write `nativy/app.json`, `custom.css`, `custom.js`, the icons and, for local apps, `site/`.
3. Brand it (below).
4. Sign it (macOS; Windows optional).
5. Register it with the OS: shortcut, menu entry, uninstall entry.

The identifier stays stable across renames, as today.

### Windows
- **Location:** `%LOCALAPPDATA%\Programs\Nativy Apps\<identifier>\<name>.exe`. This is per user, so there is no UAC prompt. The folder follows the identifier, so a rename only renames the exe and the shortcut. `install.json` in the folder records the exe and shortcut it made, so a rename leaves no stale copy.
- **Branding** (built: `src-tauri/src/winbrand.rs`): rewrite the exe's resources with `BeginUpdateResource`/`UpdateResource` (the `windows` crate, already in the dependency tree through Tauri). Every resource is kept except the icons and VERSIONINFO, which are replaced: a PNG becomes 16 to 256 px icons (scaled in Nativy, proportions kept), an ICO is used as it is, and VERSIONINFO carries the app's name and version. SVG, WebP, JPEG and ICNS icons keep the runtime's icon for now. A copy is branded first and moved into place last, so a failure leaves the installed app as it was.
- **Start menu shortcut** (`.lnk`, through `IShellLink`) with the AppUserModelID set, so taskbar grouping and toasts use the app's identity. A name another program's shortcut already has gets ` (Nativy)` added.
- **Uninstall entry** under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\<identifier>`. Its command closes the app, waits two seconds and removes the folder, the shortcut and the entry. The app's data (sign-ins) stays, as **Reset app data** in Nativy removes it.
- **Updating a running app** is refused with "Close it, then try again": Windows can't replace a running exe, and a renamed copy beside it would run twice.
- **SmartScreen:** an unsigned, locally created exe has no Mark of the Web, so SmartScreen doesn't warn. Defender may scan a freshly patched exe once.
- **WebView2** is part of Windows 11 and recent Windows 10, so there is no bootstrapper. Nativy checks the version at start, as Pake's installer did.

### macOS
- **Location:** `~/Applications/<name>.app` by default, so no admin password is needed. `/Applications` is optional.
- **Bundle:** a template `.app` with the runtime binary. Nativy writes `Contents/Info.plist`:
  - `CFBundleIdentifier`, `CFBundleName`, `CFBundleDisplayName`, versions;
  - camera and microphone strings when they are on;
  - ATS as Pake has it.

  It also writes `Contents/Resources/AppIcon.icns` (built from the PNG with a small pure-Rust ICNS writer) and `Contents/Resources/nativy/`.
- **Signing:** `codesign --force --options runtime --entitlements <generated> --sign <macsign identity>`. Entitlements are generated per app (camera, microphone). Signing comes last, after every file is in place. This is already proven in CI by `macsign::tests`.
- **Gatekeeper:** apps made on the Mac carry no quarantine flag, so there is no warning. Notarization isn't needed.
- **Registration:** Launch Services picks up the app in `~/Applications` by itself. Nativy runs `lsregister -f` to make it show at once.

### Linux
- **Location:** `~/.local/share/nativy/apps/<identifier>/`.
- **Branding:** no binary editing. The runtime reads its icon from the folder (section 4.1).
- **Registration:**
  - `~/.local/share/applications/<identifier>.desktop` with `Exec`, `Icon`, and a `StartupWMClass` that matches the runtime's window class;
  - the icons in `~/.local/share/icons/hicolor/<size>/apps/`;
  - `update-desktop-database` when it is there.
- **Requirement:** WebKitGTK 4.1 and the other system libraries the runtime links against: the runtime packages, not the `-dev` packages and compilers that pake-cli builds need today (Pake's docs list about 16 packages). The runtime is built against a stable baseline: Ubuntu 22.04 in CI, matching Tauri's guidance.

### Export (later)
"Share this app" makes a portable zip (Windows, Linux) or a `.dmg` (`hdiutil`, macOS). It is not part of the first release.

## 6. Content blocking

Pake compiles the lists into the binary, so they go stale within days. The fork loads them at runtime instead:

- **Nativy keeps the lists in a shared cache** (`<Nativy data dir>/filters/`):
  - EasyList, EasyPrivacy, AdGuard Cookie Notices, EasyList China, uBO Unbreak;
  - the same sources as Pake's `filters/sources.json`.

  Nativy downloads them on first use, then checks for updates once a day when an app with blocking is created or Nativy starts. It uses conditional requests (ETag or Last-Modified) from the list publishers only, with nothing personal in the request.
- **The runtime reads the cache** when it starts, and falls back to a copy shipped with the runtime when the cache is missing. On macOS and Linux it compiles WebKit content rules once per list version and caches them.
- **Per app:** the groups the user picks (ads, trackers, cookie notices, regional), plus a per-site **Allow** list for sites that break.
- **Be honest in the UI:**
  - YouTube video ads and Twitch stitched ads are not blocked, because there are no scriptlets;
  - Windows doesn't block top-level or iframe document loads;
  - cookie banners are only partly covered.

  This follows FEATURE_AUDIT §8 and the `FEATURES.md` rule against over-claiming.
- **Licences:** the lists are GPL-3.0 or CC BY-SA, and the adblock engine is MPL-2.0. Credit them in the About window and in `THIRD_PARTY.md`.

## 7. Licensing and trademark

- **The runtime is GPL-3.0.** It is modified Pake, so Pake's output exception doesn't apply. **Apps Nativy creates are GPL-3.0 too.**
  - For apps people make for themselves, this changes nothing.
  - It matters only when someone shares an app and wants to keep it closed-source.
  - Say so in the README and in the export dialog when that comes.
- **Obligations when shipping the runtime** inside Nativy's installer:
  - include the GPL-3.0 text and Pake's copyright notice;
  - point to the exact runtime source (this repo, at the release tag);
  - keep Pake's `LICENSE-EXCEPTION` out of the runtime folder, since it no longer applies.

  The runtime's About window and each app's `nativy/LICENSE.txt` carry the notice and the link.
- **Nativy itself stays MIT.** It is a separate program that only exchanges files with the runtime. This is a reading of the licences, not legal advice.
- **Trademark:**
  - no Pake name or logo as Nativy's own;
  - factual attribution only ("based on Pake by tw93, GPL-3.0");
  - every Pake mark removed from generated apps (section 4.3).

## 8. CI and releases

- **A new `runtime` job** in `ci.yml` and `release.yml`, for each target:
  - Windows x64 and arm64;
  - macOS universal (`aarch64` plus `x86_64`, `lipo`);
  - Linux x64 and arm64.

  It builds with `--release` and runs the runtime's tests, including the Rust tests carried over from Pake. Its artifact goes into Nativy's Tauri `resources` before Nativy is bundled.
- **The filter-list fallback** is fetched in CI at release time and shipped with the runtime.
- **macOS:** the runtime binary inside Nativy's bundle is signed with Nativy's release certificate (`MACOS_CERTIFICATE`). Each app copy is re-signed on the user's Mac with the local identity.
- **End-to-end tests become possible in CI on all three platforms**, because creating an app no longer compiles anything. Create an app pointing at a local test page, launch it, and check that:
  - the IPC grant works across subdomains;
  - a changed setting wins over saved state;
  - custom CSS is applied before first paint;
  - the window opens at the logical size.

  This turns FEATURE_AUDIT §13.3 into automated checks.

## 9. Migrating existing apps

Apps built through pake-cli keep working. Nativy offers **Move to the new runtime** per app, or for all apps:

- **Identifier:** kept, so the window state and `app_data_dir` carry over.
- **Logins and cookies:**
  - **Windows and Linux:** pake-cli apps keep their WebView profile under `<config dir>/<productName>`, while runtime apps use `<config dir>/<identifier>`. Nativy moves the profile folder, or the fork reads the old path when the new one is missing.
  - **macOS:** the WebKit store follows the bundle id, which stays the same, so nothing moves.
- **Old installs:**
  - Windows MSI apps are installed per machine. Nativy runs their uninstaller (`msiexec /x {ProductCode}`, with a UAC prompt) after the new copy works, and asks first.
  - macOS apps in `/Applications` are replaced.
  - Linux deb and rpm packages need the package manager. Nativy shows the command rather than running it.
- **The pake-cli path stays for one or two releases**, behind **Settings → Build with pake-cli (legacy)**. Then it is removed, together with `envcheck.rs`, the build queue's compile handling and the Node/Rust requirements.

## 10. Phases

Each phase ends in something that can be tried. Windows comes first because it is the only platform that can be tested locally; macOS and Linux follow through CI and someone with a Mac or Linux machine.

| # | Phase | Done when |
| --- | --- | --- |
| 0 | **Spike** on the `rewrite-plan` branch (**done for Windows, 2026-12-08: see [spike/RESULTS.md](spike/RESULTS.md)**): build Pake's `runtime-template` unmodified on Windows (with the five filter lists from Pake's repo), then make an app by copying the exe and writing `pake-runtime/`. | A twitch.tv app opens, with Ctrl+W working. Creation time and start-up time are measured against a pake-cli build. |
| 1 | **Fork and identity** (**done, 2026-12-08**): `runtime/` crate, GPL licence, `nativy/app.json` with defaults and error dialogs, identity from config, Pake marks removed. Windows creation: exe icon and VERSIONINFO patch, shortcut with AUMID, uninstall entry. | Nativy creates, launches, renames, updates and removes a Windows app with no compiler installed. **Checked** with the release build, started with no Node or Rust on its PATH: a twitch.tv app was made in 0.3 to 1.2 s (once 10.5 s, most likely Defender scanning the new exe), opened with its own name and icon and working IPC on `www.`, refused an update while open, renamed cleanly, and was removed with its shortcut, uninstall entry and data. The uninstall entry's own command works too. |
| 2 | **§13 fixes** (section 4.2) and custom CSS/JS at document start, with automated tests (**built, 2026-12-09**). | The §13.3 checks pass in CI on Windows. **Passing locally:** `scripts/e2e-runtime.mjs` checks the address, custom CSS before the page's first script under a strict CSP and with `@import`, the size in logical pixels, IPC on `www.`, and zoom reset and kept. The CI job is in `ci.yml` and runs once the branch is pushed. Three items are deferred (section 13). |
| 3 | **macOS and Linux creation** (section 5), with signing through `macsign` (**CI passes on all three platforms, 2026-12-09; one manual Mac check left**; see `NEXT_STEPS.md`). | Created apps pass the CI end-to-end tests on all three platforms. One manual check on a real Mac. |
| 4 | **Content blocking** with Nativy's list cache, per-app groups and the allow list (**CI passes on all three platforms, 2026-12-09**). | Blocking works on a test page in CI on all three platforms. The lists update without recreating apps. |
| 5 | **Nativy UI:** instant creation (the queue and build log become a short progress step), **Update apps**, migration, and the legacy pake-cli setting. | The 0.2.0 release. |
| 6 | **Template features:** launch at login, site-style toggle, the macOS title-bar extras, Dock icon, then extensions with permission prompts. | One by one, in later 0.2.x releases. |
| 7 | **Remove the pake-cli path** (**released in 0.3.0, 2026-12-11**): WebAssembly through the runtime's switch, Debug build replaced by a Developer tools option, the packaging options removed; apps built with pake-cli before still offer to move. | The 0.3.0 release. |

## 11. Keeping up with Pake

- The fork starts from Pake **V3.21.0** (commit `705f738`, the audited source). `runtime/UPSTREAM.md` records the commit it is based on.
- For each Pake release:
  - diff its `src-tauri/` against that commit;
  - take the fixes that apply;
  - note anything skipped and why.

  Security fixes come first.
- Keep the fork's changes in a few clearly marked places (config loading, identity, IPC grant, saved state, script injection), so upstream merges stay small.
- New quirks still go into FEATURE_AUDIT §13 (see the project memory on Pake quirks).

### Upstream review, 2026-12-08

Pake released **V3.22.0** on 2026-12-07, two weeks after our V3.21.0 base. It has 59 commits, 41 files in `src-tauri/` and about 6,000 changed lines. Since then there are only Docker changes. No pull requests are open. Pake's own defect log is `docs/incidents.md` (I-1 to I-32), with the fix and the test for each.

**Take into the fork** (merge V3.22.0 before phase 2 goes further, while our changes are still few):
- **#1458, dark mode stuck on Windows** (`d413602`, `theme_refresh.js`). A page that marks dark mode with a class stays dark after Windows goes back to light.
- **`cookie` 0.18.3** (#1453, a security advisory). The runtime's lock has 0.18.2; Nativy's own lock already has 0.18.3.
- **`local_site.rs`** (`d98261b`, `fbba237`, `b2e4e83`): serves a runtime app's own pages from `pake-runtime/site`. This is section 4.3's local-file apps, already written upstream; with it, local apps no longer need pake-cli (decision 8).
- **Sign-in popups kept on screen** (`1a09719`, I-29); **downloads through an unusable proxy fall back to direct** (`bf472da`, `c454d93`, I-28).
- **Windows ARM64** (#1450) for the runtime's CI build.
- New template features for phase 6: native app menus, steady unread badges, tray-anchored popover windows (macOS and Windows), macOS Back/Forward title-bar buttons.

**Compare with our own change:**
- **#1457, apex and `www.`** (`c9e72c7`, I-31). Pake now grants `example.com` and `www.example.com` together, checked against the Public Suffix List (`psl` crate, ICANN section only). It still excludes other subdomains on purpose, sign-in subdomains included. Our fork grants the site and every subdomain (decision 7), which also covers twitch.tv's sign-in subdomains. But with no suffix check it has a hole: an address like `www.github.io` or `www.co.uk` would grant every site under that suffix. **To fix when merging:** take upstream's `psl` check, and refuse to strip `www.` or widen to subdomains when the rest is a public suffix (ICANN or private). Keep or drop the subdomain grant per decision 7.

**Checked, nothing to do:**
- I-24 (ad-block CSS threw at document creation on Windows): our `custom_css.js` runs at that moment too, but it does nothing until there is a root element, and tries again at `DOMContentLoaded`. The e2e check covers it.
- I-25 and I-26 are fixed in our base already.
- The two open issues: #1456 is a macOS layout report for X; #1448 is a Windows build failure from missing Visual Studio C++ tools, which the runtime removes.

**Merged 2026-12-08** as planned above, with the `psl` check added to our grant (see `runtime/UPSTREAM.md` for what was adapted).

**Keeping up costs more than section 12 assumed:** two weeks gave 6,000 lines. Merge each release within days, while the diff is small.

**Pake now sells "Pake App"** (pake.run): a closed desktop app that makes apps from a gallery or any URL on Mac, Windows and Linux, with no Node or Rust, plus ad blocking and app updates. That is close to what Nativy becomes after this rewrite. Nativy stays free and open source; worth stating in the README.

## 12. Risks

| Risk | Impact | Mitigation |
| --- | --- | --- |
| **Upkeep:** Nativy now owns a 15,000-line runtime. | Upstream fixes must be ported by hand. | Small, marked changes (section 11). Track Pake releases. Most features stay Pake's code. |
| **macOS and Linux can't be tested locally.** | Bugs found late. | CI end-to-end tests from phase 3; a manual check per release on a real Mac. |
| **Windows exe patching** (icon, version) goes wrong, or antivirus dislikes freshly changed exes. | Broken or flagged apps. | Use only the documented `UpdateResource` API, verify the exe still starts in CI, and fall back to the unpatched icon (the window icon is still set at runtime). |
| **WebView2 or WebKitGTK version differences** on user machines. | Features missing at runtime. | Check versions at start and say what is missing, as Pake does for content blocking on older WebView2. |
| **The GPL on generated apps** surprises someone who wants to sell an app. | A licensing complaint. | State it clearly in the README and the export dialog. |
| **Filter-list hosts** change or rate-limit. | Stale or missing lists. | The fallback copy ships with the runtime, and the conditional requests are cheap. |
| **Migration** loses logins. | Users have to sign in again. | Move the profiles (section 9), test it in phase 5, and keep the old app until the new one has started once. |

## 13. Decisions needed

Work went on with the recommended answer for each question below. Each can still change; the **Taken** note says what was built.

1. **Monorepo or a separate repo** for the runtime. Recommended: a `runtime/` folder in this repo. **Taken:** `runtime/`.
2. **Where apps are installed:** per user by default, as in section 5, or let the user pick a folder. **Taken:** per user, `%LOCALAPPDATA%\Programs\Nativy Apps` on Windows; no folder choice yet. Confirmed by the owner.
3. **The runtime's name** in the About window and in process names: for example `Nativy Runtime`, with the binary named after each app. **Taken:** the crate and binary are `nativy-runtime`; each app's exe, process and window carry the app's own name. Confirmed by the owner.
4. **Minimum versions:** macOS 14 (as Pake), Windows 10 21H2+ with WebView2, and WebKitGTK 4.1. **Taken:** as proposed; nothing checks them yet. Confirmed by the owner: no check.
5. **The export formats** wanted later: portable zip, dmg, or none. **Open.** Until then a Windows app made from the runtime has no installer to share; **Build with pake-cli** still makes one.
6. **Start the spike (phase 0)** now, on this branch. **Done.**

Questions that came up while building phase 1 (same rule: the default was taken, to be confirmed):

7. **How far the IPC grant reaches.** Taken: the configured host without `www.`, plus its subdomains, plus https for an http address. Not the whole registrable domain (`app.example.com` doesn't grant `example.com`). Since the V3.22.0 merge it never crosses a public suffix, checked with the `psl` crate as upstream does: `www.github.io` keeps its `www.`. Wider if sign-ins on a parent domain need it? Confirmed by the owner.
8. **What still goes through pake-cli on Windows:** apps that open a local file, WebAssembly apps (they need COOP/COEP headers set at compile time) and debug builds. Taken: they fall back to pake-cli, and the log says why. **Local-file apps moved to the runtime on 2026-12-09:** Nativy copies the pages into `nativy/site` (a folder whole, a file alone or with its folder, as pake-cli does; links skipped), and the runtime serves them with upstream's `local_site.rs`. Confirmed by the owner: keep the fallback.
9. **Icons in SVG, WebP, JPEG or ICNS** aren't converted for the exe yet, so those apps keep the runtime's icon. Taken: leave them for phase 5, since Nativy's site icons and monograms are PNG. Owner: convert them in phase 5. Built 2026-12-10 (`appicons::decode`).
10. **Removing an app keeps its data** (sign-ins, settings), both from Nativy's Delete (unless **Reset app data** is ticked) and from Windows' Settings > Apps. Taken: keep it, as a browser keeps a profile. Confirmed by the owner.
11. **Three `invoke.rs` tests** carried over from Pake fail on this PC (local-server redirect and cookie tests). Unmodified Pake fails them here too, so it's the machine, not the fork. Taken: leave them; CI shows whether they pass on a clean runner.
12. **The macOS runtime build** (universal binary) is left for phase 3, with macOS creation.

Questions from phase 2 (same rule):

13. **Custom CSS with `@import`.** A constructed stylesheet can't hold `@import` rules, so they become `<link>` elements, which load only where the site's Content-Security-Policy allows their address. The rest of the CSS is never blocked. Taken: that, and the editor help could say so. Owner: add the hint to the custom CSS editor. Built 2026-12-10.
14. **Deferred from phase 2:**
    - Showing the window before the page loads. It needs a first-paint signal and a saved background colour on Windows; start-up already equals pake-cli's. Built 2026-12-10: shown at once in the page's remembered colour (owner's choice). Owner: do this before the runtime ships; the other two can wait.
    - Extra IPC domains listed in the config.
    - One shared shortcut parser list (the runtime's) instead of the copies in `validate.rs` and `validation.ts`. The runtime now reports a bad shortcut, which Nativy shows on the app's page.
15. **Start-up error dialogs on macOS and Linux** use the system's own tools (`osascript`; `zenity`, else `kdialog`) rather than a GUI library in the runtime. A Linux desktop with neither shows nothing; `last-error.txt` and Nativy's card still say why. Taken: that. Confirmed by the owner.
16. **Content blocking options** are four switches (ads, trackers, cookie notices, Chinese sites) and one text field of sites to leave alone, not a group picker. Lists are checked at most once a day, when an app with blocking is made or Nativy starts, never on a timer while Nativy runs. A list that fails to download keeps its copy, and a failed check waits a day too, unless a list is missing. Taken: that. Confirmed by the owner.
17. **Sign-ins when moving to the runtime** are copied, not moved, without the caches, so the old pake-cli install keeps working until the user removes it. It happens only for an app built before, and never replaces a runtime profile. If the app was renamed since its pake-cli build, the old profile (under the old name) is not found. Taken: that. Confirmed by the owner.
18. **The runtime's version** comes from `runtime/src-tauri/Cargo.toml` and drives **Update apps**. Nothing checks that it was raised when the runtime changed in a release. Decided by the owner: **derive it automatically** from a hash of the runtime's source at build time, so any runtime change makes **Update apps** offer a remake. Built 2026-12-10 (`src-tauri/build.rs`).
19. **Old pake-cli installs** (§9: MSI uninstall with a UAC prompt, macOS `/Applications`, Linux packages) are not handled yet. Decided 2026-12-09 by the owner: **offer removal, asking before each one** (as §9 says). Built 2026-12-10 (`oldcopies.rs`; see `NEXT_STEPS.md`).
20. **Camera and microphone on macOS:** every app declares both (entitlements), so video sites work; macOS still asks before each first use. Confirmed by the owner.
21. **Mac signing without an identity:** apps are signed ad hoc. Confirmed by the owner.
22. **The Update apps banner** is hidden while **Build with pake-cli** is on. Confirmed by the owner.
23. **A renamed app's old pake-cli sign-ins** (under its old name) are not looked up when it moves to the runtime. Confirmed by the owner: leave it.
24. **Filter lists:** the five lists in `runtime/filters/sources.json`, a 32 MB cap per download, the user agent `Nativy/<version> (filter list update)`, and "Ads on Chinese sites" under advanced options. Confirmed by the owner.
25. **How old pake-cli copies are removed** (after a confirm for each): Windows runs the uninstaller quietly (MSI still shows its admin prompt), macOS moves the bundle to the Trash, Linux shows the command to run. Confirmed by the owner.
26. **The first automatic runtime version** makes every app made so far (recorded `0.1.0`) offer one remake. Confirmed by the owner.

Noticed in phase 1, to fix later:

- ~~`npm run app:build` recompiles the runtime every time.~~ Fixed 2026-12-09: Pake's `build.rs` watched files only its CLI writes (FEATURE_AUDIT §13.4).
- Settings still says "Building needs Node.js, Rust and your platform's native tools" on Windows. The environment section belongs to the pake-cli path now; phase 5 reworks it with the rest of the build UI.
