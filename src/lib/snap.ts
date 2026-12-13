import * as C from "./curves.ts";
import type { Pt, Output } from "./types.ts";
// Przyciąganie jak w Blenderze: cele (punkty, krawędzie, środki, siatka…), baza (najbliższy punkt / środek)
// i to, na co działa (przesuwanie, obrót, skala). Ctrl odwraca włączenie na czas ruchu.

export type SnapTarget = "increment" | "grid" | "vertex" | "edge" | "edge_center" | "perpendicular" | "center";
export interface SnapCfg {
  on: boolean;
  base: "closest" | "center";
  targets: SnapTarget[];
  grid: number; // krok siatki / przyrostu (mm)
  rot: number; // krok obrotu (°)
  move: boolean;
  rotate: boolean;
  scale: boolean;
}
export const SNAP_DEFAULT: SnapCfg = { on: false, base: "closest", targets: ["vertex", "edge", "grid"], grid: 1, rot: 5, move: true, rotate: true, scale: true };

export interface Geo { verts: Pt[]; mids: Pt[]; centers: Pt[]; rings: { p: Pt[]; closed: boolean }[] }
export interface Hit { p: Pt; kind: SnapTarget }

/// Geometria do przyciągania: punkty, środki odcinków i krzywe kształtów wektorowych (linia, po której się rysowało),
/// obrysy (flat) obiektów bez kształtu i środki wszystkich obiektów.
/// skip = obiekty pomijane (przesuwany), extra = dodatkowe punkty (np. niezaznaczone punkty edytowanego kształtu).
export function geometry(out: Output | null, skip: number[] = [], extra: Pt[] = []): Geo {
  const g: Geo = { verts: [...extra], mids: [], centers: [], rings: [] };
  (out?.objects ?? []).forEach((o, i) => {
    if (!o.visible || skip.includes(i)) return;
    g.centers.push([(o.bbox[0] + o.bbox[2]) / 2, (o.bbox[1] + o.bbox[3]) / 2]);
    if (!o.vector) return;
    for (const cv of C.curves(o.vector)) {
      g.verts.push(...cv.pts);
      const line: Pt[] = [];
      for (let s = 0; s < C.segCount(cv); s++) {
        const sec = C.section(cv, s, 12);
        g.mids.push(C.section(cv, s, 2)[1]);
        line.push(...(s ? sec.slice(1) : sec));
      }
      if (line.length > 1) g.rings.push({ p: line, closed: false });
    }
  });
  const vec = new Set((out?.objects ?? []).map((o, i) => (o.vector ? i : -1)));
  for (const f of out?.flat ?? []) if (!skip.includes(f.obj) && !vec.has(f.obj)) g.rings.push(...f.rings.map((p) => ({ p, closed: true })));
  return g;
}

const dist = (a: Pt, b: Pt) => Math.hypot(a[0] - b[0], a[1] - b[1]);
/// Rzut punktu na odcinek (t w [0, 1]).
function foot(p: Pt, a: Pt, b: Pt, clamp = true): [Pt, number] {
  const dx = b[0] - a[0], dy = b[1] - a[1], L = dx * dx + dy * dy || 1e-12;
  let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / L;
  if (clamp) t = Math.max(0, Math.min(1, t));
  return [[a[0] + dx * t, a[1] + dy * t], t];
}

// Kolejność ważności przy podobnej odległości: punkt > środek krawędzi > środek obiektu > prostopadła > krawędź.
const BIAS: Partial<Record<SnapTarget, number>> = { vertex: 0, edge_center: 0.15, center: 0.2, perpendicular: 0.3, edge: 0.5 };

/// Cel geometryczny najbliżej `m` (w promieniu tol mm). from = poprzedni punkt (dla „prostopadle”).
export function nearest(m: Pt, cfg: SnapCfg, g: Geo, tol: number, from: Pt | null = null): Hit | null {
  const T = new Set(cfg.targets);
  let best: Hit | null = null, bs = Infinity;
  const test = (p: Pt, kind: SnapTarget) => {
    const d = dist(p, m);
    if (d > tol) return;
    const s = d + BIAS[kind]! * tol;
    if (s < bs) (bs = s), (best = { p: [p[0], p[1]], kind });
  };
  if (T.has("vertex")) g.verts.forEach((p) => test(p, "vertex"));
  if (T.has("edge_center")) g.mids.forEach((p) => test(p, "edge_center"));
  if (T.has("center")) g.centers.forEach((p) => test(p, "center"));
  if (T.has("edge") || (T.has("perpendicular") && from)) {
    for (const { p: r, closed } of g.rings) {
      for (let i = 0; i < (closed ? r.length : r.length - 1); i++) {
        const a = r[i], b = r[(i + 1) % r.length];
        if (T.has("edge")) test(foot(m, a, b)[0], "edge");
        if (from && T.has("perpendicular")) {
          const [q, t] = foot(from, a, b, false);
          if (t >= 0 && t <= 1) test(q, "perpendicular");
        }
      }
    }
  }
  return best;
}

const round = (p: Pt, s: number): Pt => [Math.round(p[0] / s) * s, Math.round(p[1] / s) * s];

/// Punkt rysowania: cel geometryczny, a bez niego siatka (siatka / przyrost działają tu tak samo).
export function snapPoint(m: Pt, cfg: SnapCfg, g: Geo, tol: number, from: Pt | null = null): Hit | null {
  const hit = nearest(m, cfg, g, tol, from);
  if (hit) return hit;
  if (cfg.targets.includes("grid") || cfg.targets.includes("increment")) return { p: round(m, cfg.grid), kind: "grid" };
  return null;
}

/// Przesunięcie `d` punktów `src` (baza „najbliższy”: wszystkie punkty, „środek”: ich środek).
/// Zwraca poprawione przesunięcie i trafiony cel (do znacznika).
export function snapMove(d: Pt, src: Pt[], cfg: SnapCfg, g: Geo, tol: number): { d: Pt; hit: Hit | null } {
  if (!src.length) return { d, hit: null };
  let pts = src;
  if (cfg.base === "center") {
    const xs = src.map((p) => p[0]), ys = src.map((p) => p[1]);
    pts = [[(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2]];
  }
  if (pts.length > 400) pts = pts.filter((_, i) => i % Math.ceil(pts.length / 400) === 0);
  let best: { d: Pt; hit: Hit } | null = null, bd = Infinity;
  for (const s of pts) {
    const m: Pt = [s[0] + d[0], s[1] + d[1]];
    const hit = nearest(m, cfg, g, tol);
    if (hit && dist(hit.p, m) < bd) (bd = dist(hit.p, m)), (best = { d: [hit.p[0] - s[0], hit.p[1] - s[1]], hit });
  }
  if (best) return best;
  if (cfg.targets.includes("grid")) {
    const s = pts[0], q = round([s[0] + d[0], s[1] + d[1]], cfg.grid);
    return { d: [q[0] - s[0], q[1] - s[1]], hit: { p: q, kind: "grid" } };
  }
  if (cfg.targets.includes("increment")) return { d: round(d, cfg.grid), hit: null };
  return { d, hit: null };
}
