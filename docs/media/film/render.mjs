// node render.mjs <url> <outdir> [fps] [from] [to]: save every frame of the film as JPEG
import { mkdirSync, writeFileSync } from 'node:fs';
const [url, outdir, fps = '30', from = '0', to = ''] = process.argv.slice(2);
mkdirSync(outdir, { recursive: true });
const list = await (await fetch('http://127.0.0.1:9333/json/list')).json();
const page = list.find(t => t.type === 'page');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise(r => ws.addEventListener('open', r, { once: true }));
let id = 0; const pending = new Map();
ws.addEventListener('message', e => { const m = JSON.parse(e.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } });
const send = (method, params = {}) => new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const evaluate = async expr => { const m = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (m.result?.exceptionDetails) throw new Error(JSON.stringify(m.result.exceptionDetails)); return m.result?.result?.value; };

await send('Emulation.setDeviceMetricsOverride', { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
await send('Page.navigate', { url });
for (let i = 0; i < 100; i++) { await new Promise(r => setTimeout(r, 200)); if (await evaluate('typeof window.render === "function" && !!window.ready')) break; }
await evaluate('window.ready');
const duration = await evaluate('window.DURATION');
const n = Math.round((to ? +to : duration) * +fps);
for (let f = Math.round(+from * +fps); f < n; f++) {
  await evaluate(`render(${f / +fps})`);
  await evaluate('new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))');
  const shot = await send('Page.captureScreenshot', { format: 'jpeg', quality: 93, captureBeyondViewport: false });
  writeFileSync(`${outdir}/f${String(f).padStart(5, '0')}.jpg`, Buffer.from(shot.result.data, 'base64'));
  if (f % 150 === 0) console.log(`frame ${f}/${n}`);
}
ws.close(); console.log('done', n);
