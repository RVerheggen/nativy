// Phase 0 spike: print the visible text of a running app's page over
// WebView2's DevTools port. Usage: node page-text.mjs [port] [maxChars]
const port = process.argv[2] ?? "9224";
const max = Number(process.argv[3] ?? "1500");
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = targets.find((t) => t.type === "page" && t.url.startsWith("http"));
if (!page) {
  console.log("no page yet");
  process.exit(0);
}
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
const result = await new Promise((resolve) => {
  ws.addEventListener("message", (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id === 1) resolve(msg.result);
  });
  ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: "document.body.innerText", returnByValue: true } }));
});
console.log(String(result.result.value).replace(/\n{2,}/g, "\n").slice(0, max));
ws.close();
