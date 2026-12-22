// Faktury, wygięcie rzędów i wzorki w panelu obiektu.
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { launch, sleep, OUT } from "./cdp.mjs";
const ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/[\/]$/, "");
const p = await launch(ROOT + "/samples/lucky-cat.nui");
let fails = 0;
const check = (name, ok, info = "") => { if (!ok) fails++; console.log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`); };
const total = () => p.eval(`+document.querySelector("footer.status").innerText.match(/([\\d,]+) stitches/)[1].replace(/,/g, "")`);
const has = (label) => p.eval(`[...document.querySelectorAll(".pcontent .label, .pcontent .dim")].some(e => e.textContent.trim() === ${JSON.stringify(label)})`);
// Kafelek `to` w grupie, w której zaznaczony jest `from`.
const pick = async (from, to) => {
  await p.eval(`[...document.querySelectorAll(".pcontent .tiles")].find(g => g.querySelector(".tile.on")?.innerText.trim() === ${JSON.stringify(from)})
    .querySelectorAll(".tile").forEach(b => b.innerText.trim() === ${JSON.stringify(to)} && b.click())`);
  await sleep(1800);
};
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
  await sleep(4000);
  await p.eval(`document.querySelectorAll(".props .tabs button")[3].click()`);
  await p.click(520, 600); // brzuch kota: duże wypełnienie
  await sleep(600);
  check("every tile has a picture", await p.eval(`[...document.querySelectorAll(".pcontent .tile svg")].length > 8 && [...document.querySelectorAll(".pcontent .tile svg")].every(s => s.children.length > 0)`));
  check("tatami object selected", await p.eval(`document.querySelector(".pcontent .tile.on")?.innerText.trim() === "Tatami"`));
  const n0 = await total();
  check("texture and bend shown", (await has("Texture")) && (await has("Row bend")) && !(await has("Number of arcs")));
  await pick("Smooth", "Diamonds");
  const n1 = await total();
  check("texture keeps the stitch count close", n1 !== n0 && Math.abs(n1 - n0) < n0 * 0.15, `${n0} → ${n1}`);
  await set("Row bend", 60);
  const n2 = await total();
  check("bend changes stitches and shows arcs", n2 !== n1 && (await has("Number of arcs")), `${n1} → ${n2}`);
  await p.shot(join(OUT, "fills-texture.png"));
  await pick("Tatami", "Motifs");
  const n3 = await total();
  check("motif is much lighter", n3 < n1 - 100, `${n2} → ${n3}`);
  check("motif hides underlay and row spacing", (await has("Motif size")) && !(await has("Underlay")) && !(await has("Row spacing")));
  await pick("Scales", "Hearts");
  await set("Motif size", 8);
  await p.shot(join(OUT, "fills-motif.png"));
  await p.key("z", "KeyZ", 90, 2);
  await sleep(1500);
  await p.key("z", "KeyZ", 90, 2);
  await sleep(1500);
  await p.key("z", "KeyZ", 90, 2);
  await sleep(1800);
  check("undo restores the fill", (await total()) === n2, String(await total()));
} catch (e) {
  fails++;
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "fills-fail.png"));
} finally {
  if (p.logs.length) console.log("LOGS:\n" + p.logs.join("\n"));
  console.log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
