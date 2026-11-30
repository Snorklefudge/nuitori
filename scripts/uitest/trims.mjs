// Statystyki wzoru (ściegi / obcięcia) dla pliku: node scripts/uitest/trims.mjs <plik> [bake]
// Porównanie dwóch buildów: NUI_EXE=... dla każdego.
import { launch, sleep } from "./cdp.mjs";
const [file, bake] = process.argv.slice(2);
const p = await launch(file);
try {
  await sleep(3000);
  if (bake) {
    await p.clickEl("button.mbtn", "Edit");
    await p.clickEl("button.mitem", "Bake");
    await sleep(4000);
  }
  // ostatnia zakładka właściwości: „Wynik i cena”
  await p.eval(`[...document.querySelectorAll(".tabs button")].at(-1)?.click()`);
  await sleep(500);
  const stats = await p.eval(`[...document.querySelectorAll(".kv")].map(e => e.innerText.replace(/\s+/g, " ").trim()).join(" | ")`);
  console.log(stats ?? "no stats panel found");
  if (process.env.SHOT) await p.shot(process.env.SHOT);
} catch (e) {
  console.log("FAIL", e.message);
} finally {
  if (p.logs.length) console.log("LOGS:\n" + p.logs.join("\n"));
  p.close();
}
