// Edycja krzywej obiektu jak w Blenderze: Object Mode (cały kształt) i Edit Mode (punkty, uchwyty).
// Interfejs-agnostyczny: Viewport przekazuje zdarzenia i przekształcenia widoku, edytor rysuje na płótnie
// i oddaje gotowy kształt przez `commit`.
import * as C from "./curves.ts";
import type { Vector, Pt, HandleTypes } from "./types.ts";

/** Stan edytora dla paska narzędzi (Edit Mode). */
export interface EditorState {
  count: number; total: number; width: number | null; types: HandleTypes | null; rails: boolean; closed: boolean;
  subs: number; canExtrude: boolean; satin: boolean; info: string | null;
}

const HIT_PT = 8, HIT_H = 7; // promienie trafienia (px)

export class CurveEditor {
  commit: (v: Vector) => void;
  redraw: () => void;
  notify?: (st: EditorState) => void;
  index: number | null = null;
  v: Vector | null = null;
  mode = "object";
  sel: number[] = []; // klucze punktów (C.key)
  xf: any = null; // transformacja w toku
  drag: any = null; // przeciąganie punktu / uchwytu / prostokąt zaznaczenia
  mouse: Pt = [0, 0];
  lastWorld: Pt | null = null;

  /// commit(v) – nowy kształt, redraw() – odśwież płótno, notify(state) – stan dla paska narzędzi.
  constructor({ commit, redraw, notify }: { commit: (v: Vector) => void; redraw: () => void; notify?: (st: EditorState) => void }) {
    this.commit = commit;
    this.redraw = redraw;
    this.notify = notify;
  }

  /// Nowy obiekt albo nowa wersja kształtu z backendu.
  attach(index, vector, mode) {
    const other = index !== this.index;
    this.mode = mode;
    if (other) {
      this.index = index;
      this.sel = [];
      this.xf = this.drag = null;
    }
    if (!this.xf && !this.drag) this.v = vector ? C.normalize(C.clone(vector)) : null;
    if (this.v) this.sel = this.sel.filter((k) => C.pointOf(this.v, k));
    this.emit();
  }

  get active() {
    return !!this.v;
  }

  get busy() {
    return !!(this.xf || this.drag);
  }

  emit() {
    const v = this.v;
    const first = this.sel[0];
    this.notify?.({
      count: this.sel.length,
      total: v ? C.allKeys(v).length : 0,
      width: v && first != null && C.kc(first) === 0 && v.widths?.length ? v.widths[C.ki(first)] : null,
      types: v && first != null ? C.curves(v)[C.kc(first)].types[C.ki(first)] : null,
      rails: !!v?.rail,
      closed: !!v?.closed,
      subs: v?.subs?.length ?? 0,
      // Wyciągnięcie możliwe: jeden koniec linii (szyny: koniec albo cały szczebel na końcu).
      canExtrude: !!v && !v.closed && this.sel.length > 0 && (() => {
        const i = C.ki(this.sel[0]), n = C.curves(v)[C.kc(this.sel[0])].pts.length;
        return (i === 0 || i === n - 1) && (v.rail ? this.sel.every((k) => C.ki(k) === i) : this.sel.length === 1);
      })(),
      satin: !!v?.widths?.length && !v.closed && !v.rail,
      info: this.xf?.info ?? null,
    });
  }

  done(v) {
    this.v = v;
    this.emit();
    this.redraw();
    this.commit(C.clone(v));
  }

  // ------------------------------------------------------------ zaznaczenie

  setSel(keys) {
    this.sel = keys;
    this.emit();
    this.redraw();
  }

  /// A: wszystko; drugi raz albo Alt+A: nic.
  selectAll(none = false) {
    if (!this.v || this.mode !== "edit") return false;
    const all = C.allKeys(this.v);
    this.setSel(none || this.sel.length === all.length ? [] : all);
    return true;
  }

  hitPoint(vw, [mx, my]) {
    let best = null, bd = HIT_PT * HIT_PT;
    for (const k of C.allKeys(this.v)) {
      const [x, y] = vw.toScreen(C.pointOf(this.v, k));
      const d = (x - mx) ** 2 + (y - my) ** 2;
      if (d < bd) [best, bd] = [k, d];
    }
    return best;
  }

