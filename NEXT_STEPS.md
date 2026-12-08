# Where the runtime rewrite stands (handoff, 2026-12-08)

Branch `rewrite-plan`. The plan is `REWRITE_PLAN.md`. Its section 13 lists the decisions taken without asking, to confirm with the owner.

## Done
- **Phase 0 and phase 1: done and pushed** (`de002e7`).
  - Windows apps are made from the runtime in about a second.
  - This was checked end to end with the release build: create, launch, update while open (refused), rename, remove, and the uninstall entry.
- **CI run on the pushed branch:** https://github.com/RVerheggen/nativy/actions/runs/47956794526. It was still running at handoff. **Check its result first.** CI runs on main and PRs only, so start it by hand with `gh workflow run ci.yml --ref rewrite-plan`.

## Phase 2: in progress, committed locally as WIP, not pushed, not fully verified
Built, and passing unit tests and clippy on both crates:
1. **Custom CSS at document start.**
   - The runtime reads `nativy/custom.css` and injects `src/inject/custom_css.js`: an adopted stylesheet, with a `<style>` fallback for `@import`.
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
0. ~~Merge Pake V3.22.0~~ **Done 2026-12-08** (see `runtime/UPSTREAM.md`). The IPC grant now stops at a public suffix. Tests and clippy pass, apart from the three `invoke.rs` tests that fail on this PC only. **Not yet checked in a real app:** the owner asked not to open app windows until they say so (they take focus). Do that check together with step 1.
   - Follow-up: the runtime can now serve local-file apps from `nativy/site` (upstream's `local_site.rs`). Nativy still sends Local apps to pake-cli (`runtimeapp::pake_cli_reason`); make it copy the files into `nativy/site` instead (decision 8).
1. **Finish `scripts/e2e-runtime.mjs` (written, never run).**
   - It calls the ignored test `e2e_runtime_app_removed`, which **doesn't exist yet**. Add it to `src-tauri/src/runtimeapp.rs`: read `NATIVY_E2E_DIR/app.json` and call `remove()`. Without it, the app's registry entry and folder stay after a run.
   - Run it locally:
     1. `npm run runtime:build`
     2. `node scripts/e2e-runtime.mjs`
   - Fix whatever fails. Things to watch:
     - whether `*.localhost` resolves in WebView2;
     - whether `Page.reload` re-runs init scripts;
     - the exact `innerWidth` against 900 at 125 % scaling.
2. **Check custom CSS by hand in a real app:** for example a site with a strict CSP, and `@import`.
3. **Add a CI job** (Windows) that runs `npm run runtime:build` and then `node scripts/e2e-runtime.mjs`. That is phase 2's "done when".
4. **Deferred from phase 2** (note it in the plan, section 13):
   - Showing the window before the page loads needs a first-paint signal and a saved background colour on Windows. Start-up already equals pake-cli's.
   - Extra IPC domains in config.
   - A shared shortcut parser list.
5. **Then:** update `REWRITE_PLAN.md` (phase 2 row, section 4.2), the CHANGELOG Unreleased section and FEATURE_AUDIT §13, then commit and push. Phase 3 (macOS and Linux creation) follows.

## Known, not yet fixed
- `npm run app:build` recompiles the runtime every time (several minutes), even when it is unchanged.
- Two or three `invoke.rs` tests carried over from Pake fail on this PC only. Unmodified Pake fails them here too.
- Nativy started from Claude's shell runs in the desktop app's sandbox: AppData and HKCU writes are redirected. Fine for tests, but it's not the user's real library.

## How things were tested
These helpers are in the session scratchpad and may be gone; they're simple to rewrite:
- `cdp-eval.mjs`: evaluates one expression in a running app's page over WebView2's DevTools port.
- `e2e-drive.mjs`: drives Nativy's own commands through `window.__TAURI_INTERNALS__.invoke` on its DevTools port.

To give either one a port, start the program with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=N`.
