// Fastryga: opcja w zakładce Materiał, podgląd, plik PES większy o 10 mm, za mały tamborek, zapis w projekcie. node scripts/uitest/baste.mjs <plik>
import { join } from "node:path";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { launch, sleep, OUT } from "./cdp.mjs";
const p = await launch(process.argv[2]);
const ok = (c, m) => console.log(c ? "ok" : "FAIL", m);
const box = () => p.clickEl(".pcontent button.check", "Basting box around the design");
const hoop = async (from, to) => { await p.clickEl("button", from); await sleep(300); await p.clickEl("button", to); await sleep(400); };
async function pes(name) {
  const to = join(OUT, name);
  rmSync(to, { force: true });
  await p.eval(`window.__nuiSaveTo = ${JSON.stringify(to)}`);
  await p.clickEl("button", "File");
  await sleep(300);
  await p.clickEl("button", "Export PES (machine)");
  for (let i = 0; i < 40 && !existsSync(to); i++) await sleep(250);
  await sleep(300);
  const b = readFileSync(to), pec = b.readUInt32LE(8) + 512;
  return [b.readUInt16LE(pec + 8) / 10, b.readUInt16LE(pec + 10) / 10, b.length];
}
try {
  await sleep(4000);
  await p.eval(`document.querySelectorAll(".props .tabs button")[2].click()`);
  await sleep(400);
  const a = await pes("baste-off.pes");
  await box();
  await sleep(500);
  const b = await pes("baste-on.pes");
  ok(Math.abs(b[0] - a[0] - 10) < 0.3 && Math.abs(b[1] - a[1] - 10) < 0.3, `box 5 mm around: ${a.slice(0, 2)} -> ${b.slice(0, 2)} mm`);
  await p.shot(join(OUT, "baste.png"));
  await hoop("170 × 200", "100 × 100");
  ok(await p.eval(`document.querySelector(".pcontent").innerText.includes("does not fit")`), "too small hoop: warning");
  const c = await pes("baste-small.pes");
  ok(c[2] === a[2], "too small hoop: file without the box");
  await box();
  await sleep(300);
  ok((await pes("baste-off2.pes"))[2] === a[2], "off again: same file as before");
} catch (e) {
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "baste-fail.png"));
} finally {
  p.close();
}