  hitHandle(vw, [mx, my]) {
    const cs = C.curves(this.v);
    for (const k of this.sel) {
      const cv = cs[C.kc(k)], i = C.ki(k), p = cv.pts[i], h = cv.handles[i];
      for (const side of [0, 1]) {
        const d = side ? [h[2], h[3]] : [h[0], h[1]];
        if (!this.showHandle(cv, i, side)) continue;
        const [x, y] = vw.toScreen([p[0] + d[0], p[1] + d[1]]);
        if ((x - mx) ** 2 + (y - my) ** 2 < HIT_H * HIT_H) return { k, side };
      }
    }
    return null;
  }

  /// Uchwyt ma sens: nie na wolnym końcu linii i nie zerowy.
  showHandle(cv, i, side) {
    const n = cv.pts.length;
    if (!cv.closed && ((side === 0 && i === 0) || (side === 1 && i === n - 1))) return false;
    const h = cv.handles[i];
    return side ? h[2] || h[3] : h[0] || h[1];
  }

  // ------------------------------------------------------------ mysz

  /// true = zdarzenie obsłużone.
  down(e, vw) {
    if (!this.v) return false;
    this.mouse = vw.pos(e);
    if (this.xf) {
      if (e.button === 0) this.confirm();
      else if (e.button === 2) this.cancel();
      return e.button !== 1;
    }
    if (this.mode !== "edit" || e.button !== 0) return false;
    const m = vw.toWorld(...this.mouse);
    const hh = this.hitHandle(vw, this.mouse);
    if (hh) {
      this.drag = { mode: "handle", ...hh, x: e.clientX, y: e.clientY, moved: false, v: C.clone(this.v) };
      return true;
    }
    let k = this.hitPoint(vw, this.mouse);
    let v = this.v;
    if (k == null && e.ctrlKey) {
      // Ctrl+klik: na krzywej — nowy punkt w tym miejscu, obok — wyciągnięcie od zaznaczonego końca.
      v = C.clone(this.v);
      const near = C.nearestOnCurve(v, m);
      let keys: number[] | null = null;
      if (near && Math.sqrt(near.d2) * vw.scale < 10) keys = [C.insertAt(v, near.c, near.i, near.t)];
      else keys = C.extrude(v, this.sel, m);
      if (!keys) return true;
      this.sel = keys;
      this.done(v);
      return true;
    }
    if (k != null) {
      if (e.shiftKey) {
        this.setSel(this.sel.includes(k) ? this.sel.filter((x) => x !== k) : [...this.sel, k]);
        return true;
      }
      if (!this.sel.includes(k)) this.setSel([k]);
      this.drag = { mode: "points", x: e.clientX, y: e.clientY, moved: false, start: m, v0: C.clone(v) };
      return true;
    }
    // Pusto: prostokąt zaznaczenia (Shift dodaje, Ctrl odejmuje); samo kliknięcie odznacza.
    this.drag = { mode: "box", a: this.mouse, b: this.mouse, x: e.clientX, y: e.clientY, moved: false, add: e.shiftKey, subtract: e.ctrlKey };
    return true;
  }

