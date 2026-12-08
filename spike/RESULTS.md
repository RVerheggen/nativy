# Phase 0 spike: results (Windows, 2026-12-08)

The spike from [REWRITE_PLAN.md §10](../REWRITE_PLAN.md#10-phases): build Pake's `runtime-template` **unmodified**, then make apps by copying the exe and writing `pake-runtime/`, without a compiler. Windows 11 x64 only; macOS and Linux follow in phase 3.

**Verdict: the approach works.** An app is created in milliseconds instead of a minute and a half. It behaves like a pake-cli app, and Pake's content blocking works on Windows. The unmodified runtime keeps the exact-origin IPC problem (§13), which the fork has to fix.

## How it was run

1. Pake **V3.21.0** (commit `705f738`, the audited source) was cloned outside this repo, with its `filters/` lists.
2. It was built with `cargo build --release --features runtime-template` in `src-tauri/`, using Pake's pinned Rust 1.95.0.
3. Apps were made with [`make-app.ps1`](make-app.ps1). It copies `pake.exe` as `<Name>.exe` and writes:
   - `pake-runtime/pake.json`: every field `PakeConfig` requires, with the CLI's defaults and user agents;
   - `pake-runtime/app.json`: the identifier and name.
4. The apps were measured with:
   - [`start-timing.ps1`](start-timing.ps1) and [`page-timing.mjs`](page-timing.mjs): window visible, then page timings and one IPC call over WebView2's DevTools port;
   - [`block-probe.mjs`](block-probe.mjs): blocking;
   - the real-keyboard Ctrl+W test from the 0.1.5 fix.
5. The baseline is the same Twitch app built through pake-cli 3.21.0 by `e2e_settings_app`, with its compile cache warm.

## Numbers

| | pake-cli (today) | Runtime template (spike) |
| --- | --- | --- |
| Build the runtime | — | **2 min 12 s, once**: in CI, not on the user's machine |
| Create one app | **85 s** (warm cache; a first build takes several minutes) | **6–78 ms** (copy the exe, write two JSON files) |
| Tools needed on the user's machine | Node, Rust, MSVC Build Tools, Windows SDK, WiX | none |
| App size | 9.1 MB exe (+ 3.7 MB MSI) | 16.5 MB exe |
| Window visible after start (run 1 / 2 / 3) | 246 / 48 / 47 ms | 482 / 47 / 63 ms |
| twitch.tv first contentful paint (run 1 / 2 / 3) | 464 / 332 / 272 ms | 440 / 344 / 344 ms |

**Start-up is the same**, as expected, because it is the same runtime code. The first run is slower in both because the WebView2 profile is new.

**The runtime is 7.4 MB larger**, for three reasons:
- the adblock engine and the five compressed filter lists compiled into it (about 1.9 MB of lists);
- Pake's release profile unwinds on panic, where the CLI builds Windows with `panic=abort` (Pake measured that at about 4.5 MB on Windows x64);
- the extension and autostart code.

The fork can build with `panic=abort` on Windows and Linux, and load the filter lists from Nativy's cache instead (plan §6).

## Behaviour

| Check | Result |
| --- | --- |
| A `www.twitch.tv` app opens and loads the page. | Yes |
| IPC from the page (`set_zoom` 100 %) on `www.twitch.tv` | `ok` |
| A real Ctrl+W key press on `www.twitch.tv` | The app closes. |
| An app configured as plain `twitch.tv` (redirects to `www.`) | IPC `Command set_zoom not allowed by ACL`, and **Ctrl+W does nothing**. |
| Identity from `app.json` | The data folder follows the identifier (`%APPDATA%pp.nativy.spike.twitch`). The window title came from `title` in `pake.json`. The exe still has Pake's icon and version resources, as expected (plan §5, Windows branding). |

The plain `twitch.tv` result confirms that the exact-origin grant (FEATURE_AUDIT §13.2) lives in the runtime, not in the CLI. The fork has to widen it (plan §4.2 and §4.4). Until then, Nativy's `landing_address` workaround would be needed here too.

## Content blocking on Windows

Two apps were made on `https://example.com/`: one with `content_blocking: ["ads","trackers","cookies"]` and one without. Each loaded seven well-known ad and tracker scripts and one ordinary script (the control). The reason each request ended was read from the DevTools network events.

| Script | Blocking on | Blocking off |
| --- | --- | --- |
| Google Ads (`pagead2.googlesyndication.com`) | `net::ERR_ABORTED` | HTTP 200 |
| Google Tag Manager | `net::ERR_ABORTED` | HTTP 200 |
| DoubleClick GPT | `net::ERR_ABORTED` | HTTP 200 |
| X/Twitter ads (`static.ads-twitter.com`) | `net::ERR_ABORTED` | HTTP 200 |
| Facebook pixel (`connect.facebook.net`) | `net::ERR_ABORTED` | HTTP 200 |
| Amazon ads (`c.amazon-adsystem.com`) | `net::ERR_ABORTED` | HTTP 200 |
| Hotjar | `net::ERR_ABORTED` | `ERR_BLOCKED_BY_ORB` (the browser's own content check, not blocking) |
| Control: jsDelivr | HTTP 200 | HTTP 200 |

The probe was run twice: once with the machine's own DNS-level ad blocker on, and once with it off (DNS then resolved `pagead2.googlesyndication.com` to Google instead of `0.0.0.0`). The results were the same both times. WebView2 likely uses its own secure DNS, so the system blocker didn't reach it. With blocking off every ad script loads, so the blocking comes from Pake's runtime alone.

FEATURE_AUDIT §8 says the Windows blocker answers with 403. DevTools reports the request as aborted instead (`ERR_ABORTED`). Either way the script never loads.

**Not tested here:**
- element hiding (CSS);
- cookie notices on a real site;
- YouTube or Twitch video ads (expected not blocked: plan §6);
- how fresh the lists are (frozen at Pake's commit).

## What this changes in the plan

- **Phase 0 is done for Windows.** The prebuilt-runtime approach holds, and creating an app goes from 85 s to well under a second.
- **Phase 1 should start with:**
  - IPC for the whole site (§4.2): the unmodified runtime fails on any redirecting site;
  - the Windows exe branding (icon and VERSIONINFO);
  - a smaller release profile (`panic=abort` on Windows and Linux).
- **Error handling matters early.** A required field missing from `pake.json` makes the app exit silently (the GUI subsystem has no console). The first version of `make-app.ps1` would have hit this with empty user agents: the runtime sets the user agent even when it is empty.

## Reproduce

```powershell
git clone --depth 1 --branch V3.21.0 https://github.com/tw93/Pake.git pake
cd pake\src-tauri; cargo build --release --features runtime-template; cd ..\..
.\spike\make-app.ps1 -Runtime pake\src-tauri\target\release\pake.exe -Out apps\Twitch -Name Twitch -Identifier app.nativy.spike.twitch -Url https://www.twitch.tv/
.\spike\start-timing.ps1 -Exe apps\Twitch\Twitch.exe
```

The Pake source and the built runtime stay outside this repo. Only the spike scripts and these results are committed.
