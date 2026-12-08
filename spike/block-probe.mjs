// Phase 0 spike: does Pake's content blocking stop requests? In a running
// app's page, load a few well-known ad and tracker scripts plus one ordinary
// script as a control, and report how each request ended. The reason tells
// the blockers apart:
//   HTTP 403                  Pake's in-process blocker (Windows)
//   net::ERR_BLOCKED_BY_CLIENT WebView2's own tracking prevention
//   ERR_ADDRESS_INVALID / NAME_NOT_RESOLVED  DNS-level blocking on the network
// Usage: node block-probe.mjs [port]
const port = process.argv[2] ?? "9224";
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = targets.find((t) => t.type === "page" && t.url.startsWith("http"));
if (!page) {
  console.log("no page yet");
  process.exit(0);
}
const urls = [
  "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
  "https://www.googletagmanager.com/gtag/js?id=G-TEST",
  "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
  "https://static.ads-twitter.com/uwt.js",
  "https://connect.facebook.net/en_US/fbevents.js",
  "https://c.amazon-adsystem.com/aax2/apstag.js",
  "https://script.hotjar.com/modules.js",
  "https://cdn.jsdelivr.net/npm/lodash@4.17.21/lodash.min.js",
];
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
let next = 1;
const pending = new Map();
const byId = new Map();
const outcome = new Map();
ws.addEventListener("message", (m) => {
  const msg = JSON.parse(m.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg.result);
    pending.delete(msg.id);
  } else if (msg.method === "Network.requestWillBeSent") {
    byId.set(msg.params.requestId, msg.params.request.url);
  } else if (msg.method === "Network.responseReceived") {
    outcome.set(msg.params.response.url, `HTTP ${msg.params.response.status}`);
  } else if (msg.method === "Network.loadingFailed") {
    const url = byId.get(msg.params.requestId);
    if (url) outcome.set(url, msg.params.errorText + (msg.params.blockedReason ? ` (${msg.params.blockedReason})` : ""));
  }
});
const send = (method, params = {}) =>
  new Promise((resolve) => {
    const id = next++;
    pending.set(id, resolve);
    ws.send(JSON.stringify({ id, method, params }));
  });
await send("Network.enable");
const expr = `Promise.all(${JSON.stringify(urls)}.map((src) => new Promise((done) => {
  const s = document.createElement("script");
  s.src = src;
  s.onload = s.onerror = () => done();
  setTimeout(done, 10000);
  document.head.appendChild(s);
})))`;
await send("Runtime.evaluate", { expression: expr, awaitPromise: true });
await new Promise((r) => setTimeout(r, 500));
for (const url of urls) console.log(`${(outcome.get(url) ?? "no answer").padEnd(36)} ${url}`);
ws.close();
