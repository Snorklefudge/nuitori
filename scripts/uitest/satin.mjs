// Odstęp satyny: pole materiału i nadpisanie na obiekcie zmieniają liczbę ściegów; ↺ wraca do wartości z materiału; napis ✿ też.
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { launch, sleep, OUT } from "./cdp.mjs";
const ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
const p = await launch(ROOT + "/samples/przyklad_logo.svg");
let fails = 0;
const check = (name, ok, info = "") => { if (!ok) fails++; console.log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`); };
const total = () => p.eval(`+document.querySelector("footer.status").innerText.match(/([\\d,]+) stitches/)[1].replace(/,/g, "")`);
const tab = (i) => p.eval(`[...document.querySelectorAll(".props .tabs button")][${i}].click()`);
const set = async (label, v) => {
  const xy = await p.eval(`(() => { const f = [...document.querySelectorAll(".pcontent .num")].find(e => e.querySelector(".label")?.textContent.trim() === ${JSON.stringify(label)});
    if (!f) return null; const r = f.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
  if (!xy) throw new Error("brak pola " + label);
  await p.click(...xy);
  await sleep(150);
  await p.eval(`(() => { const i = document.querySelector(".pcontent .num input"); i.value = "${v}"; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await p.key("Enter", "Enter", 13);
  await sleep(1800);
};
try {
  await sleep(3000);
  const n0 = await total();
  await tab(2);
  await sleep(300);
  await set("Satin spacing", 0.14);
  const n1 = await total();
  check("denser fabric value → more stitches", n1 > n0 + 100, `${n0} → ${n1}`);
  await set("Satin spacing", 0.2);
  check("back to 0.20 → same as before", (await total()) === n0, String(await total()));
  await p.clickEl(".outliner .row", "Line 3");
  await sleep(300);
  await tab(3);
  await sleep(300);
  await set("Satin spacing", 0.3);
  const n2 = await total();
  check("sparser object value → fewer stitches", n2 < n0 - 50, `${n0} → ${n2}`);
  await p.shot(join(OUT, "satin.png"));
  await p.clickEl('.pcontent button[title="Same as fabric"]').catch(() => p.eval(`[...document.querySelectorAll(".pcontent button")].find(b => b.textContent.trim() === "↺" && !/auto/i.test(b.title)).click()`));
  await sleep(1500);
  check("↺ → fabric value", (await total()) === n0, String(await total()));
} catch (e) {
  check(e.message, false);
  await p.shot(join(OUT, "satin-fail.png"));
} finally {
  console.log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  console.log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
