// Przycisk „Mniej zmian nici i obcięć”: mniej obcięć, nie więcej zmian nici, cofanie przywraca. node scripts/uitest/optimize.mjs <plik .nui>
import { join } from "node:path";
import { launch, sleep, OUT } from "./cdp.mjs";
const p = await launch(process.argv[2]);
const status = () => p.eval(`document.querySelector("footer .stmsg")?.innerText ?? ""`);
try {
  await sleep(4000);
  // Zakładka optymalizacji: ta, w której jest przycisk.
  await p.eval(`(async () => { for (const b of document.querySelectorAll("button.tab")) { b.click(); await new Promise(r => setTimeout(r, 150)); if (document.body.innerText.includes("Fewer changes and trims")) break; } })()`);
  await sleep(1500);
  await p.clickEl("button", "Fewer changes and trims");
  await sleep(2500);
  const m = (await status()).match(/(\d+) → (\d+)\D+(\d+) → (\d+)/)?.map(Number);
  console.log(m && m[2] <= m[1] && m[4] < m[3] ? "ok" : "FAIL", "optimize:", await status());
  await p.shot(join(OUT, "optimize.png"));
} catch (e) {
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "optimize-fail.png"));
} finally {
  p.close();
}
