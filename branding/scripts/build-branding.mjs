#!/usr/bin/env node
/**
 * Nativy branding exploration generator.
 *
 * Single source of truth for the four exploratory logo concepts. Each concept
 * is defined as an ordered list of flat vector layers on a 64 × 64 grid
 * (bottom → top). From that geometry this script writes, per concept:
 *
 *   symbol.svg             Ember colour symbol (transparent background)
 *   symbol-mono-dark.svg   Single colour, Graphite — for light backgrounds
 *   symbol-mono-light.svg  Single colour, Ivory — for dark backgrounds
 *   lockup-light.svg       Symbol + graphite wordmark — for light backgrounds
 *   lockup-dark.svg        Symbol + white wordmark — for dark backgrounds
 *   lockup-mono.svg        Symbol + wordmark, single colour Graphite
 *   app-icon-dark.svg      1024 × 1024 application icon, Carbon tile
 *   app-icon-light.svg     1024 × 1024 application icon, Ivory tile
 *
 * plus a shared wordmark.svg and the review page branding/index.html.
 *
 * Monochrome versions are derived automatically: every layer is separated
 * from the layers above it by a transparent gap (an SVG mask), so the
 * construction stays legible without relying on a second tone.
 *
 * Usage: node branding/scripts/build-branding.mjs
 * No dependencies. Output SVGs are plain, hand-editable files.
 */

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/* ------------------------------------------------------------------ */
/* Palette — DESIGN.md §4                                              */
/* ------------------------------------------------------------------ */

export const PALETTE = {
  ember: "#F97316",
  emberHover: "#EA580C",
  // Logo-only shade used to express folds / back planes. Derived from Ember
  // (same hue, lower lightness); never used as a UI colour.
  emberDeep: "#C2410C",
  emberSoft: "#FFF0E5",
  graphite: "#292524",
  carbon: "#171717",
  stone: "#A8A29E",
  ivory: "#FAFAF9",
  white: "#FFFFFF",
};

/* ------------------------------------------------------------------ */
/* Geometry helpers                                                    */
/* ------------------------------------------------------------------ */

const f = (n) => Number(n.toFixed(2)).toString();
const poly = (...pts) => `M${pts.map(([x, y]) => `${f(x)} ${f(y)}`).join(" L")}Z`;
const rect = (x1, y1, x2, y2) => poly([x1, y1], [x2, y1], [x2, y2], [x1, y2]);
const rrect = (x1, y1, x2, y2, r) =>
  `M${f(x1 + r)} ${f(y1)}H${f(x2 - r)}A${f(r)} ${f(r)} 0 0 1 ${f(x2)} ${f(y1 + r)}` +
  `V${f(y2 - r)}A${f(r)} ${f(r)} 0 0 1 ${f(x2 - r)} ${f(y2)}H${f(x1 + r)}` +
  `A${f(r)} ${f(r)} 0 0 1 ${f(x1)} ${f(y2 - r)}V${f(y1 + r)}A${f(r)} ${f(r)} 0 0 1 ${f(x1 + r)} ${f(y1)}Z`;

/* ------------------------------------------------------------------ */
/* Concepts                                                            */
/*   layer.tone: "primary" (Ember) | "secondary" (Ember Deep)          */
/*   layer.evenodd: use even-odd fill (for shapes with holes)          */
/* ------------------------------------------------------------------ */

