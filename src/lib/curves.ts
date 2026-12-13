import { t } from "./i18n.ts";
import type { Pt, Rail, Handles, HandleTypes } from "./types.ts";
// Krzywe Béziera obiektów rysowanych ręcznie (odpowiednik Vector w objects.rs).
//
// Kształt v = { pts, widths, closed, smooth, handles, types, rail }:
//   pts      – punkty [x, y] w mm,
//   handles  – uchwyty [we_dx, we_dy, wy_dx, wy_dy] względem punktu (zawsze rozwiązane — backend ich nie liczy),
//   types    – typ uchwytu [we, wy]: AUTO, VECTOR (prosto do sąsiada), ALIGNED (współliniowe), FREE (niezależne),
//   widths   – szerokość satyny w punktach (satyna po osi),
//   rail     – druga szyna { pts, handles, types } (satyna szynowa; punkty o tym samym numerze = szczebel),
//   subs     – dodatkowe zamknięte kontury obszaru { pts, handles, types } (dziury, litery; parzysto-nieparzyste).
// Punkt adresujemy kluczem: krzywa * 65536 + indeks (krzywa 0 = główna, potem szyna, potem kontury dodatkowe).

export const AUTO = 0, VECTOR = 1, ALIGNED = 2, FREE = 3;
export const HANDLE_NAMES = [t("Automatyczny"), t("Wektor"), t("Wyrównany"), t("Wolny")];
export const HANDLE_ICONS = ["h_auto", "h_vector", "h_aligned", "h_free"];
const SUB = 12;

export const key = (c, i) => c * 65536 + i;
export const kc = (k) => k >> 16;
export const ki = (k) => k & 0xffff;
export const clone = (v) => JSON.parse(JSON.stringify(v)); // działa też na obiektach reaktywnych Svelte

