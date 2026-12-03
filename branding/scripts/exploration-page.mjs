/**
 * Renders branding/index.html — the review document for the logo exploration.
 * The page only references the generated SVG files; it contains no logo
 * geometry of its own.
 */

const esc = (s) =>
  String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const img = (src, alt, size, extra = "") =>
  `<img src="${src}" alt="${esc(alt)}" width="${size}" height="${size}"${extra}>`;

function swatch(name, hex, note) {
  return `<div class="swatch"><span class="chip" style="background:${hex}"></span><span class="swatch-name">${name}</span><code>${hex}</code><span class="swatch-note">${note}</span></div>`;
}

function sizes(dir, file, name, bg) {
  return `<div class="panel ${bg} sizes">${[96, 48, 32, 24, 16]
    .map((s) => `<figure>${img(`${dir}/${file}`, `${name} at ${s}px`, s)}<figcaption>${s}</figcaption></figure>`)
    .join("")}</div>`;
}

function dockMockup(dir, name, tone) {
  const ghosts = Array.from({ length: 4 }, () => `<span class="ghost"></span>`);
  ghosts.splice(2, 0, img(`${dir}/app-icon-${tone}.svg`, `${name} application icon in a dock`, 56, ' class="dock-icon"'));
  return `<div class="dock ${tone === "dark" ? "dock-dark" : "dock-light"}">${ghosts.join("")}</div>`;
}

function taskbarMockup(dir, name) {
  return `<div class="taskbar">
    <span class="tb-ghost"></span><span class="tb-ghost"></span>
    <span class="tb-item active">${img(`${dir}/symbol.svg`, `${name} symbol in a taskbar`, 24)}</span>
    <span class="tb-ghost"></span>
  </div>`;
}

function conceptSection(c, index) {
  const dir = `concepts/${c.id}`;
  return `
<section class="concept" id="${c.id}" aria-labelledby="${c.id}-title">
  <header class="concept-head">
    <span class="concept-index">0${index + 1}</span>
    <div>
      <h2 id="${c.id}-title">${esc(c.name)}${c.selected ? ' <span class="badge">Final</span>' : ""}</h2>
      <p class="concept-theme">${esc(c.theme)}</p>
    </div>
  </header>
  <p class="concept-summary">${esc(c.summary)}</p>
  ${c.source ? `<h3>Supplied sketch → rebuilt on the grid</h3>
  <div class="grid-2">
    <div class="panel source"><img src="${c.source}" alt="Supplied sketch" width="420" height="263"></div>
    <div class="panel carbon hero">${img(`${dir}/symbol.svg`, `${c.name} symbol rebuilt, on Carbon`, 176)}</div>
  </div>` : ""}

  <h3>Symbol</h3>
  <div class="grid-2">
    <div class="panel ivory hero">${img(`${dir}/symbol.svg`, `${c.name} symbol on Ivory`, 176)}</div>
    <div class="panel carbon hero">${img(`${dir}/symbol.svg`, `${c.name} symbol on Carbon`, 176)}</div>
  </div>

  <h3>Symbol + wordmark</h3>
  <div class="grid-2">
    <div class="panel ivory lockup">${`<img src="${dir}/lockup-light.svg" alt="${esc(c.name)} lockup, light" width="310" height="93">`}</div>
    <div class="panel carbon lockup">${`<img src="${dir}/lockup-dark.svg" alt="${esc(c.name)} lockup, dark" width="310" height="93">`}</div>
  </div>

  <h3>Monochrome</h3>
  <div class="grid-3">
    <div class="panel white mono">${img(`${dir}/symbol-mono-dark.svg`, `${c.name} monochrome graphite`, 96)}</div>
    <div class="panel carbon mono">${img(`${dir}/symbol-mono-light.svg`, `${c.name} monochrome ivory`, 96)}</div>
    <div class="panel white lockup">${`<img src="${dir}/lockup-mono.svg" alt="${esc(c.name)} monochrome lockup" width="240" height="70">`}</div>
  </div>

  <h3>Small sizes</h3>
  <div class="grid-2">
    ${sizes(dir, "symbol.svg", c.name, "ivory")}
    ${sizes(dir, "symbol.svg", c.name, "carbon")}
  </div>

  <h3>Application icon</h3>
  <div class="grid-2">
    <div class="panel icons">
      ${img(`${dir}/app-icon-dark.svg`, `${c.name} app icon, Carbon tile`, 128)}
      ${img(`${dir}/app-icon-dark.svg`, `${c.name} app icon, Carbon tile, 64px`, 64)}
      ${img(`${dir}/app-icon-dark.svg`, `${c.name} app icon, Carbon tile, 32px`, 32)}
      ${img(`${dir}/app-icon-light.svg`, `${c.name} app icon, Ivory tile`, 128)}
      ${img(`${dir}/app-icon-light.svg`, `${c.name} app icon, Ivory tile, 64px`, 64)}
      ${img(`${dir}/app-icon-light.svg`, `${c.name} app icon, Ivory tile, 32px`, 32)}
    </div>
    <div class="panel mock-stack">
      ${dockMockup(dir, c.name, "dark")}
      ${dockMockup(dir, c.name, "light")}
      ${taskbarMockup(dir, c.name)}
    </div>
  </div>

  <div class="notes">
    <div>
      <h4>Why it works</h4>
      <ul>${c.rationale.map((r) => `<li>${esc(r)}</li>`).join("")}</ul>
    </div>
    <div>
      <h4>Watch-outs</h4>
      <ul>${c.risks.map((r) => `<li>${esc(r)}</li>`).join("")}</ul>
    </div>
  </div>
</section>`;
}

