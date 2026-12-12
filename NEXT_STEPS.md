# Nativy: where things stand (2026-12-12)

The latest release is **0.3.2**. Every phase of [REWRITE_PLAN.md](REWRITE_PLAN.md) has shipped: apps are made from Nativy's own runtime (`runtime/`, from Pake V3.22.0, Pake's latest release as of 2026-12-12) in about a second, and pake-cli is gone since 0.3.0. What changed and when is in [CHANGELOG.md](CHANGELOG.md) and the git history; the decisions taken along the way are in REWRITE_PLAN.md §13.

Work happens on `main`. CI runs on every push and pull request on Windows, macOS and Linux, and skips changes to Markdown files and `docs/` alone. Releases follow the README's "Releases and updates"; don't push to `main` while the Release workflow runs.

## Open

1. **A manual check on a real Mac.** No Mac is available, so macOS rests on CI. The **Mac screenshots** workflow (run by hand, 2026-12-12, macOS 26.7) made two apps on the runner and showed them working: the icons in the Dock and Finder are right, signing as "Nativy Local App Signing" works, the window opens, the macOS menus and the Developer tools item are there, and the page-coloured title bar and the Back and Forward buttons work. Launchpad is gone in macOS 26. Two things left from it:
   - A 640-high window gives the page only 602 with the normal title bar, even on a display with room; with the page-coloured title bar it gives 637. The window's height seems to include the title bar. Check against Pake and decide whether Nativy should add it.
   - `spctl` rejects both apps, as expected for an app signed only on that Mac. Apps made on a Mac open there; a `.app` handed to someone else would be blocked.
   Still to see on a real Mac: signing as a user meets it (the keychain prompt), the camera permission kept across an update, Open at sign-in, and no Dock icon.
2. **Export: share an app with someone else.** The settings file is done (unreleased): **Export settings…** writes a website app's `.nativy` file, and **Import…** opens the editor filled in from one (`appfile.rs`). Tested in the preview and in a dev build on Windows. Left open, the owner's call:
   - Exporting apps made from local files (the file would have to carry the pages).
   - Opening a `.nativy` file by double-clicking it (a file association in the installers).
   - A portable app: a zip of the program and its `nativy` folder on Windows and Linux, a `.dmg` (made with `hdiutil`) on macOS. Runs without Nativy, but it is unsigned: SmartScreen and Gatekeeper warn the receiver.
   - A self-installing program on Windows: the app installs itself (Start menu, uninstall entry) on first run.
   Nativy can only export for its own platform: it carries that platform's runtime alone.
3. **Extensions, two leftovers.** An e2e check on macOS needs a macOS 15.4 or later CI runner. Pake's extension settings page (`pake-settings.html`) was not carried over.
4. **Old pake-cli copies.** Remove… on an app's page has not been tried on a real install (none on this PC). Not found at all: an MSI installed to a folder the user picked, and AppImages.
5. **Keep up with Pake.** Merge each new Pake release soon, as [runtime/UPSTREAM.md](runtime/UPSTREAM.md) describes, and record changed behaviour in FEATURE_AUDIT.md §13.

## Decided

- **No cookie import from the browser** (owner, 2026-12-12). Reading a browser's cookie store is blocked by Chrome's app-bound encryption and looks like malware to antivirus software; importing a cookies file the user exports is possible but more work and less safe than signing in once inside the app, which keeps the sign-in. Revisit only if users ask, as a file import with a clear warning.
- **Release pages carry no screenshot** (owner, 2026-12-12); the README has them (`npm run screenshots`).
- **Extensions:** unpacked folders only.
- **Move to the new runtime** can't be dismissed while an app is still built with pake-cli.

## Working here

- **Ask the owner before opening windows:** the e2e (`scripts/e2e-runtime.mjs`) and launching apps take focus.
- **Checks:** `npm run typecheck`; in `src-tauri`, `cargo clippy --no-default-features --all-targets -- -D warnings` and `cargo test --no-default-features` (MSRV 1.80); in `runtime/src-tauri`, `cargo clippy --all-targets -- -D warnings`.
- **Browser preview:** `npm run dev` with the mock backend (`?empty`, `?reset`, `?update`, `?showcase`).

## Known, not yet fixed

- Three `invoke.rs` tests carried over from Pake fail on this PC only; unmodified Pake fails them here too.
- `filterlists::tests::lists_download_once_then_only_when_changed` fails about one run in three on this PC (connection reset, os error 10054); it passes in CI.
- Nativy started from Claude's shell runs in the desktop app's sandbox: AppData and HKCU writes are redirected.
- AdGuard on this PC rewrites Content-Security-Policy headers and `<meta>` policies to allow inline styles, even on localhost; the e2e page sets its policy from script for that reason.
