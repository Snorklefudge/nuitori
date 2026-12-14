// Otwarcie pliku: node scripts/uitest/open.mjs <plik> → zrzut open.png + lista obiektów.
import { join } from "node:path";
import { launch, sleep, OUT } from "./cdp.mjs";
const p = await launch(process.argv[2]);
try {
  await sleep(4000);
  if (process.argv[3] === "wire") { await p.eval(`document.querySelector(".vmodes + .seg button").click()`); await sleep(1000); }
  await p.shot(join(OUT, "open.png"));
  console.log(await p.eval(`[...document.querySelectorAll(".row")].map(r => r.textContent.trim().slice(0,60)).join("\\n")`));
} catch (e) {
  console.log("FAIL", e.message);
} finally {
  if (p.logs.length) console.log("LOGS:\n" + p.logs.join("\n"));
  p.close();
}
