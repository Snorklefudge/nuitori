// Ctrl+M lustro (X / Y w osi obiektu), Ctrl+A zastosuj obrót / skalę, kąt wypełnienia obraca się z obiektem.
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`);
};
const near = (a, b, tol = 0.15) => a != null && Math.abs(a - b) <= tol;
const nearDeg = (a, b, tol = 0.6) => a != null && Math.min(Math.abs(a - b) % 180, 180 - (Math.abs(a - b) % 180)) <= tol;
const p = await launch();
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
const num = (grp, label) => p.eval(`(() => { let g = "";
  for (const el of document.querySelectorAll(".sb .grp, .sb .num")) {
    if (el.classList.contains("grp")) { g = el.textContent.trim(); continue; }
    if (g === ${JSON.stringify(grp)} && el.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)}) return parseFloat(el.querySelector(".value").textContent);
  } return null; })()`);
const angle = () => p.eval(`(() => { const e = [...document.querySelectorAll(".num")].find(e => e.querySelector(".label")?.textContent.trim() === "Angle"); return e ? parseFloat(e.querySelector(".value").textContent) : null; })()`);
const type = async (grp, label, text) => {
  const xy = await p.eval(`(() => { let g = "";
    for (const el of document.querySelectorAll(".sb .grp, .sb .num")) {
      if (el.classList.contains("grp")) { g = el.textContent.trim(); continue; }
      if (g === ${JSON.stringify(grp)} && el.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)}) { const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }
    } return null; })()`);
  await p.click(xy[0], xy[1]);
  await sleep(150);
  await p.eval(`(() => { const i = document.querySelector(".sb .num input"); i.value = ${JSON.stringify(String(text))}; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await k("enter");
  await sleep(2000);
};
const menu = () => p.eval(`(() => { const m = document.querySelector(".menu"); return m ? { title: m.querySelector(".title")?.textContent.trim(), items: [...m.querySelectorAll(":scope > .wrap > button")].map(b => b.textContent.trim()) } : null; })()`);
const ctrl = 2;
try {
  for (let i = 0; i < 3; i++) {
    await p.clickEl("button.mbtn", "File");
    if (await p.at("button.mitem", "New project")) break;
  }
  await p.clickEl("button.mitem", "New project");
  await sleep(800);
  await p.clickEl('.vmodes button[title^="Stitches"]');
  // trapez: prostokąt, potem jeden róg przesunięty w Edit Mode
  await p.clickEl('nav.ftools button[title*="(Shift+4)"]');
  await p.clickEl('.toolbar button[title^="Rectangle"]');
  await p.drag(420, 600, 620, 740);
  await sleep(1500);
  await p.clickEl('nav.ftools button[title^="Select"]');
  await sleep(300);
  const objMode = () => p.eval(`!!document.querySelector(".toolbar")?.innerText.includes("Object Mode")`);
  if (await objMode()) await k("tab");
  await sleep(300);
  await p.click(420, 600);
  await sleep(200);
  await k("g");
  await p.move(450, 600);
  await p.move(480, 600);
  await p.click(480, 600);
  await sleep(1500);
  if (!(await objMode())) await k("tab");
  await sleep(300);
  check("back in Object Mode", await objMode());
  if (!(await p.eval(`!!document.querySelector(".sb")`))) await k("n");
  await sleep(200);
  if (!(await p.eval(`document.querySelector(".sb")?.innerText.includes("Location")`))) await p.clickEl(".sbtab", "Item");
  await sleep(300);
  if ((await angle()) == null) await p.eval(`[...document.querySelectorAll(".tabs button")][3]?.click()`);
  await sleep(300);
  const x0 = await num("Location", "X"), a0 = await angle();
  log("start", x0, a0);
  check("fill angle visible", a0 != null);

  // 1. obrót obiektu obraca kąt wypełnienia
  await type("Rotation", "Z", "30");
  check("rotation 30 → fill angle −30", nearDeg(await angle(), a0 - 30), `${a0} → ${await angle()}`);
  await p.mouse("mouseMoved", 700, 450);
  await p.key("r", "KeyR", 82, 1);
  await sleep(2000);
  check("Alt+R → fill angle back", nearDeg(await angle(), a0), String(await angle()));

  // 2. Ctrl+M → menu, X = lustro
  await p.mouse("mouseMoved", 700, 450);
  await p.key("m", "KeyM", 77, ctrl);
  await sleep(300);
  const m1 = await menu();
  check("Ctrl+M opens Mirror menu", m1?.title === "Mirror" && m1.items.length === 2, JSON.stringify(m1));
  const s0 = await p.eval(`(() => { const c = document.querySelector("canvas"); const x = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let s = 0; for (let i = 0; i < x.length; i += 97) s = (s * 31 + x[i]) % 1e9; return s; })()`);
  await p.key("x", "KeyX", 88);
  await sleep(2500);
  check("menu closed by hotkey, object not deleted", !(await menu()) && (await num("Location", "X")) != null);
  const x1 = await num("Location", "X");
  check("mirror X moves bbox centre of trapezoid", !near(x1, x0, 0.3), `${x0} → ${x1}`);
  check("mirror X → fill angle mirrored", nearDeg(await angle(), -a0), `${a0} → ${await angle()}`);
  await p.shot(OUT + "/mirror-x.png");
  await p.key("m", "KeyM", 77, ctrl);
  await sleep(300);
  await p.key("x", "KeyX", 88);
  await sleep(2500);
  check("mirror X twice → back", near(await num("Location", "X"), x0, 0.15) && nearDeg(await angle(), a0), `${await num("Location", "X")} ${await angle()}`);

  // 3. Ctrl+A → zastosuj obrót: kształt zostaje, obrót 0, kąt wypełnienia bez zmian
  await type("Rotation", "Z", "30");
  const a30 = await angle(), xl = await num("Location", "X"), yl = await num("Location", "Y");
  await p.mouse("mouseMoved", 700, 450);
  await p.key("a", "KeyA", 65, ctrl);
  await sleep(300);
  const m2 = await menu();
  check("Ctrl+A opens Apply menu", m2?.title === "Apply" && m2.items.length === 3, JSON.stringify(m2));
  await p.key("r", "KeyR", 82);
  await sleep(2500);
  check("apply rotation → rotation 0", near(await num("Rotation", "Z"), 0, 0.01), String(await num("Rotation", "Z")));
  check("apply keeps fill angle", nearDeg(await angle(), a30), `${a30} → ${await angle()}`);
  check("apply keeps location", near(await num("Location", "X"), xl, 0.15) && near(await num("Location", "Y"), yl, 0.15));
  await k("z", ctrl);
  await sleep(2500);
  check("undo apply → rotation 30", near(await num("Rotation", "Z"), 30, 0.05), String(await num("Rotation", "Z")));

  // 4. PPM w widoku: Lustro / Zastosuj
  const box = await p.eval(`(() => { const c = document.querySelector("canvas").getBoundingClientRect(); return [c.x + c.width / 2, c.y + c.height / 2]; })()`);
  await p.eval(`document.querySelector("canvas").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: ${box[0]}, clientY: ${box[1]} }))`);
  await sleep(300);
  const om = await menu();
  check("RMB object menu has Mirror + Apply", om?.items.some((s) => s.startsWith("Mirror")) && om.items.some((s) => s.startsWith("Apply")), om?.items.join(" | "));
  await k("esc");
  check("no backend error in status", !(await p.status())?.toLowerCase().includes("error"), await p.status());
} catch (e) {
  fails++;
  log("FAIL", e.message);
  await p.shot(OUT + "/mirror-fail.png");
} finally {
  log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