export function renderExplorationPage({ concepts, palette }) {
  const overview = (bg) =>
    concepts
      .map(
        (c, i) =>
          `<a class="ov-item${c.selected ? " is-selected" : ""}" href="#${c.id}">${img(`concepts/${c.id}/symbol.svg`, `${c.name} symbol`, 88)}<span><b>0${i + 1}</b> ${esc(c.name)}</span></a>`,
      )
      .join("");

  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Nativy — Brand exploration</title>
<!-- Generated by branding/scripts/build-branding.mjs. Do not edit by hand. -->
<style>
  :root {
    --bg: ${palette.ivory}; --surface: #FFFFFF; --surface-2: #F5F5F5;
    --fg: #171717; --muted: #737373; --border: #E5E5E5; --border-2: #F0F0F0;
    --accent: ${palette.ember};
    --font: "Geist", "Geist Variable", Inter, "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
    --mono: "Geist Mono", "Geist Mono Variable", ui-monospace, "Cascadia Code", Consolas, monospace;
    color-scheme: light dark;
  }
  @media (prefers-color-scheme: dark) {
    :root { --bg: #171717; --surface: #202020; --surface-2: #262626; --fg: #FAFAF9; --muted: #A3A3A3; --border: #303030; --border-2: #262626; }
  }
  * { box-sizing: border-box; }
  body { margin: 0; background: var(--bg); color: var(--fg); font: 14px/1.6 var(--font); -webkit-font-smoothing: antialiased; }
  main { max-width: 1080px; margin: 0 auto; padding: 56px 32px 96px; }
  h1 { font-size: 30px; line-height: 1.2; font-weight: 600; letter-spacing: -0.02em; margin: 0 0 8px; }
  h2 { font-size: 20px; font-weight: 600; letter-spacing: -0.01em; margin: 0; }
  h3 { font-size: 12px; font-weight: 500; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 32px 0 10px; }
  h4 { font-size: 13px; font-weight: 600; margin: 0 0 6px; }
  p { margin: 0; }
  .lede { color: var(--muted); max-width: 640px; }
  .status { display: inline-flex; gap: 8px; align-items: center; font-size: 12px; font-weight: 500; color: var(--muted); border: 1px solid var(--border); border-radius: 6px; padding: 2px 8px; margin-bottom: 20px; }
  .status::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: var(--accent); }
  .toc { display: flex; flex-wrap: wrap; gap: 4px 16px; margin: 20px 0 0; padding: 0; list-style: none; font-size: 13px; }
  .toc a { color: var(--fg); text-decoration: none; border-bottom: 1px solid var(--border); }
  .toc a:hover { border-color: var(--accent); }
  section { margin-top: 64px; }
  .rule { border: 0; border-top: 1px solid var(--border); margin: 64px 0 0; }
  .palette { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 8px; margin-top: 12px; }
  .swatch { display: grid; grid-template-columns: 28px 1fr; grid-template-rows: auto auto auto; column-gap: 10px; padding: 10px; border: 1px solid var(--border); border-radius: 10px; background: var(--surface); }
  .chip { grid-row: 1 / 4; width: 28px; height: 28px; border-radius: 7px; border: 1px solid rgba(0,0,0,.08); }
  .swatch-name { font-weight: 500; font-size: 13px; }
  .swatch code { font: 12px var(--mono); color: var(--muted); }
  .swatch-note { font-size: 12px; color: var(--muted); }
  .overview { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 12px; }
  .overview .panel { display: grid; grid-template-columns: repeat(5, 1fr); padding: 24px 12px; }
  .ov-item { display: flex; flex-direction: column; align-items: center; gap: 12px; text-decoration: none; font-size: 12px; color: inherit; border-radius: 10px; padding: 8px 0; }
  .ov-item:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .ov-item b { font-weight: 600; opacity: .55; margin-right: 2px; }
  .panel { border: 1px solid var(--border); border-radius: 12px; overflow: hidden; }
  .panel.ivory { background: ${palette.ivory}; color: #171717; }
  .panel.white { background: #FFFFFF; color: #171717; }
  .panel.carbon { background: ${palette.carbon}; color: #FAFAF9; border-color: #303030; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .grid-3 { display: grid; grid-template-columns: 1fr 1fr 1.6fr; gap: 12px; }
  .hero { display: grid; place-items: center; height: 280px; }
  .lockup { display: grid; place-items: center; min-height: 168px; padding: 24px; }
  .lockup img { max-width: 100%; height: auto; }
  .mono { display: grid; place-items: center; min-height: 168px; }
  .sizes { display: flex; align-items: flex-end; justify-content: center; gap: 22px; padding: 28px 16px 16px; }
  .sizes figure { margin: 0; display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .sizes figcaption { font: 11px var(--mono); opacity: .5; }
  .icons { background: #E7E5E4; border-color: #D6D3D1; display: grid; grid-template-columns: 128px 64px 32px; grid-auto-rows: auto; align-items: end; justify-content: center; gap: 20px 24px; padding: 24px; }
  .mock-stack { display: flex; flex-direction: column; gap: 12px; justify-content: center; padding: 20px; background: var(--surface-2); }
  .dock { display: flex; gap: 10px; align-items: center; justify-content: center; padding: 8px 12px; border-radius: 18px; width: fit-content; margin: 0 auto; }
  .dock-dark { background: #262626; border: 1px solid #303030; }
  .dock-light { background: #FFFFFF; border: 1px solid #E5E5E5; }
  .dock .ghost { width: 44px; height: 44px; border-radius: 10px; background: #A3A3A3; opacity: .28; }
  .dock-icon { width: 56px; height: 56px; margin: -6px; }
  .taskbar { display: flex; gap: 4px; align-items: center; justify-content: center; background: #202020; border: 1px solid #303030; border-radius: 10px; padding: 6px; width: fit-content; margin: 0 auto; }
  .tb-ghost, .tb-item { width: 40px; height: 40px; border-radius: 6px; display: grid; place-items: center; }
  .tb-ghost::after { content: ""; width: 22px; height: 22px; border-radius: 5px; background: #737373; opacity: .45; }
  .tb-item.active { background: #2E2E2E; position: relative; }
  .tb-item.active::after { content: ""; position: absolute; bottom: 2px; width: 14px; height: 3px; border-radius: 2px; background: ${palette.ember}; }
  .concept-head { display: flex; gap: 16px; align-items: baseline; }
  .concept-index { font: 500 13px var(--mono); color: var(--accent); }
  .badge { display: inline-block; vertical-align: middle; margin-left: 8px; font-size: 11px; font-weight: 500; color: var(--accent); border: 1px solid var(--accent); border-radius: 6px; padding: 0 6px; line-height: 18px; }
  .panel.source { display: grid; place-items: center; height: 280px; background: #0A2739; border-color: #0A2739; }
  .panel.source img { max-width: 100%; height: auto; }
  .ov-item.is-selected span { color: var(--accent); font-weight: 600; }
  .concept-theme { color: var(--muted); font-size: 13px; }
  .concept-summary { margin-top: 12px; max-width: 720px; }
  .notes { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 32px; }
  .notes > div { border: 1px solid var(--border); border-radius: 10px; padding: 16px 18px; background: var(--surface); }
  .notes ul { margin: 0; padding-left: 18px; color: var(--muted); }
  .notes li + li { margin-top: 4px; }
  .wordmark-row { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 12px; }
  .wordmark-row .panel { display: grid; place-items: center; height: 140px; }
  footer { margin-top: 72px; color: var(--muted); font-size: 13px; border-top: 1px solid var(--border); padding-top: 20px; }
  code.path { font: 12px var(--mono); }
  @media (max-width: 760px) {
    .grid-2, .grid-3, .notes, .overview, .wordmark-row { grid-template-columns: 1fr; }
    .overview .panel { grid-template-columns: repeat(2, 1fr); row-gap: 16px; }
  }
</style>
</head>
<body>
<main>
  <span class="status">Final direction: Fold</span>
  <h1>Nativy brand exploration</h1>
  <p class="lede">Five symbol constructions combining a geometric uppercase N with two overlapping application windows. All artwork below is vector SVG on a 64-unit grid, rendered from one geometry source. Concept 01, Fold, is the approved identity — based on the supplied sketch; 02–05 are the earlier explorations, kept for reference. Final assets: branding/final/.</p>
  <ul class="toc">
    <li><a href="#overview">Overview</a></li>
    <li><a href="#palette">Palette</a></li>
    <li><a href="#wordmark">Wordmark</a></li>
    ${concepts.map((c, i) => `<li><a href="#${c.id}">0${i + 1} ${esc(c.name)}</a></li>`).join("")}
  </ul>

  <section id="overview" aria-labelledby="overview-title">
    <h3 id="overview-title">Overview</h3>
    <div class="overview">
      <div class="panel ivory">${overview("ivory")}</div>
      <div class="panel carbon">${overview("carbon")}</div>
    </div>
  </section>

  <section id="palette" aria-labelledby="palette-title">
    <h3 id="palette-title">Palette — Ember &amp; Graphite</h3>
    <div class="palette">
      ${swatch("Ember", palette.ember, "Brand accent, symbol")}
      ${swatch("Ember Hover", palette.emberHover, "Fold rear planes, hover")}
      ${swatch("Ember Deep", palette.emberDeep, "Earlier concepts only")}
      ${swatch("Graphite", palette.graphite, "Wordmark, mono")}
      ${swatch("Carbon", palette.carbon, "Dark background")}
      ${swatch("Ivory", palette.ivory, "Light background")}
      ${swatch("Stone", palette.stone, "Secondary text")}
    </div>
  </section>

  <section id="wordmark" aria-labelledby="wordmark-title">
    <h3 id="wordmark-title">Wordmark — shared by all concepts</h3>
    <p class="lede">Custom geometric lowercase built from a single 5.2-unit stroke: single-storey a, square-shouldered n, flat-vertex v and y. Natural spacing, no added tracking.</p>
    <div class="wordmark-row">
      <div class="panel ivory"><img src="wordmark/wordmark-graphite.svg" alt="nativy wordmark in Graphite" width="216" height="84"></div>
      <div class="panel carbon"><img src="wordmark/wordmark-white.svg" alt="nativy wordmark in white" width="216" height="84"></div>
    </div>
  </section>

  ${concepts.map(conceptSection).join('\n  <hr class="rule">\n')}

  <footer>
    <p>Source: <code class="path">branding/scripts/build-branding.mjs</code> → regenerate with <code class="path">node branding/scripts/build-branding.mjs</code>. Files per concept live in <code class="path">branding/concepts/&lt;id&gt;/</code>. The approved Fold assets are exported to <code class="path">branding/final/</code>, <code class="path">src/assets/brand/</code> and <code class="path">public/favicon.svg</code>; platform icons are generated with <code class="path">npm run icons</code>.</p>
  </footer>
</main>
</body>
</html>
`;
}
