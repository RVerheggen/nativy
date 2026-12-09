// Nativy: remembers the colour behind the page in the main window, so the
// next start opens the window at once in that colour instead of white
// (window.rs, lib.rs). Reported a moment after the page loads and when the
// system's colour scheme changes. Pages outside the app's own site cannot
// report, and the last colour stays.
(function () {
  if (window.top !== window) return;
  const MIN_ALPHA = 128;
  const DARK_CANVAS = { red: 18, green: 18, blue: 18 };
  const LIGHT_CANVAS = { red: 255, green: 255, blue: 255 };
  let probe = null;
  let lastSent = "";

  // A 1x1 canvas resolves any CSS colour the engine supports into sRGB bytes.
  function toRgb(value) {
    if (!value || value === "transparent") return null;
    if (!probe) {
      const canvas = document.createElement("canvas");
      canvas.width = 1;
      canvas.height = 1;
      probe = canvas.getContext("2d", { willReadFrequently: true });
      if (!probe) return null;
    }
    probe.clearRect(0, 0, 1, 1);
    probe.fillStyle = "rgba(0, 0, 0, 0)";
    probe.fillStyle = value;
    probe.fillRect(0, 0, 1, 1);
    const [red, green, blue, alpha] = probe.getImageData(0, 0, 1, 1).data;
    return alpha >= MIN_ALPHA ? { red, green, blue } : null;
  }

  function backgroundOf(element) {
    while (element) {
      const color = toRgb(window.getComputedStyle(element).backgroundColor);
      if (color) return color;
      element = element.parentElement;
    }
    return null;
  }

  // The page's own background, else what fills the middle of the window (an
  // app that paints a full-page container), else the engine's empty canvas,
  // which is dark when the page asks for a dark scheme.
  function pageBackground() {
    const root = document.documentElement;
    const own = backgroundOf(document.body) || backgroundOf(root);
    if (own) return own;
    const middle = document.elementFromPoint?.(window.innerWidth / 2, window.innerHeight / 2);
    const painted = middle && backgroundOf(middle);
    if (painted) return painted;
    const scheme = window.getComputedStyle(root).colorScheme || "";
    const prefersDark = window.matchMedia?.("(prefers-color-scheme: dark)")?.matches;
    const dark = scheme.includes("dark") && (prefersDark || !scheme.includes("light"));
    return dark ? DARK_CANVAS : LIGHT_CANVAS;
  }

  function report() {
    const invoke = window.__PAKE_NATIVE__?.core?.invoke;
    if (!invoke || !document.documentElement) return;
    const color = pageBackground();
    const key = `${color.red},${color.green},${color.blue}`;
    if (key === lastSent) return;
    lastSent = key;
    invoke("set_page_background", color).catch(() => {});
  }

  const soon = (delay) => () => setTimeout(report, delay);
  if (document.readyState === "complete") {
    soon(1000)();
  } else {
    window.addEventListener("load", soon(1000), { once: true });
  }
  window
    .matchMedia?.("(prefers-color-scheme: dark)")
    ?.addEventListener?.("change", soon(500));
})();
