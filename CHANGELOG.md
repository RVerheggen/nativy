# Changelog

All notable changes to Nativy. Each release has one `## x.y.z (date)` section; the release page and the in-app update dialog both read it. Sections under `### Releases`, `### Development` or `### Internal` are for developers and are hidden from both.

## Unreleased

### Changed
- On Windows, Nativy makes web apps from its own runtime instead of compiling each one: an app is ready in about a second, and Node.js, Rust and the Visual Studio build tools are no longer needed. Each app is installed for you alone under `%LOCALAPPDATA%\Programs\Nativy Apps`, with its own name, icon and version, a Start menu shortcut and an entry in Settings > Apps. Apps that open a local HTML file or folder are made this way too, with a copy of the pages in the app's folder; update the app to pick up changed pages. WebAssembly apps and debug builds are still built with pake-cli, and so is every app when **Build with pake-cli (legacy)** is on in Settings.
- Apps made from the runtime are GPL-3.0, like the runtime, which is a modified version of Pake. That changes nothing for apps you use yourself; it matters only if you share an app and want to keep its code closed.
- Ctrl+W, zoom, downloads and notifications work on every page of the app's site, `www.` and sign-in subdomains included, not only on its exact address.
- In apps made from the runtime on Windows:
  - Custom CSS applies before the page is drawn, even on sites with a strict security policy. `@import` rules load where the site allows them.
  - A changed address, Width and Height, Zoom or Frameless window setting now wins over what the app remembered from before.
  - Width and Height are the same size at any display scaling.
  - A problem with the activation shortcut is shown on the app's page in Nativy.
  - New option **Run custom JavaScript early**: custom JavaScript runs before the page's own scripts.
- On macOS and Linux too, Nativy makes apps from its runtime instead of compiling them. On macOS each app goes in `~/Applications`, signed with Nativy's own certificate; on Linux in `~/.local/share/nativy/apps`, with a menu entry. An app that cannot start now says why in a dialog on every platform.
- New **Content blocking** options for apps made from the runtime: block ads, trackers, cookie notices and ads on Chinese sites, with a list of sites to leave alone. Nativy keeps the filter lists up to date for every app, checking once a day, so apps don't need remaking. Ads played inside a video (YouTube, Twitch) are not blocked, and cookie notices are hidden on many sites, not all.
- Apps made from the runtime get their own icon from SVG, WebP, JPEG and ICNS files too, not only PNG and ICO. SVG text is left out, and an ICNS file needs PNG images inside (any made in the last decade has them).
- Browser extensions for apps made from the runtime, on Windows and macOS 15.4 or later: **Add extension…** in the editor takes an unpacked extension's folder and first shows which sites it can read and change and what else it may do.
- New macOS options for apps made from the runtime: **Title bar in the page's colour**, **Back and Forward buttons** in the title bar, and **No Dock icon** (the app lives in its menu bar icon).
- New option **Open at sign-in** (Behaviour): an app made from the runtime opens when you sign in to your computer, hidden in the tray if it starts there. Removing the app, or turning the option off and remaking it, removes it from sign-in again.
- Apps still built with pake-cli can be moved to Nativy's runtime: the Applications page and each app's page offer **Move to the new runtime**, which remakes the app in a moment. Its sign-ins and settings come along, and its page then offers to remove the old copy.
- Settings groups everything only pake-cli builds use (output folder, pake-cli source, mirrors, the build tools check and the build cache) under "pake-cli (legacy)". While Build with pake-cli is off it is folded away, and the build tools are only checked once it is opened.
- Building an app made from the runtime shows a short list of what was done (its icon, Start menu shortcut or install, signing, sign-ins and the app file, each marked done or with a warning) instead of the build log, which stays one click away under "Show full log".
- Apps made from the runtime open their window at once, in the colour their page had last time, and the page draws into it as it loads. Before, the window stayed hidden until the page had finished loading, which on a slow site took seconds.
- When a new version of Nativy brings a changed runtime, the Applications page offers **Update apps**, which remakes the apps made from the earlier one in a moment, keeping their logins and settings.
- An app that Nativy has moved to its runtime shows on its page when the copy installed from an earlier pake-cli build is still there, with a **Remove…** button that asks first. On Windows Nativy runs that copy's uninstaller (an MSI asks for administrator permission); on macOS it moves the app to the Trash; on Linux it shows the command to run. Only copies that carry the app's identifier are listed, so another program with the same name never is.

### Fixed
- In apps made from the runtime on Windows, a site that switches to dark mode with a class on the page now goes back to light when Windows does. Sign-in popups stay on screen, and a download falls back to a direct connection when the proxy can't be used. These come from Pake V3.22.0.

### Development
- `runtime/` holds the runtime (GPL-3.0, based on Pake V3.22.0; see `runtime/UPSTREAM.md` and `runtime/NOTICE.md`). `npm run runtime:build` builds it into `src-tauri/resources/runtime/`, and `npm run app:build` does that first.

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
