# Nativy: where things stand (2026-12-22)

The latest release is **0.3.9**. Every phase of [REWRITE_PLAN.md](REWRITE_PLAN.md) has shipped: apps are made from Nativy's own runtime (`runtime/`, from Pake V3.22.0, Pake's latest release as of 2026-12-13) in about a second, and pake-cli is gone since 0.3.0. What changed and when is in [CHANGELOG.md](CHANGELOG.md) and the git history; the decisions taken along the way are in REWRITE_PLAN.md §13.

Work happens on `main`. CI (`ci.yml`) builds and tests every push and pull request on Windows, macOS and Linux, unless it changes only Markdown, `docs/`, `branding/`, `spike/` or Nativy's own screens (`src/` and the frontend's config). Those screens get the Frontend workflow instead (`frontend.yml`: typecheck and build on Linux, about a minute). Releases follow the README's "Releases and updates"; don't push to `main` while the Release workflow runs.

## Open

1. **A manual check on a real Mac.** No Mac is available, so macOS rests on CI. The **Mac screenshots** workflow (run by hand; last on 2026-12-12, macOS 26.7) makes three apps on the runner and shows them working: the icons in the Dock and Finder, signing as "Nativy Local App Signing", the window at the asked size, the macOS menus and the Developer tools item, the page-coloured title bar, Back and Forward, and the menu bar icon with its menu (Hide, Show, Quit). It found the normal title bar taking 32 points from the page, fixed since (FEATURE_AUDIT 13.4). Launchpad is gone in macOS 26. `spctl` rejects the apps, as expected for an app signed only on that Mac: apps made on a Mac open there, but a `.app` handed to someone else would be blocked.
   Still to see on a real Mac: signing as a user meets it (the keychain prompt), the camera permission kept across an update, Open at sign-in, and no Dock icon.
2. **A document icon for `.nativy` files on macOS.** Double-click to open ships in 0.3.4 and works on all three systems (Windows tried by hand; macOS on the Mac screenshots run: a file opened at launch and one opened while Nativy runs, one Nativy). On Windows the files show Nativy's icon. On macOS 26, `CFBundleTypeIconSystemGenerated` (`src-tauri/Info.plist`) gives only a text page labelled NATIVY, and Finder's icon view previews the JSON, as the type conforms to `public.json`. A proper icon needs a document `.icns` (Nativy's logo on a page) as `CFBundleTypeIconFile` (owner, 2026-12-13: release without it). Linux file managers show their generic icon.
3. **Old pake-cli copies.** Remove… on an app's page has not been tried on a real install (none on this PC). Not found at all: an MSI installed to a folder the user picked, and AppImages.
4. **Keep up with Pake.** Merge each new Pake release soon, as [runtime/UPSTREAM.md](runtime/UPSTREAM.md) describes, and record changed behaviour in FEATURE_AUDIT.md §13.

## Decided

- **No cookie import from the browser** (owner, 2026-12-12). Reading a browser's cookie store is blocked by Chrome's app-bound encryption and looks like malware to antivirus software; importing a cookies file the user exports is possible but more work and less safe than signing in once inside the app, which keeps the sign-in. Revisit only if users ask, as a file import with a clear warning.
- **Release pages carry no screenshot** (owner, 2026-12-12); the README has them (`npm run screenshots`).
- **Extensions:** unpacked folders only. The e2e check runs an added extension on Windows and on macOS 15.4 and later.
- **Export** (owner, 2026-12-13): website apps only, as a `.nativy` settings file. Not now: exporting apps made from local files (only if people ask), a portable app, a self-installing app.
- **No extension settings page** (owner, 2026-12-13). Pake's runtime can carry an extension's own settings into a built app through a hidden `pake-settings.html` in the extension's folder (`runtime/.../extensions/settings.rs`), but no Pake release writes that page; Pake found it unreliable on Windows. Nativy needs none: each build copies an extension to the same folder, which macOS names it after and Windows identifies it by, so its settings survive a rebuild. Revisit if exports ever carry extensions.
- **Move to the new runtime** can't be dismissed while an app is still built with pake-cli.
- **Update apps for a newer runtime can be put off** (owner, 2026-12-13): **Not now** hides it until the runtime changes again. The version stays a hash of the whole runtime source, so a change for another system (a macOS-only fix) also raises it; a hash per system would have to read Rust `cfg` attributes, which is fragile.

## Working here

- **Workflows pin every action to a commit** (`uses: owner/action@<sha> # vX.Y.Z`): the release build holds the signing key and certificate, and a moved tag would run someone else's code with them. To update one, look up the new tag's commit (`gh api repos/<owner>/<action>/commits/<tag> --jq .sha`) and change the SHA and comment together. `dtolnay/rust-toolchain` is pinned to a commit on its `master` branch with `toolchain: stable`: a commit on its `stable` branch gets garbage-collected. The repository also asks approval before any outside pull request runs a workflow, and the "Protect main" ruleset blocks force-pushes and deleting `main` (2026-12-22).
- **Ask the owner before opening windows:** the e2e (`scripts/e2e-runtime.mjs`) and launching apps take focus.
- **Checks:** `npm run typecheck`; in `src-tauri`, `cargo clippy --no-default-features --all-targets -- -D warnings` and `cargo test --no-default-features` (MSRV 1.94, what tauri-plugin-dialog needs); in `runtime/src-tauri`, `cargo clippy --all-targets -- -D warnings`.
- **Browser preview:** `npm run dev` with the mock backend (`?empty`, `?reset`, `?update`, `?showcase`).

## Known, not yet fixed

- GitHub sometimes has no free macOS runner: the job is cancelled after 15 minutes with "not acquired by Runner" (twice on 2026-12-15). Nothing is wrong with the code; `gh run rerun <id> --failed` reruns only that job, in CI and in the Release workflow.
- Three `invoke.rs` tests carried over from Pake fail on this PC only; unmodified Pake fails them here too.
- Nativy started from Claude's shell runs in the desktop app's sandbox: AppData and HKCU writes are redirected.
- AdGuard on this PC rewrites Content-Security-Policy headers and `<meta>` policies to allow inline styles, even on localhost; the e2e page sets its policy from script for that reason. It also sits between test clients and local test servers: a test server must behave like an ordinary keep-alive server (see `filterlists::tests::publisher`). Even so, `lists_download_once_then_only_when_changed` once failed five runs in a row here (the forced check got a 200), then passed 15 of 15; CI never fails it.
