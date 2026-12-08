// Nativy: the app's custom CSS (nativy/custom.css), applied at document start,
// so it is there before the first paint, not after the page has drawn.
//
// A constructed stylesheet in `document.adoptedStyleSheets` sorts after every
// sheet of the page, so the custom CSS wins ties with the page's own rules
// wherever it is inserted, and the page's Content-Security-Policy does not
// block it. A constructed sheet cannot hold @import rules, so those become
// <link> elements at the end of <head>, once there is one: they sort before
// the adopted sheet, as imported rules sort before the importing sheet's own,
// and they load wherever the site's policy allows their address. CSS the
// split cannot express (an import with layer() or supports(), or no adopted
// sheets) goes whole in a <style> at the end of <head>. A page that replaces
// its adopted sheets gets ours back at DOMContentLoaded and load.
(function () {
  const css = __NATIVY_CUSTOM_CSS__;
  const ID = "nativy-custom-css";
  if (!css || window.top !== window) return;

  // The leading @import rules (after an optional @charset), and the rest.
  function split(text) {
    const imports = [];
    let rest = text.replace(/^\s*@charset\s+"[^"]*"\s*;/i, "");
    const rule = /^(?:\s|\/\*[\s\S]*?\*\/)*@import\s+(?:url\(\s*(["']?)([^"')]*)\1\s*\)|(["'])([^"']*)\3)\s*([^;]*);/i;
    for (let match; (match = rule.exec(rest)); rest = rest.slice(match[0].length)) {
      const media = match[5].trim();
      if (/\b(?:layer|supports)\b/i.test(media)) return null;
      imports.push({ href: match[2] || match[4], media });
    }
    return /@import/i.test(rest) ? null : { imports, rest };
  }

  let sheet = null;
  let imports = [];
  const parts = split(css);
  if (parts && typeof window.CSSStyleSheet === "function" && "adoptedStyleSheets" in document) {
    try {
      sheet = new CSSStyleSheet();
      sheet.replaceSync(parts.rest);
      imports = parts.imports;
    } catch (_) {
      sheet = null;
    }
  }

  function adopt() {
    try {
      const sheets = Array.from(document.adoptedStyleSheets);
      if (!sheets.includes(sheet)) document.adoptedStyleSheets = sheets.concat(sheet);
      return true;
    } catch (_) {
      return false;
    }
  }

  // Last in <head>, after the page's own styles, so it wins ties.
  function placeLast(element) {
    const parent = document.head || document.documentElement;
    if (parent && parent.lastElementChild !== element) parent.appendChild(element);
  }

  function links() {
    imports.forEach((item, index) => {
      const id = `${ID}-import-${index}`;
      let link = document.getElementById(id);
      if (!link) {
        link = document.createElement("link");
        link.id = id;
        link.rel = "stylesheet";
        link.href = item.href;
        if (item.media) link.media = item.media;
      }
      placeLast(link);
    });
  }

  function styleElement() {
    let style = document.getElementById(ID);
    if (!style) {
      style = document.createElement("style");
      style.id = ID;
      style.textContent = css;
    }
    placeLast(style);
  }

  function apply() {
    if (sheet && adopt()) return links();
    sheet = null;
    styleElement();
  }

  apply();
  document.addEventListener("DOMContentLoaded", apply, { once: true });
  window.addEventListener("load", apply, { once: true });
})();
