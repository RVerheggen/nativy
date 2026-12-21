# Changelog

All notable changes to Nativy. Each release has one `## x.y.z (date)` section; the release page and the in-app update dialog both read it. Sections under `### Releases`, `### Development` or `### Internal` are for developers and are hidden from both.

## 0.3.9 (2026-12-22)

### Fixed
- An app whose address moves for good to another site got the monogram instead of the site's icon: Nativy looked for the icon on the old address, which has none. It now looks on the site the address leads to, when making the app and in the editor's preview.

## 0.3.8 (2026-12-21)

### Fixed
- An app whose address moves for good to another site, such as a company address that now sends you to its supplier's portal, lost Ctrl+W, Ctrl+Q, Ctrl+L, zoom, downloads and notifications on all its pages: it trusted only the address's own site. Nativy now notices a permanent redirect when it makes the app, and the app also trusts the domain it leads to, with all the names under it (a portal, its sign-in page, its other modules). Temporary redirects, such as to a sign-in page, are not followed. Apps need **Update apps** for this.

## 0.3.7 (2026-12-15)

### Changed
- Dropdowns in the app editor open a list in Nativy's own style, in light and dark, instead of the system's. This needs a recent WebView2; where the webview cannot style the list, the system's own still opens.

## 0.3.6 (2026-12-14)

### Changed
- On Windows, an app that is minimized or hidden in the tray asks its webview to use less memory after a moment; it frees caches and lets Windows page out the rest, while music, video and notifications keep running. It goes back to normal as soon as the window is shown. Apps need **Update apps** for this.

## 0.3.5 (2026-12-13)

### Added
- **Not now** on the Applications page's "older runtime" notice hides it until Nativy brings another runtime. Any change to the runtime raises the notice, also one that only matters on another system; each app's page still builds it again from the current runtime.

### Changed
- **Import…** moved from the Applications page into the New application dialog, beside its close button. Double-clicking a `.nativy` file still opens the dialog filled in.

### Fixed
- Nativy's window fits a small screen: it shrinks to the screen's free area, keeping its minimum size, instead of reaching behind the taskbar (a 1366 × 768 laptop) or past the screen's edge (a 1024-wide Mac).

