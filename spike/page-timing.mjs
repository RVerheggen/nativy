// Phase 0 spike: read a running app's navigation timings over WebView2's
// DevTools port. Usage: node page-timing.mjs [port]
const port = process.argv[2] ?? "9224";
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = targets.find((t) => t.type === "page" && t.url.startsWith("http"));
if (!page) {
  console.log("no page yet");
  process.exit(0);
}
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
// `ipc` tries one harmless call (zoom to 100 %): "ok", or the error, which
// says "not allowed by ACL" when the page's origin has no grant.
const expr = `(async () => {
  const n = performance.getEntriesByType("navigation")[0];
  const paint = Object.fromEntries(performance.getEntriesByType("paint").map((e) => [e.name, Math.round(e.startTime)]));
  let ipc = "no bridge";
  const invoke = window.__PAKE_NATIVE__?.core?.invoke;
  if (invoke) ipc = await invoke("set_zoom", { percent: 100 }).then(() => "ok", (e) => String(e).slice(0, 80));
  return { url: location.href, ttfb: Math.round(n.responseStart), domContentLoaded: Math.round(n.domContentLoadedEventEnd),
    load: Math.round(n.loadEventEnd), firstContentfulPaint: paint["first-contentful-paint"], ipc };
})()`;
const result = await new Promise((resolve) => {
  ws.addEventListener("message", (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id === 1) resolve(msg.result);
  });
  ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: expr, returnByValue: true, awaitPromise: true } }));
});
console.log(JSON.stringify(result.result.value));
ws.close();