export const CONCEPTS = [
  {
    id: "fold",
    name: "Fold",
    theme: "Folded window N — approved identity",
    selected: true,
    source: "reference/nativy-symbol-dark.svg",
    summary:
      "One broad band runs from top-left to bottom-right; two wedge-shaped planes stand behind it as the stems, as if the band were folded down between two windows. Thin open slits between the band and the planes carry the fold — depth comes from overlap, not shading. Based on the supplied sketch, rebuilt on the 64-unit grid with exact 180° rotational symmetry.",
    rationale: [
      "The diagonal leads: the eye reads one movement — from web to native — before it reads the letter.",
      "Stems are wedges, not bars, so the silhouette differs clearly from ribbon-over-stems N marks.",
      "Uses only palette colours: Ember for the band, Ember Hover for the rear planes.",
    ],
    risks: [
      "The slits close below ~24 px; at 16 px it reads as a solid hourglass-like N (acceptable fallback).",
      "The window reference is abstract — the planes read as folded panes rather than literal windows.",
    ],
    fills: { secondary: PALETTE.emberHover },
    layers: [
      // Rear planes (stems). Their inner edges diverge from the band, leaving the fold slits.
      { d: `${poly([6, 27], [24, 41], [24, 47], [6, 58])}${poly([58, 37], [40, 23], [40, 17], [58, 6])}`, tone: "secondary" },
      // Front band (diagonal).
      { d: poly([6, 6], [58, 37], [58, 58], [6, 27]), tone: "primary" },
    ],
  },
  {
    id: "a-hinge",
    name: "Hinge",
    theme: "Folded geometric N",
    summary:
      "Two identical pieces, each a band folded once at a sharp crease: up a stem, then folded into the diagonal. The pieces meet head-on in the middle of the N, like two windows hinged together. Pointed apexes replace the usual flat corners.",
    rationale: [
      "The fold is a crease in the geometry, not shading — no ribbon, no faux 3D.",
      "180° rotational symmetry: one piece, used twice — easy to construct and to animate (two halves meeting).",
      "The break in the diagonal is the moment of 'web → native': two parts clicking into one.",
    ],
    risks: [
      "The central gap must stay ≥ 1 px; at 16 px it closes and the mark reads as a solid pointed N.",
      "Pointed apexes need care on pixel grids (Windows tray icons) — hinted PNGs advisable.",
    ],
    layers: [
      { d: poly([6, 6], [34.14, 27.13], [28.14, 35.13], [16, 26], [16, 58], [6, 58]), tone: "secondary" },
      { d: poly([58, 58], [29.86, 36.87], [35.86, 28.87], [48, 38], [48, 6], [58, 6]), tone: "primary" },
    ],
  },
  {
    id: "b-cascade",
    name: "Cascade",
    theme: "Interlocking application windows",
    summary:
      "The stems are two window frames cascaded the way windows stack on a desktop — the back window higher, the front window lower. The diagonal links them: it passes over the back frame and slips behind the front frame, visible through its opening.",
    rationale: [
      "The most explicit window reference of the four, without any browser detail.",
      "Over/under interlock makes the two windows one object — the app and the site, joined.",
      "Hollow stems give a silhouette unlike any solid N.",
    ],
    risks: [
      "Most detail: the openings close below ~24 px, leaving a staggered N (acceptable fallback).",
      "Needs dedicated small-size artwork (solid stems) for 16 px favicons and tray icons.",
    ],
    gapsInColor: true,
    layers: [
      { d: `${rrect(6, 6, 22, 50, 3)}${rect(11.5, 11.5, 16.5, 44.5)}`, tone: "secondary", evenodd: true },
      // Grows out of the back frame's top corner; ends beneath the front
      // frame's left side (clipped at its opening, so nothing shows through).
      { d: poly([6, 6], [17, 6], [47, 49.33], [47, 58], [42, 58]), tone: "primary" },
      { d: `${rrect(42, 14, 58, 58, 3)}${rect(47.5, 19.5, 52.5, 52.5)}`, tone: "primary", evenodd: true },
    ],
  },
  {
    id: "c-aperture",
    name: "Aperture",
    theme: "Negative-space N",
    summary:
      "Start with two window panes set edge to edge, the back pane higher than the front one. Cut away the N's two counters and the letter is what remains — the outer corners keep the panes' soft radius, and the seam between the panes runs straight through the diagonal.",
    rationale: [
      "The letter is never drawn; it is carved out of two windows.",
      "Staggered stems and the vertical seam make the silhouette ownable.",
      "Soft outer corners with sharp inner cuts: approachable but precise.",
    ],
    risks: [
      "The seam is subtle at 16 px; below 24 px it reads as a plain staggered N.",
      "Two tones are essential to show two panes; monochrome relies on the seam gap.",
    ],
    layers: [
      { d: rrect(6, 6, 32, 50, 5), tone: "secondary" },
      { d: rrect(32, 14, 58, 58, 5), tone: "primary" },
    ],
    // Counters cut through every layer (transparent in all variants).
    // Diagonal runs from x 6–18 at y 6 to x 46–58 at y 58 (slope 40/52).
    cuts: [
      poly([13.38, 0], [46, 0], [46, 42.4]),
      poly([18, 21.6], [18, 64], [50.62, 64]),
    ],
  },
  {
    id: "d-monolith",
    name: "Monolith",
    theme: "Architectural geometric monogram",
    summary:
      "A single solid built on a 4-unit grid. Broad flat shoulders at the top-left and bottom-right turn the N into a piece of architecture, and two narrow window openings — one in each stem, at opposite corners — mark it as two windows sharing one structure.",
    rationale: [
      "One flat colour, one piece: the most robust option for embossing, monochrome and favicons.",
      "Flat shoulders and rotational symmetry feel engineered and permanent — close to Tauri's technical character.",
      "The openings are a quiet window reference that disappears gracefully at small sizes.",
    ],
    risks: [
      "Without the openings it is close to a heavy display-font N; the openings carry its identity.",
      "Least explicit about overlap — the two windows share a wall rather than overlap.",
    ],
    layers: [
      {
        d:
          poly([6, 58], [6, 6], [29, 6], [44, 46], [46, 46], [46, 6], [58, 6], [58, 58], [35, 58], [20, 18], [18, 18], [18, 58]) +
          rect(9.5, 43, 14.5, 52) +
          rect(49.5, 12, 54.5, 21),
        tone: "primary",
        evenodd: true,
      },
    ],
  },
];