### Development
- CI's full run on Windows, macOS and Linux skips pushes that change only Nativy's screens (`src/` and the frontend's config), `branding/` or `spike/`. A new Frontend workflow typechecks and builds the screens in about a minute.

## 0.3.4 (2026-12-13)

### Added
- Open a shared `.nativy` file by double-clicking it: Nativy starts, or comes to the front, with the import editor filled in. If the editor is open with changes, Nativy asks before replacing them. On Windows the files show Nativy's icon; Finder and Linux file managers name them "Nativy app settings".

### Changed
- Starting Nativy while it already runs brings the open window to the front instead of starting a second copy.

### Fixed
- On macOS, Nativy's dialogs (the app editor among them) could open one line high, with the rest to scroll.

### Development
- Nativy needs Rust 1.94 to build, as its dependencies already did; the manifest said 1.80.
- The end-to-end check runs an added extension on macOS 15.4 and later too, not only on Windows.
- The filter-list download test uses an ordinary keep-alive test server, so a local proxy (such as AdGuard) can't make it fail.
- The Mac screenshots workflow also opens a `.nativy` file with Nativy, as a double-click in Finder does.

## 0.3.3 (2026-12-12)

### Added
- Share a website app's settings with someone else: **Export settings…** in the app's More actions menu saves them as a `.nativy` file, with the address, name, every option, custom CSS and JavaScript, and the icon. **Import…** on the Applications page opens the New application editor filled in from such a file, so you check the settings before creating the app. It warns when the file adds JavaScript, a proxy or a risky option. Extensions, extra CSS and JS files and the download folder stay behind, as they live on the sender's computer. Apps made from local files can't be exported yet.

### Fixed
- On macOS, an app with the normal title bar now gives the page the height you set. The title bar was counted in it, so the page was about 30 points shorter. The page-coloured and hidden title bars were already right. Apps get the fix with **Update apps** on the Applications page; an app keeps a window size it saved before until you change its size.

### Development
- A Mac screenshots workflow, started by hand, makes three apps on a macOS runner and photographs them: the window, its menus, the title bar options, the menu bar icon and Finder. It found the title bar bug above.
- The macOS end-to-end check now expects the page's exact height.

## 0.3.2 (2026-12-12)

### Fixed
- On Windows, a rebuilt app's new icon now shows in the Start menu and on the taskbar straight away. Windows kept showing the icon it had cached for the app (such as the small YouTube icon fixed in 0.3.1) until it rebuilt its icon cache.

### Development
- CI lints Nativy's own Rust code on all three platforms and fails on any warning; two warnings only macOS and Linux saw are fixed.
- CI skips pushes and pull requests that change only Markdown files or `docs/`.

## 0.3.1 (2026-12-11)

### Fixed
- An app whose site icon has a wide transparent border, such as YouTube's, no longer looks small in the taskbar, Start menu and Dock: the border is cut down to a small margin. Build the app again to get the new icon.

### Development
- Screenshots of the app in the README and on the release page. `npm run screenshots` takes them again from the browser preview's new `?showcase` library.

## 0.3.0 (2026-12-10)

Nativy no longer uses pake-cli: every app is made from Nativy's own runtime, as most already were in 0.2.0. Apps you built with pake-cli keep working, and Nativy offers to move them.

### Changed
- Apps still built with pake-cli show **Move to the new runtime** on the Applications page and on their own page. Moving keeps their sign-ins and settings; close the apps first.
- **WebAssembly threads (SharedArrayBuffer)** no longer needs a compiled app: on Windows the app turns it on for every page. It still has no effect on websites on macOS and Linux.
- **Debug build** is now **Developer tools** (under Version and developer tools, Advanced options): the browser's developer tools in the app, with F12 or Ctrl+Shift+I, or View > Toggle Developer Tools on macOS. Apps that had a debug build keep them.
- The packaging options only pake-cli used are gone: format, installer language, Install into /Applications, universal binary, installer packages and toolchain. Apps install themselves, and on macOS they are always universal.
- Settings no longer has the pake-cli section, its build tools check or the output folder. While the build cache pake-cli left is still there, Settings > Storage offers to remove it.
- An app being made can no longer be cancelled, since it takes about a second; an app waiting its turn can still be taken out of the queue.

### Fixed
- The editor no longer says apps hide X's promoted posts and YouTube's banner ad by themselves: they don't. Content blocking blocks ads and trackers.

### Not yet tried on a Mac
Besides the items listed for 0.2.0, the Developer tools menu item has not been tried on a real Mac.

## 0.2.0 (2026-12-10)

Nativy now makes apps from its own runtime instead of compiling each one with pake-cli. An app is ready in about a second, and Node.js, Rust and the platform build tools are no longer needed.

### Apps are made in a second
- On Windows, each app is installed for you alone under `%LOCALAPPDATA%\Programs\Nativy Apps`, with its own name, icon and version, a Start menu shortcut and an entry in Settings > Apps. On macOS it goes in `~/Applications`, signed with Nativy's own certificate; on Linux in `~/.local/share/nativy/apps`, with a menu entry.
- Apps that open a local HTML file or folder are made this way too, with a copy of the pages in the app's folder; update the app to pick up changed pages.
- Building shows a short list of what was done (the icon, the Start menu shortcut or install, signing, sign-ins, the app file), each marked done or with a warning. The full log is one click away under **Show full log**.
- Apps open their window at once, in the colour their page had last time, and the page draws into it as it loads. Before, the window stayed hidden until the page had finished loading.
- An app that cannot start says why in a dialog.
- WebAssembly apps and debug builds are still built with pake-cli, and so is every app when **Build with pake-cli (legacy)** is on in Settings.

### Moving your existing apps
- Apps built with an earlier Nativy can be moved to the runtime: the Applications page and each app's page offer **Move to the new runtime**, which remakes the app in a moment. Its sign-ins and settings come along. Close the apps first.
- Once moved, an app's page shows the copy the earlier build installed, with a **Remove…** button that asks first. On Windows Nativy runs that copy's uninstaller (an MSI asks for administrator permission); on macOS it moves it to the Trash; on Linux it shows the command to run. Only copies that carry the app's identifier are listed.
- When a later Nativy brings a changed runtime, the Applications page offers **Update apps**, which remakes the apps in a moment and keeps their sign-ins and settings.

### New options
These need an app made from the runtime; apps built with pake-cli don't have them.
- **Content blocking:** block ads, trackers, cookie notices and ads on Chinese sites, with a list of sites to leave alone. Nativy keeps the filter lists up to date for every app, checking once a day, so apps don't need remaking. Ads played inside a video (YouTube, Twitch) are not blocked, and cookie notices are hidden on many sites, not all.
- **Extensions** (Windows, and macOS 15.4 or later): **Add extension…** takes an unpacked extension's folder and first shows which sites it can read and change and what else it may do. The app then grants all of it.
- **Open at sign-in:** the app opens when you sign in to your computer, hidden in the tray if it starts there. Removing the app, or turning the option off and remaking it, takes it off again.
- **Run custom JavaScript early:** custom JavaScript runs before the page's own scripts.
- On macOS: **Title bar in the page's colour**, **Back and Forward buttons** in the title bar, and **No Dock icon** (the app lives in its menu bar icon).

### Changed
- Custom CSS applies before the page is drawn, even on sites with a strict security policy. `@import` rules load where the site allows them.
- A changed address, Width and Height, Zoom or Frameless window setting wins over what the app remembered from before. Width and Height are the same size at any display scaling.
- Ctrl+W, zoom, downloads and notifications work on every page of the app's site, `www.` and sign-in subdomains included, not only on its exact address.
- App icons can be SVG, WebP, JPEG and ICNS files too, not only PNG and ICO. SVG text is left out, and an ICNS file needs PNG images inside (any made in the last decade has them).
- A problem with an app's activation shortcut is shown on its page in Nativy.
- Settings puts everything only pake-cli builds use (output folder, pake-cli source, mirrors, the build tools check, the build cache) under **pake-cli (legacy)**, folded away while pake-cli is off.
- Apps made from the runtime are GPL-3.0, like the runtime, which is a modified version of Pake. That changes nothing for apps you use yourself; it matters only if you share an app and want to keep its code closed.

### Fixed
- A site that switches to dark mode with a class on the page goes back to light when the system does. Sign-in popups stay on screen, and a download falls back to a direct connection when the proxy can't be used. These come from Pake V3.22.0.

### Not yet tried on a Mac
The macOS side passes automated tests, but nobody has tried it on a real Mac yet: the app icon and signing as you see them, camera and microphone permission kept across an update, Launchpad, the window height on a normal display, the three macOS options and Open at sign-in. Please report anything that looks wrong.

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
