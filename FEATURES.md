# Nativy — Functional Requirements & Feature Preservation

> See [`FEATURE_AUDIT.md`](FEATURE_AUDIT.md) for the audit behind these requirements. It covers Pake V3.21.0, commit `705f738`, and gives the source files, test coverage and platform evidence for each feature. Requirement IDs such as **R-WIN-3** refer to the [coverage checklist](#11-pake-capability-coverage-checklist).

> **Since 0.3.0** Nativy no longer runs pake-cli: every app is made from its own runtime (see [REWRITE_PLAN.md](REWRITE_PLAN.md)). The requirements below were written for pake-cli builds; those about its process, config file, cache and packaging options (R-PKG-*) no longer apply.

## 1. Project Objective

Nativy is a custom-developed desktop application based on the open-source Pake project.

The goal is to preserve the useful functionality of Pake while developing an independent product identity, improved user experience and maintainable architecture.

**Important:** Rebranding must never be treated as permission to remove existing functionality.

Before implementing changes, inspect the existing repository and document all implemented features, their dependencies and their current behaviour. That audit is done: see `FEATURE_AUDIT.md`.

The existing implementation is the primary reference for feature preservation.

### 1.1 How Nativy relates to Pake

- Nativy is a desktop application (Tauri, Rust, Vite). It creates and manages apps by running the open-source `pake-cli` as a separate process, using a per-app `--config` JSON file and `--json` machine output.
- Every app Nativy builds **is Pake's runtime shell**. All of Pake's runtime features (sections 4–5 of the audit) are therefore preserved by construction. Nativy's job is to **expose their options well**, not to reimplement them.
- Nativy pins a tested `pake-cli` version, because Pake's option set changes often.
- Pake is GPL-3.0 with an output exception. Nativy stays an unmodified-Pake consumer unless a deliberate decision says otherwise (see section 3.3 and audit section 11).

## 2. Core Application Features

Nativy must support:

- Creating desktop applications from arbitrary website URLs.
- Creating desktop applications from a **local HTML file or a folder containing `index.html`** (Pake supports both).
- Custom application names, validated before the build against Pake's rules (Linux is stricter).
- Custom application icons from PNG, JPG, WebP, SVG, ICO or ICNS. Nativy always supplies the icon itself, so Pake never sends the hostname to third-party logo services. Without an image of its own, a web app gets the site's own icon, fetched by Nativy from the site itself (the icons its HTML and web app manifest declare, then `/favicon.ico`); otherwise the monogram Nativy shows for it. **Settings → Use each site's own icon** turns this off; the editor offers **Use monogram** per app.
- A **stable application identifier** per app, generated once by Nativy and kept across renames, so that app data and upgrades survive.
- Custom window dimensions, including minimum width and height.
- Configurable window decorations (hidden title bar on macOS, frameless on Windows/Linux).
- Persistent website sessions, with one isolated WebView profile per app. Nativy must keep app names unique, because Pake keys profiles by name on Windows and Linux.
- Website authentication and cookies, including sign-in popups and SSO flows (see 4.3).
- Application configuration and persistence.
- Application editing, rebuilding and removal, including an optional "reset app data" that clears the app's profile on every platform.
- Multiple independently configured applications.

## 3. Website Customization

Preserve and improve Pake's customization capabilities.

### 3.1 Custom CSS

- Inject custom CSS into packaged websites (Pake: `--inject *.css`).
- Allow users to customize website appearance.
- Support hiding unwanted website elements.
- Support website-specific styling.
- Keep Pake's fallback for sites whose Content Security Policy blocks `<style>`; it uses `adoptedStyleSheets`.

### 3.2 Custom JavaScript

- Inject custom JavaScript into packaged websites (Pake: `--inject *.js`).
- Allow website-specific functionality.
- Support keyboard shortcuts and custom interactions.
- Provide appropriate error handling: validate the files before the build and show build errors clearly.
- Warn the user about two Pake behaviours:
  - injected code runs on **every** site the app opens, sign-in pages included;
  - code that contains the text `__TAURI__` exposes the native bridge to all pages.

### 3.3 Ad Removal

What Pake actually provides (audit section 8):

- **Built-in site CSS (always on in every Pake app):** hides X promoted tweets and YouTube's masthead ad, plus layout tweaks for a few sites. This must be preserved; it comes with the runtime.
- **User CSS/JS rules:** allow website-specific customization rules, kept isolated to the relevant application.
- **Filter-list content blocking** (EasyList, EasyPrivacy, AdGuard Cookie Notices, EasyList China) exists in Pake's code, but only in its *runtime-template* build, used by the separate Pake desktop app. **`pake-cli` cannot enable it.** For Nativy to offer it, one of the routes in audit section 12 must be chosen and implemented:
  - a runtime template, preferred because Pake stays unmodified;
  - a patched Pake build.

  Asking Pake upstream for a CLI option was considered and declined (2026-12-04).

Do not claim network-level ad blocking unless it is implemented and verified. Even then, state its limits: lists are frozen at build time, YouTube video ads are not blocked, and on Windows it needs a recent WebView2.

## 4. Desktop Integration

Preserve native desktop functionality.

### 4.1 Windows and app lifecycle

- Window size, minimum size, maximize on start, fullscreen on start, always on top.
- Window size and position remembered between launches (automatic).
- No white flash on start: windows show once the page has loaded (automatic).
- Window controls and immersive modes: the hidden title bar (macOS) and frameless window (Windows/Linux) both get Pake's drag strip, where double-click toggles fullscreen.
- Fullscreen: F11 on Windows/Linux, the macOS menu, and the site's own fullscreen API.
- Light/dark theme: follows the system, or forced dark. The window also follows the page's own theme markers.
- Zoom controls with an initial zoom level (50–200 %).
- Reopen the last visited page on launch (default on; can be disabled).
- Single instance by default: relaunching focuses the app. Multi-instance as an advanced option.

### 4.2 System tray and background behaviour

- System tray icon and menu (Show, Hide, Quit, plus New Window when multi-window is on). Left-click toggles the window on Windows and macOS; Linux has the menu only.
- Custom tray icon. Pake's CLI path for this is likely broken (audit 5.2), so Nativy defaults to the app icon until it is verified or fixed.
- Hide on close. On Windows/Linux, Nativy must require the tray or a global shortcut alongside it, otherwise the app becomes invisible but keeps running.
- Start hidden in the tray.
- A global activation shortcut that shows or hides the app, validated by Nativy.
- macOS Dock reopen (automatic).

### 4.3 Multiple windows, popups and links

- Multi-window support: extra windows from the tray, from a relaunch, and from ⌘N on macOS, where they also become native tabs.
- Sign-in popups and SSO: Google, Microsoft, Apple, Okta, OneLogin and OAuth/SAML flows stay inside the app (automatic). Real popup windows close themselves when done.
- External link handling:
  - external links open in the system browser;
  - "internal" domains can be configured (Pake: `--safe-domain`, `--internal-url-regex`);
  - links that open a new window can open in-app (`--new-window`);
  - everything can be forced in-app (`--force-internal-navigation`);
  - mailto: and tel: go to the OS.

### 4.4 Downloads

- File downloads go to the system Downloads folder or a configured folder, with toasts and "show in folder". The session cookies are used, so signed-in downloads work.
- The in-page right-click menu on images, videos and links (Download, Copy address, Open in browser) is preserved (automatic).

### 4.5 Notifications and badges

- Native notifications from the website's Notification API, including click-to-focus.
- Dock/taskbar badge from the Badging API on macOS and on Linux (Unity-style launchers only). Windows has no badge support (Tauri limitation); document it.

### 4.6 Other integration

- Drag and drop: the site's own HTML5 drag and drop must keep working. Pake disables Tauri's file-drop handler for this.
- Find in page (opt-in).
- Clipboard helpers, and the IME Enter guard for Chinese, Japanese and Korean input (automatic).
- Platform-appropriate keyboard shortcuts (section 5).
- macOS:
  - native `alert`, `confirm` and `prompt` sheets;
  - swipe back and forward;
  - passkeys with Touch ID, bound to the app;
  - HTTP Basic auth prompt;
  - camera and microphone entitlements.
- Windows: the built-in password saving of the browser engine, WebView2 (opt-in).
- Linux:
  - per-site camera and microphone prompts;
  - the Wayland header bar;
  - WebKitGTK rendering workarounds;
  - an error page with "Try again" when a load fails.
- Crash recovery: the page reloads after a web-process crash (automatic).

## 5. Keyboard Shortcuts

Preserve existing navigation shortcuts where supported. Pake's shortcuts per platform are:

| Action | macOS (native menu) | Windows / Linux (in-page) |
| --- | --- | --- |
| Back / Forward | ⌘[ / ⌘], swipe | Ctrl+[ / Ctrl+], Alt+← / Alt+→ |
| Refresh | ⌘R | Ctrl+R |
| Zoom in / out / reset | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| Fullscreen | ⌃⌘F (menu) | F11 |
| Close / hide window | ⌘W | Ctrl+W |
| Quit | ⌘Q | Ctrl+Q |
| Return to application home | ⌘⇧H | Ctrl+Shift+H |
| Copy current URL | ⌘L | Ctrl+L |
| Scroll to top / bottom | ⌘↑ / ⌘↓ | Ctrl+↑ / Ctrl+↓ |
| Find / next / previous (opt-in) | ⌘F / ⌘G / ⌘⇧G | Ctrl+F / Ctrl+G / Ctrl+Shift+G |
| New window (multi-window) | ⌘N | (tray menu only) |
| Paste and match style | ⌘⇧⌥V | — |
| Clear cache and restart | ⌘⇧⌫ | — (Nativy offers "reset app data" instead) |
| Toggle always on top | Window menu | — |

- **Customizable shortcuts where appropriate:**
  - Pake offers a global activation shortcut, and a switch that turns off the in-page shortcuts (`--disabled-web-shortcuts`).
  - Pake does not support remapping individual shortcuts. That remains a future enhancement.
- **Avoid intercepting keyboard shortcuts that should belong to the packaged website.** Expose `--disabled-web-shortcuts` for sites whose own shortcuts clash.

## 6. Packaging & Developer Experience

Preserve the ability to create distributable desktop applications.

Support:

- **Custom application metadata:** name, identifier, version, window title.
- **Custom icons.**
- **Configurable window settings.**
- **Declarative configuration:** one JSON config per app, Pake's `--config` schema.
- **CLI-based packaging.**
- **Local project packaging where supported.**
- **Machine-readable CLI output:** `--json` and exit codes 0/1/2/3/4.
- **Installers per platform:**

  | Platform | Formats | Architectures |
  | --- | --- | --- |
  | Windows | MSI | x64, arm64 |
  | macOS | DMG or `.app`, with optional install to /Applications | Intel, Apple silicon, universal |
  | Linux | deb, AppImage, rpm, Arch `.pkg.tar.zst` | x64, arm64 |

  Plus the raw executable (`--keep-binary`), which Nativy uses to launch apps.
- **Advanced build options:**
  - debug build;
  - Windows toolchain (MSVC/GNU);
  - MSI installer language;
  - China mirrors.
- **Build robustness that Pake lacks:**
  - a full environment pre-flight check covering Node, Rust, MSVC/WebView2, Xcode CLT and the Linux webkit packages;
  - a dedicated build cache;
  - one output folder per app;
  - reliable cancellation that also clears Pake's build lock;
  - a build queue: builds run one at a time, because Pake builds inside its own install folder, and the rest wait their turn;
  - validation of the fields Pake does not validate.
- **Automated builds through GitHub Actions:** Nativy's own CI covers Windows, macOS and Ubuntu. Pake's `action.yml` probably only works inside a Pake checkout, so it is not relied on.

The CLI and desktop application should share the same underlying configuration model wherever practical. Nativy's per-app settings map one-to-one onto Pake's config keys.

## 7. Cross-Platform Requirements

All core functionality must support:

- Windows.
- macOS.
- Linux.

Platform-specific functionality must be implemented with appropriate fallbacks.

A feature must not silently disappear on a platform without documenting the limitation. Known limitations inherited from Pake that Nativy must show in its UI or documentation:

| Limitation | Platforms |
| --- | --- |
| Hidden title bar | macOS only; Windows/Linux use a frameless window instead |
| No tray click (menu only); global shortcuts unreliable on Wayland; sign-in popups navigate in place; no popup self-close | Linux |
| No taskbar badge; `--wasm` only effective here | Windows |
| No native menu: shortcuts are in-page and stop working after navigating to another site | Windows/Linux |
| Proxy needs a macOS 14+ build machine | macOS |
| Proxy accepts http and socks5 only | all |
| `--ignore-certificate-errors` | every site on Windows; one host on macOS; no effect on Linux |
| Passkeys | macOS: Pake's app-bound passkeys; Windows: engine-native; Linux: none |
| Clear cache in-app | macOS only; Nativy covers the others with "reset app data" |
| Unsigned builds: SmartScreen (Windows) and Gatekeeper (macOS) warnings | Windows, macOS |

## 8. Feature Preservation Rules

Before modifying existing functionality:

- Inspect the existing Pake implementation.
- Identify all existing features and their implementation locations.
- Document feature dependencies and platform limitations.
- Identify functionality that is already working.
- Preserve working functionality during the redesign.
- Implement missing functionality only after understanding the existing architecture.
- Test changes against the original behaviour.

Do not rewrite existing working Rust or Tauri functionality merely to make the architecture look cleaner.

Do not remove features without explicitly documenting the reason. Options Nativy deliberately does not expose are listed with reasons in the [coverage checklist](#11-pake-capability-coverage-checklist).

Security-relevant Pake options must carry a clear warning in the UI:

- `--ignore-certificate-errors`;
- `--force-internal-navigation`;
- injected JS that mentions `__TAURI__`;
- camera and microphone access.

## 9. Future Enhancements

The following are potential Nativy improvements. They are not available through `pake-cli` today.

- **Network-level ad and tracker blocking.** Implemented in Pake's runtime template only; not reachable from the CLI (section 3.3).
- **Other runtime-template-only Pake features:**
  - launch at login;
  - browser extensions;
  - macOS title-bar back/forward buttons;
  - a transparent title bar that follows the page colour;
  - hiding the Dock icon;
  - turning off the built-in site CSS.
- **Parity with the separate Pake desktop app.** It is closed source; these items come from its public description:
  - a gallery of ready-made apps;
  - app updates;
  - separate apps for other accounts;
  - no Node.js or Rust required.
- **Remapping individual keyboard shortcuts.**
- Centralized application management.
- Website-specific customization profiles.
- Improved application backup and restore.
- Advanced application configuration.
- Better application update management.
- Enhanced developer tooling.

Future enhancements must not compromise the lightweight nature of Nativy.

## 10. Definition of Completion

Nativy should not be considered a successful Pake replacement merely because it looks different.

It must preserve the useful existing functionality, provide a polished user experience and maintain cross-platform compatibility. Concretely, every row of the checklist below marked **Expose** must be reachable from Nativy's UI, or its config for Advanced items.

The visual redesign and functional implementation are separate responsibilities.

Both must be completed.

## 11. Pake capability coverage checklist

This lists every Pake capability found in the audit. **How** says how Nativy provides it:
- **Expose**: an option in Nativy.
- **Auto**: always on inside every built app; nothing to configure.
- **Pinned**: Nativy sets the value itself.
- **Later**: not reachable through `pake-cli` today.
- **No**: deliberately not exposed, with the reason given.

### Input and identity

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-IN-1 | Website URL | `url` | Expose |
| R-IN-2 | Local HTML file / folder | `url` (path), `useLocalFile` | Expose |
| R-IN-3 | App name | `name` | Expose (validated) |
| R-IN-4 | App identifier | `identifier` | Pinned (stable per app) |
| R-IN-5 | Icon (file or URL) | `icon` | Expose |
| R-IN-6 | Icon auto-fetch from third-party services | (no icon given) | No: privacy; replaced by an explicit fetch action |
| R-IN-7 | macOS Icon Composer `.icon` | `icon` | Later |
| R-IN-8 | App version | `appVersion` | Expose (validated) |
| R-IN-9 | Window title | `title` | Expose |

### Window

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-WIN-1 | Width / height | `width`, `height` | Expose |
| R-WIN-2 | Min width / height | `minWidth`, `minHeight` | Expose |
| R-WIN-3 | Fullscreen on start | `fullscreen` | Expose |
| R-WIN-4 | Maximize on start | `maximize` | Expose |
| R-WIN-5 | Always on top | `alwaysOnTop` | Expose |
| R-WIN-6 | Hidden title bar (macOS) | `hideTitleBar` | Expose |
| R-WIN-7 | Frameless window (Windows/Linux) | `hideWindowDecorations` | Expose |
| R-WIN-8 | Dark mode | `darkMode` | Expose |
| R-WIN-9 | Initial zoom | `zoom` | Expose |
| R-WIN-10 | Remember window state | — | Auto |
| R-WIN-11 | No-flash reveal, crash recovery, Wayland header bar | — | Auto |
| R-WIN-12 | Resizable | (none; always true) | Auto |

### Behaviour

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-BEH-1 | System tray | `showSystemTray` | Expose |
| R-BEH-2 | Tray icon | `systemTrayIcon` | Expose once verified (likely broken upstream) |
| R-BEH-3 | Start to tray | `startToTray` | Expose (needs the tray) |
| R-BEH-4 | Hide on close | `hideOnClose` | Expose (guarded) |
| R-BEH-5 | Global activation shortcut | `activationShortcut` | Expose (validated) |
| R-BEH-6 | Multi-window | `multiWindow` | Expose |
| R-BEH-7 | Multi-instance | `multiInstance` | Expose (Advanced) |
| R-BEH-8 | Open new-window links in-app | `newWindow` | Expose |
| R-BEH-9 | Find in page | `enableFind` | Expose |
| R-BEH-10 | Disable in-page shortcuts | `disabledWebShortcuts` | Expose |
| R-BEH-11 | Restore last URL | `restoreLastUrl` | Expose |
| R-BEH-12 | Shortcuts, menus, swipe, clipboard, IME guard | — | Auto |

### Navigation

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-NAV-1 | Safe domains | `safeDomain` | Expose |
| R-NAV-2 | Internal URL regex | `internalUrlRegex` | Expose (Advanced, validated) |
| R-NAV-3 | Force internal navigation | `forceInternalNavigation` | Expose (with warning) |
| R-NAV-4 | SSO / popup handling, mailto/tel | — | Auto |

### Content

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-CON-1 | Custom CSS / JS | `inject` | Expose |
| R-CON-2 | Built-in site CSS (incl. 2 ad rules) | — | Auto |
| R-CON-3 | Filter-list content blocking | (template only) | Later (section 3.3) |
| R-CON-4 | Context menu, toasts, fullscreen API, script dialogs | — | Auto |

### Downloads and notifications

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-DL-1 | Download directory | `downloadDir` | Expose |
| R-DL-2 | Download handling and reveal | — | Auto |
| R-NOT-1 | Notifications and badges | — | Auto |

### Sessions and privacy

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-SES-1 | Persistent per-app profile | — | Auto (unique names enforced) |
| R-SES-2 | Incognito | `incognito` | Expose |
| R-SES-3 | Password autosave (Windows) | `passwordAutosave` | Expose |
| R-SES-4 | Passkeys (macOS) | — | Auto |
| R-SES-5 | HTTP Basic auth (macOS) | `basicAuth` | Expose |
| R-SES-6 | Camera / microphone (macOS) | `camera`, `microphone` | Expose (with warning) |
| R-SES-7 | Clear app data | (macOS menu) | Auto, plus Nativy's "reset app data" for every platform |

### Network

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-NET-1 | Proxy | `proxyUrl` | Expose (validated) |
| R-NET-2 | User agent | `userAgent` | Expose |
| R-NET-3 | Ignore certificate errors | `ignoreCertificateErrors` | Expose (Advanced, strong warning) |
| R-NET-4 | WASM / SharedArrayBuffer | `wasm` | Expose (Advanced; Windows/local apps) |

### Packaging

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-PKG-1 | Targets / architectures | `targets`, `multiArch` | Expose |
| R-PKG-2 | Keep raw binary | `keepBinary` | Pinned on (Nativy launches it) |
| R-PKG-3 | Binary only (Linux) | `bundle: false` | Expose (Advanced) |
| R-PKG-4 | Install to /Applications | `install` | Expose (macOS) |
| R-PKG-5 | Windows toolchain | `windowsToolchain` | Expose (Advanced) |
| R-PKG-6 | Installer language | `installerLanguage` | Expose (list) |
| R-PKG-7 | Debug build | `debug` | Expose (Advanced) |
| R-PKG-8 | China mirrors | env `PAKE_USE_CN_MIRROR` | Expose (setting) |
| R-PKG-9 | Machine-readable output | `--json` | Pinned (always on) |
| R-PKG-10 | Config file | `--config` | Pinned (always on) |
| R-PKG-11 | Iterative build | `iterativeBuild` | No: the `.app` target covers it |
| R-PKG-12 | Drag-drop flag | `enableDragDrop` | No: deprecated and ignored by Pake |

### Template only

| ID | Capability | Pake option | How |
| --- | --- | --- | --- |
| R-TPL-1 | Launch at login, extensions, macOS nav buttons, transparent title bar, hide Dock icon, site-style toggle | runtime `pake.json` | Later (section 9) |
