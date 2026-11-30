// Napis: obrót / skala z panelu N przechodzą przez zmianę czcionki (zwykła ↔ haftu ✿) i zmianę treści.
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`);
};
const near = (a, b, tol = 0.05) => Math.abs(a - b) <= tol;
const p = await launch();
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
const num = (grp, label) => p.eval(`(() => { let g = "";
  for (const el of document.querySelectorAll(".sb .grp, .sb .num")) {
    if (el.classList.contains("grp")) { g = el.textContent.trim(); continue; }
    if (g === ${JSON.stringify(grp)} && el.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)}) return parseFloat(el.querySelector(".value").textContent);
  } return null; })()`);
const setNum = async (grp, label, val) => {
  const xy = await p.eval(`(() => { let g = "";
    for (const el of document.querySelectorAll(".sb .grp, .sb .num")) {
      if (el.classList.contains("grp")) { g = el.textContent.trim(); continue; }
      if (g === ${JSON.stringify(grp)} && el.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)}) { const r = el.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }
    } return null; })()`);
  await p.click(...xy);
  await sleep(150);
  await p.eval(`(() => { const i = document.querySelector(".sb .num input"); i.value = ${JSON.stringify(String(val))}; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await k("enter");
  await sleep(2500);
};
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
const font = () => p.eval(`[...document.querySelectorAll(".pcontent .field")].find(e => e.querySelector(".dim")?.textContent.trim() === "Font")?.querySelector(".btn").textContent.trim()`);
try {
  for (let i = 0; i < 3; i++) {
    await p.clickEl("button.mbtn", "File");
    if (await p.at("button.mitem", "New project")) break;
  }
  await p.clickEl("button.mitem", "New project");
  await sleep(800);
  await p.clickEl('nav.ftools button[title^="Text"]');
  await p.eval(`(() => { const e = document.querySelector(".ttext"); e.focus(); e.select(); })()`);
  await p.type("Abc");
  await p.click(548, 466);
  await sleep(2500);
  await p.eval(`document.activeElement.blur()`);
  await p.clickEl('nav.ftools button[title^="Select"]');
  await p.click(548, 466);
  await sleep(500);
  if (!(await p.eval(`!!document.querySelector(".sb")`))) await k("n");
  await sleep(200);
  if (!(await p.eval(`document.querySelector(".sb")?.innerText.includes("Location")`))) await p.clickEl(".sbtab", "Item");
  await sleep(300);
  log("font:", await font(), "rot:", await num("Rotation", "Z"));

  await setNum("Rotation", "Z", 30);
  await setNum("Scale", "X", 1.5);
  check("plain text rot 30", near(await num("Rotation", "Z"), 30));
  check("plain text scale X 1.5", near(await num("Scale", "X"), 1.5, 0.001));

  // zmiana treści (zwykła czcionka): obrót i skala zostają
  await p.eval(`(() => { const i = document.querySelector(".pcontent .field input"); i.value = "Abcd"; i.dispatchEvent(new Event("change", { bubbles: true })); })()`);
  await sleep(2500);
  check("text change keeps rot", near(await num("Rotation", "Z"), 30), String(await num("Rotation", "Z")));
  check("text change keeps scale", near(await num("Scale", "X"), 1.5, 0.001), String(await num("Scale", "X")));
  await p.shot(OUT + "/tr1.png");

  // → czcionka haftu
  await pickFont("", "✿");
  log("font now:", await font());
  check("✿ font keeps rotation", near(await num("Rotation", "Z"), 30), String(await num("Rotation", "Z")));
  check("✿ font keeps scale", near(await num("Scale", "X"), 1.5, 0.001), String(await num("Scale", "X")));
  await p.shot(OUT + "/tr2.png");

  await setNum("Rotation", "Z", -45);
  check("✿ rotation field -45", near(await num("Rotation", "Z"), -45), String(await num("Rotation", "Z")));

  // R w widoku na napisie ✿
  await p.move(700, 500);
  await k("r"); await p.keys("15"); await k("enter");
  await sleep(2500);
  check("✿ R 15 → -30", near(await num("Rotation", "Z"), -30), String(await num("Rotation", "Z")));

  // → z powrotem zwykła czcionka
  await pickFont("Arial", "Arial");
  log("font back:", await font());
  check("plain font keeps rotation -30", near(await num("Rotation", "Z"), -30), String(await num("Rotation", "Z")));
  await p.shot(OUT + "/tr3.png");
} catch (e) {
  fails++;
  log("FAIL", e.message);
  await p.shot(OUT + "/tr-fail.png");
} finally {
  log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
