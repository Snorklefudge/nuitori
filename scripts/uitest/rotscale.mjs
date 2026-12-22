// Panel N › Element › Transformacja: obrót i skala (pola + R / S w widoku), edytowalne wymiary, cofanie.
import { fileURLToPath } from "node:url";
const HERE_ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`);
};
const near = (a, b, tol = 0.15) => Math.abs(a - b) <= tol;

const p = await launch(HERE_ROOT + "/samples/przyklad_logo.svg");
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
// Pola panelu N: [{ grp, label, value }] (wartość jako liczba).
const fields = () => p.eval(`(() => {
  const out = []; let grp = "";
  for (const el of document.querySelectorAll(".sb .grp, .sb .num, .sb .kv")) {
    if (el.classList.contains("grp")) { grp = el.textContent.trim(); continue; }
    if (el.classList.contains("kv")) { out.push({ grp: "kv", label: el.children[0].textContent.trim(), value: parseFloat(el.children[1].textContent) }); continue; }
    out.push({ grp, label: el.querySelector(".label")?.textContent.trim(), value: parseFloat(el.querySelector(".value")?.textContent) });
  }
  return out; })()`);
const st = async () => {
  const f = await fields();
  const g = (grp, label) => f.find((x) => x.grp === grp && x.label === label)?.value;
  const panels = await p.eval(`[...document.querySelectorAll(".sb .panel")].map(e => e.querySelector(".head")?.textContent.trim())`);
  const dimIdx = f.findIndex((x) => x.grp === "Rotation" || x.grp === "Scale" || x.grp === "Location");
  // Wymiary: pola po ostatniej grupie Transformacji — rozpoznajemy po kolejności (druga para X/Y bez grupy „Scale”).
  const nums = f.filter((x) => x.grp !== "kv");
  const dims = nums.slice(-2);
  return { loc: [g("Location", "X"), g("Location", "Y")], rot: g("Rotation", "Z"), scale: [nums.find((x) => x.grp === "Scale" && x.label === "X")?.value, nums.find((x) => x.grp === "Scale" && x.label === "Y")?.value], dims: [dims[0]?.value, dims[1]?.value], panels, dimIdx };
};
// Wpisz wartość w n-te pole (indeks wśród .sb .num).
const setField = async (idx, val) => {
  const xy = await p.eval(`(() => { const e = document.querySelectorAll(".sb .num")[${idx}]; const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  await p.click(...xy);
  await sleep(150);
  await p.eval(`(() => { const i = document.querySelector(".sb .num input"); i.value = ${JSON.stringify(String(val))}; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await k("enter");
  await sleep(1200);
};
// Indeksy pól: 0 Loc X, 1 Loc Y, 2 Rot Z, 3 Scale X, 4 Scale Y, 5 Dim X, 6 Dim Y
try {
  await sleep(2500);
  await p.clickEl('.vmodes button[title^="Stitches"]');
  // prostokąt
  await p.clickEl('nav.ftools button[title*="(Shift+4)"]');
  await p.clickEl('.toolbar button[title^="Rectangle"]');
  await p.drag(420, 650, 600, 760);
  await sleep(1500);
  await p.clickEl('nav.ftools button[title^="Select"]');
  await sleep(300);
  if (await p.eval(`document.querySelector(".editing, .emode")`)) await k("tab");
  await p.click(510, 705);
  await sleep(500);
  if (!(await p.eval(`!!document.querySelector(".sb")`))) await k("n");
  await sleep(200);
  if (!(await p.eval(`document.querySelector(".sb")?.innerText.includes("Location")`))) await p.clickEl(".sbtab", "Item");
  await sleep(300);
  const s0 = await st();
  log("start:", JSON.stringify(s0));
  check("panel Transform present", s0.panels.includes("Transform"));
  check("rotation 0", s0.rot === 0);
  check("scale 1 1", s0.scale[0] === 1 && s0.scale[1] === 1);

  await setField(2, 30);
  const s1 = await st();
  log("rot 30:", JSON.stringify(s1));
  check("rotation field = 30", near(s1.rot, 30, 0.01));
  check("location kept after rotate", near(s1.loc[0], s0.loc[0], 0.3) && near(s1.loc[1], s0.loc[1], 0.3), `${s1.loc} vs ${s0.loc}`);
  check("dimensions stay in object axes after rotate", Math.abs(s1.dims[0] - s0.dims[0]) < 0.3 && Math.abs(s1.dims[1] - s0.dims[1]) < 0.3, `${s1.dims}`);

  await setField(2, 0);
  const s2 = await st();
  check("rotate back restores dims", near(s2.dims[0], s0.dims[0], 0.3) && near(s2.dims[1], s0.dims[1], 0.3), `${s2.dims} vs ${s0.dims}`);
  check("rotate back restores location", near(s2.loc[0], s0.loc[0], 0.2) && near(s2.loc[1], s0.loc[1], 0.2), `${s2.loc} vs ${s0.loc}`);

  await setField(3, 2);
  const s3 = await st();
  log("scale x 2:", JSON.stringify(s3));
  check("scale X = 2", near(s3.scale[0], 2, 0.001));
  check("dim X roughly doubles", near(s3.dims[0] / s0.dims[0], 2, 0.06), `${s3.dims[0]} / ${s0.dims[0]}`);
  check("dim Y unchanged", near(s3.dims[1], s0.dims[1], 0.3));

  // R 90 w widoku (klawisz) — pole obrotu nadąża.
  await p.move(700, 500);
  await k("r"); await p.keys("90"); await k("enter");
  await sleep(1300);
  const s4 = await st();
  log("R 90:", JSON.stringify(s4));
  check("R key updates rotation field", near(s4.rot, 90, 0.01), String(s4.rot));
  check("after R 90 dims unchanged (object axes)", near(s4.dims[0], s3.dims[0], 0.4) && near(s4.dims[1], s3.dims[1], 0.4), `${s4.dims} vs ${s3.dims}`);

  // Skala Y w polu przy obrocie 90° — w osiach obiektu, więc rośnie szerokość na ekranie.
  await setField(4, 1.5);
  const s5 = await st();
  log("scale y 1.5 @90:", JSON.stringify(s5));
  check("scale Y = 1.5", near(s5.scale[1], 1.5, 0.001));
  check("scale Y grows local Y dimension", near(s5.dims[1] / s4.dims[1], 1.5, 0.06) && near(s5.dims[0], s4.dims[0], 0.4), `${s5.dims} vs ${s4.dims}`);

  // S 0.5 w widoku — skala jednolita.
  await p.move(700, 500);
  await k("s"); await p.keys("0.5"); await k("enter");
  await sleep(1300);
  const s6 = await st();
  log("S 0.5:", JSON.stringify(s6));
  check("S key halves both scales", near(s6.scale[0], 1, 0.001) && near(s6.scale[1], 0.75, 0.001), String(s6.scale));

  // Wymiar X wpisany ręcznie.
  await setField(5, 40);
  const s7 = await st();
  log("dim x 40:", JSON.stringify(s7));
  check("dim X ≈ 40", near(s7.dims[0], 40, 0.6), String(s7.dims[0]));
  check("dim edit keeps location", near(s7.loc[0], s6.loc[0], 0.3) && near(s7.loc[1], s6.loc[1], 0.3), `${s7.loc} vs ${s6.loc}`);

  // Cofnij: wraca do stanu po S 0.5.
  await k("z", 2);
  await sleep(1300);
  const s8 = await st();
  check("Ctrl+Z restores dims and scale", near(s8.dims[0], s6.dims[0], 0.3) && near(s8.scale[1], s6.scale[1], 0.001), `${s8.dims} ${s8.scale}`);

  // Wpisany ułamek stopnia nie jest zaokrąglany do kroku.
  await setField(2, 22.5);
  const s9 = await st();
  check("typed 22.5° kept", near(s9.rot, 22.5, 0.01), String(s9.rot));

  // Podgląd na żywo (pełny): ściegi liczone w trakcie przeciągania, ale całość to jeden krok cofania.
  await p.eval(`window.__pumpLog = []`);
  const rxy = await p.eval(`(() => { const e = document.querySelectorAll(".sb .num")[2]; const r = e.getBoundingClientRect(); return [r.x + 30, r.y + r.height / 2]; })()`);
  await p.mouse("mouseMoved", ...rxy); p._down = true; await p.mouse("mousePressed", ...rxy);
  for (let i = 1; i <= 20; i++) await p.mouse("mouseMoved", rxy[0] + i * 2, rxy[1]);
  const during = await p.eval(`window.__pumpLog.filter(e => e[0] === "vec").length`);
  const fieldDuring = (await st()).rot;
  await p.shot(OUT + "/live.png");
  p._down = false; await p.mouse("mouseReleased", rxy[0] + 40, rxy[1]);
  await sleep(1500);
  check("live drag: stitches recomputed while dragging", during > 0, String(during));
  check("live drag: value applied", near((await st()).rot, fieldDuring, 0.05), `${(await st()).rot} vs ${fieldDuring}`);
  await p.move(548, 466);
  await p.key(...KEYS.z, 2);
  await sleep(1500);
  check("live drag: one undo step", near((await st()).rot, 22.5, 0.01), String((await st()).rot));
  await p.shot(OUT + "/rotscale.png");
} catch (e) {
  fails++;
  log("FAIL", e.message);
  await p.shot(OUT + "/rotscale-fail.png");
} finally {
  log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
