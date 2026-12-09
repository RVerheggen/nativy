# Where the runtime rewrite stands (handoff, 2026-12-09)

Branch `rewrite-plan`. The plan is `REWRITE_PLAN.md`; its section 13 lists the decisions taken without asking, to confirm with the owner. CI runs on main and PRs only, so start it by hand: `gh workflow run ci.yml --ref rewrite-plan`.

## Done
- **Phases 0 and 1** (pushed): Windows apps are made from the runtime in about a second.
- **Phase 2** (pushed): custom CSS at document start, saved state yielding to changed settings, logical window size, shortcut problems on the app's page, Pake V3.22.0 merged, local-file apps (pages copied into `nativy/site`).
- **The e2e check** (`scripts/e2e-runtime.mjs`) no longer uses a DevTools port: each test page runs its checks and posts them to the test server. It runs in CI on all three platforms (`/etc/hosts` entries on macOS and Linux, `xvfb-run` on Linux). 12 checks pass locally on Windows; the blocking checks added since have run in CI only.

## Phase 3: macOS and Linux creation (CI passes on all three; one manual Mac check left)
- `runtimeapp::Places` per platform, `macapp.rs` (Info.plist, entitlements, codesign with `macsign`, Launch Services), `linuxapp.rs` (`.desktop` entry), `appicons.rs` (PNG sizes and ICNS).
- **Linux, CI run 48193310483:** "Make a real app from the runtime" passed. The e2e passed 10 of 12 checks; the two failures were the test's (a 0 x 0 window size at load under xvfb, and `tauri://localhost` without a slash), fixed in `11a3dc1`, not yet rerun.
- **macOS and Windows:** that run was still going at the time of writing.
- Start-up errors now show a dialog on macOS (osascript) and Linux (zenity or kdialog).
- The release workflow checks with `lipo` that the macOS build bundles a universal runtime.
- Still to do: **one manual check on a real Mac** (icon, signing, camera permission kept across an update, Launchpad, and that a 640-high window gives the page 640 on a display with room: CI's small display gave 602, which fits a work area the runtime saw as about 35 px shorter than `screen.availHeight`).

## Phase 4: content blocking (CI passes on all three)
- Options: Block ads, Block trackers, Hide cookie notices, Block ads on Chinese sites (advanced), and "Don't block on these sites". Runtime apps only.
- `filterlists.rs` keeps `<Nativy data>/filters/<group>.txt.gz` fresh: first download when an app blocks, then a check at most daily (when such an app is made or Nativy starts), with ETag / Last-Modified. A failed list keeps its copy.
- The runtime reads the cache (`content_blocking_lists`) and falls back to its built-in lists; the Allow list (`content_blocking_allow`) becomes `$document` exceptions, and Windows skips those sites explicitly.
- Windows element hiding now uses an adopted stylesheet, so a strict CSP no longer blocks it.
- The e2e web app blocks with a test list in a temporary cache: an ad script blocked, a control script loaded, an element hidden.
- Still to do: read the e2e on all three platforms in CI. The notes on what is not blocked are in the option help (§6 "Be honest in the UI").

## Phase 5: Nativy UI (started)
- **Update apps:** each runtime app records the runtime version (`runtimeapp::RUNTIME_VERSION`, from the runtime's Cargo.toml) in its build record and `app.json`; the Applications page offers to remake apps made from another version. Checked in the browser preview with the mock backend.
- **Sign-ins carry over** from a pake-cli app's profile on its first make from the runtime (`appdata::carry_over_profile`; a copy, without caches).
- Still to do: old pake-cli installs (§13 item 19, open), the Settings environment section (pake-cli only now), and making the build log a short progress step for runtime apps.

## Next
1. **CI run 48199848391 (`9ac9568`) passed on all three platforms:** a real app made, renamed and removed (signed and verified on macOS), and all 14 e2e checks, blocking included.
2. **Old pake-cli installs (§13 item 19, decided: offer removal, ask before each).** Nothing written yet. Design, from a look on 2026-12-09:
   - **Find**, per app, only installs that are surely this app: match the name, then confirm by finding the app's identifier inside its program, so a real "Slack" is never offered because a web app is called Slack. Never Nativy's own runtime copy.
     - Windows: the Uninstall keys in HKLM (64- and 32-bit views) and HKCU, matched on `DisplayName` and the exe under `InstallLocation`/`DisplayIcon`. Tauri's NSIS writes HKCU with `MainBinaryName` and `UninstallString` (seen in Nativy's own entry); MSI writes HKLM with an MSI product code. Read with `RegOpenKeyExW`/`RegEnumKeyExW`/`RegGetValueW` (the `windows` crate already has `Win32_System_Registry`).
     - macOS: `/Applications/<Name>.app` whose `CFBundleIdentifier` is the app's identifier.
     - Linux: the `.deb`/`.rpm` package `linux_package_name(name)` (`dpkg -s`, `rpm -q`) and AppImages in the usual folders.
   - **Remove** one only after a confirm dialog that says what happens: Windows runs its `UninstallString` (NSIS quietly, MSI `msiexec /x` with its admin prompt); macOS moves the bundle to the Trash; Linux shows the package-manager command to run, since it needs a password.
   - **Show** them on the app's page as a notice ("An older copy made with pake-cli is still installed"), one **Remove** button each, the same card style as the problems list (`app_problems`).
   - Tests: the finding logic with fake registry rows, bundles and packages; nothing that uninstalls in CI.
3. The rest of phase 5: the build log as a short progress step for runtime apps (screen design for the owner to decide).
3. The manual Mac check (above).

## Questions for the owner (deferred)
- Run the e2e locally again (opens two app windows briefly) to see the blocking checks on this PC, or rely on CI?
- The manual Mac check needs a real Mac: when can you do it?
- **Ask these first, interactively, at the start of the next session (the owner's request, 2026-12-09):** REWRITE_PLAN.md §13 items 15 to 17 were taken without asking. Put each to the owner as a question with options before any other work:
  - 15: start-up error dialogs on macOS and Linux use the system's tools (osascript; zenity, else kdialog), so a Linux desktop with neither shows nothing.
  - 16: content blocking is four switches plus a field of sites to leave alone; lists checked at most once a day, at app make or Nativy start, never on a timer.
  - 17: sign-ins are copied (not moved) to the runtime app, without caches, once, for apps built before.
- §13 item 18 (raising the runtime version: by hand at release, or derived automatically) is still open.

The e2e script opens app windows, which take focus: **ask the owner before running it locally.**

## Known, not yet fixed
- Three `invoke.rs` tests carried over from Pake fail on this PC only. Unmodified Pake fails them here too.
- Nativy started from Claude's shell runs in the desktop app's sandbox: AppData and HKCU writes are redirected.
- AdGuard on this PC rewrites Content-Security-Policy headers and `<meta>` policies to allow inline styles, even on localhost. The e2e page sets its policy from script for that reason.