/* ------------------------------------------------------------------ */
/* Wordmark — custom geometric lowercase "nativy"                      */
/*   x-height 14 → 40 (26 units), baseline y = 40, stroke 5.2          */
/* ------------------------------------------------------------------ */

const WM = { width: 135, stroke: 5.2 };

function wordmarkMarkup(color) {
  const s = WM.stroke;
  const h = s / 2;
  const strokeAttrs = `fill="none" stroke="${color}" stroke-width="${s}" stroke-linecap="butt" stroke-linejoin="round"`;
  return [
    // n — stem + single arch
    `<path ${strokeAttrs} d="M${h} 40V14M${h} 25.3A8.7 8.7 0 0 1 20 25.3V40"/>`,
    // a — single-storey bowl + stem
    `<circle ${strokeAttrs} cx="41.6" cy="27" r="${f(13 - h)}"/>`,
    `<path ${strokeAttrs} d="M52 14V40"/>`,
    // t — stem + crossbar
    `<path ${strokeAttrs} d="M63.3 7V40M57.4 16.6H69.2"/>`,
    // i — stem + dot
    `<path ${strokeAttrs} d="M77.6 14V40"/>`,
    `<circle fill="${color}" cx="77.6" cy="7.6" r="3.1"/>`,
    // v — filled for a flat, crisp vertex on the baseline
    `<path fill="${color}" d="${poly([84, 14], [89.6, 14], [96, 32.5], [102.4, 14], [108, 14], [99, 40], [93, 40])}"/>`,
    // y — v with the right arm continued as a descender
    `<path fill="${color}" d="${poly([111, 14], [116.6, 14], [123, 32.5], [129.4, 14], [135, 14], [120.5, 56], [114.9, 56], [120.2, 40.6])}"/>`,
  ].join("\n    ");
}

/* ------------------------------------------------------------------ */
/* Symbol rendering                                                    */
/* ------------------------------------------------------------------ */

const GAP = 2.4; // separation used by monochrome variants (grid units)

function symbolColorMarkup(concept, prefix) {
  const fills = { primary: PALETTE.ember, secondary: PALETTE.emberDeep, ...concept.fills };
  return symbolMarkup(concept, prefix, (layer) => fills[layer.tone], Boolean(concept.gapsInColor));
}

