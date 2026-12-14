// Realistyczny podgląd haftu: każdy ścieg rysowany jako błyszcząca, skręcona nić z cieniem.
// Ścieg = jeden drawImage gotowego obrazka (sprite) nici w danym kolorze, kierunku i długości.
// Światło prosto z góry: jasność nie zależy od kierunku ściegu (inaczej obszary z ukośnymi ściegami wychodziły ciemniejsze).

type Block = { rgb: number[]; runs: number[][]; objs?: number[] };

const ANG = 12; // kierunki co 15° (0..180°, nić jest symetryczna)
const SEG = [0, 0.5, 1, 2, 4, 8, 16, 32, 64]; // długość odcinka sprite'a w promieniach nici
const TW = 0.5; // grubość nici na wzorze (mm): nić się rozpłaszcza, wierzchnia warstwa kryje spód
// Ściąganie materiału: uszyty ścieg jest krótszy niż w pliku (plik ma kompensację), przy wkłuciach widać przerwy.
const PULL = 0.25;
const LIGHT = (() => {
  const v = [0, 0, 1];
  const n = Math.hypot(...v);
  return v.map((c) => c / n);
})();
const HALF = (() => {
  const v = [LIGHT[0], LIGHT[1], LIGHT[2] + 1];
  const n = Math.hypot(...v);
  return v.map((c) => c / n);
})();

const sprites = new Map<string, HTMLCanvasElement>();

const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/// Nić o promieniu r px, odcinku seg·r px, w kierunku ai (kąt ai·15°).
function sprite(rgb: number[], r: number, ai: number, si: number): HTMLCanvasElement {
  const key = `${rgb}|${r}|${ai}|${si}`;
  let c = sprites.get(key);
  if (c) return c;
  if (sprites.size > 4000) sprites.clear();
  const pad = Math.ceil(r * 0.7);
  const seg = SEG[si] * r;
  const W = Math.ceil(seg + 2 * (r + pad)), H = 2 * (r + pad);
  c = document.createElement("canvas");
  c.width = W;
  c.height = H;
  const cx = c.getContext("2d")!;
  const img = cx.createImageData(W, H);
  const th = (ai * Math.PI) / ANG;
  const d = [Math.cos(th), Math.sin(th)], n = [-d[1], d[0]];
  // Cień: odsunięty od światła (w układzie ekranu), przeliczony na oś nici.
  const so = [-LIGHT[0] * r * 0.3, -LIGHT[1] * r * 0.3];
  const sa = so[0] * d[0] + so[1] * d[1], sn = so[0] * n[0] + so[1] * n[1];
  const x0 = (W - seg) / 2, x1 = x0 + seg, ym = H / 2;
  const [R, G, B] = rgb.map((v) => v / 255);
  const twist = r * 2.6, cap = r * 0.6;
  for (let py = 0; py < H; py++) {
    for (let px = 0; px < W; px++) {
      const x = px + 0.5, y = py + 0.5;
      const dy = y - ym;
      // Kształt: nić zwęża się ku wkłuciom (e = odległość od bliższego końca), za końcem — krótki zaokrąglony czubek.
      const e = Math.min(x - x0, x1 - x);
      const hw = e >= 0 ? r * (0.45 + 0.55 * smooth(0, 1.8 * r, e)) : Math.sqrt(Math.max(0, cap * cap - e * e));
      const sxp = x - sa, syp = y - sn;
      const sd = Math.hypot(sxp - Math.min(x1, Math.max(x0, sxp)), syp - ym);
      const shadow = 0.12 * (1 - smooth(r * 0.8 - 2, r * 0.8 + pad * 0.8, sd));
      const a = hw > 0 ? Math.min(1, Math.max(0, hw - Math.abs(dy) + 0.5)) : 0;
      let cr = 0, cg = 0, cb = 0;
      if (a > 0) {
        // Normalna spłaszczonego walca (nić rozkłada się na materiale), z układu nici do ekranu.
        const ln = Math.max(-1, Math.min(1, dy / hw)) * 0.995;
        const la = e < 0 ? Math.sign(x - x0 - (x1 - x0) / 2) * (-e / cap) * 0.85 : 0;
        const nz = Math.sqrt(Math.max(0, 1 - la * la - ln * ln));
        const N = [la * d[0] + ln * n[0], la * d[1] + ln * n[1], nz];
        const dif = Math.max(0, N[0] * LIGHT[0] + N[1] * LIGHT[1] + N[2] * LIGHT[2]);
        const spec = Math.pow(Math.max(0, N[0] * HALF[0] + N[1] * HALF[1] + N[2] * HALF[2]), 18);
        // Skręt nici: ukośne prążki; końce ciemniejsze (nić wchodzi w materiał).
        const ply = 0.75 + 0.4 * Math.pow(0.5 + 0.5 * Math.sin((2 * Math.PI * (x - x0 + dy * 1.3)) / twist), 0.7);
        const end = 0.62 + 0.38 * smooth(-cap, 1.8 * r, e);
        const k = (0.14 + 1.45 * dif * dif) * ply * end;
        const s = spec * 0.6 * end * ply;
        cr = R * k + s * (0.35 + 0.65 * R);
        cg = G * k + s * (0.35 + 0.65 * G);
        cb = B * k + s * (0.35 + 0.65 * B);
      }
      // Nić na cieniu.
      const al = a + shadow * (1 - a);
      const i = 4 * (py * W + px);
      if (al > 0) {
        img.data[i] = Math.min(255, (cr * a * 255) / al);
        img.data[i + 1] = Math.min(255, (cg * a * 255) / al);
        img.data[i + 2] = Math.min(255, (cb * a * 255) / al);
        img.data[i + 3] = al * 255;
      }
    }
  }
  cx.putImageData(img, 0, 0);
  sprites.set(key, c);
  return c;
}

