import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const log = (...a) => console.log(...a);
const p = await launch();
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
try {
  await p.clickEl("button.mbtn", "Edit"); await sleep(200);
  await k("esc"); await sleep(200);
  log("menu closed by esc:", (await p.eval(`document.querySelectorAll(".pop").length`)) === 0);
  await p.clickEl("button.mbtn", "Edit"); await sleep(200);
  await p.clickEl("button.mitem", "Settings"); await sleep(500);
  log("prefs:", await p.eval(`!!document.querySelector(".win")`));
  await k("esc"); await sleep(300);
  log("prefs closed by esc:", !(await p.eval(`!!document.querySelector(".win")`)));
  await p.clickEl("button.mbtn", "Edit"); await sleep(300);
  await p.clickEl("button.mitem", "My threads"); await sleep(500);
  log("threads:", await p.eval(`!!document.querySelector(".win")`));
  await k("esc"); await sleep(300);
  await p.clickEl("button.mbtn", "Help"); await sleep(200);
  await p.clickEl("button.mitem", "Support"); await sleep(500);
  log("support:", await p.eval(`!!document.querySelector(".win")`));
  await k("esc"); await sleep(300);
  await p.clickEl("button.mbtn", "Edit"); await sleep(200);
  await p.clickEl("button.mitem", "Screen calibration"); await sleep(500);
  log("calib:", await p.eval(`!!document.querySelector(".win")`));
  await k("esc"); await sleep(300);
  log("all closed:", !(await p.eval(`!!document.querySelector(".win")`)));
} catch (e) { log("FAIL", e.message); } finally { log(p.logs.join(String.fromCharCode(10))); p.close(); }
