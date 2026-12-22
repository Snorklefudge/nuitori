import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const S = OUT;
const log = (...a) => console.log(...a);
const p = await launch();
const txt = (sel) => p.eval(`(document.querySelector(${JSON.stringify(sel)})?.innerText ?? "").split(String.fromCharCode(10)).filter(Boolean).join(" | ")`);
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
const step = async (name, fn) => { try { await fn(); } catch (e) { log("FAIL", name, e.message); await p.shot(S + `/fail-${name}.png`); } };
await step("new", async () => {
  for (let i = 0; i < 3; i++) { await p.clickEl("button.mbtn", "File"); if (await p.at("button.mitem", "New project")) break; }
  await p.clickEl("button.mitem", "New project"); await sleep(800);
});
await step("rect+edit", async () => {
  await p.clickEl('nav.ftools button[title*="(Shift+4)"]');
  await p.clickEl('.toolbar button[title^="Rectangle"]');
  await p.drag(450, 400, 650, 520);
  await sleep(1500);
  log("after rect:", await p.status(), "| toolbar:", await txt(".toolbar"));
  log("hint:", await txt(".sthint"));
  // edit mode: select corner point and move with G
  await p.click(450, 400);
  await sleep(200);
  log("edit sel:", await txt(".toolbar"));
  await k("g"); await p.move(470, 380); await p.move(480, 370); await p.click(480, 370);
  await sleep(1500);
  log("after G point:", await p.status());
  await k("tab"); await sleep(300);
  log("after tab:", await txt(".toolbar"));
  await p.shot(S + "/f1.png");
});
await step("system text", async () => {
  await p.clickEl('nav.ftools button[title^="Text"]');
  await p.eval(`(() => { const e = document.querySelector(".ttext"); e.focus(); e.select(); })()`);
  await p.type("Abc");
  await p.click(548, 650); await sleep(2000);
  log("sys text:", await p.status());
  await p.clickEl('nav.ftools button[title^="Select"]');
  await p.click(548, 650); await sleep(300);
  await p.move(600, 650); await k("r"); await p.keys("45"); await k("enter"); await sleep(1500);
  log("sys text R45:", await p.status());
  // switch to embroidery font through props
  await p.clickEl(".pcontent .field .btn", "Arial");
  await sleep(600);
  await p.clickEl('.pop input[type="search"]');
  await p.type("Emilio"); await sleep(200);
  await p.clickEl(".pop .item", "Emilio");
  await sleep(2500);
  log("switched font:", (await txt(".pcontent")).slice(0, 200));
  await p.shot(S + "/f2.png");
});
await step("layers", async () => {
  const before = await p.eval(`document.querySelectorAll(".outliner .lrow").length`);
  await p.clickEl('.ocol button[title^="New stitch layer"]');
  await sleep(800);
  log("layers:", before, "->", await p.eval(`document.querySelectorAll(".outliner .lrow").length`));
});
await step("menus", async () => {
  await p.clickEl("button.mbtn", "Help"); await sleep(200);
  log("help items:", await txt(".pop"));
  await k("esc"); await p.click(700, 15);
  await p.clickEl("button.mbtn", "View"); await sleep(200);
  log("view items:", await txt(".pop"));
  await p.click(700, 15);
  await p.clickEl("button.mbtn", "Edit"); await sleep(200);
  await p.clickEl("button.mitem", "Settings"); await sleep(500);
  await p.shot(S + "/f3.png");
  log("prefs open:", await p.eval(`!!document.querySelector(".modal, .dialog, [role=dialog]")`));
  await k("esc"); await sleep(300);
  await p.clickEl("button.mbtn", "Edit"); await p.clickEl("button.mitem", "My threads"); await sleep(500);
  await p.shot(S + "/f4.png");
  await k("esc"); await sleep(300);
});
await step("rmb menu", async () => {
  await p.clickEl('nav.ftools button[title^="Select"]');
  await p.click(550, 460); await sleep(300);
  await k("tab"); await sleep(300);
  await p.click(560, 470, "right"); await sleep(400);
  log("ctx:", (await txt(".ctx, .cmenu, .menu")).slice(0, 200));
  await p.shot(S + "/f5.png");
  await k("esc");
});
log("LOGS:\n" + p.logs.join("\n"));
p.close();