function symbolMonoMarkup(concept, color, prefix) {
  return symbolMarkup(concept, prefix, () => color, true);
}

/**
 * Renders the layers. When `gaps` is true each layer is masked by the layers
 * above it, dilated by GAP, so overlaps stay visible in a single colour.
 * Cuts are always applied to every layer.
 */
function symbolMarkup(concept, prefix, fillFor, gaps) {
  const { layers, cuts = [] } = concept;
  const defs = [];
  const body = [];
  layers.forEach((layer, i) => {
    const above = gaps ? layers.slice(i + 1) : [];
    const needsMask = above.length > 0 || cuts.length > 0;
    const id = `${prefix}-m${i}`;
    if (needsMask) {
      const holes = [
        ...above.map(
          (l) =>
            `<path d="${l.d}" fill="#000" stroke="#000" stroke-width="${GAP * 2}" stroke-linejoin="miter"${l.evenodd ? ' fill-rule="evenodd"' : ""}/>`,
        ),
        ...cuts.map((d) => `<path d="${d}" fill="#000"/>`),
      ];
      defs.push(
        `<mask id="${id}" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">` +
          `<rect width="64" height="64" fill="#fff"/>${holes.join("")}</mask>`,
      );
    }
    body.push(
      `<path d="${layer.d}" fill="${fillFor(layer)}"${layer.evenodd ? ' fill-rule="evenodd"' : ""}${needsMask ? ` mask="url(#${id})"` : ""}/>`,
    );
  });
  return { defs: defs.join("\n    "), body: body.join("\n    ") };
}

/* ------------------------------------------------------------------ */
/* File builders                                                       */
/* ------------------------------------------------------------------ */

const header = (title, viewBox, w, h) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox}" width="${w}" height="${h}" role="img" aria-label="${title}">\n  <title>${title}</title>`;

function symbolFile(concept, variant) {
  const prefix = `${concept.id}-${variant}`;
  const m =
    variant === "color"
      ? symbolColorMarkup(concept, prefix)
      : symbolMonoMarkup(concept, variant === "mono-dark" ? PALETTE.graphite : PALETTE.ivory, prefix);
  return `${header(`Nativy symbol — ${concept.name}`, "0 0 64 64", 64, 64)}
  <defs>
    ${m.defs}
  </defs>
  <g>
    ${m.body}
  </g>
</svg>
`;
}

// Lockup layout: symbol on the 64 grid, wordmark x-height centred on the
// symbol's optical centre, 14 units of clear space between them.
const LOCKUP = { wordX: 72, wordY: 5, viewBox: "4 2 207 62", w: 414, h: 124 };

function lockupFile(concept, variant) {
  const prefix = `${concept.id}-lockup-${variant}`;
  const mono = variant === "mono";
  const m = mono
    ? symbolMonoMarkup(concept, PALETTE.graphite, prefix)
    : symbolColorMarkup(concept, prefix);
  const wordColor = mono || variant === "light" ? PALETTE.graphite : PALETTE.white;
  return `${header(`nativy — ${concept.name} lockup`, LOCKUP.viewBox, LOCKUP.w, LOCKUP.h)}
  <defs>
    ${m.defs}
  </defs>
  <g id="symbol">
    ${m.body}
  </g>
  <g id="wordmark" transform="translate(${LOCKUP.wordX} ${LOCKUP.wordY})">
    ${wordmarkMarkup(wordColor)}
  </g>
</svg>
`;
}

