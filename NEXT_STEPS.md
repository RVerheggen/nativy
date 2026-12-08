# Where the runtime rewrite stands (handoff, 2026-12-09)

Branch `rewrite-plan`. The plan is `REWRITE_PLAN.md`. Its section 13 lists the decisions taken without asking, to confirm with the owner.

## Done
- **Phase 0 and phase 1: done and pushed** (`de002e7`).
  - Windows apps are made from the runtime in about a second.
  - This was checked end to end with the release build: create, launch, update while open (refused), rename, remove, and the uninstall entry.
- **CI run on the pushed phase 1:** passed (run 47956794526). CI runs on main and PRs only, so start it by hand with `gh workflow run ci.yml --ref rewrite-plan`.

## Phase 2: built and checked locally, not pushed
Built, passing unit tests, clippy and `scripts/e2e-runtime.mjs` locally:
1. **Custom CSS at document start.**
   - The runtime reads `nativy/custom.css` and injects `src/inject/custom_css.js`: an adopted stylesheet, with `@import` rules as `<link>` elements.
   - Nativy writes CSS there instead of wrapping it in `custom.js`. The inline code comes first, then the extra files, as the editor help says. The pake-cli path's order was fixed to match.
   - New option `runScriptsEarly` ("Run custom JavaScript early"): Windows only, and runtime apps only.
2. **Saved state yields to changed settings** (`runtime/src-tauri/src/app/saved_state.rs`).
   - A record in `<data>/<id>/nativy-settings.json` drops the last page, the main window's size, or the `decorated` flag when its setting changed.
   - `zoom_setting_script` resets `htmlZoom` once per site.
   - Nativy skips `sync_saved_state` and `zoom_script` for runtime apps (`runtimeapp::is_made_from_runtime`).
3. **Logical window size on every platform** (`window.rs`). An unset minimum stays unset; Nativy no longer pairs the minimums for runtime apps.
4. **Activation shortcut problems.**
   - The runtime writes them to `nativy/last-warnings.txt` (`util::report_warning`), cleared at each start.
   - Nativy's `app_problems` command shows them, together with `last-error.txt`, in a card on the app's page.
   - `BuildRecord.runtime` hides the SmartScreen note for runtime apps.

## Next, in order
- **Done 2026-12-08/09:** Pake V3.22.0 merged (see `runtime/UPSTREAM.md`), with the IPC grant stopping at a public suffix. `scripts/e2e-runtime.mjs` passes locally (9 checks), custom CSS `@import` fixed (now `<link>` elements), the Windows CI step added to `ci.yml`. Phase 2's deferred items are in `REWRITE_PLAN.md` §13 (14).
1. **Push `rewrite-plan` (ask the owner first) and run CI on it:** `gh workflow run ci.yml --ref rewrite-plan`. Phase 2 is done when the new "Runtime end-to-end check" step passes there. Watch for: whether the runner can show a WebView2 window, and the `invoke.rs` tests that fail on this PC.
2. ~~Local-file apps through the runtime~~ **Done 2026-12-09:** Nativy copies the pages into `nativy/site` (`runtimeapp::write_site`), and the e2e script checks a local-folder app (13 checks pass locally). WebAssembly local apps still use pake-cli: the runtime would need COOP/COEP headers on its local pages.
3. **Phase 3, in progress (committed locally, `9ccbf9c`):** macOS and Linux creation is written (`runtimeapp::Places`, `macapp.rs`, `linuxapp.rs`, `appicons.rs`). Each layout is tested on every platform with a stand-in runtime; CI's new step "Make a real app from the runtime" makes, renames and removes a real one on all three (on macOS it also signs and checks the signature). **Not yet run anywhere real.** Still to do:
   - Push and read that CI step on macOS and Linux.
   - An end-to-end check that starts the app on macOS and Linux. They have no DevTools protocol, so the page should report its checks to the test server (`fetch` to its own origin), stepping through reloads with `sessionStorage`. That would also work on Windows and drop the DevTools port. On macOS and Linux CI, `app.localhost` and `www.app.localhost` may need lines in `/etc/hosts`; Linux needs `xvfb-run`.
   - A start-up error has no dialog on macOS and Linux yet (Windows shows a message box); `last-error.txt` and Nativy's card still say why.
   - One manual check on a real Mac: the icon, signing, camera permission kept across an update, Launchpad.
   - Then the CHANGELOG entry (not written yet, since nothing is verified).

The e2e script opens an app window, which takes focus: **ask the owner before running it locally.**

## Known, not yet fixed
- `npm run app:build` recompiles the runtime every time (several minutes), even when it is unchanged.
- Two or three `invoke.rs` tests carried over from Pake fail on this PC only. Unmodified Pake fails them here too.
- Nativy started from Claude's shell runs in the desktop app's sandbox: AppData and HKCU writes are redirected. Fine for tests, but it's not the user's real library.
- AdGuard on this PC rewrites Content-Security-Policy headers and `<meta>` policies to allow inline styles, even on localhost.

## How things were tested
These helpers are in the session scratchpad and may be gone; they're simple to rewrite:
- `cdp-eval.mjs`: evaluates one expression in a running app's page over WebView2's DevTools port.
- `e2e-drive.mjs`: drives Nativy's own commands through `window.__TAURI_INTERNALS__.invoke` on its DevTools port.

To give either one a port, start the program with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=N`.