const add = (a: number[], b: number[]): Pt => [a[0] + b[0], a[1] + b[1]];
const sub = (a: number[], b: number[]): Pt => [a[0] - b[0], a[1] - b[1]];
const mul = (a: number[], f: number): Pt => [a[0] * f, a[1] * f];
const len = (a: number[]) => Math.hypot(a[0], a[1]);
const lerp = (a: number[], b: number[], t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
const rot = ([x, y]: number[], a: number): Pt => [x * Math.cos(a) - y * Math.sin(a), x * Math.sin(a) + y * Math.cos(a)];

/// Krzywe kształtu jako widoki na jego tablice (zmiana widoku zmienia kształt).
export function curves(v) {
  const c = [{ pts: v.pts, handles: v.handles, types: v.types, closed: v.closed, c: 0 }];
  if (v.rail) c.push({ pts: v.rail.pts, handles: v.rail.handles, types: v.rail.types, closed: false, c: 1 });
  // Numer krzywej = jej indeks w tablicy (kontury dodatkowe po szynie albo zaraz po głównej).
  for (const s of v.subs ?? []) c.push({ pts: s.pts, handles: s.handles, types: s.types, closed: true, c: c.length });
  return c;
}

/// Uzupełnia brakujące tablice (starsze kształty) i rozwiązuje uchwyty. Zmienia `v`, zwraca je.
export function normalize(v) {
  v.smooth ??= true;
  const fix = (o, closed) => {
    const n = o.pts.length;
    const had = o.handles?.length === n;
    if (o.types?.length !== n) o.types = o.pts.map(() => (had || v.smooth ? (had ? [FREE, FREE] : [AUTO, AUTO]) : [VECTOR, VECTOR]));
    if (!had) o.handles = o.pts.map(() => [0, 0, 0, 0]);
    resolveCurve({ ...o, closed });
  };
  fix(v, v.closed);
  if (v.rail) fix(v.rail, false);
  v.subs ??= [];
  for (const s of v.subs) fix(s, true);
  v.smooth = true;
  if (v.widths?.length && v.widths.length !== v.pts.length) v.widths = v.pts.map((_, i) => v.widths[i] ?? v.widths.at(-1));
  return v;
}

/// Uchwyty automatyczne i wektorowe według typów (pozostałe zostają, jak są).
export function resolveCurve(cv) {
  const { pts, handles, types, closed } = cv;
  const n = pts.length;
  const nb = (i, d) => {
    const j = i + d;
    if (closed) return pts[(j + n) % n];
    return j < 0 || j >= n ? null : pts[j];
  };
  for (let i = 0; i < n; i++) {
    const p = pts[i], prev = nb(i, -1), next = nb(i, 1), h = handles[i], t = types[i];
    if (t[0] === AUTO || t[1] === AUTO) {
      const tan = mul(sub(next ?? p, prev ?? p), 1 / 6);
      if (t[0] === AUTO) [h[0], h[1]] = [-tan[0], -tan[1]];
      if (t[1] === AUTO) [h[2], h[3]] = tan;
    }
    if (t[0] === VECTOR) [h[0], h[1]] = prev ? mul(sub(prev, p), 1 / 3) : [0, 0];
    if (t[1] === VECTOR) [h[2], h[3]] = next ? mul(sub(next, p), 1 / 3) : [0, 0];
  }
}

export function resolve(v) {
  for (const cv of curves(v)) resolveCurve(cv);
  return v;
}

/// Punkty kontrolne odcinka i → i+1.
function bez(cv, i: number): [Pt, Pt, Pt, Pt] {
  const n = cv.pts.length, j = (i + 1) % n;
  const p = cv.pts[i], q = cv.pts[j], hi = cv.handles[i], hj = cv.handles[j];
  return [p, add(p, [hi[2], hi[3]]), add(q, [hj[0], hj[1]]), q];
}

const at = ([a, b, c, d]: number[][], t: number): Pt => {
  const u = 1 - t;
  return <Pt>[0, 1].map((k) => u * u * u * a[k] + 3 * u * u * t * b[k] + 3 * u * t * t * c[k] + t * t * t * d[k]);
};

export const segCount = (cv) => (cv.closed ? cv.pts.length : cv.pts.length - 1);

/// Odcinek jako gęsta łamana (z parametrem t).
export function section(cv, i, sub = SUB) {
  const B = bez(cv, i);
  return Array.from({ length: sub + 1 }, (_, k) => at(B, k / sub));
}

/// Gęsta linia krzywej głównej z szerokościami (podgląd satyny, obrysy).
export function dense(v) {
  const cv = curves(v)[0], n = v.pts.length;
  const w = v.widths?.length === n ? v.widths : v.pts.map(() => 0);
  if (n < 2) return { pts: v.pts, w };
  const out: Pt[] = [], ow: number[] = [];
  for (let i = 0; i < segCount(cv); i++) {
    const s = section(cv, i), j = (i + 1) % n;
    s.slice(0, -1).forEach((p, k) => (out.push(p), ow.push(w[i] + ((w[j] - w[i]) * k) / SUB)));
  }
  if (!v.closed) (out.push(v.pts[n - 1]), ow.push(w[n - 1]));
  return { pts: out, w: ow };
}

/// Zamknięta krzywa jako gęsta łamana.
export function ring(cv) {
  const out: Pt[] = [];
  for (let i = 0; i < segCount(cv); i++) out.push(...section(cv, i).slice(0, -1));
  return out;
}

/// Kontury dodatkowe (dziury, kolejne litery) jako łamane.
export const subRings = (v) => curves(v).filter((cv) => cv.closed && cv.c > 0).map(ring);

/// Obrys obszaru: zamknięty kształt albo szyna A tam i szyna B z powrotem.
export function outline(v) {
  if (!v.rail) return dense(v).pts;
  const [a, b] = curves(v);
  const A: Pt[] = [], B: Pt[] = [];
  for (let i = 0; i < segCount(a); i++) A.push(...section(a, i));
  for (let i = 0; i < segCount(b); i++) B.push(...section(b, i));
  return [...A, ...B.reverse()];
}

/// Najbliższe miejsce na krzywej (mm): { c, i (odcinek), t, d2 }.
export function nearestOnCurve(v, m: Pt) {
  let best: { c: number; i: number; t: number; d2: number } | null = null;
  for (const cv of curves(v)) {
    for (let i = 0; i < segCount(cv); i++) {
      const s = section(cv, i, 32);
      for (const [k, p] of s.entries()) {
        const d2 = (p[0] - m[0]) ** 2 + (p[1] - m[1]) ** 2;
        if (!best || d2 < best.d2) best = { c: cv.c, i, t: k / 32, d2 };
      }
    }
  }
  return best;
}

// ---------------------------------------------------------------- operacje

/// Wstawia punkt na odcinku `i` w miejscu `t` bez zmiany kształtu (de Casteljau). Zwraca indeks nowego punktu.
function splitCurve(cv, i, t, widths) {
  const n = cv.pts.length, j = (i + 1) % n;
  const [P0, P1, P2, P3] = bez(cv, i);
  const Q0 = lerp(P0, P1, t), Q1 = lerp(P1, P2, t), Q2 = lerp(P2, P3, t);
  const R0 = lerp(Q0, Q1, t), R1 = lerp(Q1, Q2, t), S = lerp(R0, R1, t);
  const straight = cv.types[i][1] === VECTOR && cv.types[j][0] === VECTOR;
  // Krótsze uchwyty sąsiadów: typy auto/wektor przechodzą na wolne, żeby kształt się nie zmienił.
  const keep = (tp) => (tp === AUTO || tp === VECTOR ? FREE : tp);
  if (!straight) {
    cv.types[i][1] = keep(cv.types[i][1]);
    cv.types[j][0] = keep(cv.types[j][0]);
  }
  [cv.handles[i][2], cv.handles[i][3]] = sub(Q0, P0);
  [cv.handles[j][0], cv.handles[j][1]] = sub(Q2, P3);
  const at = i + 1;
  cv.pts.splice(at, 0, S);
  cv.handles.splice(at, 0, [...sub(R0, S), ...sub(R1, S)]);
  cv.types.splice(at, 0, straight ? [VECTOR, VECTOR] : [ALIGNED, ALIGNED]);
  if (widths?.length) widths.splice(at, 0, +(widths[i] + (widths[j] - widths[i]) * t).toFixed(2));
  return at;
}

/// Ctrl+klik na krzywej: nowy punkt w tym miejscu (na szynach — na obu, żeby szczeble się zgadzały).
export function insertAt(v, c, i, t) {
  const cs = curves(v);
  const targets = v.rail ? cs : [cs[c]];
  let idx = 0;
  for (const cv of targets) idx = splitCurve(cv, i, t, cv.c === 0 ? v.widths : null);
  resolve(v);
  return key(c, idx);
}

/// Podział odcinków, których oba końce są zaznaczone (na szynach — na obu). Zwraca nowe zaznaczenie.
export function subdivide(v, sel) {
  const s = new Set(sel);
  const cs = curves(v);
  const segs = new Set<number>();
  for (const cv of cs) {
    const n = cv.pts.length;
    for (let i = 0; i < segCount(cv); i++) if (s.has(key(cv.c, i)) && s.has(key(cv.c, (i + 1) % n))) segs.add(i + (v.rail ? 0 : cv.c * 65536));
  }
  let keys = [...sel];
  // Od końca, żeby wcześniejsze indeksy się nie przesuwały.
  for (const code of [...segs].sort((a, b) => b - a)) {
    const i = code & 0xffff;
    for (const cv of v.rail ? cs : [cs[code >> 16]]) {
      const at = splitCurve(cv, i, 0.5, cv.c === 0 ? v.widths : null);
      keys = keys.map((k) => (kc(k) === cv.c && ki(k) >= at ? k + 1 : k));
      keys.push(key(cv.c, at));
    }
  }
  resolve(v);
  return [...new Set(keys)];
}

/// Usuwa punkty (na szynach — z obu, po numerze). false, gdy zostałoby za mało punktów.
export function remove(v, sel, dissolve = false) {
  const cs = curves(v);
  const idx = v.rail ? [new Set(sel.map(ki))] : cs.map((cv) => new Set(sel.filter((k) => kc(k) === cv.c).map(ki)));
  for (const cv of cs) {
    const del = idx[v.rail ? 0 : cv.c];
    const n = cv.pts.length;
    if (n - del.size < (cv.closed ? 3 : 2)) return false;
  }
  for (const cv of cs) {
    const del = idx[v.rail ? 0 : cv.c];
    const n = cv.pts.length;
    if (dissolve) {
      // Rozpuszczenie: sąsiedzi zachowują kierunek uchwytów, długość dopasowana do nowego odcinka.
      for (let i = 0; i < n; i++) {
        if (del.has(i)) continue;
        let j = i + 1;
        while (j < (cv.closed ? i + n : n) && del.has(j % n)) j++;
        if (j === i + 1 || j >= (cv.closed ? i + n : n)) continue;
        const a = cv.pts[i], b = cv.pts[j % n], L = len(sub(b, a)) / 3;
        const ho = [cv.handles[i][2], cv.handles[i][3]], hi = [cv.handles[j % n][0], cv.handles[j % n][1]];
        if (len(ho) > 0) [cv.handles[i][2], cv.handles[i][3]] = mul(ho, L / len(ho));
        if (len(hi) > 0) [cv.handles[j % n][0], cv.handles[j % n][1]] = mul(hi, L / len(hi));
        if (cv.types[i][1] === AUTO) cv.types[i][1] = ALIGNED;
        if (cv.types[j % n][0] === AUTO) cv.types[j % n][0] = ALIGNED;
      }
    }
    const keep = (_, i) => !del.has(i);
    cv.pts.splice(0, n, ...cv.pts.filter(keep));
    cv.handles.splice(0, n, ...cv.handles.filter(keep));
    cv.types.splice(0, n, ...cv.types.filter(keep));
    if (cv.c === 0 && v.widths?.length === n) v.widths.splice(0, n, ...v.widths.filter(keep));
  }
  resolve(v);
  return true;
}

/// Typ uchwytów zaznaczonych punktów (obu stron). ALIGNED wyrównuje od razu.
export function setHandleType(v, sel, t) {
  const cs = curves(v);
  for (const k of sel) {
    const cv = cs[kc(k)], i = ki(k);
    if (!cv) continue;
    cv.types[i] = [t, t];
    if (t === ALIGNED) {
      const h = cv.handles[i];
      const dir = sub([h[2], h[3]], [h[0], h[1]]);
      const d = len(dir) || 1;
      const li = len([h[0], h[1]]), lo = len([h[2], h[3]]);
      [h[0], h[1]] = mul(dir, -li / d);
      [h[2], h[3]] = mul(dir, lo / d);
    }
  }
  resolve(v);
}

/// V → „Przełącz wolny/wyrównany”.
export function toggleFreeAligned(v, sel) {
  const cs = curves(v);
  const anyFree = sel.some((k) => cs[kc(k)]?.types[ki(k)].includes(FREE));
  setHandleType(v, sel, anyFree ? ALIGNED : FREE);
}

export function toggleCyclic(v) {
  if (v.rail || v.subs?.length) return false;
  v.closed = !v.closed;
  resolve(v);
  return true;
}

/// Odwraca kierunek (kolejność szycia): punkty od końca, uchwyty we ↔ wy.
export function reverse(v) {
  for (const cv of curves(v)) {
    const n = cv.pts.length;
    cv.pts.reverse();
    cv.handles.reverse().forEach((h, i) => (cv.handles[i] = [h[2], h[3], h[0], h[1]]));
    cv.types.reverse().forEach((t, i) => (cv.types[i] = [t[1], t[0]]));
    if (cv.c === 0 && v.widths?.length === n) v.widths.reverse();
  }
  resolve(v);
}

/// E / Ctrl+klik: nowy punkt na końcu linii od zaznaczonego punktu końcowego. Zwraca klucze nowych punktów albo null.
/// Satyna szynowa: koniec jednej szyny albo cały szczebel (oba końce) — wyciąga oba, nowy szczebel zaznaczony.
export function extrude(v, sel, m) {
  if (v.closed || !sel.length) return null;
  const cs = curves(v);
  const i = ki(sel[0]), c = kc(sel[0]), n = cs[c].pts.length;
  if (i !== 0 && i !== n - 1) return null;
  if (v.rail ? !sel.every((k) => ki(k) === i) : sel.length !== 1) return null;
  const end = i === n - 1;
  const d = sub(m, cs[c].pts[i]);
  for (const o of v.rail ? cs : [cs[c]]) {
    const p = add(o.pts[i], d);
    if (end) (o.pts.push(p), o.handles.push([0, 0, 0, 0]), o.types.push([AUTO, AUTO]));
    else (o.pts.unshift(p), o.handles.unshift([0, 0, 0, 0]), o.types.unshift([AUTO, AUTO]));
  }
  if (v.widths?.length) end ? v.widths.push(v.widths[i]) : v.widths.unshift(v.widths[i]);
  resolve(v);
  const j = end ? n : 0;
  return v.rail ? [key(0, j), key(1, j)] : [key(c, j)];
}

/// Prostokąt / elipsa z dwóch rogów (mm): gotowy zamknięty kształt.
/// Kształt po przekształceniu afinicznym: punkty przez f, uchwyty przez część liniową M = [m0, m1, m2, m3].
export function affineVector(v, f: (p: number[]) => Pt, M: number[]) {
  const out = clone(v);
  const lin = ([x, y]: number[]): Pt => [M[0] * x + M[1] * y, M[2] * x + M[3] * y];
  const map = (c) => {
    if (!c) return;
    c.pts = c.pts.map(f);
    c.handles = (c.handles ?? []).map((h) => [...lin([h[0], h[1]]), ...lin([h[2], h[3]])]);
  };
  map(out);
  map(out.rail);
  (out.subs ?? []).forEach(map);
  return out;
}

export function primitive(kind, a, b, o = { sides: 6, points: 5, inner: 45 }) {
  const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])], [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])];
  // Wielokąt foremny / gwiazda wpisane w ramkę, wierzchołek u góry.
  if (kind === "polygon" || kind === "star") {
    const star = kind === "star", n = Math.max(3, Math.round(star ? o.points : o.sides)) * (star ? 2 : 1);
    const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, rx = (x1 - x0) / 2, ry = (y1 - y0) / 2;
    const pts = Array.from({ length: n }, (_, k) => {
      const r = star && k % 2 ? o.inner / 100 : 1, an = -Math.PI / 2 + (k * 2 * Math.PI) / n;
      return [cx + rx * r * Math.cos(an), cy + ry * r * Math.sin(an)];
    });
    const shape = { kind, sides: Math.round(o.sides), points: Math.round(o.points), inner: o.inner };
    return resolve({ pts, handles: pts.map(() => [0, 0, 0, 0]), types: pts.map(() => [VECTOR, VECTOR]), closed: true, smooth: true, widths: [], shape });
  }
  if (kind === "rect") {
    const pts = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    return resolve({ pts, handles: pts.map(() => [0, 0, 0, 0]), types: pts.map(() => [VECTOR, VECTOR]), closed: true, smooth: true, widths: [] });
  }
  // Elipsa: 4 punkty, uchwyty wyrównane (k = 0,5523 promienia).
  const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, rx = (x1 - x0) / 2, ry = (y1 - y0) / 2, k = 0.5523;
  const pts = [[cx, y0], [x1, cy], [cx, y1], [x0, cy]];
  const handles = [[-rx * k, 0, rx * k, 0], [0, -ry * k, 0, ry * k], [rx * k, 0, -rx * k, 0], [0, ry * k, 0, -ry * k]];
  return { pts, handles, types: pts.map(() => [ALIGNED, ALIGNED]), closed: true, smooth: true, widths: [] };
}

