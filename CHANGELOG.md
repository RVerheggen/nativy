# Changelog

All notable changes to Nativy. Each release has one `## x.y.z (date)` section; the release page and the in-app update dialog both read it. Sections under `### Releases`, `### Development` or `### Internal` are for developers and are hidden from both.

## 0.1.6 (2026-12-08)

### Changed
- On macOS, Nativy signs every app it builds with a certificate it makes on your Mac, instead of a signature that changed with every build. A rebuilt app now keeps its camera, microphone and keychain permissions. No Apple account is needed. The certificate stays in a keychain of Nativy's own; codesign never asks for your password. Apps built before this ask for those permissions once more after their next rebuild.

## 0.1.5 (2026-12-07)

### Fixed
- Apps for a site that sends you on to `www.` (or from http to https), such as twitch.tv, lost Ctrl+W, Ctrl+Q, zoom, dragging a frameless window, downloads and notifications. The app only grants those to pages on its exact address. Nativy now builds the app with the address the site sends you to; the address you entered stays as it is. Rebuild such an app to fix it.

### Releases
- The release workflow creates the draft once, before the builds. The build jobs each made their own when they finished together, which split the files and `latest.json` over two drafts.

## 0.1.4 (2026-12-07)

### Fixed
- Turning **Frameless window** on or off now takes effect when you rebuild an app you already used. The app remembered whether its window had a title bar and kept it, over the setting.
- A changed **Initial zoom** setting now takes effect when you rebuild. The app remembered its zoom, including the one from the setting, and kept it. Zooming with Ctrl/⌘ + and − is still remembered until you change the setting.
- Changing an app's address now opens the new site. With **Reopen the last page** on, the app reopened the last page of the old site.
- **Activation shortcut** now accepts only shortcuts the app can use. Meta, AltGr, Return and Plus were accepted but did nothing; CmdOrControl and CommandOrCtrl work and are now accepted.

### Changed
- The **Width** help says that the size applies to the first start; after that, the app opens at the size you left it. It also says that on Windows the size is in screen pixels, so on a scaled display the window opens smaller.

## 0.1.3 (2026-12-07)

### Added
- Apps use the website's own icon when you don't pick an image. Nativy asks only the site itself, never a logo service, and ignores cookie-consent or sign-in pages on other sites that a site sends you to first. The editor shows the icon as soon as you enter the address, and **Use monogram** keeps the letter instead. Turn it off in Settings under **Use each site's own icon**.
- Builds queue up. Building an app while another builds puts it in line, marked **Queued**, and it starts by itself when its turn comes. **Remove from queue** takes it out again. Builds still run one at a time, because pake-cli builds inside its own install folder.

### Changed
- An app without an icon now gets the same monogram in its window and taskbar as in Nativy, instead of a generic window symbol. Existing apps pick up their site's icon, or the monogram, the next time you build them.

## 0.1.2 (2026-12-06)

### Changed
- The Windows installer shows Nativy's icon, and Windows lists Nativy as the publisher.

## 0.1.1 (2026-12-06)

### Changed
- Closing or quitting Nativy while an app is building now asks first: **Keep building**, or **Stop and quit**. Stopping cleans up the unfinished build (its processes, the build lock and temporary files) before Nativy closes, so the next build starts cleanly.

## 0.1.0 (2026-12-06)

### Added
- Turn a website, a local HTML file or a folder with `index.html` into a desktop app for Windows, macOS or Linux, built with pake-cli 3.21.
- Options for the window, tray, global shortcut, links, custom CSS and JavaScript, downloads, privacy, proxy and packaging, grouped and with warnings for risky choices. Options for other platforms are labelled.
- Live build log, cancel at any time, then launch, rebuild, reveal or remove an app. Reset an app's data on every platform.
- Environment check for Node.js, Rust and your platform's build tools.
- Light and dark appearance, a collapsible sidebar and keyboard shortcuts.
- Automatic updates: Nativy checks for new versions, shows what changed since yours, and installs signed updates. Settings and About have a **Check for updates** button and a link to the release notes.

### Releases
- Release workflow on GitHub Actions: signed updater artifacts and `latest.json` on a draft release for Windows, macOS (universal) and Linux.
- macOS builds are signed with a stable self-signed certificate, so updates keep the app's identity.
