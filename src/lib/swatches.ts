// Miniatury ściegów na kafelkach wyboru: pole 56×32, linie = nić. Faktury tatami liczone tak samo jak Pattern::grid w fill.rs.
const W = 56, H = 32;
const line = (d: string, w = 1.6) => `<path d="${d}" stroke-width="${w}"/>`;
const n = (v: number) => +v.toFixed(1);
const tri = (t: number) => 1 - Math.abs((((t % 2) + 2) % 2) - 1);
/** Rzędy ze szparkami w miejscach wkłuć: okres `p` i przesunięcia wkłuć w rzędzie. */
function rows(p: number, off: (r: number) => number[], x0 = 0, x1 = W) {
  let d = "";
  for (let r = 0, y = 1.5; y < H; r++, y += 2.65) {
    const cuts = off(r).flatMap((o) => Array.from({ length: Math.ceil(W / p) + 3 }, (_, i) => (i - 1) * p + (((o % p) + p) % p))).sort((a, b) => a - b);
    for (let i = 1; i < cuts.length; i++) {
      const a = Math.max(x0, cuts[i - 1] + 1.4), b = Math.min(x1, cuts[i] - 1.4);
      if (b - a > 0.8) d += `M${n(a)} ${n(y)}H${n(b)}`;
    }
  }
  return `<path d="${d}" stroke-width="1.900" stroke-linecap="butt"/>`;
}
const plain = (r: number) => [(r % 4) * 3.5];
const satin = (x0: number, x1: number) => {
  let d = `M${x0} 3`;
  for (let x = x0, up = false; x < x1; x += 1.5, up = !up) d += `L${n(x + 1.5)} ${up ? 3 : 29}`;
  return line(d, 1.3);
};
/** Wzorek powtarzany w cegiełkę. */
const tile = (shape: (x: number, y: number) => string, w: number, h: number) => {
  let d = "";
  for (let r = 0, y = h / 2; y < H + h / 2; r++, y += h) for (let x = r % 2 ? 0 : w / 2; x < W + w; x += w) d += shape(x, y);
  return line(d, 1.3);
};
const heart = (x: number, y: number) => `M${x} ${y + 4}C${x - 7} ${y - 1} ${x - 3.5} ${y - 6} ${x} ${y - 2}C${x + 3.5} ${y - 6} ${x + 7} ${y - 1} ${x} ${y + 4}z`;
const star = (x: number, y: number) =>
  Array.from({ length: 10 }, (_, i) => { const a = (i * Math.PI) / 5, k = i % 2 ? 2 : 4.8; return `${i ? "L" : "M"}${n(x + Math.sin(a) * k)} ${n(y - Math.cos(a) * k)}`; }).join("") + "z";
const wave = [4, 10, 16, 22, 28].map((y) => `M0 ${y}q3.500-5 7 0t7 0 7 0 7 0 7 0 7 0 7 0 7 0`).join("");

export const SWATCHES: Record<string, string> = {
  plain: rows(14, plain),
  brick: rows(14, (r) => [Math.floor(r / 2) % 2 * 7]),
  zigzag: rows(14, (r) => [tri(r / 3) * 8]),
  wave: rows(14, (r) => [Math.sin((r / 11) * Math.PI * 2) * 4.5]),
  diamond: rows(18, (r) => { const t = tri(r / 6) * 9; return t < 0.5 || t > 8.5 ? [t] : [t, -t]; }),
  scales: tile((x, y) => `M${x - 7} ${y - 3}a7 7 0 0 0 14 0`, 14, 7),
  diamonds: tile((x, y) => `M${x - 6} ${y}l6-5 6 5-6 5z`, 14, 7),
  waves: line(wave, 1.3),
  hearts: tile(heart, 14, 11),
  stars: tile(star, 14, 11),
  auto: satin(1, 17) + rows(14, plain, 22),
  tatami: rows(14, plain),
  contour: [1, 4, 7, 10, 13].map((d) => `<rect x="${d}" y="${d}" width="${W - 2 * d}" height="${H - 2 * d}" rx="${Math.max(1, 9 - d * 0.7)}" stroke-width="1.500"/>`).join(""),
  gradient: line([1.5, 3.5, 5.6, 8, 10.8, 14, 18, 23, 29.500].map((y) => `M0 ${y}H${W}`).join(""), 1.5),
  fur: line(Array.from({ length: 27 }, (_, i) => `M${n(1 + i * 2.05)} ${n(3 + Math.abs(Math.sin(i * 2.3)) * 9)}L${n(2.5 + i * 2.05)} ${n(29 - Math.abs(Math.sin(i * 3.7 + 1)) * 9)}`).join(""), 1.3),
  cross: line(Array.from({ length: 12 }, (_, i) => `M${i * 8 - 32} 0l32 32M${i * 8} 0l-32 32`).join(""), 1),
  motif: tile(heart, 14, 11),
  satin: satin(2, 53),
  running: `<path d="M3 25C16-2 32 42 53 7" stroke-width="2.200" stroke-dasharray="6 3.500"/>`,
  stitches: line("M3 27 10 6l5 20L24 5l4 22 9-20 5 19 11-20", 1.3) + `<path d="M3 27h0M10 6h0M15 26h0M24 5h0M28 27h0M37 7h0M42 26h0M53 6h0" stroke-width="3.400"/>`,
  applique: `<rect x="8" y="5" width="40" height="22" rx="7" fill="currentColor" fill-opacity=".3" stroke="none"/><rect x="8" y="5" width="40" height="22" rx="7" stroke-width="5" stroke-dasharray="1.300 .9" stroke-linecap="butt"/>`,
};
