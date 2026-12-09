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
- **Move to the new runtime (§9, built 2026-12-10, default design):** apps last built with pake-cli that the runtime can make (`canMoveToRuntime` in `types.ts`) get an offer on the Applications page (one banner, merged with Update apps when both apply) and on their own page. Moving is a rebuild: sign-ins carry over, and the page then offers to remove the old copy. Apps building or queued are left out of the banner.
- Settings (built 2026-12-10, default design): an "Apps" section (site icons, notify) and one "pake-cli (legacy)" section with the switch on top; with it off, the output folder, pake-cli source, mirrors, build tools check and build cache fold away behind "Show pake-cli settings", and the check runs only once they are shown. Hints now say "Check the build tools under pake-cli in Settings".

## Next
1. **CI run 48199848391 (`9ac9568`) passed on all three platforms:** a real app made, renamed and removed (signed and verified on macOS), and all 14 e2e checks, blocking included.
2. **Old pake-cli copies: built 2026-12-10** (`src-tauri/src/oldcopies.rs`; §13 items 19 and 25). An app made from the runtime lists, on its page, the copies its pake-cli builds installed, each only when the app's identifier is inside its program (Tauri keeps it as plain text; checked against a real pake-cli `Twitch.exe` here). Windows reads the Uninstall entries (HKCU, HKLM 64- and 32-bit) with publisher `nativy` or the app's name; an MSI's folder is not recorded, so it is looked for in `Program Files\<name>` (what pake-cli's MSI uses: `pake-<name>.exe`). macOS reads the `CFBundleIdentifier` of bundles in `/Applications` and `~/Applications`; Linux asks dpkg and rpm about `pake-<name>` and `<name>`. **Remove…** confirms, then runs `msiexec /x {code} /qb`, or the NSIS uninstaller with `/S _?=<folder>` through the shell (so it gets an admin prompt when needed), or moves the bundle to the Trash; Linux shows `sudo apt remove` / `sudo dnf remove` with a copy button. Tests cover the finding with fake installs, and read the real Windows list. **Not tried for real:** no pake-cli copy is installed on this PC, and the macOS code is compiled only in CI. Not found: an MSI installed to a folder the user picked, AppImages.
3. **The runtime version is derived automatically: built 2026-12-10** (§13 item 18). `src-tauri/build.rs` hashes every file under `runtime/` but `target`, `gen`, `*.md` and `LICENSE` (carriage returns dropped) and sets `NATIVY_RUNTIME_VERSION`, e.g. `0.1.0+bf5f7bf7`; **Update apps** offers any app whose recorded version differs. Cargo watches the runtime's source but not its build output, so a runtime build does not recompile Nativy. Apps made before record `0.1.0` and are offered one remake. **Also fixed:** `app_problems` (phase 2) and the two old-copy commands were never granted to the window, so Tauri refused them and the problems card never showed in the real app; a test now checks every command is in `build.rs` and `capabilities/main.json`.
4. **Also phase 5, from the owner's answers:** ~~convert SVG, WebP, JPEG and ICNS icons~~ **built 2026-12-10** (`appicons::decode`, used for the Windows exe icon and the macOS and Linux icons; `image` for JPEG and WebP, `resvg` without text for SVG, ICNS read by hand for its PNG images; checked on the branding SVGs and the runtime's real `icon.icns`; an ICNS with only Apple's old bitmap formats is refused with a hint to use a PNG); ~~a one-line hint under the custom CSS editor that `@import` rules may be blocked by a site's policy (item 13)~~ **built 2026-12-10**, with the notes that still said Nativy blocks no ads (editor and app page) corrected for apps made from the runtime; and ~~show the window before the page loads (item 14)~~ **built 2026-12-10**: the owner chose to show it at once, in the colour the page had last time, and on a first start to follow the system theme (dark grey `18,18,18` or white). `page_background.js` reports the page's background a second after load and on a scheme change (`set_page_background` saves `page-background.txt`, main window only); `window.rs` opens in it; `lib.rs` shows the main window right after it is built instead of on page load (Pake's way stays for pake-cli builds, tray popovers and Start in tray). Two new e2e checks: the window is visible while a slow script still holds the page, and the page's colour is remembered. Measured on this PC with twitch.tv (launch until the main window is visible, 3 runs each): 0.34–0.36 s against 0.8–1.5 s for the runtime before; the local e2e passes (16 checks).
5. **The progress step: built 2026-12-10, the design taken as a default (owner to confirm, see the questions below).** For an app made from the runtime, the Build card lists what was done instead of showing the log: Icon, Address, Pages, Start menu / Installed / Menu entry, Signing, Sign-ins, App (file and size), or Not made, each with a green, amber or red mark. `src/lib/buildSteps.ts` reads them from Nativy's own `[nativy] <Topic>:` lines (live while making, and from the stored log afterwards, older builds too); the log is behind "Show full log". pake-cli builds keep their log. A Rust test (`the_build_steps_read_lines_that_are_written`) checks each topic is still written. The mock backend now makes runtime apps too (a URL with "fail" fails).
6. The manual Mac check (above).

## Questions for the owner (deferred)
- The manual Mac check needs a real Mac: when can you do it?
- The progress step (item 5 above): is a checklist of what was done, with the log behind "Show full log", the design you want? Alternatives: a single line ("Made in 0.4 s") with the details folded away, or keep the log open as before.
- Move to the new runtime: offered on the Applications page and each app's page, with no way to dismiss it. Should it be dismissable ("Keep with pake-cli") or move apps without asking?
- Settings: is folding the pake-cli settings away (while Build with pake-cli is off) what you want, or should they stay visible?
- REWRITE_PLAN.md §13: every decision taken so far was put to the owner and answered (items 2 to 26); none is open but item 5 (export formats) and item 11 (local test failures, nothing to decide).

The e2e script opens app windows, which take focus: **ask the owner before running it locally.**

## Known, not yet fixed
- Three `invoke.rs` tests carried over from Pake fail on this PC only. Unmodified Pake fails them here too.
- Nativy started from Claude's shell runs in the desktop app's sandbox: AppData and HKCU writes are redirected.
- AdGuard on this PC rewrites Content-Security-Policy headers and `<meta>` policies to allow inline styles, even on localhost. The e2e page sets its policy from script for that reason.