  move(e, vw) {
    if (!this.v) return false;
    this.mouse = vw.pos(e);
    const m = vw.toWorld(...this.mouse);
    this.lastWorld = m;
    if (this.xf) {
      this.xf.snap = vw.snapping ? vw.snapping(e, this.xf.type === "grab" ? "move" : this.xf.type === "rotate" ? "rotate" : "scale") : e.ctrlKey;
      this.xf.v = C.applyXf(this.xf.v0, this.xf, m);
      this.emit();
      this.redraw();
      return true;
    }
    const d = this.drag;
    if (!d) return false;
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) > 3) d.moved = true;
    if (!d.moved) return true;
    if (d.mode === "box") d.b = this.mouse;
    else if (d.mode === "points") {
      d.v = C.applyXf(d.v0, { type: "grab", keys: this.sel, start: d.start, snap: vw.snapping ? vw.snapping(e, "move") : e.ctrlKey, ...this.snapInfo(vw) }, m);
    } else if (d.mode === "handle") {
      d.v = C.clone(this.v);
      C.dragHandle(d.v, d.k, d.side, m, e.altKey);
    }
    this.redraw();
    return true;
  }

  up(e, vw) {
    const d = this.drag;
    if (!d) return false;
    this.drag = null;
    if (d.mode === "box") {
      if (!d.moved) {
        if (!d.add && !d.subtract) this.setSel([]);
        return true;
      }
      const [x0, x1] = [Math.min(d.a[0], d.b[0]), Math.max(d.a[0], d.b[0])];
      const [y0, y1] = [Math.min(d.a[1], d.b[1]), Math.max(d.a[1], d.b[1])];
      const inBox = C.allKeys(this.v).filter((k) => {
        const [x, y] = vw.toScreen(C.pointOf(this.v, k));
        return x >= x0 && x <= x1 && y >= y0 && y <= y1;
      });
      const s = new Set(d.add || d.subtract ? this.sel : []);
      inBox.forEach((k) => (d.subtract ? s.delete(k) : s.add(k)));
      this.setSel([...s]);
      return true;
    }
    if (d.moved && d.v) this.done(d.v);
    else this.redraw();
    return true;
  }

  /// Punkty do przyciągania (Ctrl): wszystkie niezaznaczone; tolerancja 8 px w mm.
  snapInfo(vw) {
    const s = new Set(this.sel);
    const own = this.mode === "edit" ? C.allKeys(this.v).filter((k) => !s.has(k)).map((k) => C.pointOf(this.v, k)) : [];
    return { snapPts: own, snapTol: 8 / vw.scale, rotInc: vw.rotInc, snapMove: vw.snapMove ? (d, src, axis) => vw.snapMove(d, src, own, axis) : null };
  }

  // ------------------------------------------------------------ transformacje (G / R / S / Alt+S)

  /// Object Mode: cały kształt; Edit Mode: zaznaczone punkty. false = nie ma czego.
  start(type: string, vw, revert: Vector | null = null) {
    if (!this.v || this.drag) return false;
    const keys = this.mode === "edit" ? [...this.sel] : C.allKeys(this.v);
    if (!keys.length) return false;
    if (type === "width" && !this.v.widths?.length) return false;
    const pts = keys.map((k) => C.pointOf(this.v, k));
    const pivot = keys.length === 1 ? pts[0] : pts.reduce((a, p) => [a[0] + p[0] / pts.length, a[1] + p[1] / pts.length], [0, 0]);
    const start = vw.toWorld(...this.mouse);
    this.lastWorld = start;
    // revert: stan do przywrócenia przy anulowaniu (np. po E — bez nowego punktu).
    this.xf = { type, keys, pivot, start, axis: null, num: "", snap: false, v0: C.clone(this.v), v: this.v, revert: revert ?? this.v, ...this.snapInfo(vw) };
    this.xf.v = C.applyXf(this.xf.v0, this.xf, start);
    this.emit();
    this.redraw();
    return true;
  }

  /// Klawisze w trakcie transformacji: cyfry, kropka, minus, Backspace, X/Y, Enter. true = obsłużony.
  key(e) {
    const xf = this.xf;
    if (!xf) return false;
    const k = e.key === "," ? "." : e.key; // przecinek dziesiętny z polskiej klawiatury
    if (k === "Enter") this.confirm();
    else if (k === "x" || k === "X" || k === "y" || k === "Y") {
      const a = k.toLowerCase();
      xf.axis = xf.axis === a ? null : a;
    } else if (/^[0-9.]$/.test(k)) xf.num += k;
    else if (k === "-") xf.num = xf.num.startsWith("-") ? xf.num.slice(1) : "-" + xf.num;
    else if (k === "Backspace") xf.num = xf.num.slice(0, -1);
    else return true; // inne klawisze w trakcie transformacji nic nie robią
    if (this.xf) {
      xf.v = C.applyXf(xf.v0, xf, this.lastWorld ?? xf.start);
      this.emit();
      this.redraw();
    }
    return true;
  }

  confirm() {
    const xf = this.xf;
    this.xf = null;
    if (xf && this.mode === "object") C.trackXf(xf.v, xf.v0, xf);
    if (xf) this.done(xf.v);
  }

  cancel() {
    const had = this.xf || this.drag;
    if (this.xf) {
      this.v = this.xf.revert;
      this.sel = this.sel.filter((k) => C.pointOf(this.v, k));
    }
    this.xf = this.drag = null;
    this.emit();
    this.redraw();
    return !!had;
  }

  // ------------------------------------------------------------ operacje (menu PPM, skróty)

  op(fn) {
    if (!this.v || this.mode !== "edit") return false;
    const v = C.clone(this.v);
    const r = fn(v);
    if (r === false) return false;
    if (Array.isArray(r)) this.sel = r;
    this.done(v);
    return true;
  }

  setHandleType(t) {
    return this.sel.length && this.op((v) => C.setHandleType(v, this.sel, t));
  }
  toggleFreeAligned() {
    return this.sel.length && this.op((v) => C.toggleFreeAligned(v, this.sel));
  }
  subdivide() {
    return this.sel.length > 1 && this.op((v) => C.subdivide(v, this.sel));
  }
  remove(dissolve = false) {
    return this.sel.length && this.op((v) => (C.remove(v, this.sel, dissolve) ? [] : false));
  }
  toggleCyclic() {
    return this.op((v) => C.toggleCyclic(v));
  }
  reverse() {
    return this.op((v) => {
      const n = C.curves(v).map((cv) => cv.pts.length);
      C.reverse(v);
      return this.sel.map((k) => C.key(C.kc(k), n[C.kc(k)] - 1 - C.ki(k)));
    });
  }
  /// E: wyciągnij od zaznaczonego końca i od razu przesuwaj (jak w Blenderze).
  extrude(vw) {
    if (!this.v || this.mode !== "edit") return false;
    const old = this.v, oldSel = this.sel;
    const v = C.clone(old);
    const keys = C.extrude(v, this.sel, C.pointOf(v, this.sel[0] ?? -1) ?? [0, 0]);
    if (!keys) return false;
    this.v = v;
    this.sel = keys;
    if (this.start("grab", vw, old)) return true;
    [this.v, this.sel] = [old, oldSel];
    return false;
  }
  setWidth(w) {
    return this.op((v) => {
      for (const k of this.sel) if (C.kc(k) === 0 && v.widths?.length) v.widths[C.ki(k)] = w;
    });
  }
  taper() {
    return this.op((v) => {
      if (!v.widths?.length) return false;
      const m = Math.max(...v.widths);
      v.widths = v.widths.map((w, i) => (i === 0 || i === v.widths.length - 1 ? 0.3 : w || m));
    });
  }
  evenWidth() {
    return this.op((v) => {
      if (!v.widths?.length) return false;
      const m = Math.max(...v.widths);
      v.widths = v.widths.map(() => m);
    });
  }

  // ------------------------------------------------------------ rysowanie

  draw(ctx, vw) {
    const v = this.xf?.v ?? this.drag?.v ?? this.v;
    if (!v) return;
    const edit = this.mode === "edit";
    if (!edit && !this.xf) return;
    const S = vw.toScreen;
    // Kształt.
    ctx.lineJoin = ctx.lineCap = "round";
    if (shapePath(ctx, v, S)) {
      ctx.fillStyle = "#ffa03322";
      ctx.fill("evenodd");
    }
    ctx.strokeStyle = "#0009";
    ctx.lineWidth = 3;
    ctx.stroke();
    ctx.strokeStyle = "#ffa033";
    ctx.lineWidth = 1.3;
    ctx.stroke();
    if (!edit) return;
    const cs = C.curves(v);
    // Szczeble satyny szynowej.
    if (v.rail) {
      ctx.setLineDash([2, 3]);
      ctx.strokeStyle = "#ffffff55";
      ctx.beginPath();
      v.pts.forEach((p, i) => (ctx.moveTo(...S(p)), ctx.lineTo(...S(v.rail.pts[i]))));
      ctx.stroke();
      ctx.setLineDash([]);
    }
    const sel = new Set(this.sel);
    for (const cv of cs) {
      cv.pts.forEach((p, i) => {
        const k = C.key(cv.c, i), on = sel.has(k), [x, y] = S(p);
        if (on) {
          for (const side of [0, 1]) {
            if (!this.showHandle(cv, i, side)) continue;
            const h = cv.handles[i], t = cv.types[i][side];
            const [hx, hy] = S([p[0] + h[side * 2], p[1] + h[side * 2 + 1]]);
            ctx.strokeStyle = HANDLE_COLORS[t];
            ctx.lineWidth = 1.2;
            ctx.beginPath();
            ctx.moveTo(x, y);
            ctx.lineTo(hx, hy);
            ctx.stroke();
            ctx.fillStyle = HANDLE_COLORS[t];
            ctx.beginPath();
            ctx.arc(hx, hy, 3.5, 0, Math.PI * 2);
            ctx.fill();
          }
          if (cv.c === 0 && v.widths?.length) {
            ctx.beginPath();
            ctx.arc(x, y, Math.max(2, (v.widths[i] / 2) * vw.scale), 0, Math.PI * 2);
            ctx.strokeStyle = "#ffa03399";
            ctx.lineWidth = 1;
            ctx.stroke();
          }
        }
        ctx.fillStyle = on ? "#ffa033" : "#111";
        ctx.strokeStyle = on ? "#fff" : "#ddd";
        ctx.lineWidth = 1;
        ctx.fillRect(x - 3.5, y - 3.5, 7, 7);
        ctx.strokeRect(x - 3.5, y - 3.5, 7, 7);
      });
      // Początek linii (kierunek szycia).
      if (!cv.closed && cv.pts.length > 1) {
        const [x, y] = S(cv.pts[0]);
        ctx.strokeStyle = "#7fd17f";
        ctx.beginPath();
        ctx.arc(x, y, 7, 0, Math.PI * 2);
        ctx.stroke();
      }
    }
    // Prostokąt zaznaczenia.
    const d = this.drag;
    if (d?.mode === "box" && d.moved) dashRect(ctx, d.a[0], d.a[1], d.b[0] - d.a[0], d.b[1] - d.a[1]);
    // Linia od środka obrotu/skali do kursora, oś.
    const xf = this.xf;
    if (xf) {
      const [px, py] = S(xf.pivot);
      ctx.beginPath();
      if (xf.axis === "x") (ctx.moveTo(0, py), ctx.lineTo(vw.w, py));
      else if (xf.axis === "y") (ctx.moveTo(px, 0), ctx.lineTo(px, vw.h));
      else if (xf.type !== "grab") (ctx.moveTo(px, py), ctx.lineTo(...this.mouse));
      ctx.lineWidth = 2.5;
      ctx.strokeStyle = "#0008";
      ctx.stroke();
      ctx.setLineDash([4, 4]);
      ctx.lineWidth = 1.2;
      ctx.strokeStyle = xf.axis === "x" ? "#ff6b6b" : xf.axis === "y" ? "#8fdc6b" : "#fff";
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }
}