let off: HTMLCanvasElement | null = null;

/// Rysuje ściegi na ctx (piksele urządzenia). k = px urządzenia na mm, (ox, oy) = położenie (0, 0) mm w px urządzenia.
/// view = widoczny prostokąt w mm (reszta pomijana).
/// Każdy obiekt (kolejne przebiegi jednego obiektu w bloku koloru) rysowany osobno i nakładany z cieniem:
/// kształt leży na tym, co pod nim, jak prawdziwy haft. Pod nićmi ciemny podkład w kolorze nici = rowki między rzędami.
export function paintRealistic(
  ctx: CanvasRenderingContext2D, blocks: Block[], k: number, ox: number, oy: number,
  view: [number, number, number, number], skip: (obj: number) => boolean, alpha: (obj: number) => number,
) {
  // Rozdzielczość sprite'ów wg powiększenia: nić ma ≥ tyle px, ile na ekranie.
  const want = (TW * k) / 2;
  const r = want <= 2 ? 2 : want <= 3 ? 3 : want <= 5 ? 5 : want <= 10 ? 10 : want <= 20 ? 20 : 40;
  const sy = TW / (2 * r); // mm na px sprite'a w poprzek
  const [vx0, vy0, vx1, vy1] = view;
  const W = ctx.canvas.width, H = ctx.canvas.height;
  off ??= document.createElement("canvas");
  if (off.width !== W || off.height !== H) (off.width = W), (off.height = H);
  const c = off.getContext("2d")!;
  c.imageSmoothingEnabled = true;
  c.imageSmoothingQuality = "medium";
  const inView = (ax: number, ay: number, bx: number, by: number) =>
    !(Math.max(ax, bx) < vx0 || Math.min(ax, bx) > vx1 || Math.max(ay, by) < vy0 || Math.min(ay, by) > vy1);
  const group = (b: Block, runs: number[][], o: number) => {
    let any = false;
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.clearRect(0, 0, W, H);
    // Podkład: ciemniejsza ta sama nić, widoczna w rowkach i przy wkłuciach.
    c.beginPath();
    for (const run of runs)
      for (let i = 2; i + 1 < run.length; i += 2) {
        const ax = run[i - 2], ay = run[i - 1], bx = run[i], by = run[i + 1];
        if (!inView(ax, ay, bx, by)) continue;
        any = true;
        // Skrócony jak nić (ściąganie), żeby nie wystawał poza brzeg kształtu.
        const l = Math.hypot(bx - ax, by - ay), f = l > 1e-4 ? Math.min(PULL, l * 0.2) / 2 / l : 0;
        const ex = (bx - ax) * f, ey = (by - ay) * f;
        c.moveTo(ox + k * (ax + ex), oy + k * (ay + ey));
        c.lineTo(ox + k * (bx - ex), oy + k * (by - ey));
      }
    if (!any) return;
    c.lineWidth = TW * 0.8 * k;
    c.lineCap = "butt";
    c.strokeStyle = `rgb(${b.rgb.map((v) => Math.round(v * 0.38)).join(",")})`;
    c.stroke();
    for (const run of runs)
      for (let i = 2; i + 1 < run.length; i += 2) {
        const ax = run[i - 2], ay = run[i - 1], bx = run[i], by = run[i + 1];
        if (!inView(ax, ay, bx, by)) continue;
        let dx = bx - ax, dy = by - ay;
        const len0 = Math.hypot(dx, dy);
        const len = len0 - Math.min(PULL, len0 * 0.2);
        if (len0 > 1e-4) { dx /= len0; dy /= len0; } else { dx = 1; dy = 0; }
        // Kąt w [-pół kroku, 180° - pół kroku): nić odwrócona, gdy trzeba.
        let th = Math.atan2(dy, dx);
        const step = Math.PI / ANG;
        if (th < -step / 2) th += Math.PI, dx = -dx, dy = -dy;
        else if (th >= Math.PI - step / 2) th -= Math.PI, dx = -dx, dy = -dy;
        const ai = Math.round(th / step);
        // Długość: najbliższy sprite (z zaokrąglonymi końcami), rozciągnięty wzdłuż.
        const tot = len / sy + 2 * r;
        const u = tot / r;
        let si = 0;
        while (si + 1 < SEG.length && u / (SEG[si] + 2) > (SEG[si + 1] + 2) / u) si++;
        const sp = sprite(b.rgb, r, ai, si);
        const sx = (sy * tot) / (SEG[si] * r + 2 * r);
        const nx = -dy, ny = dx;
        const mx = (ax + bx) / 2 - dx * (sp.width / 2) * sx - nx * (sp.height / 2) * sy;
        const my = (ay + by) / 2 - dy * (sp.width / 2) * sx - ny * (sp.height / 2) * sy;
        c.setTransform(k * dx * sx, k * dy * sx, k * nx * sy, k * ny * sy, ox + k * mx, oy + k * my);
        c.drawImage(sp, 0, 0);
      }
    // Obiekt na tym, co pod nim: cień przesunięty w dół-prawo, rozmyty.
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = alpha(o);
    ctx.shadowColor = "rgba(0,0,0,0.5)";
    ctx.shadowBlur = Math.max(1, 0.35 * k);
    ctx.shadowOffsetX = 0.1 * k;
    ctx.shadowOffsetY = 0.16 * k;
    ctx.drawImage(off!, 0, 0);
    ctx.restore();
  };
  for (const b of blocks) {
    let cur = NaN, runs: number[][] = [];
    b.runs.forEach((run, ri) => {
      const o = b.objs?.[ri] ?? -1;
      if (skip(o)) return;
      if (o !== cur && runs.length) group(b, runs, cur), (runs = []);
      cur = o;
      runs.push(run);
    });
    if (runs.length) group(b, runs, cur);
  }
}
