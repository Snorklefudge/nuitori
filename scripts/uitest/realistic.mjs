// Widok „Realistyczny”: node scripts/uitest/realistic.mjs <plik> → zrzuty (cały wzór, powiększenie) i czas rysowania.
import { join } from "node:path";
import { launch, sleep, OUT } from "./cdp.mjs";
const p = await launch(process.argv[2]);
try {
  await sleep(4000);
  await p.eval(`document.querySelectorAll(".vmodes button")[1].click(); const w = document.querySelector(".vmodes + .seg button"); if (w.classList.contains("on")) w.click();`);
  await sleep(1500);
  for (let i = 0; i < 3; i++) await p.eval(`(() => { const c = document.querySelector("canvas"); const r = c.getBoundingClientRect();
    c.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, clientX: r.x + r.width / 2, clientY: r.y + r.height * 0.45, bubbles: true })); })()`);
  await sleep(1500);
  await p.shot(join(OUT, "real-fit.png"));
  // czas pełnego przerysowania (zmiana powiększenia = nowa warstwa bazowa)
  const ms = await p.eval(`(async () => { const c = document.querySelector("canvas"); const r = c.getBoundingClientRect();
    const t = []; for (let i = 0; i < 4; i++) { const t0 = performance.now();
    c.dispatchEvent(new WheelEvent("wheel", { deltaY: i % 2 ? 100 : -100, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2, bubbles: true }));
    await new Promise((f) => requestAnimationFrame(() => requestAnimationFrame(f))); t.push(Math.round(performance.now() - t0)); } return t.join(","); })()`);
  console.log("redraw ms:", ms);
  for (let i = 0; i < 9; i++) await p.eval(`(() => { const c = document.querySelector("canvas"); const r = c.getBoundingClientRect();
    c.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, clientX: r.x + r.width / 2, clientY: r.y + r.height * 0.45, bubbles: true })); })()`);
  await sleep(1500);
  await p.shot(join(OUT, "real-zoom.png"));
  for (let i = 0; i < 8; i++) await p.eval(`(() => { const c = document.querySelector("canvas"); const r = c.getBoundingClientRect();
    c.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, clientX: r.x + r.width * 0.45, clientY: r.y + r.height * 0.5, bubbles: true })); })()`);
  await sleep(1500);
  await p.shot(join(OUT, "real-close.png"));
  console.log("shots in", OUT);
} catch (e) {
  console.log("FAIL", e.message);
} finally {
  if (p.logs.length) console.log("LOGS:\n" + p.logs.join("\n"));
  p.close();
}
