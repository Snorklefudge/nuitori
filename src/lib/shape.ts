import * as C from "./curves.ts";
import type { Pt, Vector } from "./types.ts";
// Bryły z parametrami (wielokąt, gwiazda): po narysowaniu dalej można zmienić liczbę boków / ramion i wcięcie.
// Nowy kształt dostaje to samo położenie, obrót, skalę i odbicie co obecny — przekształcenie afiniczne
// dopasowane (najmniejsze kwadraty) z kształtu wzorcowego o starych parametrach do obecnych punktów.

export interface ShapeSpec { kind: "polygon" | "star"; sides: number; points: number; inner: number }

const unit = (s: ShapeSpec): Pt[] => C.primitive(s.kind, [-1, -1], [1, 1], s).pts;

/// Afiniczne a → b (najmniejsze kwadraty): [A, B, C, D, E, F], x' = A x + C y + E, y' = B x + D y + F.
function fit(a: Pt[], b: Pt[]) {
  const n = a.length;
  const mx = a.reduce((s, p) => s + p[0], 0) / n, my = a.reduce((s, p) => s + p[1], 0) / n;
  const nx = b.reduce((s, p) => s + p[0], 0) / n, ny = b.reduce((s, p) => s + p[1], 0) / n;
  let sxx = 0, sxy = 0, syy = 0, ux = 0, uy = 0, vx = 0, vy = 0;
  for (let i = 0; i < n; i++) {
    const x = a[i][0] - mx, y = a[i][1] - my, u = b[i][0] - nx, v = b[i][1] - ny;
    (sxx += x * x), (sxy += x * y), (syy += y * y), (ux += u * x), (uy += u * y), (vx += v * x), (vy += v * y);
  }
  const det = sxx * syy - sxy * sxy;
  if (Math.abs(det) < 1e-12) return null;
  const A = (ux * syy - uy * sxy) / det, Cc = (uy * sxx - ux * sxy) / det;
  const B = (vx * syy - vy * sxy) / det, D = (vy * sxx - vx * sxy) / det;
  return [A, B, Cc, D, nx - A * mx - Cc * my, ny - B * mx - D * my];
}

/// Parametry bryły, jeśli kształt dalej do nich pasuje (ta sama liczba punktów, brak dziur).
export function specOf(v: Vector | null | undefined): ShapeSpec | null {
  const s = (v as any)?.shape as ShapeSpec | undefined;
  if (!s || !v || v.rail || v.subs?.length || v.pts.length !== unit(s).length) return null;
  return s;
}

/// Ten sam kształt z nowymi parametrami (w miejscu, obrocie i skali obecnego).
export function respec(v: Vector, patch: Partial<ShapeSpec>): Vector | null {
  const old = specOf(v);
  if (!old) return null;
  const m = fit(unit(old), v.pts);
  if (!m) return null;
  const spec = { ...old, ...patch };
  const pts = unit(spec).map(([x, y]) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]] as Pt);
  // Satyna po ścieżce: szerokość w każdym nowym punkcie (liczba punktów się zmienia).
  const w = Math.max(0, ...(v.widths ?? []));
  const widths = w > 0 ? pts.map(() => w) : [];
  return { ...C.clone(v), pts, widths, handles: pts.map(() => [0, 0, 0, 0]), types: pts.map(() => [C.VECTOR, C.VECTOR]), shape: spec } as Vector;
}