/// Dwie szyny z osi (narzędzie „Satyna szynowa”): odsunięcie o ±szerokość/2 wzdłuż normalnej.
export function makeRails(cv, width) {
  const n = cv.pts.length;
  const A: Rail = { pts: [], handles: [], types: [] }, B: Rail = { pts: [], handles: [], types: [] };
  for (let i = 0; i < n; i++) {
    const h = cv.handles[i];
    let tan = sub([h[2], h[3]], [h[0], h[1]]);
    if (len(tan) < 1e-6) tan = sub(cv.pts[Math.min(n - 1, i + 1)], cv.pts[Math.max(0, i - 1)]);
    const nn = mul([-tan[1], tan[0]], width / 2 / (len(tan) || 1));
    for (const [R, s] of [[A, 1], [B, -1]] as [Rail, number][]) {
      R.pts.push(add(cv.pts[i], mul(nn, s)));
      R.handles.push([...h] as Handles);
      R.types.push([...cv.types[i]] as HandleTypes);
    }
  }
  return [A, B];
}

// ---------------------------------------------------------------- transformacje G / R / S / Alt+S

/// Transformacja zaznaczonych punktów od stanu `v0` (jak w Blenderze).
/// xf: { type: "grab" | "rotate" | "scale" | "width", keys, pivot, start, axis, num (wpisana wartość), snap, snapPts }.
/// Jeden zaznaczony punkt: R obraca, S skaluje jego uchwyty (auto → wyrównane, wektor → wolne).
export function applyXf(v0, xf, cur) {
  const v = clone(v0);
  const cs = curves(v), cs0 = curves(v0);
  const { type, keys, pivot, start, axis } = xf;
  const num = xf.num !== "" && xf.num != null && !isNaN(parseFloat(xf.num)) ? parseFloat(xf.num) : null;
  if (type === "grab") {
    let d = sub(cur, start);
    if (num != null) d = axis === "y" ? [0, num] : [num, 0];
    if (axis === "x") d[1] = 0;
    if (axis === "y") d[0] = 0;
    if (xf.snap && num == null && xf.snapMove) d = xf.snapMove(d, keys.map((k) => cs0[kc(k)].pts[ki(k)]), axis ?? null);
    else if (xf.snap && num == null) {
      // Przyciąganie: pojedynczy punkt do innego punktu, inaczej przesunięcie co 1 mm.
      const p0 = keys.length === 1 ? cs0[kc(keys[0])].pts[ki(keys[0])] : null;
      const hit = p0 && xf.snapPts?.find((q) => len(sub(q, add(p0, d))) < xf.snapTol);
      d = hit ? sub(hit, p0) : [Math.round(d[0]), Math.round(d[1])];
    }
    for (const k of keys) cs[kc(k)].pts[ki(k)] = add(cs0[kc(k)].pts[ki(k)], d);
    xf.info = t("Przesuń {0}", `${axis ? axis.toUpperCase() + " " : ""}${num != null ? num + " mm" : `${d[0].toFixed(1)}, ${d[1].toFixed(1)} mm`}`);
    return resolve(v);
  }
  const a0 = sub(start, pivot), a1 = sub(cur, pivot);
  let ang = Math.atan2(a1[1], a1[0]) - Math.atan2(a0[1], a0[0]);
  let f = len(a1) / Math.max(1e-3, len(a0));
  if (num != null) (ang = (-num * Math.PI) / 180), (f = num);
  const inc = ((xf.rotInc ?? 5) * Math.PI) / 180;
  if (xf.snap && num == null) (ang = Math.round(ang / inc) * inc), (f = Math.round(f * 10) / 10);
  const handlesOnly = keys.length === 1 && (type === "rotate" || type === "scale");
  const tf = (p) => (type === "rotate" ? rot(p, ang) : [p[0] * (axis === "y" ? 1 : f), p[1] * (axis === "x" ? 1 : f)]);
  for (const k of keys) {
    const cv = cs[kc(k)], i = ki(k), h0 = cs0[kc(k)].handles[i];
    if (type === "width") {
      if (kc(k) === 0 && v.widths?.length) v.widths[i] = Math.min(8, Math.max(0, +(v0.widths[i] * f).toFixed(2)));
      continue;
    }
    if (!handlesOnly) cv.pts[i] = add(pivot, tf(sub(cs0[kc(k)].pts[i], pivot)));
    cv.handles[i] = [...tf([h0[0], h0[1]]), ...tf([h0[2], h0[3]])];
    if (handlesOnly) cv.types[i] = cv.types[i].map((t) => (t === AUTO ? ALIGNED : t === VECTOR ? FREE : t));
  }
  (xf.ang = ang), (xf.f = f); // dla obrotu / skali obiektu po zatwierdzeniu (editor.confirm)
  const deg = ((-ang * 180) / Math.PI).toFixed(1);
  xf.info = type === "rotate" ? t("Obróć {0}°", num ?? deg) : t(type === "width" ? "Szerokość ×{0}" : "Skaluj ×{0}", `${(num ?? f).toFixed?.(2) ?? num}${axis ? " " + axis.toUpperCase() : ""}`);
  return resolve(v);
}

