// Drives the Nuitori webview through the Chrome DevTools Protocol (no OS mouse/keyboard).
import { execFileSync, execSync } from "node:child_process";
import { writeFileSync, readFileSync, mkdirSync, existsSync, symlinkSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
/** Folder na zrzuty ekranu testów. */
export const OUT = join(tmpdir(), "nuitori-uitest");
mkdirSync(OUT, { recursive: true });

const PORT = +(process.env.NUI_PORT ?? 9333); // inny port + inny TEMP = testy równolegle
export const EXE = process.env.NUI_EXE ?? "E:\\AI\\haft\\src-tauri\\target\\release\\nuitori.exe";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export { sleep };

export async function launch(file) {
  file = file?.split(String.fromCharCode(92)).join("/"); // ukośniki wsteczne giną w cytowaniu PowerShella
  // Osobne APPDATA / LOCALAPPDATA: test nie rusza ustawień ani localStorage użytkownika (czcionki Ink/Stitch przez junction).
  // Osobne APPDATA: test nie zmienia ustawień użytkownika (czcionki Ink/Stitch przez junction).
  const env = join(OUT, "env");
  mkdirSync(join(env, "roaming"), { recursive: true });
  mkdirSync(join(env, "local"), { recursive: true });
  // Kopie po zabitych testach (autozapis) zasłoniłyby okno pytaniem o odzyskanie.
  if (!process.env.NUI_KEEP_RECOVERY) rmSync(join(env, "roaming", "nuitori", "recovery"), { recursive: true, force: true });
  // Kreator startowy pominięty (testy zaczynają od pustego programu jak dotąd).
  const cfg = join(env, "roaming", "nuitori", "config.json");
  mkdirSync(dirname(cfg), { recursive: true });
  const c = existsSync(cfg) ? JSON.parse(readFileSync(cfg, "utf8")) : {};
  c.ui = { ...(c.ui ?? {}), setupDone: !process.env.NUI_SETUP, supported: true, advanced: !process.env.NUI_SIMPLE };
  writeFileSync(cfg, JSON.stringify(c));
  const ink = join(process.env.APPDATA, "inkscape");
  if (existsSync(ink) && !existsSync(join(env, "roaming", "inkscape"))) symlinkSync(ink, join(env, "roaming", "inkscape"), "junction");
  const cmd = "$env:APPDATA='" + env + "\\roaming'; $env:LOCALAPPDATA='" + env + "\\local'; " +
    "$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=" + PORT + "'; " +
    // własny folder WebView2: działa obok otwartej aplikacji użytkownika i nie rusza jej localStorage
    "$env:WEBVIEW2_USER_DATA_FOLDER='" + env + "\wv2'; " +
    "(Start-Process -PassThru -WindowStyle Minimized '" + EXE + "'" + (file ? " -ArgumentList '" + file + "'" : "") + ").Id";
  const pid = +execFileSync("powershell", ["-NoProfile", "-Command", cmd]).toString().trim();
  let target;
  for (let i = 0; i < 60 && !target; i++) {
    await sleep(500);
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      target = list.find((t) => t.type === "page");
    } catch {}
  }
  if (!target) throw new Error("no CDP target");
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener("open", r));
  let id = 0;
  const pending = new Map();
  const logs = [];
  ws.addEventListener("message", (m) => {
    const d = JSON.parse(m.data);
    if (d.id && pending.has(d.id)) {
      pending.get(d.id)(d);
      pending.delete(d.id);
    } else if (d.method === "Runtime.exceptionThrown") logs.push("EXC " + (d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text));
    else if (d.method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(d.params.type)) logs.push(d.params.type + " " + d.params.args.map((a) => a.value ?? a.description).join(" "));
  });
  const send = (method, params = {}) => new Promise((r) => {
    pending.set(++id, r);
    ws.send(JSON.stringify({ id, method, params }));
  });
  await send("Runtime.enable");
  await send("Page.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
  await sleep(1500);
  const page = {
    logs,
    send,
    async eval(expr) {
      const r = await send("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true });
      if (r.result?.exceptionDetails) throw new Error("eval: " + JSON.stringify(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails));
      return r.result?.result?.value;
    },
    async mouse(type, x, y, button = "left", mods = 0, buttons) {
      await send("Input.dispatchMouseEvent", { type, x, y, button, modifiers: mods, clickCount: type === "mouseMoved" ? 0 : 1,
        buttons: buttons ?? (type === "mousePressed" || (type === "mouseMoved" && page._down) ? (button === "right" ? 2 : 1) : 0) });
    },
    async click(x, y, button = "left") {
      await page.mouse("mouseMoved", x, y);
      page._down = true;
      await page.mouse("mousePressed", x, y, button);
      page._down = false;
      await page.mouse("mouseReleased", x, y, button);
      await sleep(150);
    },
    async drag(x0, y0, x1, y1, steps = 10) {
      await page.mouse("mouseMoved", x0, y0);
      page._down = true;
      await page.mouse("mousePressed", x0, y0);
      for (let i = 1; i <= steps; i++) await page.mouse("mouseMoved", x0 + ((x1 - x0) * i) / steps, y0 + ((y1 - y0) * i) / steps);
      page._down = false;
      await page.mouse("mouseReleased", x1, y1);
      await sleep(150);
    },
    async move(x, y) {
      await page.mouse("mouseMoved", x, y);
    },
    async key(key, code, vk, mods = 0) {
      for (const type of ["keyDown", "keyUp"])
        await send("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode: vk, modifiers: mods, text: type === "keyDown" && key.length === 1 && !(mods & 2) ? key : undefined });
      await sleep(120);
    },
    async keys(text) {
      for (const ch of text) await page.key(ch, /\d/.test(ch) ? "Digit" + ch : ch === "." ? "Period" : ch === "-" ? "Minus" : "Key" + ch.toUpperCase(), ch.toUpperCase().charCodeAt(0));
    },
    async type(text) {
      await send("Input.insertText", { text });
      await sleep(100);
    },
    async shot(file) {
      const r = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(file, Buffer.from(r.result.data, "base64"));
    },
    // Środek elementu (selektor CSS, opcjonalnie tekst).
    async at(sel, text) {
      return page.eval(`(() => { const els = [...document.querySelectorAll(${JSON.stringify(sel)})]${text ? `.filter(e => e.textContent.trim().includes(${JSON.stringify(text)}))` : ""};
        const e = els[0]; if (!e) return null; const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    },
    async clickEl(sel, text) {
      let p = null;
      for (let i = 0; i < 12 && !p; i++) {
        p = await page.at(sel, text);
        if (!p) await sleep(250);
      }
      if (!p) throw new Error("no element " + sel + " " + (text ?? ""));
      await page.click(...p);
    },
    async status() {
      return page.eval(`document.querySelector("footer.status span")?.textContent`);
    },
    close() {
      ws.close();
      try { execSync(`taskkill /PID ${pid} /F`, { stdio: "ignore" }); } catch {}
    },
  };
  for (let i = 0; i < 40; i++) {
    try { if (await page.eval(`!!document.querySelector("footer.status") && document.readyState === "complete"`)) break; } catch {}
    await sleep(250);
  }
  await sleep(1200);
  return page;
}

export const KEYS = {
  n: ["n", "KeyN", 78], t: ["t", "KeyT", 84], r: ["r", "KeyR", 82], s: ["s", "KeyS", 83], g: ["g", "KeyG", 71],
  tab: ["Tab", "Tab", 9], enter: ["Enter", "Enter", 13], esc: ["Escape", "Escape", 27], z: ["z", "KeyZ", 90], x: ["x", "KeyX", 88],
  a: ["a", "KeyA", 65], h: ["h", "KeyH", 72], del: ["Delete", "Delete", 46],
};
