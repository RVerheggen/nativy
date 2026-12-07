# Nativy

**From web to native.** Nativy is a small desktop app that turns websites, and local HTML, into standalone desktop applications for Windows, macOS and Linux.

It is built with Tauri 2, Rust, Vite, React and TypeScript. The apps it creates are built with the open-source [pake-cli](https://github.com/tw93/Pake), which Nativy runs as a separate program.

## What it does

- Create an app from a URL, a local HTML file or a folder with `index.html`. Give it a name and an icon, or let it use the site's own icon (fetched from the site, never from logo services) or its monogram.
- Configure every pake-cli option worth exposing: window size and behaviour, tray, global shortcut, link handling, custom CSS/JS, downloads, privacy, proxy and packaging. Options arrive in groups, and risky ones carry a warning. Options for other platforms are shown, labelled, and marked as having no effect here.
- Build with a live log, cancel at any time, then launch the app, reveal the installer, rebuild or remove it.
- Reset an app's data (cookies, storage, window state) on every platform.
- Check the build environment before building: Node.js, Rust, MSVC and WebView2, Xcode tools, WebKitGTK, and a stale build lock.

### How Nativy uses pake-cli

Nativy covers the gaps the [feature audit](FEATURE_AUDIT.md) found. [FEATURES.md](FEATURES.md) lists every Pake option and how Nativy handles it.

| Concern | What Nativy does |
| --- | --- |
| Version drift | Pins pake-cli **3.21.0**. It uses a global `pake` only on the same 3.21 line, otherwise `npx pake-cli@3.21.0`. |
| Config | One `--config <file> --json` file per build. It uses the camelCase keys from Pake's schema and absolute paths only. |
| Privacy | Always passes an icon, so pake-cli never sends the site's address to third-party logo services. Without an image of your own, Nativy fetches the site's icon from the site itself (its HTML, web app manifest or `/favicon.ico`), else uses the app's monogram. |
| Identity | Generates a stable `identifier` once per app, so renaming keeps the app's data. |
| Launching | Always sets `keepBinary`, so Nativy can start the built app. |
| Outputs | Each build gets its own folder. Pake writes `<name>.<ext>` into the working directory and overwrites silently. |
| Cache | `CARGO_TARGET_DIR` points to Nativy's cache folder instead of the npm package. |
| Results | Reads the single JSON line from stdout and streams stderr as the build log. Handles exit codes 2, 3, 4 and 1. |
| Cancel | Kills the whole process tree (`taskkill /T /F` on Windows, the process group elsewhere), then removes the stale `.pake-build.lock` and Pake's temporary workspaces. Closing Nativy during a build asks first, then cancels the same way before it quits. |
| Validation | Checks the app name, version (MSI rules), proxy scheme (http/socks5), global shortcut, safe domains and internal-URL regex (compiled with Node, as the app does). Checks happen before a build. |
| Profiles | Keeps app names unique, because pake-cli shares a browser profile between apps of the same name on Windows and Linux. |

### Ad removal, honestly

Every app includes Pake's built-in site styles, which hide X's promoted posts and YouTube's banner ad. You can hide anything else with your own CSS or JavaScript. **Nativy does not block ads or trackers at the network level.** Pake's filter-list blocking is only available in its runtime template, which pake-cli cannot enable.

### Known platform limits

These limits come from Pake and are shown in the app (About, app details, and next to each option).

- The hidden title bar works on macOS only; Windows and Linux use a frameless window.
- Linux: the tray icon has a menu but no click action, global shortcuts are unreliable on Wayland, and sign-in popups open in the same window.
- Windows: no taskbar badge.
- Windows/Linux: keyboard shortcuts live in the page, so they stop working after the app navigates to another site.
- A proxy must be http or socks5. On macOS it only works when the app is built on macOS 14 or later.
- Apps are not signed by a publisher. On Windows, SmartScreen may warn the first time an app is opened. On macOS, Nativy signs each app with a certificate it makes on your Mac (in a keychain of its own, `Nativy Local App Signing`), so a rebuilt app keeps its camera, microphone and keychain permissions. Gatekeeper does not warn for apps built on your Mac, but does when you copy one to another Mac.

## Develop

Requirements: Node.js 22.12+, Rust (stable), and Tauri's [platform prerequisites](https://v2.tauri.app/start/prerequisites/). Building *apps* with Nativy needs the same tools.

```sh
npm install
npm run dev          # UI only, in the browser, with a mock backend (?empty, ?reset, ?update)
npm run app:dev      # the real desktop app
npm run typecheck
npm run build        # frontend
npm run app:build    # desktop app and installers
cd src-tauri && cargo test
```

In plain Vite (`npm run dev`) the UI talks to an in-browser mock backend, so it can be designed and tested without Rust. Builds are simulated there; a URL containing `fail` simulates a failed build.

### Layout

```
src/
  styles/tokens.css    design tokens (light and dark)
  styles/app.css       component and layout styles
  components/          Button, Input, Dialog, DropdownMenu, Toast, ApplicationItem, Sidebar…
  views/               Applications, App details, Create/Edit dialog, Settings, About
  lib/options.ts       catalogue of per-app options, platform limits and warnings
  lib/validation.ts    client-side mirror of the Rust validation
  lib/backend.ts       backend interface; tauriBackend.ts and mockBackend.ts implement it
  lib/updates.tsx      update checks and install; views/UpdateDialog.tsx shows what's new
src-tauri/src/
  pake.rs              config writer, CLI resolution, process control, result parsing
  builder.rs           build orchestration, log streaming, notifications
  validate.rs          authoritative validation
  envcheck.rs          pre-flight environment check
  appdata.rs           "reset app data"
  store.rs             JSON library with atomic writes
  e2e.rs               end-to-end build test (ignored by default)
  commands.rs          Tauri commands (each granted explicitly in capabilities/main.json)
```

### Testing

Development and manual testing happen on **Windows**. GitHub Actions builds and tests on `windows-latest`, `macos-latest` and `ubuntu-latest`. A green CI build on macOS or Linux means it compiles and packages. It does not mean those platforms were tested at runtime.

An end-to-end test runs a real pake-cli build through the same code the app uses (validation, config file, process, log, result). It needs the build tools and network access and takes a few minutes, so it only runs when asked:

```sh
cd src-tauri && cargo test e2e -- --ignored --nocapture
```

## Releases and updates

Installed copies update themselves from this repository's GitHub releases. Every update is checked against the public key in `tauri.conf.json` before it installs, and the update dialog shows the `CHANGELOG.md` sections since the installed version.

1. Bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, and rename `## Unreleased` in `CHANGELOG.md` to `## x.y.z (date)`. Notes under `### Releases`, `### Development` or `### Internal` are hidden from users.
2. Push to `main`, then run **Actions → Release → Run workflow**. It builds Windows, macOS (universal) and Linux, signs the updater files and uploads everything with `latest.json` to a **draft** release. Don't push to `main` until it has finished: if the workflow files on `main` change mid-run, GitHub refuses to create the draft.
3. Check the draft, then **Publish** it. Installed copies see the update on their next check. Don't push `v*` tags yourself: publishing creates them.

The workflow needs these repository secrets:

| Secret | What it is |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The updater key. Installed copies only accept updates signed with it. |
| `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD` | A self-signed code signing certificate ("Nativy Code Signing", base64 `.p12`). |

Keep both backed up. Without the updater key, installed copies can never accept another update. Without the same certificate, macOS treats the next build as a different app. Updater artifacts are only made by release builds (`--config src-tauri/tauri.release.conf.json`), so local builds and CI don't need the updater key.

**macOS signing.** The macOS app is signed with the self-signed certificate (`.github/scripts/macos-signing.sh`), so every build has the same identity: macOS keeps its keychain items and privacy permissions across updates and reinstalls. It is not notarized, so Gatekeeper still warns on first open; that needs an Apple Developer ID. Tauri's own certificate import only accepts Apple-issued certificates, which is why the script imports it and passes the name in `APPLE_SIGNING_IDENTITY`. Both workflows check the signature afterwards (`macos-verify.sh`).

## Attribution and licence

Nativy is released under the MIT licence.

Apps are built with [pake-cli](https://github.com/tw93/Pake) by tw93 and contributors, licensed GPL-3.0 with the Pake output exception. Nativy does not bundle, modify or redistribute pake-cli. It downloads the pinned version from npm, or uses one you installed, and runs it as a separate program. Apps produced through pake-cli's standard build process may be licensed as their authors choose.

Nativy is an independent project. It is not affiliated with or endorsed by the Pake project, and "Pake" is used here only to identify the software Nativy runs. Some names inside generated apps are fixed by pake-cli and cannot be changed through its options: the `pake-` binary prefix, the Linux desktop-entry prefix, and the macOS "About Pake" menu item.