// App icon: 1024 canvas, 824 tile (macOS grid), symbol at ~50 % of the tile.
function appIconFile(concept, variant) {
  const prefix = `${concept.id}-icon-${variant}`;
  const m = symbolColorMarkup(concept, prefix);
  const tile = variant === "dark" ? PALETTE.carbon : PALETTE.ivory;
  const edge =
    variant === "dark"
      ? `<rect x="103" y="103" width="818" height="818" rx="182" fill="none" stroke="#303030" stroke-width="6"/>`
      : `<rect x="103" y="103" width="818" height="818" rx="182" fill="none" stroke="#D4D4D4" stroke-width="6"/>`;
  return `${header(`Nativy application icon — ${concept.name}`, "0 0 1024 1024", 1024, 1024)}
  <defs>
    ${m.defs}
  </defs>
  <rect x="100" y="100" width="824" height="824" rx="185" fill="${tile}"/>
  ${edge}
  <g transform="translate(192 192) scale(10)">
    ${m.body}
  </g>
</svg>
`;
}

function wordmarkFile(color, label) {
  return `${header(`nativy wordmark — ${label}`, "-2 2 139 56", 278, 112)}
  ${wordmarkMarkup(color)}
</svg>
`;
}

/* ------------------------------------------------------------------ */
/* Write                                                               */
/* ------------------------------------------------------------------ */

function write(rel, content) {
  const path = join(ROOT, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content);
  return rel;
}

const written = [];
for (const c of CONCEPTS) {
  const dir = `concepts/${c.id}`;
  written.push(
    write(`${dir}/symbol.svg`, symbolFile(c, "color")),
    write(`${dir}/symbol-mono-dark.svg`, symbolFile(c, "mono-dark")),
    write(`${dir}/symbol-mono-light.svg`, symbolFile(c, "mono-light")),
    write(`${dir}/lockup-light.svg`, lockupFile(c, "light")),
    write(`${dir}/lockup-dark.svg`, lockupFile(c, "dark")),
    write(`${dir}/lockup-mono.svg`, lockupFile(c, "mono")),
    write(`${dir}/app-icon-dark.svg`, appIconFile(c, "dark")),
    write(`${dir}/app-icon-light.svg`, appIconFile(c, "light")),
  );
}
written.push(
  write("wordmark/wordmark-graphite.svg", wordmarkFile(PALETTE.graphite, "Graphite")),
  write("wordmark/wordmark-white.svg", wordmarkFile(PALETTE.white, "White")),
);

/* ------------------------------------------------------------------ */
/* Final identity — the approved direction, exported for the app        */
/* ------------------------------------------------------------------ */

export const FINAL_CONCEPT_ID = "fold";
const final = CONCEPTS.find((c) => c.id === FINAL_CONCEPT_ID);
const APP_ROOT = join(ROOT, "..");
function writeApp(rel, content) {
  const path = join(APP_ROOT, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content);
  return `../${rel}`;
}
const finalFiles = {
  "nativy-symbol.svg": symbolFile(final, "color"),
  "nativy-symbol-mono-dark.svg": symbolFile(final, "mono-dark"),
  "nativy-symbol-mono-light.svg": symbolFile(final, "mono-light"),
  "nativy-lockup-light.svg": lockupFile(final, "light"),
  "nativy-lockup-dark.svg": lockupFile(final, "dark"),
  "nativy-lockup-mono.svg": lockupFile(final, "mono"),
  "nativy-app-icon.svg": appIconFile(final, "dark"),
  "nativy-app-icon-light.svg": appIconFile(final, "light"),
  "nativy-wordmark.svg": wordmarkFile(PALETTE.graphite, "Graphite"),
};
for (const [name, svg] of Object.entries(finalFiles)) written.push(write(`final/${name}`, svg));
// Application assets (consumed by the Vite frontend and `npm run icons`).
for (const name of ["nativy-symbol.svg", "nativy-symbol-mono-dark.svg", "nativy-wordmark.svg", "nativy-app-icon.svg"]) {
  written.push(writeApp(`src/assets/brand/${name}`, finalFiles[name]));
}
written.push(writeApp("public/favicon.svg", finalFiles["nativy-symbol.svg"]));

const { renderExplorationPage } = await import("./exploration-page.mjs");
written.push(write("index.html", renderExplorationPage({ concepts: CONCEPTS, palette: PALETTE })));

console.log(`Nativy branding: wrote ${written.length} files to ${ROOT}`);
