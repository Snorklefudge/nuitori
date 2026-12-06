import { fileURLToPath } from "node:url";
const HERE_ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
const p = await launch(HERE_ROOT + "/samples/test_maszyna.pes.png");
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
try {
  await sleep(3000);
  await p.clickEl("button.mbtn", "Edit"); await p.clickEl("button.mitem", "Bake"); await sleep(3000);
  await p.click(548, 470); await sleep(500);
  log("sel:", await p.eval(`document.querySelector(".toolbar")?.innerText.split(String.fromCharCode(10)).join(" | ")`));
  // frame timing during R
  await p.eval(`window.__ft = []; (function f(t){ window.__ft.push(t); if (window.__ft.length < 400) requestAnimationFrame(f); })(performance.now())`);
  await p.move(650, 470); await k("r");
  const t0 = Date.now();
  for (let i = 0; i < 60; i++) await p.move(650 - i * 3, 470 + i * 4);
  const dt = Date.now() - t0;
  await p.click(470, 710);
  await sleep(1500);
  const ft = await p.eval(`(() => { const d = window.__ft.slice(1).map((t, i) => t - window.__ft[i]); d.sort((a,b)=>a-b); return { n: d.length, p50: d[d.length>>1], p95: d[Math.floor(d.length*0.95)], max: d[d.length-1] }; })()`);
  log("60 moves dispatched in", dt, "ms; frame times", JSON.stringify(ft));
  log("after confirm:", await p.status());
} catch (e) { log("FAIL", e.message); } finally { log(p.logs.join(String.fromCharCode(10))); p.close(); }
