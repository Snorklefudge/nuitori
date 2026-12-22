import type { Output } from "./types.ts";
// ---- za gęste miejsca: nić (mm) i wkłucia na 1 mm² ----
// Wypełnienie 0,22 mm ≈ 4,5 mm nici / mm² (z podkładem ≈ 5,7); satyna (0,4 mm szczyt–szczyt) z podkładem ≈ 5,5–7.
// Ostrzeżenie dopiero powyżej tego — satyna na satynie / na kilku warstwach wypełnienia. Wkłucia: krawędzie wąskiej satyny ≈ 5–6.
const COVER_WARN = 8.5, COVER_BAD = 12, PEN_WARN = 10, PEN_BAD = 15;
export function computeDensity(out: Output) {
  const cov = new Map(), pen = new Map();
  const k = (x, y) => `${Math.floor(x)},${Math.floor(y)}`;
  for (const b of out.blocks)
    for (const r of b.runs)
      for (let i = 0; i < r.length; i += 2) {
        pen.set(k(r[i], r[i + 1]), (pen.get(k(r[i], r[i + 1])) ?? 0) + 1);
        if (i < 2) continue;
        const [x0, y0, x1, y1] = [r[i - 2], r[i - 1], r[i], r[i + 1]];
        const L = Math.hypot(x1 - x0, y1 - y0), n = Math.max(1, Math.ceil(L / 0.25));
        for (let j = 0; j < n; j++) {
          const t = (j + 0.5) / n, c = k(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
          cov.set(c, (cov.get(c) ?? 0) + L / n);
        }
      }
  const cells: [number, number, number][] = [];
  for (const c of new Set([...cov.keys(), ...pen.keys()])) {
    const cv = cov.get(c) ?? 0, pn = pen.get(c) ?? 0;
    const lvl = cv > COVER_BAD || pn > PEN_BAD ? 2 : cv > COVER_WARN || pn > PEN_WARN ? 1 : 0;
    if (lvl) {
      const [x, y] = c.split(",").map(Number);
      cells.push([x, y, lvl]);
    }
  }
  return { cells, bad: cells.filter((c) => c[2] > 1).length, warn: cells.filter((c) => c[2] === 1).length };
}
