// Outliner: na górze listy obiekt na wierzchu (szyty ostatni); strzałka ↑ = szyty później.
import { launch, sleep } from "./cdp.mjs";
const log = (...a) => console.log(...a);
let fails = 0;
const check = (name, ok, info = "") => {
  if (!ok) fails++;
  log(`${ok ? "ok  " : "FAIL"} ${name}${info ? " — " + info : ""}`);
};
const p = await launch();
const rows = () => p.eval(`[...document.querySelectorAll(".outliner .row")].map(r => r.querySelector(".oname")?.textContent.trim())`);
try {
  for (let i = 0; i < 3; i++) {
    await p.clickEl("button.mbtn", "File");
    if (await p.at("button.mitem", "New project")) break;
  }
  await p.clickEl("button.mitem", "New project");
  await sleep(800);
  await p.clickEl('nav.ftools button[title*="(Shift+4)"]');
  await p.clickEl('.toolbar button[title^="Rectangle"]');
  await p.drag(420, 300, 500, 380);
  await sleep(1500);
  await p.clickEl('nav.ftools button[title*="(Shift+4)"]');
  await p.clickEl('.toolbar button[title^="Rectangle"]');
  await p.drag(420, 500, 500, 580);
  await sleep(1500);
  const r0 = await rows();
  log(JSON.stringify(r0));
  check("empty project: one layer, no Original", r0[0] === "Layer 1" && !r0.includes("Original"));
  check("last drawn on top", r0.indexOf("Fill 2") < r0.indexOf("Fill 1"));
  await p.clickEl(".outliner .row", "Fill 1");
  await sleep(300);
  await p.clickEl('.outliner .ocol button[title^="Up"]');
  await sleep(1500);
  const r1 = await rows();
  check("↑ moves Fill 1 to top (sewn last)", r1.indexOf("Fill 1") < r1.indexOf("Fill 2"), JSON.stringify(r1));
} catch (e) {
  fails++;
  log("FAIL", e.message);
} finally {
  log(p.logs.length ? "LOGS:\n" + p.logs.join("\n") : "no page errors");
  log(fails ? `${fails} FAILED` : "ALL OK");
  p.close();
}