/// Kąt w (-180, 180], zaokrąglony do 0,01°.
export const normDeg = (a: number) => {
  const r = (((a % 360) + 360) % 360);
  return +(r > 180 ? r - 360 : r).toFixed(2);
};

/// Ramka obiektu w jego własnych osiach (obiekt obrócony o `rot` °, przeciwnie do wskazówek, Y w dół):
/// narożniki w mm (lewy-górny, prawy-górny, prawy-dolny, lewy-dolny przed obrotem) i wymiary w tych osiach.
/// Napis czcionką haftu: gotowa ramka z `vector.pts`. null = brak punktów.
export function objectBox(o: { vector: any; bbox: number[]; obj?: number }, rings: number[][][]) {
  const v = o.vector;
  if (v?.text?.font?.startsWith("✿ ") && v.pts?.length === 4) {
    const [p0, p1, , p3] = v.pts;
    return { corners: v.pts.map((p) => [p[0], p[1]]), w: Math.hypot(p1[0] - p0[0], p1[1] - p0[1]), h: Math.hypot(p3[0] - p0[0], p3[1] - p0[1]) };
  }
  const rot = v?.rot ?? 0;
  const [b0, b1, b2, b3] = o.bbox;
  if (!rot || !rings.length) return { corners: [[b0, b1], [b2, b1], [b2, b3], [b0, b3]], w: b2 - b0, h: b3 - b1 };
  const a = (rot * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a);
  let [u0, v0, u1, v1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const r of rings)
    for (const [x, y] of r) {
      const u = x * c - y * s, w = x * s + y * c;
      (u0 = Math.min(u0, u)), (u1 = Math.max(u1, u)), (v0 = Math.min(v0, w)), (v1 = Math.max(v1, w));
    }
  if (!(u0 <= u1)) return null;
  const back = ([u, w]: number[]) => [u * c + w * s, -u * s + w * c];
  return { corners: [[u0, v0], [u1, v0], [u1, v1], [u0, v1]].map(back), w: u1 - u0, h: v1 - v0 };
}

