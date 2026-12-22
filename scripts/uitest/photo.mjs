// Zdjęcie: otwarte jako podkład, konwersja na haft (widoki, obok siebie), potem ukrywanie obiektu, wypalenie i cofanie.
import { fileURLToPath } from "node:url";
const HERE_ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
import { launch, sleep, KEYS, OUT } from "./cdp.mjs";
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${info !== "" ? " — " + info : ""}`);
};
const p = await launch(HERE_ROOT + "/samples/test_maszyna.pes.png");
const k = (n, mods = 0) => p.key(...KEYS[n], mods);
const nobj = () => p.eval(`document.querySelectorAll(".outliner .row:not(.lrow)").length`);
const stitches = () => p.eval(`+((document.querySelector("footer.status").innerText.match(/([\\d,.\\s]+) stitches/) ?? [])[1] ?? "0").replace(/\\D/g, "")`);
const mode = (m) => p.clickEl(`.vmodes button[title^="${m}"]`);
const until = async (f, ms = 15000) => { for (let t = 0; t < ms && !(await f()); t += 250) await sleep(250); };
try {
  await until(async () => (await nobj()) === 1);
  check("photo opens as one reference", (await nobj()) === 1 && (await stitches()) === 0);
  await p.clickEl(".outliner .row:not(.lrow)");
  await sleep(300);
  if (!(await p.at("button", "Convert to embroidery"))) await p.clickEl(".sbtab", "Item");
  await p.clickEl("button", "Convert to embroidery");
  await until(async () => (await stitches()) > 0);
  check("conversion preview has stitches", (await stitches()) > 0, await stitches());
  for (const m of ["Colors", "Original", "Stitches"]) await mode(m), await sleep(400);
  await p.clickEl('.vhead button[title^="Original beside"]');
  await sleep(600);
  check("side by side: two viewports", (await p.eval(`document.querySelectorAll(".vp").length`)) === 2);
  await p.clickEl('.vhead button[title^="Original beside"]');
  await p.clickEl(".pcontent button.primary", "Apply");
  await until(async () => (await nobj()) > 1);
  await sleep(500);
  const [n, s] = [await nobj(), await stitches()];
  check("applied: new objects", n > 1 && s > 0, `${n} rows, ${s} stitches`);
  await p.clickEl(".outliner .row:not(.lrow)");
  await p.move(548, 466);
  await k("h"); await sleep(1500);
  check("H hides the object", (await stitches()) < s, await stitches());
  await k("h", 1 /*alt*/); await sleep(1500);
  check("Alt+H shows it again", (await stitches()) === s, await stitches());
  await k("z", 2); await sleep(1500);
  check("undo", (await stitches()) < s, await stitches());
  await k("z", 2 | 8); await sleep(1500);
  check("redo", (await stitches()) === s, await stitches());
} catch (e) {
  fails++;
  console.log("FAIL", e.message);
  await p.shot(OUT + "/photo-fail.png");
} finally {
  console.log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  console.log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
