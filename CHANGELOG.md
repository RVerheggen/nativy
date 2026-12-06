# Changelog

All notable changes to Nativy. Each release has one `## x.y.z (date)` section; the release page and the in-app update dialog both read it. Sections under `### Releases`, `### Development` or `### Internal` are for developers and are hidden from both.

## Unreleased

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
