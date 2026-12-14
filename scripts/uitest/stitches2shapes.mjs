// Wczytane ściegi → edytowalne kształty: node scripts/uitest/stitches2shapes.mjs <plik bez spacji>
import { join } from "node:path";
import { launch, sleep, OUT } from "./cdp.mjs";
const p = await launch(process.argv[2]);
const objs = () => p.eval(`document.querySelector(".statusbar, footer")?.innerText ?? ""`);
try {
  await sleep(4000);
  await p.clickEl(".row.child", "Color 1");
  await sleep(800);
  await p.clickEl("button", "editable shapes");
  await sleep(6000);
  await p.shot(join(OUT, "s2s-trace.png"));
  await p.clickEl("button.primary", "Apply");
  await sleep(5000);
  await p.shot(join(OUT, "s2s-done.png"));
  console.log("status:", await p.eval(`document.body.innerText.split("\\n").filter(l => /objects|stitches|obiekt/i.test(l)).slice(-3).join(" | ")`));
} catch (e) {
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "s2s-fail.png"));
} finally {
  if (p.logs.length) console.log("LOGS:\n" + p.logs.join("\n"));
  p.close();
}
