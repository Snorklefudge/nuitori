import { fileURLToPath } from "node:url";
const HERE_ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const S = OUT;
const log = (...a) => console.log(...a);
const txt = (p, sel) => p.eval(`(document.querySelector(${JSON.stringify(sel)})?.innerText ?? "").split(String.fromCharCode(10)).filter(Boolean).join(" | ")`);
// 1) SVG
let p = await launch(HERE_ROOT + "/samples/przyklad_logo.svg");
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
try {
  await sleep(2500);
  log("svg status:", await p.status(), "| footer:", await txt(p, "footer.status"));
  log("outliner:", (await txt(p, ".outliner")).slice(0, 200));
  await p.shot(S + "/d1.png");
  await p.clickEl('.vmodes button[title^="Colors"]');
  await sleep(500);
  await p.shot(S + "/d2.png");
  // klik na obiekt z obrazu, G przesuwa, Enter
  await p.clickEl('.vmodes button[title^="Stitches"]');
  await p.click(548, 466);
  await sleep(400);
  log("selected props:", (await txt(p, ".pcontent")).slice(0, 160));
  // N panel: otwórz zakładkę Item
  if (!(await p.eval(`!!document.querySelector(".sb")`))) await k("n");
  await sleep(200);
  if (!(await txt(p, ".sb")).includes("Location")) await p.clickEl(".sbtab", "Item");
  await sleep(200);
  log("sb item:", await txt(p, ".sb"));
  // grip drag: collapse + reexpand + release
  const g = await p.at(".grip");
  const w0 = await p.eval(`document.querySelector(".sb").style.width`);
  await p.mouse("mouseMoved", ...g); p._down = true; await p.mouse("mousePressed", ...g);
  for (let x = g[0]; x <= g[0] + 400; x += 40) await p.mouse("mouseMoved", x, g[1]);
  const mid = await p.eval(`!!document.querySelector(".sb")`);
  for (let x = g[0] + 400; x >= g[0] - 150; x -= 40) await p.mouse("mouseMoved", x, g[1]);
  const back = await p.eval(`document.querySelector(".sb")?.style.width`);
  p._down = false; await p.mouse("mouseReleased", g[0] - 150, g[1]); await sleep(200);
  log(`grip: start ${w0} collapsedMid=${!mid} reexpanded=${back} after=${await p.eval(`document.querySelector(".sb")?.style.width`)}`);
  // drag to close and release
  const g2 = await p.at(".grip");
  await p.drag(g2[0], g2[1], g2[0] + 500, g2[1]);
  log("closed after release:", !(await p.eval(`!!document.querySelector(".sb")`)));
  // drag from tab to open
  const tb = await p.at(".sbtab");
  await p.drag(tb[0], tb[1], tb[0] - 300, tb[1]);
  log("opened by dragging tab:", await p.eval(`document.querySelector(".sb")?.style.width`));
  await p.shot(S + "/d3.png");
  // Toolbar T
  await k("t"); log("toolbar hidden:", !(await p.eval(`!!document.querySelector(".ftools")`)));
  await k("t"); log("toolbar back:", await p.eval(`!!document.querySelector(".ftools")`));
  // Rysowanie: prostokąt
  await p.clickEl('nav.ftools button[title*="(Shift+4)"]');
  await p.clickEl('.toolbar button[title^="Rectangle"]');
  await p.drag(420, 650, 600, 760);
  await sleep(1500);
  log("after rect:", await p.status());
  // linia prosta
  await p.clickEl('nav.ftools button[title^="Running"]');
  await p.click(400, 300); await p.click(500, 320); await p.click(600, 280);
  await k("enter");
  await sleep(1500);
  log("after running:", await p.status());
  await p.clickEl('nav.ftools button[title^="Select"]');
  await p.shot(S + "/d4.png");
  await p.clickEl('.vmodes button[title^="Colors"]');
  await sleep(400);
  await p.shot(S + "/d5.png");
} catch (e) { log("FAIL", e.message); await p.shot(S + "/fail.png"); }
finally { log("LOGS:\n" + p.logs.join("\n")); p.close(); }
