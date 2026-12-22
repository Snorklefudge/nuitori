// Układ okna: podpisane zakładki, materiał / tamborek / rozmiar zawsze w pasku, trudne pola pod „Advanced”. node scripts/uitest/layout.mjs <plik .nui>
import { join } from "node:path";
process.env.NUI_SIMPLE = "1";
const { launch, sleep, OUT } = await import("./cdp.mjs");
const p = await launch(process.argv[2]);
const ok = (c, m) => console.log(c ? "ok" : "FAIL", m);
const panel = () => p.eval(`document.querySelector(".pcontent").innerText`);
const bar = () => p.eval(`document.querySelector(".always").innerText.replace(/\\s+/g, " ")`);
const tab = async (i) => (await p.eval(`document.querySelectorAll(".props .tabs button")[${i}].click()`), await sleep(300));
const fits = (what) => p.eval(`(() => { return [".toolbar", ".vhead"].every((q) => { const t = document.querySelector(q); return t.scrollWidth <= t.clientWidth; }); })()`).then((v) => ok(v, `toolbar fits: ${what}`));
try {
  await sleep(4000);
  ok((await p.eval(`[...document.querySelectorAll(".props .tabs button")].map((b) => b.innerText.trim()).join()`)) === "Size,Image,Fabric,Object,Check,Result", "tabs are labelled");
  ok(/T-shirt.*\d+ × \d+.*\d+ × \d+ mm/.test(await bar()), `always visible: ${await bar()}`);
  await p.click(520, 600);
  await sleep(500);
  await tab(3);
  ok(!(await panel()).includes("Row spacing") && (await panel()).includes("Texture"), "object: basics only");
  await p.clickEl(".adv");
  await sleep(300);
  ok((await panel()).includes("Row spacing"), "object: Advanced opens");
  await tab(2);
  ok((await panel()).includes("Satin spacing"), "fabric tab keeps Advanced open");
  await p.clickEl(".adv");
  await sleep(300);
  ok(!(await panel()).includes("Satin spacing"), "Advanced closes everywhere");
  // Materiał z paska: ustawia parametry i zakładkę Fabric.
  const before = await p.eval(`document.querySelector("footer").innerText`);
  await p.eval(`document.querySelector(".always .chip button").click()`);
  await sleep(300);
  await p.eval(`[...document.querySelectorAll(".list .item")].find((b) => /cotton|woven/i.test(b.innerText)).click()`);
  await sleep(3000);
  ok(!(await bar()).includes("T-shirt") && !(await panel()).includes("T-shirt"), `fabric changed in both places: ${await bar()}`);
  ok((await p.eval(`document.querySelector("footer").innerText`)) !== before, "design recalculated for the new fabric");
  for (const t of ["Text", "Satin", "Shapes", "Pen"]) {
    await p.eval(`[...document.querySelectorAll("nav.ftools button")].find((b) => b.title.startsWith("${t}"))?.click()`);
    await sleep(400);
    await fits(t);
    await p.shot(join(OUT, `layout-${t}.png`));
  }
} catch (e) {
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "layout-fail.png"));
} finally {
  p.close();
}
