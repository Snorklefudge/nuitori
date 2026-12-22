// Panel N: podgląd na żywo przy narzędziu Tekst, skala napisu przez zmianę czcionki, reset pól (Backspace, PPM),
// Alt+G/R/S, wyrażenia w polach, strzałki, menu PPM obiektu w widoku.
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`);
};
const near = (a, b, tol = 0.05) => a != null && Math.abs(a - b) <= tol;
const p = await launch();
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
// pole panelu N: grupa + etykieta
const fieldXY = (grp, label) => p.eval(`(() => { let g = "";
  for (const el of document.querySelectorAll(".sb .grp, .sb .num")) {
    if (el.classList.contains("grp")) { g = el.textContent.trim(); continue; }
    if (g === ${JSON.stringify(grp)} && el.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)}) { const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, r.x, r.width]; }
  } return null; })()`);
const num = (grp, label) => p.eval(`(() => { let g = "";
  for (const el of document.querySelectorAll(".sb .grp, .sb .num")) {
    if (el.classList.contains("grp")) { g = el.textContent.trim(); continue; }
    if (g === ${JSON.stringify(grp)} && el.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)}) return parseFloat(el.querySelector(".value").textContent);
  } return null; })()`);
const type = async (grp, label, text) => {
  const xy = await fieldXY(grp, label);
  await p.click(xy[0], xy[1]);
  await sleep(150);
  await p.eval(`(() => { const i = document.querySelector(".sb .num input"); i.value = ${JSON.stringify(String(text))}; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await k("enter");
  await sleep(2500);
};
const canvasSum = () => p.eval(`(() => { const c = document.querySelector("canvas"); const x = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let s = 0; for (let i = 0; i < x.length; i += 97) s = (s * 31 + x[i]) % 1e9; return s; })()`);
const pickFont = async (query, match) => {
  const xy = await p.eval(`(() => { const f = [...document.querySelectorAll(".pcontent .field")].find(e => e.querySelector(".dim")?.textContent.trim() === "Font");
    const r = f.querySelector(".btn").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  await p.click(...xy);
  await sleep(500);
  await p.clickEl('.pop input[type="search"]');
  await p.type(query);
  await sleep(300);
  await p.clickEl(".pop .item", match);
  await sleep(3000);
};
try {
  for (let i = 0; i < 3; i++) {
    await p.clickEl("button.mbtn", "File");
    if (await p.at("button.mitem", "New project")) break;
  }
  await p.clickEl("button.mitem", "New project");
  await sleep(800);
  await p.clickEl('nav.ftools button[title^="Text"]');
  await p.clickEl(".tfont .btn");
  await sleep(500);
  await p.clickEl('.pop input[type="search"]');
  await p.type("Emilio 20");
  await sleep(300);
  await p.clickEl(".pop .item", "Emilio 20");
  await p.eval(`(() => { const e = document.querySelector(".ttext"); e.focus(); e.select(); })()`);
  await p.type("Abc");
  await p.click(548, 466);
  await sleep(3500);
  await p.eval(`document.activeElement.blur()`);
  if (!(await p.eval(`!!document.querySelector(".sb")`))) await k("n");
  await sleep(300);
  if (!(await p.eval(`document.querySelector(".sb")?.innerText.includes("Location")`))) await p.clickEl(".sbtab", "Item");
  await sleep(300);
  await p.eval(`[...document.querySelectorAll(".tabs button")][3]?.click()`);
  await sleep(300);
  check("text tool still active", await p.eval(`!!document.querySelector('nav.ftools button[title^="Text"].on, nav.ftools button[title^="Text"].active')`));

  // 1. podgląd na żywo przy narzędziu Tekst
  await p.eval(`window.__pumpLog = []`);
  const s0 = await canvasSum();
  const rxy = await fieldXY("Rotation", "Z");
  await p.mouse("mouseMoved", rxy[0], rxy[1]); p._down = true; await p.mouse("mousePressed", rxy[0], rxy[1]);
  for (let i = 1; i <= 15; i++) await p.mouse("mouseMoved", rxy[0] + i * 2, rxy[1]);
  await sleep(200);
  const s1 = await canvasSum();
  await p.shot(OUT + "/polish-live.png");
  const during = await p.eval(`window.__pumpLog.filter(e => e[0] === "vec").length`);
  p._down = false; await p.mouse("mouseReleased", rxy[0] + 30, rxy[1]);
  await sleep(2500);
  check("live preview draws with Text tool", s1 !== s0);
  check("full preview: stitches recomputed during drag", during > 0, String(during));
  const rot1 = await num("Rotation", "Z");
  check("rotation applied on release", Math.abs(rot1) > 5, String(rot1));

  // 2. Backspace nad polem = 0
  await p.mouse("mouseMoved", rxy[0], rxy[1]);
  await sleep(100);
  await p.key("Backspace", "Backspace", 8);
  await sleep(2500);
  check("Backspace on hovered field resets rotation", near(await num("Rotation", "Z"), 0), String(await num("Rotation", "Z")));

  // 3. skala napisu, wyrażenie *2, przez zmianę czcionki
  const w0 = await num("Dimensions", "X");
  await type("Scale", "X", "*2");
  check("expression *2 → scale X 2", near(await num("Scale", "X"), 2, 0.001), String(await num("Scale", "X")));
  check("lettering width doubles", near((await num("Dimensions", "X")) / w0, 2, 0.08), `${await num("Dimensions", "X")} / ${w0}`);
  await pickFont("Emilio 20 Simple", "Simple");
  check("scale kept after ✿ font change", near(await num("Scale", "X"), 2, 0.001), String(await num("Scale", "X")));
  await pickFont("Arial", "Arial");
  check("scale kept after switch to plain font", near(await num("Scale", "X"), 2, 0.001), String(await num("Scale", "X")));
  await pickFont("Emilio 20", "Emilio 20");
  check("scale kept after switch back to ✿", near(await num("Scale", "X"), 2, 0.001), String(await num("Scale", "X")));

  // 4. PPM na polu: menu z resetem
  const sxy = await fieldXY("Scale", "X");
  await p.mouse("mouseMoved", sxy[0], sxy[1]);
  await p.mouse("mousePressed", sxy[0], sxy[1], "right"); await p.mouse("mouseReleased", sxy[0], sxy[1], "right");
  await sleep(300);
  const menuItems = await p.eval(`[...document.querySelectorAll(".ctx button, .ctxmenu button, .menu button")].map(b => b.textContent.trim())`);
  check("field RMB menu has reset", menuItems.some((s) => s.includes("Reset to Default")), menuItems.slice(0, 5).join(" | "));
  await p.clickEl(".ctx button, .ctxmenu button, .menu button", "Reset All to Default");
  await sleep(2500);
  check("Reset All → scale 1 1", near(await num("Scale", "X"), 1, 0.001) && near(await num("Scale", "Y"), 1, 0.001), `${await num("Scale", "X")} ${await num("Scale", "Y")}`);

  // 5. strzałka ▸ przy Location X: +0.1
  const lx = await num("Location", "X");
  const lxy = await fieldXY("Location", "X");
  await p.mouse("mouseMoved", lxy[2] + lxy[3] - 6, lxy[1]);
  await sleep(100);
  await p.click(lxy[2] + lxy[3] - 6, lxy[1]);
  await sleep(2500);
  check("arrow › adds one step", near((await num("Location", "X")) - lx, 0.1, 0.02), `${lx} → ${await num("Location", "X")}`);

  // 6. Alt+R / Alt+S / Alt+G w widoku (narzędzie Select)
  await p.clickEl('nav.ftools button[title^="Select"]');
  await type("Rotation", "Z", "45");
  await type("Scale", "Y", "1.5");
  await p.mouse("mouseMoved", 700, 500);
  await p.key("r", "KeyR", 82, 1); // Alt
  await sleep(2500);
  check("Alt+R clears rotation", near(await num("Rotation", "Z"), 0), String(await num("Rotation", "Z")));
  await p.key("s", "KeyS", 83, 1);
  await sleep(2500);
  check("Alt+S clears scale", near(await num("Scale", "Y"), 1, 0.001), String(await num("Scale", "Y")));
  await type("Location", "X", "12");
  await p.mouse("mouseMoved", 700, 500);
  await p.key("g", "KeyG", 71, 1);
  await sleep(2500);
  check("Alt+G clears location", near(await num("Location", "X"), 0, 0.15) && near(await num("Location", "Y"), 0, 0.15), `${await num("Location", "X")} ${await num("Location", "Y")}`);

  // 7. PPM w widoku: menu obiektu
  const box = await p.eval(`(() => { const c = document.querySelector("canvas").getBoundingClientRect(); return [c.x + c.width / 2, c.y + c.height / 2]; })()`);
  await p.eval(`document.querySelector("canvas").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: ${box[0]}, clientY: ${box[1]} }))`);
  await sleep(300);
  const om = await p.eval(`[...document.querySelectorAll(".ctx button, .ctxmenu button, .menu button")].map(b => b.textContent.trim())`);
  check("viewport RMB → object menu with Clear items", om.some((s) => s.includes("Clear Rotation")), om.slice(0, 8).join(" | "));
  await p.shot(OUT + "/polish-menu.png");
  await k("esc");
} catch (e) {
  fails++;
  log("FAIL", e.message);
  await p.shot(OUT + "/polish-fail.png");
} finally {
  log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
