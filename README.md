# Nativy

**From web to native.** Nativy is a small desktop app that turns websites, and local HTML, into standalone desktop applications for Windows, macOS and Linux. Give a site such as YouTube, Twitch, your web mail or your team's tools its own window, icon and place in the Start menu, Dock or app menu, instead of one more browser tab.

It is built with Tauri 2, Rust, Vite, React and TypeScript. Nativy makes each app from its own runtime, a modified version of [Pake](https://github.com/tw93/Pake)'s, in about a second and without build tools. Until 0.3.0 it could also compile apps with pake-cli; apps built that way offer to move to the runtime.

![Nativy's Applications page: six apps, each with its icon, address and status](docs/screenshots/applications.png)

<p>
  <img src="docs/screenshots/app-page.png" width="32%" alt="An app's own page: launch, rebuild, its installed program and its details">
  <img src="docs/screenshots/editor.png" width="32%" alt="Editing an app: address, name, icon, and options in groups">
  <img src="docs/screenshots/applications-dark.png" width="32%" alt="The Applications page as a list, in the dark theme">
</p>

## What it does

- Create an app from a URL, a local HTML file or a folder with `index.html`. Give it a name and an icon, or let it use the site's own icon (fetched from the site, never from logo services) or its monogram.
- Configure window size and behaviour, tray, global shortcut, open at sign-in, link handling, custom CSS/JS, browser extensions, content blocking, downloads, privacy and proxy. Options arrive in groups, and risky ones carry a warning. Options for other platforms are shown, labelled, and marked as having no effect here.
- Make the app in about a second: it is installed for you alone, with a Start menu shortcut on Windows, in `~/Applications` on macOS (signed with a certificate Nativy makes on your Mac) and with a menu entry on Linux. Then launch it, remake it or remove it.
- Remake every app in a moment when a new Nativy brings a changed runtime (**Update apps**), and move apps built with pake-cli to the runtime, keeping their sign-ins.
- Reset an app's data (cookies, storage, window state) on every platform.

### The runtime

`runtime/` is Pake's runtime template (V3.22.0), modified for Nativy: the app's settings, identity and pages live in a `nativy` folder next to a copy of one prebuilt program, so making an app means copying that program and writing its settings. [REWRITE_PLAN.md](REWRITE_PLAN.md) explains the design, [FEATURE_AUDIT.md](FEATURE_AUDIT.md) §13 the changes made to Pake's behaviour, and `runtime/NOTICE.md` lists them.

### Content blocking, honestly

Apps made from the runtime can block ads, trackers and cookie notices with public filter lists (EasyList, EasyPrivacy, AdGuard's Cookie Notices, EasyList China), which Nativy keeps up to date for every app. Ads played inside a video (YouTube, Twitch) are not blocked, cookie notices are hidden on many sites but not all, and on Windows a page or frame itself is never blocked, only what it loads.

### Known platform limits

These limits come from Pake and are shown in the app (About, app details, and next to each option).

- The hidden title bar works on macOS only; Windows and Linux use a frameless window.
- Linux: the tray icon has a menu but no click action, global shortcuts are unreliable on Wayland, and sign-in popups open in the same window.
- Windows: no taskbar badge.
- Windows/Linux: keyboard shortcuts live in the page, so they stop working after the app navigates to another site.
- A proxy must be http or socks5. On macOS it needs macOS 14 or later.
- Apps are not signed by a publisher. On Windows, SmartScreen may warn the first time an app is opened. On macOS, Nativy signs each app with a certificate it makes on your Mac (in a keychain of its own, `Nativy Local App Signing`), so a rebuilt app keeps its camera, microphone and keychain permissions. Gatekeeper does not warn for apps built on your Mac, but does when you copy one to another Mac.

## Develop

Requirements: Node.js 22.12+, Rust (stable), and Tauri's [platform prerequisites](https://v2.tauri.app/start/prerequisites/). Making *apps* with Nativy needs none of these.

```sh
npm install
npm run dev          # UI only, in the browser, with a mock backend (?empty, ?reset, ?update, ?showcase)
npm run screenshots  # with `npm run dev` running: the README screenshots, into docs/screenshots/
npm run app:dev      # the real desktop app
npm run typecheck
npm run build        # frontend
npm run runtime:build  # the runtime, into src-tauri/resources/runtime/
npm run app:build    # the runtime, then the desktop app and installers
cd src-tauri && cargo test --no-default-features
cd runtime/src-tauri && cargo test
```

In plain Vite (`npm run dev`) the UI talks to an in-browser mock backend, so it can be designed and tested without Rust. Builds are simulated there; a URL containing `fail` simulates a failed build. `?showcase` loads the tidy library the screenshots show; `npm run screenshots` photographs it in a headless Edge or Chrome (no window opens) at the app's default size, in light and dark.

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
  runtimeapp.rs        making an app from the runtime: copy, settings, icons, shortcut, install
  builder.rs           the build queue, site icons, the log and notifications
  macapp.rs, macsign.rs, linuxapp.rs, winbrand.rs   per-platform install, signing and branding
  filterlists.rs       the shared, self-updating filter lists for content blocking
  extensions.rs, loginitem.rs, oldcopies.rs         extensions, open at sign-in, earlier pake-cli copies
  validate.rs          authoritative validation
  appdata.rs           "reset app data"
  store.rs             JSON library with atomic writes
  commands.rs          Tauri commands (each granted explicitly in capabilities/main.json)
```

### Testing

Development and manual testing happen on **Windows**. GitHub Actions builds and tests on `windows-latest`, `macos-latest` and `ubuntu-latest`. A green CI build on macOS or Linux means it compiles and packages. It does not mean those platforms were tested at runtime.

`scripts/e2e-runtime.mjs` makes real apps from the runtime and checks them from inside their pages: the address, custom CSS before the page's own scripts under a strict security policy, window size, functions on subdomains, zoom, content blocking, an extension (Windows), the window showing while the page loads, and local pages. CI runs it on all three platforms. It opens app windows, so run it locally only when you mean to:

```sh
npm run runtime:build
node scripts/e2e-runtime.mjs src-tauri/resources/runtime/nativy-runtime.exe
```

## Releases and updates

Installed copies update themselves from this repository's GitHub releases. Every update is checked against the public key in `tauri.conf.json` before it installs, and the update dialog shows the `CHANGELOG.md` sections since the installed version.

1. Bump the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (and `Cargo.lock`), `package.json` (and `package-lock.json`), and rename `## Unreleased` in `CHANGELOG.md` to `## x.y.z (date)`. Notes under `### Releases`, `### Development` or `### Internal` are hidden from users.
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

**The runtime** (`runtime/`) is a modified version of [Pake](https://github.com/tw93/Pake)'s runtime by tw93 and contributors, and is licensed GPL-3.0 (`runtime/LICENSE`). Nativy ships it as a separate program, with its licence and notice beside it, and copies it into every app it makes, so **apps made from the runtime are GPL-3.0**. That changes nothing for apps you use yourself; it matters if you share an app. The runtime's source is in this repository, at the tag of each release; `runtime/NOTICE.md` lists the changes made to Pake.

Apps built with pake-cli by Nativy before 0.3.0 fall under pake-cli's output exception, so their authors chose their licence; once moved to the runtime they are GPL-3.0 like any other.

Nativy is an independent project. It is not affiliated with or endorsed by the Pake project, and "Pake" is used here only to say where the runtime comes from.
