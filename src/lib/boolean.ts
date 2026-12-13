import pc from "polygon-clipping";
import * as C from "./curves.ts";
import type { Pt, Vector } from "./types.ts";
// Operacje logiczne na zamkniętych kształtach (jak w Illustratorze / Blenderze): suma, różnica, część wspólna, wykluczenie.
// Krzywe zamieniają się w gęste łamane (punkty typu Wektor) — kształt zostaje, uchwyty Béziera nie.

export const BOOL_OPS = ["union", "difference", "intersection", "xor"] as const;
export type BoolOp = (typeof BOOL_OPS)[number];

/// Kształt nadaje się do operacji logicznych: zamknięty obszar (wypełnienie, satyna szynowa, tekst).
export const closedShape = (v: Vector | null | undefined) => !!v && (v.closed || !!v.rail);

type Ring = [number, number][];
const closeRing = (r: Pt[]): Ring => (r.length ? [...r, r[0]] : []) as Ring;

/// Kształt jako wielokąt parzysto-nieparzysty (kontur główny + dodatkowe).
function region(v: Vector) {
  const rings = [C.outline(v), ...(v.rail ? [] : C.subRings(v))].filter((r) => r.length >= 3).map(closeRing);
  const [first, ...rest] = rings.map((r) => [[r]] as pc.MultiPolygon);
  return rest.length ? pc.xor(first, ...rest) : first;
}

// Upraszczanie łamanej (Ramer–Douglas–Peucker), tolerancja w mm.
function rdp(pts: Pt[], eps: number): Pt[] {
  if (pts.length < 3) return pts;
  const [a, b] = [pts[0], pts[pts.length - 1]];
  const dx = b[0] - a[0], dy = b[1] - a[1], L = Math.hypot(dx, dy) || 1;
  let best = -1, at = 0;
  for (let i = 1; i < pts.length - 1; i++) {
    const d = Math.abs((pts[i][0] - a[0]) * dy - (pts[i][1] - a[1]) * dx) / L;
    if (d > best) (best = d), (at = i);
  }
  if (best <= eps) return [a, b];
  return [...rdp(pts.slice(0, at + 1), eps).slice(0, -1), ...rdp(pts.slice(at), eps)];
}

const SIMPLIFY = 0.03;
function toRail(r: Ring) {
  const open = r.slice(0, -1) as Pt[];
  // RDP na zamkniętym konturze: dzielimy w najdalszym od startu punkcie, żeby oba końce zostały.
  let far = 0;
  open.forEach((p, i) => { if (Math.hypot(p[0] - open[0][0], p[1] - open[0][1]) > Math.hypot(open[far][0] - open[0][0], open[far][1] - open[0][1])) far = i; });
  const pts = [...rdp(open.slice(0, far + 1), SIMPLIFY).slice(0, -1), ...rdp([...open.slice(far), open[0]], SIMPLIFY).slice(0, -1)];
  return { pts, handles: pts.map(() => [0, 0, 0, 0]), types: pts.map(() => [C.VECTOR, C.VECTOR]) };
}

/// Wynik operacji jako nowy kształt obiektu `a` (null = pusto). Dziury i osobne kawałki trafiają do `subs`.
export function booleanOp(op: BoolOp, a: Vector, b: Vector): Vector | null {
  const res = pc[op](region(a), region(b));
  const rings = res.flat().filter((r) => r.length >= 4).map(toRail).filter((r) => r.pts.length >= 3);
  if (!rings.length) return null;
  const [main, ...subs] = rings;
  return { ...main, closed: true, smooth: true, widths: [], rail: null, subs, text: null, rot: 0, scale: null } as unknown as Vector;
}