/// Przekształcenie liniowe całego kształtu wokół `pivot`: x' = m0·x + m1·y, y' = m2·x + m3·y.
export function linearXf(v0, pivot: Pt, m: number[]) {
  const v = normalize(clone(v0));
  const L = ([x, y]: number[]): Pt => [m[0] * x + m[1] * y, m[2] * x + m[3] * y];
  for (const cv of curves(v))
    cv.pts.forEach((p, i) => {
      cv.pts[i] = add(pivot, L(sub(p, pivot)));
      const h = cv.handles[i];
      cv.handles[i] = [...L([h[0], h[1]]), ...L([h[2], h[3]])];
    });
  return resolve(v);
}

/// Macierz: skala [sx, sy] w osiach obróconych o `deg` (° przeciwnie do wskazówek, Y w dół) → [m0..m3].
/// R · S · R⁻¹; R = obrót o −deg w układzie Y-w-dół.
export function scaleInFrame(deg: number, sx: number, sy: number) {
  const a = (-deg * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a);
  // R = [c −s; s c], R⁻¹ = [c s; −s c]
  return [c * c * sx + s * s * sy, c * s * sx - s * c * sy, s * c * sx - c * s * sy, s * s * sx + c * c * sy];
}

/// Po zatwierdzonym R / S w Object Mode: dopisuje do `v` obrót / skalę obiektu (panel N).
/// Skala wzdłuż osi ekranu przy obrocie innym niż wielokrotność 90° nie da się zapisać jako skala własna — zostaje bez zmian.
export function trackXf(v, v0, xf) {
  const r0 = v0.rot ?? 0;
  if (xf.type === "rotate") v.rot = normDeg(r0 + (-xf.ang * 180) / Math.PI);
  if (xf.type !== "scale") return;
  const [sx, sy] = v0.scale ?? [1, 1], f = xf.f;
  const a = (r0 * Math.PI) / 180, straight = Math.abs(Math.sin(a)) < 1e-3, across = Math.abs(Math.cos(a)) < 1e-3;
  let s = [sx, sy];
  if (!xf.axis) s = [sx * f, sy * f];
  else if (straight || across) s = (xf.axis === "x") === straight ? [sx * f, sy] : [sx, sy * f];
  v.scale = s.map((x) => +x.toFixed(4));
}

/// Przeciąganie końca uchwytu: wyrównany → drugi współliniowo (swoja długość), auto → wyrównany, wektor → wolny.
export function dragHandle(v, k, side, m, free) {
  const cv = curves(v)[kc(k)], i = ki(k), p = cv.pts[i], h = cv.handles[i], t = cv.types[i];
  const d = sub(m, p);
  const s = side === 0 ? 0 : 2, o = side === 0 ? 2 : 0, os = side === 0 ? 1 : 0;
  [h[s], h[s + 1]] = d;
  t[side] = t[side] === AUTO ? ALIGNED : t[side] === VECTOR ? FREE : t[side];
  if (t[os] === AUTO) t[os] = ALIGNED;
  if (t[side] === ALIGNED && t[os] === ALIGNED && !free) {
    const ol = len([h[o], h[o + 1]]), dl = len(d) || 1;
    [h[o], h[o + 1]] = mul(d, -ol / dl);
  }
  if (free) t[side] = FREE;
  resolve(v);
}

export const allKeys = (v) => curves(v).flatMap((cv) => cv.pts.map((_, i) => key(cv.c, i)));
export const pointOf = (v, k) => curves(v)[kc(k)]?.pts[ki(k)];
