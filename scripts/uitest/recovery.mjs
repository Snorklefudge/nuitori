// Autozapis: program zabity w trakcie pracy → przy starcie pytanie → projekt wraca z niezapisaną zmianą. node scripts/uitest/recovery.mjs <plik .nui>
import { join } from "node:path";
import { existsSync, readdirSync, statSync } from "node:fs";
import { launch, sleep, OUT } from "./cdp.mjs";
const dir = join(OUT, "env", "roaming", "nuitori", "recovery");
const files = (ext) => (existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(ext)) : []);
const ok = (c, m) => console.log(c ? "ok" : "FAIL", m);
const text = (p) => p.eval("document.body.innerText");
const count = (s) => +(s.match(/([\d ,.\u00a0]+) stitches/)?.[1].replace(/\D/g, "") ?? 0);
let p = await launch(process.argv[2]);
try {
  await sleep(4000);
  await p.eval("window.__nuiAutosave()");
  ok(files(".nui").length === 0, "no copy without changes");
  const before = count(await text(p));
  // Zmiana, której nikt nie zapisał: usunięty obiekt spod kursora.
  await p.click(520, 600);
  await sleep(500);
  await p.key("x", "KeyX", 88);
  await sleep(500);
  await p.key("Delete", "Delete", 46);
  await sleep(2500);
  const after = count(await text(p));
  ok(after > 0 && after !== before, `design changed ${before} → ${after}`);
  const t = Date.now();
  await p.eval("window.__nuiAutosave()");
  ok(files(".nui").length === 1, `copy written in ${Date.now() - t} ms, ${files(".nui").map((f) => statSync(join(dir, f)).size >> 10)} kB`);
  p.close(); // taskkill /F = awaria
  await sleep(1500);
  process.env.NUI_KEEP_RECOVERY = "1";
  p = await launch();
  await sleep(3000);
  ok((await text(p)).includes("Project recovery"), "recovery offered after a crash");
  await p.shot(join(OUT, "recovery.png"));
  await p.clickEl("button", "Recover");
  await sleep(4000);
  ok(count(await text(p)) === after, `recovered design has the unsaved change (${count(await text(p))})`);
  ok(await p.eval(`window.__TAURI_INTERNALS__.invoke("is_dirty")`), "recovered project still counts as unsaved");
  ok(files(".nui").length === 1, "copy now belongs to the running program");
  await p.eval(`window.__TAURI_INTERNALS__.invoke("discard_recovery")`);
  ok(files("").length === 0, "discarding removes the copy");
} catch (e) {
  console.log("FAIL", e.message);
  await p.shot(join(OUT, "recovery-fail.png"));
} finally {
  p.close();
}
