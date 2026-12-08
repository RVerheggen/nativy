# Notice

This is a modified version of Pake's runtime (https://github.com/tw93/Pake, GPL-3.0, Copyright tw93 and contributors). Nativy changed it, starting 2026-12-08. The list below names the main changes; `git log -- runtime/` has every one.

The program is free software under the GNU General Public License version 3 (see [LICENSE](LICENSE)). It comes with no warranty. Its source is at https://github.com/RVerheggen/nativy, folder `runtime/`.

"Pake" is a trademark of its authors (see Pake's TRADEMARK.md). This runtime is not Pake and is not endorsed by its authors; the name appears here only to say where the code comes from.

## Changes from Pake

First imported from V3.21.0, now based on V3.22.0 (see [UPSTREAM.md](UPSTREAM.md)).

- Renamed to `nativy-runtime`, version 0.1.0, built as the prebuilt runtime by default (`runtime-template`).
- Pake's marks removed from what users see: the default icon and identifier (Nativy's icon, `app.nativy.runtime`), and the macOS app menu, which now shows the app's own name, an About window with a factual credit, and a link to this source instead of "Built with Pake" (localized, as upstream's menus are).
- An embedded placeholder page (`dist/index.html`) instead of Pake's CLI bundle.
- One settings file, `nativy/app.json` (identity, version and only the settings that differ, merged over the compiled defaults), instead of `pake-runtime/pake.json` and `app.json`. The runtime alone is not an app, and an app that cannot start says why in a message box on Windows and in `nativy/last-error.txt`.
- The page's IPC grant covers the configured site without `www.` and its subdomains (and https for an http address), instead of the exact origin and its `www.` twin. Like upstream, it never crosses a public suffix.
