# Notice

This is a modified version of Pake's runtime (https://github.com/tw93/Pake, GPL-3.0, Copyright tw93 and contributors). Nativy changed it, starting 2026-12-08. The list below names the main changes; `git log -- runtime/` has every one.

The program is free software under the GNU General Public License version 3 (see [LICENSE](LICENSE)). It comes with no warranty. Its source is at https://github.com/RVerheggen/nativy, folder `runtime/`.

"Pake" is a trademark of its authors (see Pake's TRADEMARK.md). This runtime is not Pake and is not endorsed by its authors; the name appears here only to say where the code comes from.

## Changes from Pake V3.21.0

- Renamed to `nativy-runtime`, version 0.1.0, built as the prebuilt runtime by default (`runtime-template`).
- Pake's marks removed from what users see: the default icon and identifier (Nativy's icon, `app.nativy.runtime`), and the macOS app menu, which now shows the app's own name, an About window with a factual credit, and a link to this source instead of "Built with Pake".
- An embedded placeholder page (`dist/index.html`) instead of Pake's CLI bundle.
