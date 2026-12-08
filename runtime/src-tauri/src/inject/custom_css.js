// Nativy: the app's custom CSS (nativy/custom.css), applied at document start,
// so it is there before the first paint, not after the page has drawn.
//
// A constructed stylesheet in `document.adoptedStyleSheets` sorts after every
// sheet of the page, so the custom CSS wins ties with the page's own rules
// wherever it is inserted, and page CSP rules for <style> do not block it.
// `replaceSync` drops @import rules, so CSS with imports goes in a <style> at
// the end of <head> instead, once there is one. A page that replaces its
// adopted sheets gets ours back at DOMContentLoaded and load.
(function () {
  const css = __NATIVY_CUSTOM_CSS__;
  const ID = "nativy-custom-css";
  if (!css || window.top !== window) return;

  let sheet = null;
  if (!/@import/i.test(css) && typeof window.CSSStyleSheet === "function" && "adoptedStyleSheets" in document) {
    try {
      sheet = new CSSStyleSheet();
      sheet.replaceSync(css);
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

  function styleElement() {
    let style = document.getElementById(ID);
    if (!style) {
      style = document.createElement("style");
      style.id = ID;
      style.textContent = css;
    }
    const parent = document.head || document.documentElement;
    // Last in <head>, after the page's own styles, so it wins ties.
    if (parent && parent.lastElementChild !== style) parent.appendChild(style);
  }

  function apply() {
    if (sheet && adopt()) return;
    sheet = null;
    styleElement();
  }

  apply();
  document.addEventListener("DOMContentLoaded", apply, { once: true });
  window.addEventListener("load", apply, { once: true });
})();
