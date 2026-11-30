// Wydajność edycji napisu: przeciąganie pola „Height” w panelu Obiekt — czasy komend backendu i klatek.
import { launch, sleep } from "./cdp.mjs";
const log = (...a) => console.log(...a);
const font = process.argv[2] ?? "Emilio 20";
const p = await launch();
try {
  for (let i = 0; i < 3; i++) {
    await p.clickEl("button.mbtn", "File");
    if (await p.at("button.mitem", "New project")) break;
  }
  await p.clickEl("button.mitem", "New project");
  await sleep(800);
  await p.clickEl('nav.ftools button[title^="Text"]');
  await p.clickEl(".tfont .btn");
  await sleep(600);
  await p.clickEl('.pop input[type="search"]');
  await p.type(font);
  await sleep(300);
  await p.clickEl(".pop .item", font);
  await p.eval(`(() => { const e = document.querySelector(".ttext"); e.focus(); e.select(); })()`);
  await p.type("Nuitori Haft");
  await p.click(548, 466);
  await sleep(4000);
  await p.eval(`document.activeElement.blur()`);
  await p.clickEl('nav.ftools button[title^="Select"]');
  await p.click(548, 466);
  await sleep(800);
  await p.eval(`[...document.querySelectorAll(".tabs button")][3]?.click()`);
  await sleep(300);
  // czasy komend
  await p.eval(`(() => {
    window.__inv = window.__pumpLog = [];
    window.__ft = []; (function f(t) { window.__ft.push(t); if (window.__ft.length < 600) requestAnimationFrame(f); })(performance.now());
  })()`);
  const xy = await p.eval(`(() => { const e = [...document.querySelectorAll(".pcontent .num")].find(n => n.textContent.includes("Height")); const r = e.getBoundingClientRect(); return [r.x + 20, r.y + r.height / 2]; })()`);
  const t0 = Date.now();
  await p.mouse("mouseMoved", ...xy);
  p._down = true;
  await p.mouse("mousePressed", ...xy);
  for (let i = 1; i <= 40; i++) await p.mouse("mouseMoved", xy[0] + i * 3, xy[1]);
  p._down = false;
  await p.mouse("mouseReleased", xy[0] + 120, xy[1]);
  const drag = Date.now() - t0;
  // czekaj aż kolejka się opróżni
  for (let i = 0; i < 60; i++) {
    await sleep(250);
    if (!(await p.eval(`document.querySelector(".busy, .spinner") != null`))) break;
  }
  await sleep(1500);
  const r = await p.eval(`(() => {
    const by = {}; for (const [c, ms] of window.__inv) (by[c] ??= []).push(ms);
    const stat = (a) => { a = [...a].sort((x, y) => x - y); return { n: a.length, p50: Math.round(a[a.length >> 1]), max: Math.round(a.at(-1)) }; };
    const d = window.__ft.slice(1).map((t, i) => t - window.__ft[i]).sort((a, b) => a - b);
    return { cmds: Object.fromEntries(Object.entries(by).map(([c, a]) => [c, stat(a)])), frames: { p50: Math.round(d[d.length >> 1]), p95: Math.round(d[Math.floor(d.length * 0.95)]), max: Math.round(d.at(-1)) } };
  })()`);
  log(font, "drag", drag, "ms", JSON.stringify(r));
} catch (e) {
  log("FAIL", e.message);
} finally {
  if (p.logs.length) log("LOGS:\n" + p.logs.join("\n"));
  p.close();
}
