import { fileURLToPath } from "node:url";
const HERE_ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
const S = OUT;
const log = (...a) => console.log(...a);
const p = await launch(HERE_ROOT + "/samples/test_maszyna.pes.png");
const txt = (sel) => p.eval(`(document.querySelector(${JSON.stringify(sel)})?.innerText ?? "").split(String.fromCharCode(10)).filter(Boolean).join(" | ")`);
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
const nobj = () => p.eval(`document.querySelectorAll(".outliner .row:not(.lrow)").length`);
try {
  await sleep(3000);
  log("photo:", await txt("footer.status"));
  log("objects:", await nobj());
  await p.shot(S + "/e1.png");
  await p.clickEl('.vmodes button[title^="Colors"]'); await sleep(400); await p.shot(S + "/e2.png");
  await p.clickEl('.vmodes button[title^="Original"]'); await sleep(400); await p.shot(S + "/e3.png");
  await p.clickEl('.vmodes button[title^="Stitches"]');
  // split
  await p.clickEl('.vhead button[title^="Original next"]').catch(async () => p.clickEl('.vhead .seg button:nth-child(2)'));
  await sleep(600); await p.shot(S + "/e4.png");
  log("split viewports:", await p.eval(`document.querySelectorAll(".vp").length`));
  await p.clickEl('.vhead .seg button:nth-child(2)');
  // density
  await p.clickEl('.vhead .seg button:nth-child(1)'); await sleep(600);
  log("density btn:", await p.eval(`document.querySelector(".vhead .seg button").innerText`));
  await p.shot(S + "/e5.png");
  await p.clickEl('.vhead .seg button:nth-child(1)');
  // select first object row in outliner, hide, unhide, duplicate via bake, delete
  await p.clickEl(".outliner .row:not(.lrow)");
  await sleep(300);
  log("sel:", (await txt(".pcontent")).slice(0, 120));
  await p.click(548, 300); // focus viewport area (no object maybe)
  await p.clickEl(".outliner .row:not(.lrow)");
  await p.move(548, 466);
  await k("h"); await sleep(1500);
  log("after H stitches:", await txt("footer.status"));
  await k("h", 1 /*alt*/); await sleep(1500);
  log("after Alt+H:", await txt("footer.status"));
  // bake
  await p.clickEl("button.mbtn", "Edit");
  await p.clickEl("button.mitem", "Bake");
  await sleep(2500);
  log("after bake objects:", await nobj(), await p.status());
  // undo twice / redo
  await k("z", 2); await sleep(1500); log("undo:", await nobj(), await p.status());
  await k("z", 2 | 8); await sleep(1500); log("redo:", await nobj(), await p.status());
  await p.shot(S + "/e6.png");
} catch (e) { log("FAIL", e.message); await p.shot(S + "/fail.png"); }
finally { log("LOGS:\n" + p.logs.join("\n")); p.close(); }
