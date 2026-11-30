// Obrót / skala obiektu wektorowego jak w Blenderze (panel N, Alt+G/R/S, menu PPM).
import * as C from "./curves.ts";
import type { Vector } from "./types.ts";

/// Napis czcionką haftu: obrót = kąt napisu (spec.angle), reszta jak w innych kształtach.
export const isLettering = (v: Vector | null | undefined) => !!v?.text?.font?.startsWith("✿ ");

/// Obrót obiektu w stopniach (przeciwnie do wskazówek, jak w Blenderze).
export const rotOf = (v: Vector | null | undefined) => (v ? (isLettering(v) ? C.normDeg(-(v.text!.angle ?? 0)) : (v.rot ?? 0)) : 0);

export const scaleOf = (v: Vector | null | undefined): [number, number] => v?.scale ?? [1, 1];

/// Środek = średnia punktów kontrolnych — nie zmienia się przy obrocie i skali (tam i z powrotem = to samo miejsce).
export function pivot(v: Vector): [number, number] {
  const ps = C.curves(v).flatMap((cv) => cv.pts);
  return ps.reduce((a, p) => [a[0] + p[0] / ps.length, a[1] + p[1] / ps.length], [0, 0]) as [number, number];
}

/// Kształt obrócony do kąta `deg` (null = bez zmian).
export function rotated(v: Vector, deg: number): Vector | null {
  const d = deg - rotOf(v);
  if (Math.abs(d) < 1e-6) return null;
  const a = (-d * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a);
  const r = C.linearXf(v, pivot(v), [c, -s, s, c]);
  r.rot = C.normDeg(deg);
  return r;
}

/// Kształt ze skalą `ns` [x, y] w osiach obiektu (null = bez zmian).
export function scaled(v: Vector, ns: number[]): Vector | null {
  const sc = scaleOf(v);
  if ((Math.abs(ns[0] - sc[0]) < 1e-6 && Math.abs(ns[1] - sc[1]) < 1e-6) || !sc[0] || !sc[1] || !ns[0] || !ns[1]) return null;
  const r = C.linearXf(v, pivot(v), C.scaleInFrame(rotOf(v), ns[0] / sc[0], ns[1] / sc[1]));
  r.scale = ns.map((x) => +x.toFixed(4)) as [number, number];
  return r;
}

/// Kąt wypełnienia (0–180°, w prawo przy Y w dół) po obrocie obiektu o `d`° w lewo.
export const norm180 = (a: number) => +((((a % 180) + 180) % 180).toFixed(2));
export const angleRotated = (a: number, d: number) => norm180(a - d);

/// Lustro w osi obiektu (Ctrl+M): geometria odbita względem środka, obrót i skala bez zmian.
export function mirrored(v: Vector, axis: "x" | "y"): Vector {
  const r = C.linearXf(v, pivot(v), C.scaleInFrame(rotOf(v), axis === "x" ? -1 : 1, axis === "y" ? -1 : 1));
  r.rot = v.rot;
  r.scale = v.scale;
  return r;
}
/// Kąt wypełnienia po lustrze w osiach obiektu obróconego o `rot`° (odbicie kierunku ≡ −2·rot − a).
export const angleMirrored = (a: number, rot: number) => norm180(-2 * rot - a);

/// Zastosuj obrót / skalę (Ctrl+A): kształt zostaje, obiekt zaczyna od 0° / 1 (null = nic do zrobienia).
export function applied(v: Vector, what: "rot" | "scale" | "all"): Vector | null {
  const r: Vector = C.clone(v);
  let changed = false;
  if (what !== "scale" && (r.rot ?? 0) !== 0) {
    r.rot = 0;
    changed = true;
  }
  if (what !== "rot" && r.scale) {
    delete r.scale;
    changed = true;
  }
  return changed ? r : null;
}
