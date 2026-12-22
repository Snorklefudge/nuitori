// Eksporty z menu Plik do prawdziwych plików: realistyczny PNG (z tłem i bez), szablon 1:1 PDF, PES. node scripts/uitest/exports.mjs <plik .nui>
import { join } from "node:path";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { launch, sleep, OUT } from "./cdp.mjs";
const p = await launch(process.argv[2]);
const ok = (c, m) => console.log(c ? "ok" : "FAIL", m);
try {
  await sleep(4000);
  for (const [label, file] of [["Realistic picture (PNG)", "real.png"], ["Realistic picture, no background (PNG)", "clear.png"], ["Printable 1:1 template (PDF)", "template.pdf"], ["Export PES (machine)", "design.pes"],
    ["Send to machine (Wi-Fi)", "wifi/lucky-cat.pes"]]) {
    const to = join(OUT, file);
    rmSync(to, { force: true });
    // Wi-Fi: podaje się folder; w teście program Brothera się nie otwiera.
    await p.eval(`window.__nuiSaveTo = ${JSON.stringify(file.startsWith("wifi") ? join(OUT, "wifi") : to)}`);
    await p.clickEl("button", "File");
    await sleep(300);
    await p.clickEl("button", label);
    for (let i = 0; i < 40 && !existsSync(to); i++) await sleep(250);
    await sleep(300);
    const b = existsSync(to) ? readFileSync(to) : Buffer.alloc(0);
    const size = file.endsWith("png") && b.length ? ` ${b.readUInt32BE(16)}×${b.readUInt32BE(20)} px` : "";
    const magic = { png: "PNG", pdf: "%PDF", pes: "#PES" }[file.split(".")[1]];
    ok(b.subarray(0, 8).toString("latin1").includes(magic), `${label}: ${b.length >> 10} kB${size} | ${await p.eval(`document.querySelector("footer .stmsg")?.innerText`)}`);
  }
} catch (e) {
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "exports-fail.png"));
} finally {
  p.close();
}
