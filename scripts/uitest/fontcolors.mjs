// Napis wielokolorową czcionką haftu: kolory z czcionki, przełącznik „Font colors”, wybór jednej nici.
import { launch, sleep, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`);
};
const p = await launch();
const changes = async () => {
  await p.eval(`[...document.querySelectorAll(".tabs button")].at(-1)?.click()`);
  await sleep(300);
  const v = await p.eval(`(() => { const kv = [...document.querySelectorAll(".kv")].find(e => /Color change/.test(e.innerText)); return kv ? parseInt(kv.children[1].textContent) : null; })()`);
  await p.eval(`[...document.querySelectorAll(".tabs button")][3]?.click()`); // Obiekt
  await sleep(300);
  return v;
};
const toggle = () => p.eval(`[...document.querySelectorAll(".pcontent button.check")].find(b => b.textContent.includes("Font colors"))`);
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
  await p.type("Abril");
  await sleep(300);
  await p.clickEl(".pop .item", "Abril");
  await p.eval(`(() => { const e = document.querySelector(".ttext"); e.focus(); e.select(); })()`);
  await p.type("Nu");
  await p.click(548, 466);
  await sleep(4000);
  await p.eval(`document.activeElement.blur()`);
  await p.clickEl('nav.ftools button[title^="Select"]');
  await p.click(548, 466);
  await sleep(600);
  await p.eval(`[...document.querySelectorAll(".tabs button")][3]?.click()`);
  await sleep(300);
  const loc = () => p.eval(`(() => { if (!document.querySelector(".sb")) return null; return [...document.querySelectorAll(".sb .num")].slice(0, 3).map(e => e.querySelector(".value")?.textContent).join(" "); })()`);
  if (!(await p.eval(`!!document.querySelector(".sb")`))) await p.key("n", "KeyN", 78);
  await sleep(300);
  if (!(await p.eval(`document.querySelector(".sb")?.innerText.includes("Location")`))) await p.clickEl(".sbtab", "Item");
  await sleep(300);
  const L0 = await loc();
  await p.eval(`[...document.querySelectorAll(".pcontent button.check")].find(b => b.textContent.includes("Font colors"))?.click()`);
  await sleep(3500);
  const L1 = await loc();
  await p.eval(`[...document.querySelectorAll(".pcontent button.check")].find(b => b.textContent.includes("Font colors"))?.click()`);
  await sleep(3500);
  const L2 = await loc();
  check("toggle keeps location", L0 === L1 && L1 === L2, `${L0} / ${L1} / ${L2}`);
  const c1 = await changes();
  check("multicolor: several color changes", c1 >= 2, String(c1));
  check("Font colors toggle shown", !!(await p.eval(`!!${"[...document.querySelectorAll('.pcontent button.check')].find(b => b.textContent.includes('Font colors'))"}`)));
  await p.shot(OUT + "/fc1.png");

  await p.eval(`[...document.querySelectorAll(".pcontent button.check")].find(b => b.textContent.includes("Font colors"))?.click()`);
  await sleep(3500);
  const c2 = await changes();
  check("toggle off → one thread", c2 === 0, String(c2));
  check("toggle still shown when off", !!(await p.eval(`!!${"[...document.querySelectorAll('.pcontent button.check')].find(b => b.textContent.includes('Font colors'))"}`)));

  await p.eval(`[...document.querySelectorAll(".pcontent button.check")].find(b => b.textContent.includes("Font colors"))?.click()`);
  await sleep(3500);
  const c3 = await changes();
  check("toggle on again → colors back", c3 === c1, `${c3} vs ${c1}`);

  // Ctrl+Z wraca do jednej nici
  await p.key("z", "KeyZ", 90, 2);
  await sleep(2500);
  check("undo → one thread", (await changes()) === 0);
  await p.shot(OUT + "/fc2.png");
} catch (e) {
  fails++;
  log("FAIL", e.message);
  await p.shot(OUT + "/fc-fail.png");
} finally {
  log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
