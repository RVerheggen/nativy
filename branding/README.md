# Nativy — brand exploration

Status: **final — 01 Fold is the approved Nativy identity.** Concepts 02–05 were the explorations before it.

Final assets live in `final/`. The build script also exports the app copies to `src/assets/brand/` and `public/favicon.svg`; `npm run icons` turns `src/assets/brand/nativy-app-icon.svg` into the Windows/macOS/Linux icon set in `src-tauri/icons/`.

`concepts/` and the review page `index.html` are not in the repository (`.gitignore`): `npm run brand` writes them locally, and the git history has the versions reviewed. Open `index.html` in a browser to see the concepts side by side.

| # | Concept  | Theme                            | Construction |
|---|----------|----------------------------------|--------------|
| 01 | **Fold** | Folded window N (**final**) | Broad diagonal band in front of two wedge-shaped rear planes; open slits carry the fold. Rebuilt from `reference/nativy-symbol-dark.svg` |
| 02 | Hinge    | Folded geometric N               | Two identical bands, each folded once at a sharp crease, meeting head-on in the diagonal |
| 03 | Cascade  | Interlocking application windows | Two hollow window frames, cascaded; the diagonal passes over the back frame and behind the front one |
| 04 | Aperture | Negative-space N                 | Two offset window panes; the N's counters are cut away and the letter is what remains |
| 05 | Monolith | Architectural geometric monogram | One solid on a 4-unit grid with flat shoulders and two window openings at opposite corners |

## Structure

```
branding/
  index.html                  review document (generated, not committed)
  final/                      approved Fold assets (symbol, mono, lockups, app icons, wordmark)
  reference/                  supplied sketch the Fold direction is based on
  scripts/build-branding.mjs  single source of truth: palette, concept geometry, wordmark
  scripts/exploration-page.mjs  renders index.html (references the SVGs, holds no geometry)
  wordmark/                   shared lowercase "nativy" wordmark (Graphite / White)
  concepts/<id>/              (generated, not committed)
    symbol.svg                colour symbol, transparent background
    symbol-mono-dark.svg      single colour, Graphite (for light backgrounds)
    symbol-mono-light.svg     single colour, Ivory (for dark backgrounds)
    lockup-light.svg          symbol + Graphite wordmark
    lockup-dark.svg           symbol + White wordmark
    lockup-mono.svg           single-colour lockup
    app-icon-dark.svg         1024 px app icon, Carbon tile
    app-icon-light.svg        1024 px app icon, Ivory tile
```

Regenerate everything after editing geometry, then refresh the platform icons:

```
npm run brand
npm run icons
```

No dependencies. All symbols are drawn on a 64 × 64 grid as flat layers; monochrome variants are derived
automatically by separating overlapping layers with a 2.4-unit transparent gap (SVG mask).

## Colour

Ember `#F97316`, Graphite `#292524`, Carbon `#171717`, Ivory `#FAFAF9`. **Ember Deep `#C2410C`** is a proposed
logo-only shade used by the earlier concepts (02–05). The proposed Fold symbol uses only Ember and
**Ember Hover `#EA580C`** (rear planes), both already in DESIGN.md.
