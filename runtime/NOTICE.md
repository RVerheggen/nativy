# Notice

This is a modified version of Pake's runtime (https://github.com/tw93/Pake, GPL-3.0, Copyright tw93 and contributors). Nativy changed it, starting 2026-12-08. The list below names the main changes; `git log -- runtime/` has every one.

The program is free software under the GNU General Public License version 3 (see [LICENSE](LICENSE)). It comes with no warranty. Its source is at https://github.com/RVerheggen/nativy, folder `runtime/`.

"Pake" is a trademark of its authors (see Pake's TRADEMARK.md). This runtime is not Pake and is not endorsed by its authors; the name appears here only to say where the code comes from.

## Changes from Pake

First imported from V3.21.0, now based on V3.22.0 (see [UPSTREAM.md](UPSTREAM.md)).

- Renamed to `nativy-runtime`, version 0.1.0, built as the prebuilt runtime by default (`runtime-template`).
- Pake's marks removed from what users see: the default icon and identifier (Nativy's icon, `app.nativy.runtime`), and the macOS app menu, which now shows the app's own name, an About window with a factual credit, and a link to this source instead of "Built with Pake" (localized, as upstream's menus are).
- An embedded placeholder page (`dist/index.html`) instead of Pake's CLI bundle.
- One settings file, `nativy/app.json` (identity, version and only the settings that differ, merged over the compiled defaults), instead of `pake-runtime/pake.json` and `app.json`. The runtime alone is not an app, and an app that cannot start says why in a dialog (a message box on Windows, an alert on macOS, zenity or kdialog on Linux) and in `last-error.txt`.
- The page's IPC grant covers the configured site without `www.` and its subdomains (and https for an http address), instead of the exact origin and its `www.` twin. Like upstream, it never crosses a public suffix.
- Custom CSS applied at document start as an adopted stylesheet, which a site's Content-Security-Policy does not block; element hiding on Windows goes in the same way.
- Content blocking reads newer filter lists from Nativy's shared cache (`content_blocking_lists`), falling back to the built-in copies, and leaves a per-app list of sites alone (`content_blocking_allow`).
- Developer tools built in (Tauri's `devtools` feature) but off unless an app's `devtools` setting turns them on, instead of only in debug builds.

## Third-party lists and code

The built-in filter lists (`filters/`) are EasyList, EasyPrivacy and EasyList China (the EasyList authors, GPL-3.0-or-later or CC BY-SA 3.0), AdGuard's Cookie Notices filter (AdGuard, GPL-3.0) and uBlock filters – Unbreak (uBlock Origin contributors, GPL-3.0); see `filters/README.md`. They are matched by Brave's adblock-rust (MPL-2.0).