/// Przerywana ramka widoczna na każdym tle: ciemna pod jasną.
export function dashRect(ctx, x, y, w, h) {
  ctx.lineWidth = 1.5;
  ctx.setLineDash([]);
  ctx.strokeStyle = "#000a";
  ctx.strokeRect(x, y, w, h);
  ctx.setLineDash([4, 3]);
  ctx.strokeStyle = "#fff";
  ctx.strokeRect(x, y, w, h);
  ctx.setLineDash([]);
}

// Kolory uchwytów jak w Blenderze: auto żółty, wektor zielony, wyrównany różowy, wolny czarno-czerwony.
export const HANDLE_COLORS = ["#e8c33a", "#5fbf5f", "#e07ad0", "#e05555"];

/// Kształt jako ścieżka: satyna po osi → obrys z szerokością, obszar / szyny → obrys, linia → linia.
/// true = zamknięty (do wypełnienia).
export function shapePath(ctx, v, S) {
  if (v.rail || v.closed) {
    ctx.beginPath();
    for (const p of C.outline(v)) ctx.lineTo(...S(p));
    ctx.closePath();
    for (const r of C.subRings(v)) {
      r.forEach((p, i) => (i ? ctx.lineTo(...S(p)) : ctx.moveTo(...S(p))));
      ctx.closePath();
    }
    return true;
  }
  const d = C.dense(v);
  if (d.w.some((x) => x > 0)) {
    const L: Pt[] = [], R: Pt[] = [], n = d.pts.length;
    for (let i = 0; i < n; i++) {
      const a = d.pts[Math.max(0, i - 1)], b = d.pts[Math.min(n - 1, i + 1)];
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const nx = -(b[1] - a[1]) / l, ny = (b[0] - a[0]) / l, h = Math.max(0.15, d.w[i] / 2);
      L.push(S([d.pts[i][0] + nx * h, d.pts[i][1] + ny * h]));
      R.push(S([d.pts[i][0] - nx * h, d.pts[i][1] - ny * h]));
    }
    ctx.beginPath();
    for (const p of [...L, ...R.reverse()]) ctx.lineTo(...p);
    ctx.closePath();
    return true;
  }
  ctx.beginPath();
  for (const p of d.pts) ctx.lineTo(...S(p));
  return false;
}
