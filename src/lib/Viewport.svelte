<script lang="ts">
  import { untrack } from "svelte";
  import { t, tb } from "./i18n.ts";
  // Płótno w milimetrach: tamborek z materiałem, ściegi rysowane wektorowo (ostre przy każdym zoomie).
  // Nawigacja jak w Blenderze: kółko = zoom, środkowy = przesuwanie, Ctrl+środkowy = zoom przeciąganiem.
  // Haft i oryginał mają osobny zoom/przesunięcie (oryginał w pikselach podglądu).
  import Icon from "./Icon.svelte";
  import { paintRealistic } from "./realistic.ts";
  import { CurveEditor, shapePath } from "./editor.ts";
  import * as C from "./curves.ts";
  import { DRAW } from "./constants.ts";
  import { SNAP_DEFAULT, geometry, snapPoint, snapMove, nearest, type SnapCfg, type Geo, type Hit } from "./snap.ts";
  import { dashRect } from "./editor.ts";
  import type { EditorState } from "./editor.ts";
  import type { Output, Hoop, Pt, Vector, EditObj, UiSettings, RefInfo } from "./types.ts";
  type RefView = RefInfo & { img: HTMLImageElement };
  type Frac = [number, number]; // punkt jako ułamek szerokości / wysokości oryginału

  let {
    out, // wynik z backendu (blocks, flat, objects…)
    view, // "stitches" | "real" | "colors" | "original"
    hoop, // { name, w, h }
    fabric, // "#rrggbb"
    sourceImage, // data URL oryginału
    selected,
    oneToOne, // px CSS na mm przy skali 1:1
    onpick, // (xmm, ymm)
    onsample, // (fx, fy) – ułamki oryginału
    tool = "pick", // "pick" | "pipette" | "wand" | "lasso"
    selImage, // data URL nakładki zaznaczenia
    onwand, // (fx, fy, mode)
    onlasso, // ([[fx, fy]…], mode)
    brush = 0.03, // promień gumki jako ułamek szerokości oryginału
    onbrush, // ([[fx, fy]…]) – pociągnięcie gumką
    drawWidth = 3, // szerokość satyny przy rysowaniu, mm
    ondraw, // (kind, [[xmm, ymm]…]) – zakończony rysunek
    editObj = null, // { index, vector } – zaznaczony obiekt wektorowy
    editMode = false, // Edit Mode (punkty) zamiast Object Mode
    onvector, // (index, vector) – zmieniony kształt
    onedit, // (stan edytora) – dla paska narzędzi
    oncontext, // (x, y) – PPM w Edit Mode (menu)
    shape = "pen", // wypełnienie: "pen" | "rect" | "ellipse"
    ontext, // (xmm, ymm) – klik narzędziem Tekst
    density = null, // { cells: [[x, y, poziom 1|2]…] } – mapa za gęstych miejsc (mm)
    onmove, // (index, dx, dy) – obiekt przeciągnięty lewym przyciskiem (Object Mode)
    onmoveimage, // (dx, dy) – przeciągnięty obraz (obiekty Oryginału razem)
    blank = false, // pusty projekt (bez obrazu)
    nav = {}, // { zoomToMouse, invertWheel, lmbPan }
    onhover, // () – kursor wszedł nad ten widok
    toolbarW = 0, // szerokość pływającego paska narzędzi (napisy w rogu zaczynają się za nim)
    onhint, // (tekst) – podpowiedź narzędzia do paska stanu
    refs = [], // obrazy-podkłady: { id, x, y (środek mm), w, h, rot (° przeciwnie do wskazówek), opacity, locked, img }
    ongroup, // G / R / S kilku obiektów (i podkładu): przekształcenie p' = pivot + M·(p − pivot) + d, rot = obrót (°)
    onboxselect, // (indeksy, podkład) — zaznaczenie ramką (Shift + przeciągnięcie)
    sim = null, // symulator: liczba uszytych już wkłuć (null = cały wzór)
    refSel = [], // zaznaczone podkłady (id)
    snap = SNAP_DEFAULT, // przyciąganie (lib/snap.ts); Ctrl odwraca włączenie na czas ruchu
    selExtra = [], // pozostałe zaznaczone obiekty (Shift+klik); `selected` = aktywny
    shapeOpts = { sides: 6, points: 5, inner: 45 }, // bryły: boki wielokąta, ramiona gwiazdy, wcięcie (%)
    onrefscale, // (id, cx, cy, w) – podkład przeskalowany za róg
    baste = 0, // odstęp fastrygi od wzoru (mm), 0 = bez
    wire = false, // obrysy i punkty wszystkich obiektów
    pull = 0.3, // kompensacja ściągania (mm): tyle materiał ściągnie, widok realistyczny pokazuje kształt po uszyciu
  }: {
    baste?: number; out: Output | null; view: string; hoop: Hoop; fabric: string; sourceImage?: string | null; selected?: number | null;
    oneToOne: number; onpick?: (x: number, y: number, add?: boolean) => void; onsample?: (fx: number, fy: number) => void;
    tool?: string; selImage?: string | null; onwand?: (fx: number, fy: number, mode: string) => void;
    onlasso?: (pts: Frac[], mode: string) => void; brush?: number; onbrush?: (pts: Frac[]) => void; drawWidth?: number;
    ondraw?: (kind: string, v: { pts: Pt[]; handles: number[][]; types: number[][]; rail?: unknown }) => void;
    editObj?: EditObj | null; editMode?: boolean; onvector?: (index: number, v: Vector) => void;
    onedit?: (st: EditorState) => void; oncontext?: (x: number, y: number) => void; shape?: string;
    ontext?: (x: number, y: number) => void; density?: { cells: [number, number, number][] } | null;
    onmove?: (index: number, dx: number, dy: number) => void; onmoveimage?: (dx: number, dy: number) => void;
    blank?: boolean; nav?: Partial<UiSettings>; onhover?: () => void; toolbarW?: number; onhint?: (h: string) => void;
    sim?: number | null; refs?: RefView[];
    ongroup?: (g: { idx: number[]; refs: number[]; pivot: Pt; M: number[]; d: Pt; rot: number }) => void; onboxselect?: (idx: number[], refs: number[], add: boolean) => void;
    refSel?: number[]; onrefscale?: (id: number, cx: number, cy: number, w: number) => void;
    wire?: boolean; pull?: number; snap?: SnapCfg; selExtra?: number[]; shapeOpts?: { sides: number; points: number; inner: number };
  } = $props();

  let canvas: HTMLCanvasElement;
  let wrap: HTMLElement;
  let w = $state(800);
  let h = $state(600);
  // Widok: zoom (px na jednostkę; null = dopasuj) i przesunięcie, osobno dla haftu i oryginału.
  let navs = $state<Record<"hoop" | "orig", { zoom: number | null; pan: { x: number; y: number } }>>({ hoop: { zoom: null, pan: { x: 0, y: 0 } }, orig: { zoom: null, pan: { x: 0, y: 0 } } });
  const isOrig = $derived(view === "original");
  const cur = $derived(navs[isOrig ? "orig" : "hoop"]);
  let paths: { p: Path2D; parts: { obj: number; p: Path2D }[]; base: string; light: string }[] = [];
  let flatPaths: { obj: number; p: Path2D; fill: string; rule: CanvasFillRule }[] = [];
  let srcImg = $state<HTMLImageElement | null>(null);
  let selImg = $state<HTMLImageElement | null>(null);
  let lasso: Frac[] | null = null; // punkty lasso w trakcie rysowania (ułamki)
  let stroke: Frac[] | null = null; // pociągnięcie gumką w trakcie (ułamki)
  let hoverPt: Pt | null = null; // kursor nad oryginałem (px ekranu) — podgląd pędzla
  let checker: CanvasPattern | null = null;
  let draft: any = null; // rysowany obiekt: { pts (mm), handles, types }
  let penDrag: any = null; // przeciąganie uchwytu ostatniego punktu przy rysowaniu
  let hoverMm: Pt | null = null; // kursor nad haftem (mm) — podgląd następnego odcinka
  let lastClick = { t: 0, x: 0, y: 0 };
  let grabbing: any = null; // { bbox, start: [mm], at: [mm], done } — przesuwanie obiektu (G)
  let prim: any = null; // prostokąt / elipsa w trakcie przeciągania: { a, b (mm), v }
  let refScale: { id: number; anchor: Pt; corner: Pt; f: number } | null = null; // skalowanie podkładu za róg (f = skala)
  let gxf: any = null; // przekształcenie grupy: { type, pivot, start, cur, axis, idx, ref, src, M, d, rot, drag }
  let boxSel: { a: Pt; b: Pt; add?: boolean } | null = null; // zaznaczanie ramką (ekran)
  let moveDrag: any = null; // przeciąganie obiektu lewym: { index, x, y, start (mm), moved, ed }
  // Pióro (jak w Illustratorze): klik = ostry róg, przeciągnięcie = łuk, klik w pierwszy punkt zamyka (wypełnienie), Enter = linia.
  const pen = $derived(tool === "pen");
  const closeHit = () => {
    if (!draft || draft.pts.length < 3) return false;
    const [x, y] = toScreen(draft.pts[0]);
    return Math.hypot(mouse[0] - x, mouse[1] - y) <= 8;
  };
  const isDraw = $derived(!isOrig && DRAW.includes(tool));
  // Pióro na istniejącym kształcie (zaznaczonym albo pod kursorem): na odcinku = dodaj punkt, na punkcie = usuń,
  // na końcu otwartej linii = kontynuuj ją.
  type PenHit = { kind: "add" | "del" | "cont"; i: number; c: number; k: number; t: number; at: Pt };
  let penHover = $state<PenHit | null>(null);
  function penTarget(): PenHit | null {
    if (!pen || draft || !out) return null;
    const m = toWorld(...mouse);
    const hit = hitObject(m);
    for (const i of [...new Set([selected, hit])]) {
      const o = i != null ? out.objects[i] : null;
      if (!o?.vector || o.locked || o.layer === 0 || o.vector.text) continue;
      const v = o.vector;
      for (const cv of C.curves(v)) {
        for (let k = 0; k < cv.pts.length; k++) {
          const [x, y] = toScreen(cv.pts[k]);
          if (Math.hypot(mouse[0] - x, mouse[1] - y) > 8) continue;
          const end = !v.rail && cv.c === 0 && !cv.closed && (k === 0 || k === cv.pts.length - 1);
          return { kind: end ? "cont" : "del", i: i!, c: cv.c, k, t: 0, at: cv.pts[k] };
        }
      }
      const near = C.nearestOnCurve(v, m);
      if (near && Math.sqrt(near.d2) * scale <= 8) return { kind: "add", i: i!, c: near.c, k: near.i, t: near.t, at: m };
    }
    return null;
  }
  /// Klik piórem na kształcie. true = obsłużone.
  function penEdit(h: PenHit) {
    const v = C.clone(out!.objects[h.i].vector);
    if (h.kind === "add") C.insertAt(v, h.c, h.k, h.t);
    else if (h.kind === "del") {
      if (!C.remove(v, [C.key(h.c, h.k)], true)) return true;
    } else {
      // Kontynuacja: rysujemy dalej od klikniętego końca (początek = odwrócona linia).
      if (h.k === 0) C.reverse(v);
      draft = { pts: v.pts, handles: v.handles, types: v.types, cont: { index: h.i, v } };
      penHover = null;
      draw();
      return true;
    }
    penHover = null;
    onvector?.(h.i, v);
    return true;
  }
  // Edycja krzywej (Object / Edit Mode) — logika w editor.js, tu tylko podpięcie do płótna.
  let edInfo = $state<string | null>(null);
  const ed = new CurveEditor({
    commit: (v) => (holdNow(), onvector?.(ed.index!, v)),
    redraw: () => draw(),
    notify: (st) => {
      edInfo = st.info;
      onedit?.(st);
    },
  });
  const edOn = $derived(!isOrig && tool === "pick" && !!editObj);
  $effect(() => {
    ed.attach(edOn ? editObj!.index : null, edOn ? editObj!.vector : null, editMode ? "edit" : "object");
    draw();
  });
  let mouse: Pt = [0, 0]; // ostatnia pozycja kursora (px)
  let inside = false; // kursor nad płótnem
  let noCtx = false; // PPM użyty do anulowania / zakończenia — bez menu
  const vw = () => ({ pos, toWorld, toScreen, scale, w, h, snapping, rotInc: snap.rot,
    // Edytowany obiekt nigdy nie jest celem (jego stare punkty i obrys przyciągałyby przesuwane punkty do starego miejsca);
    // w Edit Mode celami są za to jego niezaznaczone punkty (extra).
    snapMove: (d: Pt, src: Pt[], extra: Pt[], axis: "x" | "y" | null = null) => snapDelta(d, src, [ed.index!].filter((x) => x != null), extra, axis),
    clearSnap: () => (snapHit = null) });

  const fitZoom = $derived(isOrig
    ? (srcImg ? Math.min((w - 40) / srcImg.width, (h - 40) / srcImg.height) : 1)
    : Math.min((w - 40) / hoop.w, (h - 40) / hoop.h));
  const scale = $derived(cur.zoom ?? fitZoom);
  const center = $derived({ x: w / 2 + cur.pan.x, y: h / 2 + cur.pan.y });
  // Środek tamborka = (0, 0) w mm — widok nie skacze, gdy zmienia się zawartość wzoru.
  const dc = { x: 0, y: 0 };
  // Punkt świata pokazywany na środku (mm albo piksele oryginału).
  const wc = $derived(isOrig ? (srcImg ? { x: srcImg.width / 2, y: srcImg.height / 2 } : { x: 0, y: 0 }) : dc);

  // Ściegi → Path2D (w mm), przeliczane tylko przy nowych danych.
  $effect(() => {
    paths = (out?.blocks ?? []).map((b) => {
      // p = cały blok (symulator), parts = ciągi pogrupowane po obiekcie (krycie obiektu).
      const p = new Path2D();
      const byObj = new Map<number, Path2D>();
      b.runs.forEach((r, ri) => {
        const o = b.objs?.[ri] ?? -1;
        if (!byObj.has(o)) byObj.set(o, new Path2D());
        for (const q of [p, byObj.get(o)!]) {
          q.moveTo(r[0], r[1]);
          for (let i = 2; i < r.length; i += 2) q.lineTo(r[i], r[i + 1]);
        }
      });
      const [R, G, B] = b.rgb;
      return {
        p,
        parts: [...byObj].map(([obj, p]) => ({ obj, p })),
        base: `rgb(${R * 0.72 | 0},${G * 0.72 | 0},${B * 0.72 | 0})`,
        light: `rgb(${Math.min(255, R + 45)},${Math.min(255, G + 45)},${Math.min(255, B + 45)})`,
      };
    });
    draw();
  });

  // Krycie w widoku: obiekt / obraz × jego warstwa (grupa).
  const layerA = (id: number) => out?.layers.find((l) => l.id === id)?.opacity ?? 1;
  const opacityOf = (i: number) => (out?.objects[i]?.opacity ?? 1) * layerA(out?.objects[i]?.layer ?? 0);
  type Aff = [number, number, number, number, number, number];
  /// Obiekty w trakcie G / R / S (grupa, cały obiekt, pole panelu N) i ich przekształcenie (ctx.transform).
  function movingNow(): { idx: number[]; m: Aff } | null {
    if (gxf) {
      const [m0, m1, m2, m3] = gxf.M, [px, py] = gxf.pivot;
      return { idx: gxf.idx, m: [m0, m2, m1, m3, px - m0 * px - m1 * py + gxf.d[0], py - m2 * px - m3 * py + gxf.d[1]] };
    }
    const m = panelPrev?.m ?? (edOn && ed.xf && !editMode ? affineOf(ed.xf.v0.pts, ed.xf.v.pts) : null);
    const i = panelPrev?.index ?? ed.index;
    return m && i != null ? { idx: [i], m } : hold;
  }
  // Ostatnie przekształcenie po zatwierdzeniu: trzyma podgląd do przyjścia nowych ściegów (bez mignięcia starych).
  let lastMv: { idx: number[]; m: Aff } | null = null;
  let hold: { idx: number[]; m: Aff } | null = null;
  function holdNow() {
    const h = (hold = lastMv);
    // Gdy wynik nie przyjdzie (błąd), po 5 s wracamy do zwykłego widoku.
    if (h) setTimeout(() => hold === h && ((hold = null), draw()), 5000);
  }
  /// Przy pełnym podglądzie przesuwane obiekty znikają z warstwy statycznej i są rysowane ściegami w nowym miejscu.
  let hidden: number[] = [];
  let hiddenRefs: number[] = [];

  // Widok „Kolory”: kontury obiektów (mm) → Path2D, ostre przy każdym powiększeniu.
  $effect(() => {
    flatPaths = (out?.flat ?? []).map((s) => {
      const p = new Path2D();
      for (const r of s.rings) {
        p.moveTo(r[0][0], r[0][1]);
        for (let i = 1; i < r.length; i++) p.lineTo(r[i][0], r[i][1]);
        p.closePath();
      }
      return { obj: s.obj, p, fill: `rgb(${s.rgb[0]},${s.rgb[1]},${s.rgb[2]})`, rule: s.nonzero ? "nonzero" : "evenodd" };
    });
    baseKey = "";
    draw();
  });

  $effect(() => {
    if (!sourceImage) {
      srcImg = null;
      return;
    }
    const img = new Image();
    img.onload = () => (srcImg = img);
    img.src = sourceImage;
  });

  $effect(() => {
    if (!selImage) {
      selImg = null;
      return;
    }
    const img = new Image();
    img.onload = () => (selImg = img);
    img.src = selImage;
  });

  $effect(() => {
    // Zależności rysowania.
    void [w, h, scale, center, view, fabric, selected, srcImg, selImg, hoop, dc, edOn, editMode, density, sim, refs, refSel, snap, selExtra, wire, pull, baste];
    draw();
  });

  $effect(() => {
    const ro = new ResizeObserver(([e]) => {
      w = e.contentRect.width;
      h = e.contentRect.height;
    });
    ro.observe(wrap);
    return () => ro.disconnect();
  });

  function origRect() {
    if (!srcImg) return null;
    return { x: center.x - wc.x * scale, y: center.y - wc.y * scale, w: srcImg.width * scale, h: srcImg.height * scale };
  }

  // Rysowanie raz na klatkę (ruch myszy przy G/R/S nie rysuje kilka razy między klatkami).
  let raf = 0;
  function draw() {
    if (!raf) raf = requestAnimationFrame(() => {
      raf = 0;
      paint();
    });
  }

  // Statyczna warstwa (tamborek, ściegi / kolory, gęstość) w osobnym płótnie — przerysowana tylko przy zmianie
  // widoku albo danych; przy przesuwaniu obiektu / punktów rysujemy na niej tylko nakładki.
  let baseCanvas: HTMLCanvasElement | null = null;
  let baseKey = "";
  let dataVer = 0;
  // Widok realistyczny przy przesuwaniu / powiększaniu: zwykłe ściegi, realistyczne dopiero po zatrzymaniu (gdy rysowanie jest wolne).
  let navKey = "", navAt = 0, realSlow = false, realQuick = false;
  let realTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void [out, density];
    dataVer++;
  });

  /// Przekształcenie afiniczne punktów `a` → `b` (z trzech niewspółliniowych punktów) dla ctx.transform.
  function affineOf(a: Pt[], b: Pt[]): [number, number, number, number, number, number] | null {
    if (a.length < 2 || a.length !== b.length) return null;
    let i = 1;
    for (let k = 1; k < a.length; k++) if (Math.hypot(a[k][0] - a[0][0], a[k][1] - a[0][1]) > Math.hypot(a[i][0] - a[0][0], a[i][1] - a[0][1])) i = k;
    const cr = (k: number) => (a[i][0] - a[0][0]) * (a[k][1] - a[0][1]) - (a[i][1] - a[0][1]) * (a[k][0] - a[0][0]);
    let j = -1;
    for (let k = 1; k < a.length; k++) if (k !== i && (j < 0 || Math.abs(cr(k)) > Math.abs(cr(j)))) j = k;
    const [s1, s2] = [[a[i][0] - a[0][0], a[i][1] - a[0][1]], j >= 0 ? [a[j][0] - a[0][0], a[j][1] - a[0][1]] : [0, 0]];
    const [d1, d2] = [[b[i][0] - b[0][0], b[i][1] - b[0][1]], j >= 0 ? [b[j][0] - b[0][0], b[j][1] - b[0][1]] : [0, 0]];
    let det = s1[0] * s2[1] - s2[0] * s1[1];
    let A: number, B: number, C: number, D: number;
    if (Math.abs(det) > 1e-6) {
      // M·[s1 s2] = [d1 d2]
      A = (d1[0] * s2[1] - d2[0] * s1[1]) / det; C = (d2[0] * s1[0] - d1[0] * s2[0]) / det;
      B = (d1[1] * s2[1] - d2[1] * s1[1]) / det; D = (d2[1] * s1[0] - d1[1] * s2[0]) / det;
    } else {
      // Linia prosta: obrót + skala jednorodna z jednego odcinka.
      det = s1[0] ** 2 + s1[1] ** 2;
      if (det < 1e-9) return null;
      const c = (s1[0] * d1[0] + s1[1] * d1[1]) / det, s = (s1[0] * d1[1] - s1[1] * d1[0]) / det;
      [A, B, C, D] = [c, s, -s, c];
    }
    return [A, B, C, D, b[0][0] - (A * a[0][0] + C * a[0][1]), b[0][1] - (B * a[0][0] + D * a[0][1])];
  }

  let weave: HTMLCanvasElement | null = null;
  /// Splot płócienny 16 × 16 px (2 nitki w każdą stronę), półprzezroczysty — kolor materiału spod spodu.
  function weaveTile() {
    if (weave) return weave;
    weave = document.createElement("canvas");
    weave.width = weave.height = 16;
    const c = weave.getContext("2d")!;
    for (let i = 0; i < 2; i++) for (let j = 0; j < 2; j++) {
      const over = (i + j) % 2 === 0;
      const g = over ? c.createLinearGradient(j * 8, 0, j * 8 + 8, 0) : c.createLinearGradient(0, i * 8, 0, i * 8 + 8);
      g.addColorStop(0, "#0000002a");
      g.addColorStop(0.5, "#ffffff22");
      g.addColorStop(1, "#0000002a");
      c.fillStyle = g;
      c.fillRect(j * 8, i * 8, 8, 8);
    }
    return weave;
  }

  function paintBase(ctx: CanvasRenderingContext2D, dpr: number, tx: number, ty: number, hx: number, hy: number, hw: number, hh: number) {
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    const toMm = () => ctx.setTransform(dpr * scale, 0, 0, dpr * scale, dpr * tx, dpr * ty);
    const toPx = () => ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.save();
    ctx.shadowColor = "#0008";
    ctx.shadowBlur = 24;
    ctx.fillStyle = fabric;
    ctx.beginPath();
    ctx.roundRect(hx, hy, hw, hh, 10 * scale);
    ctx.fill();
    ctx.restore();
    if (view === "real" && scale > 6) {
      // Splot materiału: kafelek 1 × 1 mm.
      const pat = ctx.createPattern(weaveTile(), "repeat")!;
      pat.setTransform(new DOMMatrix().translate(tx, ty).scale(scale / 16));
      ctx.fillStyle = pat;
      ctx.fill();
    }
    ctx.save();
    ctx.clip();
    const light = parseInt(fabric.slice(1, 3), 16) + parseInt(fabric.slice(3, 5), 16) + parseInt(fabric.slice(5, 7), 16) > 380;
    ctx.strokeStyle = light ? "#0000001c" : "#ffffff1c";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let x = 0; x <= hoop.w / 2; x += 10) {
      for (const s of [-x, x]) {
        const px = Math.round(center.x + s * scale) + 0.5;
        ctx.moveTo(px, hy);
        ctx.lineTo(px, hy + hh);
      }
    }
    for (let y = 0; y <= hoop.h / 2; y += 10) {
      for (const s of [-y, y]) {
        const py = Math.round(center.y + s * scale) + 0.5;
        ctx.moveTo(hx, py);
        ctx.lineTo(hx + hw, py);
      }
    }
    ctx.stroke();
    ctx.strokeStyle = light ? "#00000040" : "#ffffff40";
    ctx.beginPath();
    ctx.moveTo(center.x, hy);
    ctx.lineTo(center.x, hy + hh);
    ctx.moveTo(hx, center.y);
    ctx.lineTo(hx + hw, center.y);
    ctx.stroke();

    const refsAt = (top: boolean) => {
      for (const r of refs) if (!!r.top === top && !hiddenRefs.includes(r.id)) {
        toMm();
        ctx.globalAlpha = r.opacity * layerA(r.layer);
        ctx.imageSmoothingEnabled = true;
        drawRef(ctx, r);
        ctx.globalAlpha = 1;
      }
    };
    refsAt(false);
    if (view === "colors") {
      toMm();
      for (const f of flatPaths) {
        if (hidden.includes(f.obj)) continue;
        ctx.globalAlpha = opacityOf(f.obj);
        ctx.fillStyle = f.fill;
        ctx.fill(f.p, f.rule);
      }
      ctx.globalAlpha = 1;
    } else {
      toMm();
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      const stroke = (p: { base: string; light: string }, path: Path2D) => {
        ctx.strokeStyle = p.base;
        ctx.lineWidth = 0.4;
        ctx.stroke(path);
        ctx.strokeStyle = p.light;
        ctx.lineWidth = 0.16;
        ctx.stroke(path);
      };
      // Realistycznie: połowa kompensacji, bo gęsty podkład trzyma materiał i pełnego ściągnięcia zwykle nie widać. Bez WebGL2 — zwykłe ściegi.
      const real = () => {
        if (view !== "real" || realQuick || !out) return false;
        const t0 = performance.now();
        const ok = paintRealistic(ctx, out.blocks, dpr * scale, dpr * tx, dpr * ty, { hidden, alpha: opacityOf, pull: pull / 2, sim });
        realSlow = performance.now() - t0 > 30;
        return ok;
      };
      if (sim == null) {
        if (!real())
        for (const p of paths) for (const s of p.parts) {
          if (hidden.includes(s.obj)) continue;
          ctx.globalAlpha = opacityOf(s.obj);
          stroke(p, s.p);
        }
        ctx.globalAlpha = 1;
      } else {
        // Symulator: cały wzór blado, uszyta część normalnie, igła na ostatnim wkłuciu.
        ctx.globalAlpha = 0.12;
        for (const p of paths) stroke(p, p.p);
        ctx.globalAlpha = 1;
        const drawn = real();
        toMm();
        let left = sim;
        let needle = null as [number, number] | null;
        (out?.blocks ?? []).forEach((b, i) => {
          if (left <= 0) return;
          const part = new Path2D();
          for (const r of b.runs) {
            if (left <= 0) break;
            const n = Math.min(r.length / 2, left);
            part.moveTo(r[0], r[1]);
            for (let k = 1; k < n; k++) part.lineTo(r[2 * k], r[2 * k + 1]);
            needle = [r[2 * n - 2], r[2 * n - 1]];
            left -= n;
          }
          if (!drawn) stroke(paths[i], part);
        });
        if (needle) {
          const [nx, ny] = needle;
          const s = 6 / scale;
          ctx.strokeStyle = "#ff3b3b";
          ctx.lineWidth = 1.5 / scale;
          ctx.beginPath();
          ctx.moveTo(nx - s, ny); ctx.lineTo(nx + s, ny);
          ctx.moveTo(nx, ny - s); ctx.lineTo(nx, ny + s);
          ctx.stroke();
        }
      }
    }
    refsAt(true);
    // Za gęsto: komórki 1 mm (pomarańczowe — dużo, czerwone — za dużo).
    if (density?.cells.length) {
      toMm();
      for (const [x, y, lvl] of density.cells) {
        ctx.fillStyle = lvl > 1 ? "#ff2a2ab0" : "#ff9a2a80";
        ctx.fillRect(x, y, 1, 1);
      }
    }
    ctx.restore();
    toPx();
    ctx.strokeStyle = "#8c8c8c";
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.roundRect(hx - 1.5, hy - 1.5, hw + 3, hh + 3, 10 * scale + 1.5);
    ctx.stroke();
  }

  function paint() {
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    const cw = Math.round(w * dpr), ch = Math.round(h * dpr);
    if (canvas.width !== cw || canvas.height !== ch) {
      canvas.width = cw;
      canvas.height = ch;
    }
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const g = ctx.createLinearGradient(0, 0, 0, h);
    g.addColorStop(0, "#414141");
    g.addColorStop(1, "#383838");
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);

    if (view === "original") {
      const r = origRect();
      if (!r) return;
      // Szachownica pod przezroczystością (wymazane tło).
      if (!checker) {
        const c = document.createElement("canvas");
        c.width = c.height = 16;
        const cc = c.getContext("2d")!;
        cc.fillStyle = "#555";
        cc.fillRect(0, 0, 16, 16);
        cc.fillStyle = "#777";
        cc.fillRect(0, 0, 8, 8);
        cc.fillRect(8, 8, 8, 8);
        checker = ctx.createPattern(c, "repeat");
      }
      ctx.fillStyle = checker!;
      ctx.fillRect(r.x, r.y, r.w, r.h);
      ctx.imageSmoothingEnabled = scale < 2;
      ctx.drawImage(srcImg!, r.x, r.y, r.w, r.h);
      if (selImg) ctx.drawImage(selImg, r.x, r.y, r.w, r.h);
      if (lasso) {
        ctx.beginPath();
        for (const [fx, fy] of lasso) ctx.lineTo(r.x + fx * r.w, r.y + fy * r.h);
        ctx.closePath();
        ctx.fillStyle = "#ffa03322";
        ctx.fill();
        ctx.strokeStyle = "#ffa033";
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }
      const br = brush * r.w;
      if (stroke) {
        ctx.beginPath();
        for (const [fx, fy] of stroke) ctx.lineTo(r.x + fx * r.w, r.y + fy * r.h);
        ctx.lineCap = ctx.lineJoin = "round";
        ctx.lineWidth = br * 2;
        ctx.strokeStyle = "#ff505066";
        ctx.stroke();
      }
      if (tool === "eraser" && hoverPt) {
        ctx.beginPath();
        ctx.arc(hoverPt[0], hoverPt[1], Math.max(1, br), 0, Math.PI * 2);
        ctx.lineWidth = 1;
        ctx.strokeStyle = "#fff";
        ctx.stroke();
      }
      return;
    }

    // Układ wzoru: mm → px.
    const tx = center.x - dc.x * scale;
    const ty = center.y - dc.y * scale;
    const toMm = () => ctx.setTransform(dpr * scale, 0, 0, dpr * scale, dpr * tx, dpr * ty);
    const toPx = () => ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    // Tamborek: materiał, siatka 10 mm, obrys.
    const hx = center.x - (hoop.w / 2) * scale, hy = center.y - (hoop.h / 2) * scale;
    const hw = hoop.w * scale, hh = hoop.h * scale;
    const mv = movingNow();
    lastMv = mv === hold ? null : mv;
    const live = !!mv && !nav.liveLight && sim == null;
    hidden = live ? mv!.idx : [];
    hiddenRefs = live && gxf ? gxf.refs : [];
    const nk = [scale, center.x, center.y, cw, ch].join();
    if (nk !== navKey) {
      navKey = nk;
      navAt = performance.now();
    }
    realQuick = view === "real" && realSlow && performance.now() - navAt < 220;
    if (realQuick) {
      clearTimeout(realTimer);
      realTimer = setTimeout(draw, 240);
    }
    const key = [realQuick, sim, hidden.join(":"), hiddenRefs.join(":"), cw, ch, dpr, scale, center.x, center.y, view, pull, fabric, hoop.w, hoop.h, dataVer, !!srcImg, refs.map((r) => `${r.id},${r.x},${r.y},${r.w},${r.rot},${r.opacity},${r.top}`).join("|")].join();
    if (key !== baseKey || !baseCanvas) {
      baseKey = key;
      baseCanvas ??= document.createElement("canvas");
      baseCanvas.width = cw;
      baseCanvas.height = ch;
      paintBase(baseCanvas.getContext("2d")!, dpr, tx, ty, hx, hy, hw, hh);
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(baseCanvas, 0, 0);
    toPx();

    // Siatka przyciągania: kropki co krok (rzadsze przy małym zoomie), tylko w tamborku.
    if (snap.on && snap.targets.includes("grid") && !isOrig) {
      let st = snap.grid;
      while (st * scale < 10) st *= st === snap.grid ? 5 : 2;
      const x0 = Math.ceil(Math.max(-hoop.w / 2, (-tx) / scale) / st) * st, x1 = Math.min(hoop.w / 2, (w - tx) / scale);
      const y0 = Math.ceil(Math.max(-hoop.h / 2, (-ty) / scale) / st) * st, y1 = Math.min(hoop.h / 2, (h - ty) / scale);
      ctx.fillStyle = "#ffffff30";
      for (let x = x0; x <= x1; x += st) for (let y = y0; y <= y1; y += st) ctx.fillRect(tx + x * scale - 1, ty + y * scale - 1, 2, 2);
    }

    // Zaznaczone obiekty: aktywny jasny, pozostałe (Shift+klik) ciemniejsze; tylko aktywny dostaje podgląd przekształcenia.
    for (const si of [...selExtra, selected]) {
    const o = si != null ? out?.objects?.[si] : null;
    const act = si === selected;
    if (o) {
      // Ramka w osiach obiektu (obrócona razem z nim), odsunięta o 2 px na zewnątrz; w trakcie G / R / S / pola N — w nowym położeniu.
      const box = C.objectBox(o, (out?.flat ?? []).filter((f) => f.obj === si).flatMap((f) => f.rings));
      const pm = !act ? null : panelPrev?.m ?? (edOn && ed.xf && !editMode ? affineOf(ed.xf.v0.pts, ed.xf.v.pts) : null);
      if (box) {
        const at = ([x, y]: number[]) => (pm ? [pm[0] * x + pm[2] * y + pm[4], pm[1] * x + pm[3] * y + pm[5]] : [x, y]);
        const cs = box.corners.map(at).map(([x, y]) => [tx + x * scale, ty + y * scale]);
        const mx = cs.reduce((a, p) => a + p[0] / 4, 0), my = cs.reduce((a, p) => a + p[1] / 4, 0);
        const pad = cs.map(([x, y]) => { const d = Math.hypot(x - mx, y - my) || 1; return [x + ((x - mx) / d) * 2.8, y + ((y - my) / d) * 2.8]; });
        const poly = () => { ctx.beginPath(); pad.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y))); ctx.closePath(); ctx.stroke(); };
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = "#0009";
        poly();
        ctx.strokeStyle = act ? "#ffa033" : "#c0611a";
        ctx.setLineDash([5, 3]);
        poly();
        ctx.setLineDash([]);
      }
    }
    }

    // G / R / S całego obiektu albo pole panelu N: podgląd prawdziwego kształtu (litery, wypełnienie) w nowym położeniu.
    // Pełny podgląd: ściegi (albo kolory) w nowym położeniu; lżejszy: sam kształt na starym wzorze.
    if (mv) {
      ctx.save();
      ctx.translate(tx, ty);
      ctx.scale(scale, scale);
      ctx.transform(...mv.m);
      if (gxf) for (const r of refs) if (gxf.refs.includes(r.id)) {
        ctx.globalAlpha = r.opacity * layerA(r.layer);
        drawRef(ctx, r);
      }
      if (live && view !== "colors") {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        for (const p of paths) for (const s of p.parts) if (hidden.includes(s.obj)) {
          ctx.globalAlpha = opacityOf(s.obj);
          ctx.strokeStyle = p.base;
          ctx.lineWidth = 0.4;
          ctx.stroke(s.p);
          ctx.strokeStyle = p.light;
          ctx.lineWidth = 0.16;
          ctx.stroke(s.p);
        }
      } else {
        for (const f of flatPaths) if (mv.idx.includes(f.obj)) {
          ctx.globalAlpha = live ? opacityOf(f.obj) : 0.85;
          ctx.fillStyle = f.fill;
          ctx.fill(f.p, f.rule);
        }
      }
      ctx.restore();
    }

    // Fastryga pierwszą nicią: te same ściegi do 5 mm co w `Design::basted`; ciemna obwódka, żeby biała nić była widoczna.
    if (baste && out?.blocks.length) {
      const [bw, bh] = [out.width_mm + 2 * baste, out.height_mm + 2 * baste];
      const [bx, by] = [tx + (out.origin[0] - baste) * scale, ty + (out.origin[1] - baste) * scale];
      for (const [style, lw] of [["#0007", 0.4 * scale + 1.5], [`rgb(${out.blocks[0].rgb})`, Math.max(1.2, 0.4 * scale)]] as const) {
        ctx.strokeStyle = style;
        ctx.lineWidth = lw;
        for (const [x0, y0, x1, y1, len] of [[0, 0, bw, 0, bw], [bw, 0, bw, bh, bh], [bw, bh, 0, bh, bw], [0, bh, 0, 0, bh]]) {
          const st = (len / Math.ceil(len / 5)) * scale;
          ctx.setLineDash([st * 0.82, st * 0.18]);
          ctx.beginPath();
          ctx.moveTo(bx + x0 * scale, by + y0 * scale);
          ctx.lineTo(bx + x1 * scale, by + y1 * scale);
          ctx.stroke();
        }
      }
      ctx.setLineDash([]);
    }

    // Edycja krzywej zaznaczonego obiektu.
    if (edOn) ed.draw(ctx, vw());

    // Zaznaczone podkłady: ramka (uchwyty skali, gdy zaznaczony jest jeden); przy skalowaniu obraz w nowym rozmiarze.
    const oneRef = refSel.length === 1 && selected == null && !selExtra.length;
    for (const r of refs) {
      const sc = refScale?.id === r.id ? refScale : null;
      if (!refSel.includes(r.id) && !sc) continue;
      let c: Pt = [r.x, r.y], k = 1;
      if (sc) (k = sc.f), (c = [sc.anchor[0] + (c[0] - sc.anchor[0]) * k, sc.anchor[1] + (c[1] - sc.anchor[1]) * k]);
      if (sc) {
        ctx.save();
        ctx.translate(tx, ty);
        ctx.scale(scale, scale);
        ctx.globalAlpha = r.opacity * layerA(r.layer);
        drawRef(ctx, r, c, k);
        ctx.restore();
      }
      const cs = refPoly(r, c, k).map(([x, y]) => [tx + x * scale, ty + y * scale]);
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = r.locked ? "#888" : "#ffa033";
      ctx.setLineDash([5, 3]);
      ctx.beginPath();
      cs.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
      ctx.closePath();
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = "#fff";
      if (oneRef && !r.locked) for (const [cx, cy] of cs) ctx.fillRect(cx - 4, cy - 4, 8, 8), ctx.strokeRect(cx - 4, cy - 4, 8, 8);
    }

    // Grupa w trakcie G / R / S: kształty (i podkład) w nowym położeniu.
    if (gxf) {
      const [px, py] = gxf.pivot;
      ctx.fillStyle = "#ffa033";
      ctx.fillRect(tx + px * scale - 3, ty + py * scale - 3, 6, 6);
      if (gxf.type !== "grab") {
        ctx.strokeStyle = "#ffffff80";
        ctx.setLineDash([4, 4]);
        ctx.beginPath();
        ctx.moveTo(tx + px * scale, ty + py * scale);
        ctx.lineTo(...mouse);
        ctx.stroke();
        ctx.setLineDash([]);
      }
    }
    if (boxSel) dashRect(ctx, boxSel.a[0], boxSel.a[1], boxSel.b[0] - boxSel.a[0], boxSel.b[1] - boxSel.a[1]);

    // Przesuwany obiekt: ramka w nowym miejscu.
    if (grabbing?.at && !grabbing.ref) {
      const [x0, y0, x1, y1] = grabbing.bbox;
      const dx = grabbing.at[0] - grabbing.start[0], dy = grabbing.at[1] - grabbing.start[1];
      dashRect(ctx, tx + (x0 + dx) * scale, ty + (y0 + dy) * scale, (x1 - x0) * scale, (y1 - y0) * scale);
    }

    // Znacznik przyciągania: kółko = punkt, romb = środek, kwadrat = siatka, krzyżyk = krawędź.
    if (snapHit && !isOrig) {
      const [x, y] = [tx + snapHit.p[0] * scale, ty + snapHit.p[1] * scale];
      ctx.strokeStyle = "#5ad1ff";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      const k = snapHit.kind;
      if (k === "vertex") ctx.arc(x, y, 6, 0, Math.PI * 2);
      else if (k === "grid" || k === "increment") ctx.rect(x - 4, y - 4, 8, 8);
      else if (k === "edge_center" || k === "center") (ctx.moveTo(x, y - 6), ctx.lineTo(x + 6, y), ctx.lineTo(x, y + 6), ctx.lineTo(x - 6, y), ctx.closePath());
      else if (k === "perpendicular") (ctx.moveTo(x - 6, y + 5), ctx.lineTo(x + 6, y + 5), ctx.moveTo(x, y + 5), ctx.lineTo(x, y - 6));
      else (ctx.moveTo(x - 5, y - 5), ctx.lineTo(x + 5, y + 5), ctx.moveTo(x + 5, y - 5), ctx.lineTo(x - 5, y + 5));
      ctx.stroke();
    }

    // Obrysy (wireframe): krzywe i punkty kształtów, obrys pozostałych obiektów.
    if (wire && out && !isOrig) {
      const S = ([x, y]: number[]): Pt => [tx + x * scale, ty + y * scale];
      const line = (pts: Pt[], closed: boolean) => {
        ctx.beginPath();
        pts.forEach((p, k) => { const [x, y] = S(p); k ? ctx.lineTo(x, y) : ctx.moveTo(x, y); });
        if (closed) ctx.closePath();
        ctx.lineWidth = 2.5;
        ctx.strokeStyle = "#0009";
        ctx.stroke();
        ctx.lineWidth = 1;
        ctx.strokeStyle = "#e6e6e6";
        ctx.stroke();
      };
      const verts: Pt[] = [];
      out.objects.forEach((o, i) => {
        if (!o.visible) return;
        if (o.vector && !o.vector.text) {
          for (const cv of C.curves(o.vector)) {
            const pts: Pt[] = [];
            for (let k = 0; k < C.segCount(cv); k++) pts.push(...C.section(cv, k, 12).slice(k ? 1 : 0));
            line(pts, false);
            verts.push(...cv.pts);
          }
        } else if (o.kind === "stitches") {
          // Ściegi z pliku: tysiące drobnych obrysów zakryłyby wzór, więc tylko ramka.
          const [x0, y0, x1, y1] = o.bbox;
          line([[x0, y0], [x1, y0], [x1, y1], [x0, y1]], true);
        } else for (const f of out.flat) if (f.obj === i) for (const r of f.rings) line(r as Pt[], true);
      });
      for (const p of verts) {
        const [x, y] = S(p);
        ctx.fillStyle = "#000a";
        ctx.fillRect(x - 3, y - 3, 6, 6);
        ctx.fillStyle = "#fff";
        ctx.fillRect(x - 2, y - 2, 4, 4);
      }
    }

    // Początek zamkniętej satyny (ustawiony ręcznie): zielony znacznik na ścieżce.
    const so = selected != null ? out?.objects[selected] : null;
    if (so?.kind === "satin" && so.vector?.closed && !so.vector.rail && so.opts?.start != null) {
      const ring = C.dense(so.vector).pts;
      const L = ring.map((p, i) => Math.hypot(p[0] - ring[(i + 1) % ring.length][0], p[1] - ring[(i + 1) % ring.length][1]));
      let left = (L.reduce((a, b) => a + b, 0) * so.opts.start) % Math.max(1e-6, L.reduce((a, b) => a + b, 0));
      let k = 0;
      while (k < L.length - 1 && left > L[k]) left -= L[k++];
      const a = ring[k], b = ring[(k + 1) % ring.length], f = L[k] ? left / L[k] : 0;
      const [x, y] = [tx + (a[0] + (b[0] - a[0]) * f) * scale, ty + (a[1] + (b[1] - a[1]) * f) * scale];
      ctx.fillStyle = "#3ddc84";
      ctx.strokeStyle = "#0b3";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.arc(x, y, 5, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }

    // Pióro nad kształtem: ścieżka i punkty zaznaczonego / trafionego kształtu + znak przy kursorze (+ dodaj, − usuń, ↗ kontynuuj).
    if (pen && !draft) {
      const S = ([x, y]: number[]): Pt => [tx + x * scale, ty + y * scale];
      for (const i of [...new Set([selected, penHover?.i])]) {
        const v = i != null ? out?.objects[i]?.vector : null;
        if (!v || v.text) continue;
        // Ciemna obwódka pod jasną linią — widać ją na każdym kolorze nici i tła.
        for (const cv of C.curves(v)) {
          ctx.beginPath();
          for (let sI = 0; sI < C.segCount(cv); sI++) {
            const sec = C.section(cv, sI, 16).map(S);
            sec.forEach(([x, y], k) => (k || sI ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
          }
          ctx.lineWidth = 4;
          ctx.strokeStyle = "#000000b0";
          ctx.stroke();
          ctx.lineWidth = 1.75;
          ctx.strokeStyle = "#3ec5ff";
          ctx.stroke();
        }
        for (const cv of C.curves(v)) for (const p of cv.pts) {
          const [x, y] = S(p);
          ctx.fillStyle = "#000000b0";
          ctx.fillRect(x - 5, y - 5, 10, 10);
          ctx.fillStyle = "#fff";
          ctx.fillRect(x - 3.5, y - 3.5, 7, 7);
        }
      }
      if (penHover) {
        const [x, y] = mouse;
        const sign = penHover.kind === "add" ? "+" : penHover.kind === "del" ? "−" : "↗";
        ctx.font = "bold 16px sans-serif";
        ctx.lineWidth = 3;
        ctx.strokeStyle = "#000";
        ctx.strokeText(sign, x + 10, y + 20);
        ctx.fillStyle = "#3ec5ff";
        ctx.fillText(sign, x + 10, y + 20);
        if (penHover.kind !== "add") {
          const [px, py] = S(penHover.at);
          ctx.fillStyle = "#000";
          ctx.fillRect(px - 6, py - 6, 12, 12);
          ctx.fillStyle = "#3ec5ff";
          ctx.fillRect(px - 4.5, py - 4.5, 9, 9);
        }
      }
    }

    // Rysowany obiekt.
    if (draft?.pts.length) {
      const S = ([x, y]: number[]): Pt => [tx + x * scale, ty + y * scale];
      const v = draftShape(true);
      ctx.lineCap = ctx.lineJoin = "round";
      if (shapePath(ctx, v, S)) {
        ctx.fillStyle = "#ffa03333";
        ctx.fill("evenodd");
      }
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = "#ffa033";
      ctx.setLineDash(tool === "running" ? [6, 4] : []);
      ctx.stroke();
      ctx.setLineDash([]);
      draft.pts.forEach((p, i) => {
        const [x, y] = S(p);
        const hd = draft.handles[i];
        if (draft.types[i][0] === C.ALIGNED) {
          ctx.strokeStyle = "#e07ad0";
          ctx.beginPath();
          ctx.moveTo(...S([p[0] + hd[0], p[1] + hd[1]]));
          ctx.lineTo(...S([p[0] + hd[2], p[1] + hd[3]]));
          ctx.stroke();
        }
        ctx.fillStyle = "#fff";
        ctx.fillRect(x - 3, y - 3, 6, 6);
        if (i === 0 && pen && closeHit()) {
          ctx.strokeStyle = "#ffa033";
          ctx.beginPath();
          ctx.arc(x, y, 7, 0, Math.PI * 2);
          ctx.stroke();
        }
      });
    }
    // Prostokąt / elipsa w trakcie przeciągania.
    if (prim?.v) {
      const S = ([x, y]: number[]): Pt => [tx + x * scale, ty + y * scale];
      shapePath(ctx, C.resolve(C.clone(prim.v)), S);
      ctx.fillStyle = "#ffa03333";
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = "#ffa033";
      ctx.stroke();
    }
  }

  /// Rysowany kształt (z punktem pod kursorem) — gotowy do podglądu albo wysłania.
  function draftShape(hover, closed = false) {
    const d = C.clone(draft);
    const closing = pen && closeHit();
    if (hover && hoverMm && !penDrag && !closing) {
      d.pts.push(hoverMm);
      d.handles.push([0, 0, 0, 0]);
      d.types.push(pen ? [C.VECTOR, C.VECTOR] : [C.AUTO, C.AUTO]);
    }
    const v = { ...d, closed: closed || (hover && closing), smooth: true, widths: tool === "satin" ? d.pts.map(() => drawWidth) : [] };
    C.resolve(v);
    if (tool === "rails" && v.pts.length > 1) {
      const [A, B] = C.makeRails(C.curves(v)[0], drawWidth);
      return { ...A, closed: false, smooth: true, widths: [], rail: B };
    }
    return v;
  }

  // ---- interakcja ----
  let drag = $state<{ x: number; y: number; pan: { x: number; y: number }; z0: number; at: Pt; moved: boolean; button: number; mode: string } | null>(null);

  const pos = (e: MouseEvent): Pt => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const toWorld = (mx: number, my: number): Pt => [(mx - center.x) / scale + wc.x, (my - center.y) / scale + wc.y];

  // Ustawia zoom tak, żeby punkt ekranu (mx, my) został w miejscu.
  function setZoom(z, mx = w / 2, my = h / 2) {
    z = Math.max(fitZoom * 0.2, Math.min(fitZoom * 64, z));
    const [wx, wy] = toWorld(mx, my);
    cur.pan = { x: mx - (wx - wc.x) * z - w / 2, y: my - (wy - wc.y) * z - h / 2 };
    cur.zoom = z;
  }

  function wheel(e) {
    e.preventDefault();
    // Alt+kółko: szerokość satyny w zaznaczonych punktach.
    if (e.altKey && edOn && editMode && ed.sel.length && editObj!.vector.widths?.length) {
      const f = e.deltaY < 0 ? 1.12 : 1 / 1.12, dd = e.deltaY < 0 ? 0.05 : -0.05;
      ed.op((v) => {
        for (const k of ed.sel) if (C.kc(k) === 0) v.widths[C.ki(k)] = Math.max(0, Math.min(8, +(v.widths[C.ki(k)] * f + dd).toFixed(2)));
      });
      return;
    }
    const [mx, my] = nav.zoomToMouse ? pos(e) : [w / 2, h / 2];
    setZoom(scale * Math.exp(-e.deltaY * 0.0015 * (nav.invertWheel ? -1 : 1)), mx, my);
  }

  /// Ramka wszystkich obiektów z obrazu.
  // Przyciąganie (lib/snap.ts). Geometria liczona raz na ruch (cache po danych i pominiętych obiektach).
  let snapHit: Hit | null = null;
  let geoCache: { key: string; g: Geo } | null = null;
  function geo(skip: number[] = [], extra: Pt[] = []) {
    const key = `${dataVer}|${skip.join()}|${extra.map((p) => p.join()).join(";")}`;
    if (geoCache?.key !== key) geoCache = { key, g: geometry(out, skip, extra) };
    return geoCache.g;
  }
  const snapping = (e?: MouseEvent | null, what: "move" | "rotate" | "scale" = "move") => (snap.on !== !!e?.ctrlKey) && snap[what];
  function snapAt(m: Pt, e?: MouseEvent): Pt {
    snapHit = null;
    if (!snapping(e)) return m;
    const extra = [...(draft?.pts.slice(0, -1) ?? []), ...refs.flatMap((r) => refPoly(r))];
    const from = draft?.pts.length ? draft.pts[draft.pts.length - 1] : null;
    snapHit = snapPoint(m, snap, geo([], extra), 10 / scale, from);
    return snapHit?.p ?? m;
  }
  /// Przesunięcie punktów src o d z przyciąganiem (obiekt, podkład, punkty w Edit Mode).
  /// axis: ruch zablokowany na osi (X / Y) — jak w Blenderze: cel pod kursorem, przesunięcie tylko wzdłuż osi
  /// tak, żeby punkt bazowy miał tę samą współrzędną co cel.
  function snapDelta(d: Pt, src: Pt[], skip: number[], extra: Pt[] = [], axis: "x" | "y" | null = null, skipRefs: number[] = []): Pt {
    // Rogi obrazów podkładu też są celami (oprócz przesuwanych).
    const g = geo(skip, [...extra, ...refs.filter((r) => !skipRefs.includes(r.id)).flatMap((r) => refPoly(r))]), tol = 10 / scale;
    if (axis && src.length) {
      const ax = axis === "x" ? 0 : 1;
      const hit = nearest(toWorld(...mouse), snap, g, tol);
      if (hit) {
        const xs = src.map((p) => p[0]), ys = src.map((p) => p[1]);
        const pts: Pt[] = snap.base === "center" ? [[(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2]] : src;
        let b = pts[0];
        for (const q of pts) if (Math.abs(q[ax] + d[ax] - hit.p[ax]) < Math.abs(b[ax] + d[ax] - hit.p[ax])) b = q;
        const r: Pt = [0, 0];
        r[ax] = hit.p[ax] - b[ax];
        snapHit = hit;
        return r;
      }
      const r = snapMove(d, src, { ...snap, targets: snap.targets.filter((k) => k === "grid" || k === "increment") }, g, tol);
      r.d[1 - ax] = 0;
      snapHit = null;
      return r.d;
    }
    const r = snapMove(d, src, snap, g, tol);
    snapHit = r.hit;
    return r.d;
  }
  /// Punkty bazowe przesuwanego obiektu: punkty kształtu albo rogi i środek ramki.
  function objSrc(i: number): Pt[] {
    const o = out?.objects[i];
    if (!o) return [];
    if (o.vector) return C.curves(o.vector).flatMap((cv) => cv.pts);
    const [x0, y0, x1, y1] = o.bbox;
    return [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [(x0 + x1) / 2, (y0 + y1) / 2]];
  }
  // Podkłady: środek (x, y), w × h, obrót wokół środka. c / k = środek i skala podglądu (skalowanie za róg).
  const rad = (r: RefView) => (r.rot * Math.PI) / 180;
  function refPoly(r: RefView, c?: Pt, k = 1): Pt[] {
    const a = -rad(r), cs = Math.cos(a), sn = Math.sin(a);
    const [cx, cy] = c ?? [r.x, r.y];
    return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([sx, sy]) => {
      const lx = (sx * r.w * k) / 2, ly = (sy * r.h * k) / 2;
      return [cx + lx * cs - ly * sn, cy + lx * sn + ly * cs] as Pt;
    });
  }
  /// Rysuje podkład (kontekst w mm) w środku c, w skali k.
  function drawRef(cx: CanvasRenderingContext2D, r: RefView, c?: Pt, k = 1) {
    cx.save();
    cx.translate(...(c ?? [r.x, r.y]));
    cx.rotate(-rad(r));
    cx.drawImage(r.img, (-r.w * k) / 2, (-r.h * k) / 2, r.w * k, r.h * k);
    cx.restore();
  }
  const bboxOf = (p: Pt[]) => [Math.min(...p.map((q) => q[0])), Math.min(...p.map((q) => q[1])), Math.max(...p.map((q) => q[0])), Math.max(...p.map((q) => q[1]))];
  function inRef(r: RefView, [x, y]: Pt) {
    const a = rad(r), dx = x - r.x, dy = y - r.y;
    const lx = dx * Math.cos(a) - dy * Math.sin(a), ly = dx * Math.sin(a) + dy * Math.cos(a);
    return Math.abs(lx) <= r.w / 2 && Math.abs(ly) <= r.h / 2;
  }
  /// Najwyższy niezablokowany podkład pod punktem (id) albo null.
  export function hitRef(p: Pt): number | null {
    for (let i = refs.length - 1; i >= 0; i--) if (!refs[i].locked && inRef(refs[i], p)) return refs[i].id;
    return null;
  }

  export function imageBox() {
    return (out?.objects ?? []).filter((o) => o.layer === 0 && o.visible)
      .reduce((a, o) => [Math.min(a[0], o.bbox[0]), Math.min(a[1], o.bbox[1]), Math.max(a[2], o.bbox[2]), Math.max(a[3], o.bbox[3])], [1e9, 1e9, -1e9, -1e9]);
  }

  /// Obiekt warstwy haftu pod kursorem (ramka): najpierw zaznaczony, potem najwyżej leżący.
  function hitObject([x, y]) {
    const objs = out?.objects ?? [];
    const inside = (o) => o.visible && !o.locked && x >= o.bbox[0] && x <= o.bbox[2] && y >= o.bbox[1] && y <= o.bbox[3];
    if (selected != null && objs[selected] && inside(objs[selected])) return selected;
    for (let i = objs.length - 1; i >= 0; i--) if (inside(objs[i])) return i;
    return null;
  }

  const toScreen = (p: number[]): Pt => [center.x + (p[0] - wc.x) * scale, center.y + (p[1] - wc.y) * scale];

  function down(e) {
    // Klik w widok zabiera fokus polom tekstowym — inaczej G / R / S trafiałyby do pola zamiast do widoku.
    (document.activeElement as HTMLElement | null)?.blur?.();
    mouse = pos(e);
    noCtx = false;
    // Grupa z klawisza (G / R / S): lewy zatwierdza, prawy anuluje.
    if (gxf && !gxf.drag && e.button !== 1) {
      if (e.button === 2) (noCtx = true), cancel();
      else groupConfirm();
      return;
    }
    // Prawy przy rysowaniu kończy od razu (bez czekania na puszczenie i bez progu ruchu).
    if (isDraw && e.button === 2) {
      noCtx = true;
      return finishDraw();
    }
    if (edOn) {
      const busy = ed.busy;
      if (ed.down(e, vw())) {
        if (e.button === 2 && busy) noCtx = true;
        if (ed.drag) canvas.setPointerCapture(e.pointerId);
        return;
      }
    }
    // Object Mode: lewy na obiekcie warstwy haftu = przeciąganie go (klik bez ruchu zaznacza).
    if (!isOrig && tool === "pick" && e.button === 0 && !grabbing && !(edOn && editMode)) {
      const m = toWorld(...mouse);
      const one = refSel.length === 1 && selected == null && !selExtra.length ? refs.find((r) => r.id === refSel[0] && !r.locked) : null;
      if (one) {
        const cs = refPoly(one);
        const k = cs.findIndex((c) => Math.hypot((c[0] - m[0]) * scale, (c[1] - m[1]) * scale) <= 8);
        if (k >= 0) {
          refScale = { id: one.id, anchor: cs[(k + 2) % 4], corner: cs[k], f: 1 };
          canvas.setPointerCapture(e.pointerId);
          return;
        }
      }
      const hit = hitObject(m);
      const hitR = hit == null ? hitRef(m) : null;
      // Kilka zaznaczonych: przeciągnięcie jednego z nich przesuwa wszystkie.
      const many = selExtra.length + refSel.length + (selected != null ? 1 : 0) > 1;
      const inSel = hit != null ? hit === selected || selExtra.includes(hit) : hitR != null && refSel.includes(hitR);
      if (many && inSel && !e.shiftKey) {
        moveDrag = { group: true, x: e.clientX, y: e.clientY, start: m, moved: false, index: hit };
        canvas.setPointerCapture(e.pointerId);
        return;
      }
      // Podkład: klik zaznacza, przeciągnięcie przesuwa.
      if (hitR != null) {
        moveDrag = { refId: hitR, x: e.clientX, y: e.clientY, start: m, moved: false };
        canvas.setPointerCapture(e.pointerId);
        return;
      }
      // Puste miejsce: przeciągnięcie = zaznaczenie ramką (Shift dodaje), klik = odznacz.
      if (hit == null) {
        boxSel = { a: [...mouse], b: [...mouse], add: e.shiftKey };
        canvas.setPointerCapture(e.pointerId);
        return;
      }
      if (hit != null) {
        moveDrag = { index: hit, x: e.clientX, y: e.clientY, start: m, moved: false, ed: edOn && hit === editObj!.index };
        canvas.setPointerCapture(e.pointerId);
        return;
      }
    }
    // Prostokąt / elipsa: przeciągnij od rogu (Shift = kwadrat / koło).
    if (isDraw && tool === "fill" && e.button === 0 && !draft) {
      prim = { a: snapAt(toWorld(...mouse), e), b: null, v: null };
      canvas.setPointerCapture(e.pointerId);
      return;
    }
    if (!isOrig && tool === "text" && e.button === 0) return ontext?.(...toWorld(...mouse));
    // Pióro: klik = punkt, przeciągnięcie = łuk (uchwyty), dwuklik kończy.
    if (isDraw && e.button === 0) {
      const now = performance.now();
      const dbl = now - lastClick.t < 350 && Math.hypot(e.clientX - lastClick.x, e.clientY - lastClick.y) < 6;
      lastClick = { t: now, x: e.clientX, y: e.clientY };
      if (dbl && draft) return finishDraw();
      if (pen && closeHit()) return finishDraw(true);
      if (pen && !draft) {
        const h = penTarget();
        if (h) return penEdit(h);
      }
      draft ??= { pts: [], handles: [], types: [] };
      draft.pts.push(snapAt(toWorld(...mouse), e));
      draft.handles.push([0, 0, 0, 0]);
      draft.types.push(pen ? [C.VECTOR, C.VECTOR] : [C.AUTO, C.AUTO]);
      penDrag = { x: e.clientX, y: e.clientY, moved: false };
      canvas.setPointerCapture(e.pointerId);
      hoverMm = null;
      return draw();
    }
    if (grabbing && !isOrig && e.button !== 1) {
      e.button === 2 ? cancel() : grabConfirm();
      return;
    }
    canvas.setPointerCapture(e.pointerId);
    const lassoing = isOrig && tool === "lasso" && e.button === 0;
    const erasing = isOrig && tool === "eraser" && e.button === 0;
    const mode = e.button === 1 ? (e.ctrlKey ? "zoom" : "pan")
      : lassoing ? "lasso"
      : erasing ? "brush"
      : e.button === 0 && nav.lmbPan !== false ? "pan" : "click";
    const [mx, my] = pos(e);
    drag = { x: e.clientX, y: e.clientY, pan: { ...cur.pan }, z0: scale, at: nav.zoomToMouse ? [mx, my] : [w / 2, h / 2], moved: false, button: e.button, mode };
    if (lassoing) lasso = [frac(e)];
    if (erasing) {
      stroke = [frac(e)];
      draw();
    }
  }

  // Punkt kursora jako ułamek oryginału.
  function frac(e: MouseEvent): Frac {
    const [mx, my] = pos(e), o = origRect();
    return o ? [(mx - o.x) / o.w, (my - o.y) / o.h] : [0, 0];
  }

  // Shift = dodaj, Alt/Ctrl = odejmij.
  const selMode = (e) => (e.shiftKey ? "add" : e.altKey || e.ctrlKey ? "sub" : "replace");

  function move(e) {
    mouse = pos(e);
    if (pen && !draft && !e.buttons) {
      const h = penTarget();
      if (h?.kind !== penHover?.kind || h?.i !== penHover?.i || h?.k !== penHover?.k || h?.kind === "add") (penHover = h), draw();
    }
    if (edOn && ed.move(e, vw())) return;
    if (moveDrag && !moveDrag.moved && Math.hypot(e.clientX - moveDrag.x, e.clientY - moveDrag.y) > 3) {
      const md = moveDrag;
      md.moved = true;
      if (md.group || md.refId != null) {
        if (!startGroup("grab", md.start, md.refId != null ? [md.refId] : null)) return;
        gxf.drag = true;
        return gxfMove(e);
      }
      if (md.ed) {
        ed.mouse = toScreen(md.start);
        ed.start("grab", vw());
        ed.move(e, vw());
      } else if (out!.objects[md.index].layer === 0) {
        // Obiekt z obrazu: przesuwa się cały obraz.
        grabbing = { bbox: imageBox(), start: md.start, at: toWorld(...mouse), done: (dx, dy) => onmoveimage?.(dx, dy) };
        draw();
      } else {
        const o = out!.objects[md.index];
        grabbing = { bbox: o.bbox, src: objSrc(md.index), skip: [md.index], start: md.start, at: toWorld(...mouse), done: (dx, dy) => onmove?.(md.index, dx, dy) };
        draw();
      }
      return;
    }
    if (gxf) return gxfMove(e);
    if (boxSel) {
      boxSel.b = [...mouse];
      return draw();
    }
    if (refScale) {
      // Skala jednorodna: rzut kursora na przekątną od przeciwległego rogu.
      const [ax, ay] = refScale.anchor, [cx, cy] = refScale.corner, [mx, my] = toWorld(...mouse);
      const L = (cx - ax) ** 2 + (cy - ay) ** 2 || 1;
      refScale.f = Math.max(0.05, ((mx - ax) * (cx - ax) + (my - ay) * (cy - ay)) / L);
      return draw();
    }
    if (prim) {
      let b = snapAt(toWorld(...mouse), e);
      if (e.shiftKey) {
        const d = Math.max(Math.abs(b[0] - prim.a[0]), Math.abs(b[1] - prim.a[1]));
        b = [prim.a[0] + Math.sign(b[0] - prim.a[0] || 1) * d, prim.a[1] + Math.sign(b[1] - prim.a[1] || 1) * d];
      }
      prim.b = b;
      prim.v = C.primitive(shape, prim.a, b, shapeOpts);
      return draw();
    }
    if (penDrag) {
      if (Math.hypot(e.clientX - penDrag.x, e.clientY - penDrag.y) > 3) penDrag.moved = true;
      if (penDrag.moved) {
        const i = draft.pts.length - 1, p = draft.pts[i], m = toWorld(...mouse);
        const d = [m[0] - p[0], m[1] - p[1]];
        draft.handles[i] = [-d[0], -d[1], d[0], d[1]];
        draft.types[i] = [C.ALIGNED, C.ALIGNED];
        draw();
      }
      return;
    }
    if (grabbing && !isOrig) {
      const p = toWorld(...pos(e));
      grabbing.start ??= p;
      snapHit = null;
      if (snapping(e) && grabbing.src) {
        const d = snapDelta([p[0] - grabbing.start[0], p[1] - grabbing.start[1]], grabbing.src, grabbing.skip ?? []);
        grabbing.at = [grabbing.start[0] + d[0], grabbing.start[1] + d[1]];
      } else grabbing.at = p;
      if (!drag) return draw();
    }
    if (isDraw && draft) {
      hoverMm = snapAt(toWorld(...pos(e)), e);
      if (!drag) draw();
    }
    if (isOrig && tool === "eraser") {
      hoverPt = pos(e);
      if (!drag) draw();
    }
    if (!drag) return;
    if (stroke) {
      stroke.push(frac(e));
      return draw();
    }
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (Math.hypot(dx, dy) > 3) drag.moved = true;
    if (!drag.moved) return;
    if (drag.mode === "pan") cur.pan = { x: drag.pan.x + dx, y: drag.pan.y + dy };
    else if (drag.mode === "zoom") {
      // Zoom liczony od stanu z początku przeciągania.
      cur.pan = { ...drag.pan };
      cur.zoom = drag.z0;
      setZoom(drag.z0 * Math.exp(-dy * 0.008), ...drag.at);
    } else if (lasso) {
      lasso.push(frac(e));
      draw();
    }
  }

  function up(e) {
    snapHit = null;
    if (moveDrag) {
      const md = moveDrag;
      moveDrag = null;
      if (!md.moved) return onpick?.(md.start[0], md.start[1], e.shiftKey);
      if (md.ed) return ed.confirm();
      // Przeciągnięcie obrazu albo kilku zaznaczonych idzie przez przekształcenie grupy.
      if (gxf?.drag) return groupConfirm();
      return grabConfirm();
    }
    if (edOn && ed.up(e, vw())) return;
    if (gxf?.drag) return groupConfirm();
    if (boxSel) {
      const [a, b] = [toWorld(...boxSel.a), toWorld(...boxSel.b)], boxAdd = !!boxSel.add;
      boxSel = null;
      draw();
      const [x0, x1, y0, y1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[1], b[1])];
      // Bez ruchu = zwykły klik w puste miejsce (odznacza, z Shiftem nic).
      if (Math.abs(b[0] - a[0]) * scale < 4 && Math.abs(b[1] - a[1]) * scale < 4) return onpick?.(a[0], a[1], e.shiftKey);
      const over = (bb: number[]) => bb[0] <= x1 && bb[2] >= x0 && bb[1] <= y1 && bb[3] >= y0;
      const hits = (out?.objects ?? []).map((o, i) => [o, i] as const)
        .filter(([o]) => o.visible && !o.locked && o.layer !== 0 && over(o.bbox as unknown as number[])).map(([, i]) => i);
      onboxselect?.(hits, refs.filter((r) => !r.locked && over(bboxOf(refPoly(r)))).map((r) => r.id), boxAdd);
      return;
    }
    if (refScale) {
      const { id, anchor, f } = refScale;
      refScale = null;
      const r = refs.find((q) => q.id === id);
      draw();
      if (r && Math.abs(f - 1) > 1e-4) onrefscale?.(id, anchor[0] + (r.x - anchor[0]) * f, anchor[1] + (r.y - anchor[1]) * f, r.w * f);
      return;
    }
    if (prim) {
      const p = prim;
      prim = null;
      draw();
      if (p.v && Math.abs(p.b[0] - p.a[0]) > 0.5 && Math.abs(p.b[1] - p.a[1]) > 0.5) ondraw?.("fill", p.v);
      return;
    }
    if (penDrag) {
      penDrag = null;
      return;
    }
    if (stroke) {
      onbrush?.(stroke);
      stroke = null;
      drag = null;
      return draw();
    }
    if (lasso) {
      if (drag?.moved && lasso.length >= 3) onlasso?.(lasso, selMode(e));
      lasso = null;
      draw();
    }
    if (drag && !drag.moved && drag.button === 0) {
      if (isOrig) {
        const [fx, fy] = frac(e);
        const inside = fx >= 0 && fy >= 0 && fx <= 1 && fy <= 1;
        if (inside && tool === "wand") onwand?.(fx, fy, selMode(e));
        else if (inside && tool === "pipette") onsample?.(fx, fy);
      } else {
        onpick?.(...toWorld(...pos(e)), e.shiftKey);
      }
    }
    drag = null;
  }

  export function fit() {
    cur.zoom = null;
    cur.pan = { x: 0, y: 0 };
  }

  /// Zoom n:1 (haft: względem skali 1:1 z kalibracji; oryginał: piksele podglądu).
  export function ratio(n) {
    cur.zoom = (isOrig ? 1 : oneToOne) * n;
    cur.pan = { x: 0, y: 0 };
  }

  export function actual() {
    ratio(1);
  }

  export function zoomBy(f) {
    setZoom(scale * f);
  }

  /// Pokaż zaznaczony obiekt na środku (oryginał: dopasuj).
  export function viewSelected() {
    const o = selected != null ? out?.objects?.[selected] : null;
    if (isOrig || !o) return fit();
    const [x0, y0, x1, y1] = o.bbox;
    const z = Math.max(fitZoom * 0.2, Math.min(fitZoom * 64, Math.min((w - 80) / (x1 - x0 || 1), (h - 80) / (y1 - y0 || 1))));
    cur.zoom = z;
    cur.pan = { x: -((x0 + x1) / 2 - wc.x) * z, y: -((y0 + y1) / 2 - wc.y) * z };
  }

  /// Przesuwanie obiektu za myszą; `done(dx, dy)` po zatwierdzeniu.
  export function grab(bbox, done, ref = false) {
    const [x0, y0, x1, y1] = bbox;
    const src = selected != null ? objSrc(selected) : [[x0, y0], [x1, y1]];
    grabbing = { ref, bbox, src, skip: ref || selected == null ? [] : [selected], start: null, at: null, done };
  }

  export function grabbing_() {
    return !!grabbing;
  }

  export function grabConfirm() {
    const g = grabbing;
    grabbing = null;
    draw();
    if (g?.at && (g.at[0] !== g.start[0] || g.at[1] !== g.start[1])) g.done(g.at[0] - g.start[0], g.at[1] - g.start[1]);
  }

  /// Edytor krzywej zaznaczonego obiektu (null, gdy go nie ma) — operacje z menu i skrótów.
  export function editor(): CurveEditor | undefined {
    return edOn ? ed : undefined;
  }

  /// Podgląd zmiany z panelu N (przeciąganie pola), przy każdym narzędziu: obiekt w nowym kształcie, bez liczenia ściegów.
  /// null = koniec podglądu. Po zatwierdzeniu podgląd znika, gdy przyjdzie nowy wynik z backendu.
  let panelPrev: { index: number; m: [number, number, number, number, number, number] } | null = null;
  export function preview(v) {
    const o = selected != null ? out?.objects?.[selected] : null;
    // v = nowy kształt wektorowy albo { translate: [dx, dy] } (obiekty bez wektora: samo przesunięcie)
    const m = v?.translate ? ([1, 0, 0, 1, v.translate[0], v.translate[1]] as [number, number, number, number, number, number])
      : v && o?.vector ? affineOf(o.vector.pts, v.pts) : null;
    panelPrev = m ? { index: selected!, m } : null;
    draw();
  }
  $effect(() => {
    void out;
    untrack(() => {
      if (!panelPrev && !hold) return;
      panelPrev = hold = null;
      draw();
    });
  });

  /// G / R / S / Alt+S: Object Mode — cały kształt, Edit Mode — zaznaczone punkty.
  export function xf(type) {
    return edOn && ed.start(type, vw());
  }

  /// Klawisze w trakcie transformacji (cyfry, X/Y, Enter). true = obsłużony.
  export function edKey(e) {
    if (gxf) {
      if (e.code === "KeyX" || e.code === "KeyY") {
        const a = e.code === "KeyX" ? "x" : "y";
        gxf.axis = gxf.axis === a ? null : a;
        gxfMove(null);
        return true;
      }
      if (e.code === "Enter" || e.code === "NumpadEnter") return groupConfirm(), true;
      return false;
    }
    return edOn && ed.key(e);
  }

  // ---- grupa: G / R / S kilku zaznaczonych obiektów (i podkładu) naraz ----
  /// Zaczyna przekształcenie zaznaczenia (bez obiektów zablokowanych i z Oryginału). false = nie ma czego ruszać.
  export function startGroup(type: string, start: Pt | null = null, onlyRefs: number[] | null = null) {
    const idx = onlyRefs ? [] : [selected, ...selExtra].filter((i): i is number => i != null && !!out?.objects[i] && !out.objects[i].locked && out.objects[i].layer !== 0);
    const rs = refs.filter((r) => (onlyRefs ?? refSel).includes(r.id) && !r.locked);
    const pts: Pt[] = [...idx.flatMap((i) => { const b = out!.objects[i].bbox; return [[b[0], b[1]], [b[2], b[3]]] as Pt[]; }), ...rs.flatMap((r) => refPoly(r))];
    if (!pts.length) return false;
    const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
    const pivot: Pt = [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2];
    const s0 = start ?? toWorld(...mouse);
    gxf = { type, pivot, start: s0, cur: s0, axis: null, idx, refs: rs.map((r) => r.id), src: [...idx.flatMap(objSrc), ...rs.flatMap((r) => refPoly(r))], M: [1, 0, 0, 1], d: [0, 0], rot: 0, drag: false };
    draw();
    return true;
  }
  function gxfMove(e: MouseEvent | null) {
    const g = gxf;
    if (e) g.cur = toWorld(...mouse);
    snapHit = null;
    const [px, py] = g.pivot;
    if (g.type === "grab") {
      let d: Pt = [g.cur[0] - g.start[0], g.cur[1] - g.start[1]];
      if (g.axis === "x") d[1] = 0;
      if (g.axis === "y") d[0] = 0;
      if (snapping(e, "move")) d = snapDelta(d, g.src, g.idx, [], g.axis, g.refs);
      if (g.axis === "x") d[1] = 0;
      if (g.axis === "y") d[0] = 0;
      (g.d = d), (g.M = [1, 0, 0, 1]), (g.rot = 0);
    } else if (g.type === "rotate") {
      let a = Math.atan2(g.cur[1] - py, g.cur[0] - px) - Math.atan2(g.start[1] - py, g.start[0] - px);
      const inc = (snap.rot * Math.PI) / 180;
      if (snapping(e, "rotate")) a = Math.round(a / inc) * inc;
      (g.M = [Math.cos(a), -Math.sin(a), Math.sin(a), Math.cos(a)]), (g.d = [0, 0]), (g.rot = (-a * 180) / Math.PI);
    } else {
      let f = Math.hypot(g.cur[0] - px, g.cur[1] - py) / Math.max(1e-3, Math.hypot(g.start[0] - px, g.start[1] - py));
      if (snapping(e, "scale")) f = Math.max(0.1, Math.round(f * 10) / 10);
      (g.M = [g.axis === "y" ? 1 : f, 0, 0, g.axis === "x" ? 1 : f]), (g.d = [0, 0]), (g.rot = 0);
    }
    const [m0, , , m3] = g.M;
    onhint?.(g.type === "grab" ? t("Przesuń {0}", `${g.d[0].toFixed(1)}, ${g.d[1].toFixed(1)} mm`) : g.type === "rotate" ? t("Obróć {0}°", g.rot.toFixed(1)) : t("Skaluj ×{0}", `${(g.axis === "y" ? m3 : m0).toFixed(2)}`));
    draw();
  }
  export function groupConfirm() {
    const g = gxf;
    gxf = null;
    snapHit = null;
    draw();
    if (!g) return;
    const moved = Math.hypot(g.d[0], g.d[1]) > 1e-4 || g.M.some((v: number, i: number) => Math.abs(v - [1, 0, 0, 1][i]) > 1e-5);
    if (moved) holdNow(), ongroup?.({ idx: g.idx, refs: g.refs, pivot: g.pivot, M: g.M, d: g.d, rot: g.rot });
  }
  export const grouping = () => !!gxf;

  export function extrude() {
    return edOn && ed.extrude(vw());
  }

  /// Kursor nad tamborkiem (mm) albo null.
  export function mouseWorld() {
    return inside && !isOrig ? toWorld(...mouse) : null;
  }

  export function drawing() {
    return !!draft;
  }

  export function popPoint() {
    if (!draft) return;
    for (const a of [draft.pts, draft.handles, draft.types]) a.pop();
    if (!draft.pts.length) draft = null;
    draw();
  }

  /// closed: pióro zamknięte w pierwszym punkcie (wypełnienie); bez tego pióro daje linię (ścieg prosty).
  export function finishDraw(closed = false) {
    const ok = draft && draft.pts.length >= (closed ? 3 : 2);
    const v = ok ? draftShape(false, closed) : null;
    const cont = draft?.cont;
    draft = hoverMm = penDrag = null;
    draw();
    // Kontynuowany kształt: ten sam obiekt z dłuższą (albo zamkniętą) linią.
    if (cont) return v && onvector?.(cont.index, C.normalize({ ...cont.v, pts: v.pts, handles: v.handles, types: v.types, closed: v.closed }));
    if (v) ondraw?.(pen ? (closed ? "fill" : "running") : tool, v);
  }

  export function cancel() {
    ed.cancel();
    penDrag = prim = moveDrag = refScale = gxf = boxSel = null;
    grabbing = null;
    draft = hoverMm = null;
    lasso = null;
    stroke = null;
    drag = null;
    draw();
  }

  // Podpowiedź narzędzia — w pasku stanu na dole (jak w Blenderze), nie na widoku.
  const hint = $derived(
    edInfo ? edInfo + t(" · X/Y oś · wpisz wartość · Ctrl przyciąga · Enter / LPM ok · Esc / PPM anuluj")
    : view !== "original"
      ? (isDraw && tool === "fill" ? t("Przeciągnij od rogu · Shift = foremny · Ctrl = przyciąganie")
        : pen ? (penHover ? t(penHover.kind === "add" ? "Pióro: klik = nowy punkt na kształcie" : penHover.kind === "del" ? "Pióro: klik = usuń punkt" : "Pióro: klik = kontynuuj linię od tego końca") : t("Pióro: klik = róg · przeciągnij = łuk · klik w pierwszy punkt = wypełnienie · Enter = linia · na kształcie: dodaj / usuń punkt, kontynuuj od końca"))
        : isDraw ? t("Klik = punkt · przeciągnij = łuk · Enter, dwuklik lub PPM kończy · Backspace cofa punkt · Esc anuluje")
        : !isOrig && tool === "text" ? t("Kliknij na tamborku, żeby wstawić tekst")
        : edOn && editMode ? t("Edit Mode · klik / Shift+klik zaznacza · przeciągnij po pustym = prostokąt · G R S · Alt+S szerokość · E wyciągnij · Ctrl+klik dodaje · V uchwyty · PPM menu · Tab wyjście")
        : edOn ? (editObj?.vector.text?.font.startsWith("✿ ") ? t("G / R / S — przesuń, obróć, skaluj") : t("Tab — edycja punktów · G / R / S — cały kształt"))
        : "")
      : sourceImage || blank
        ? (tool === "wand" ? t("Różdżka: kliknij obszar · Shift dodaj · Alt odejmij")
          : tool === "lasso" ? t("Lasso: obrysuj obszar · Shift dodaj · Alt odejmij")
          : tool === "pipette" ? t("Pipeta: kliknij tło, żeby go nie wyszywać")
          : tool === "eraser" ? t("Gumka: przeciągnij, żeby wymazać piksele · Ctrl+Z cofa")
          : t("Wybierz różdżkę lub lasso (W), żeby zaznaczyć obszar"))
        : "",
  );
  $effect(() => {
    onhint?.(hint);
  });
  const zoomPct = $derived(Math.round((scale / (isOrig ? 1 : oneToOne)) * 100));
</script>

<!-- W trakcie G / R / S klik w dowolnym miejscu okna (też na pływających panelach) zatwierdza / anuluje — jak w Blenderze. -->
<svelte:window onpointerdowncapture={(e) => {
  if (e.target === canvas || isOrig || !((edOn && ed.xf) || grabbing)) return;
  e.stopPropagation();
  e.preventDefault();
  down(e);
}} />

<div class="vp" bind:this={wrap} onpointerenter={() => { inside = true; onhover?.(); }} onpointerleave={() => { inside = false; hoverPt = null; draw(); }} role="presentation">
  <canvas bind:this={canvas} style="width:{w}px;height:{h}px" onwheel={wheel} onpointerdown={down} onpointermove={move}
    onpointerup={up} oncontextmenu={(e) => { e.preventDefault(); if (!noCtx && !isOrig && !(edOn && ed.busy)) oncontext?.(e.clientX, e.clientY); noCtx = false; }} class:pick={(isOrig && tool !== "pick") || isDraw} class:brush={isOrig && tool === "eraser"}
    class:editing={edOn && (editMode || !!edInfo)} class:texting={!isOrig && tool === "text"}
    class:panning={drag?.mode === "pan" && drag.moved}></canvas>
  <div class="overlay" style:left="{12 + toolbarW}px">
    <div class="ovtitle">{view === "stitches" ? t("Haft") : view === "real" ? t("Realistyczny") : view === "colors" ? t("Kolory") : t("Oryginał")}</div>
    {#if view !== "original"}
      <div class="dim">{hoop.name}</div>
      {#if out?.stitches}
        <div class="dim">{t("Wzór {0} × {1} mm", out.width_mm.toFixed(0), out.height_mm.toFixed(0))}</div>
      {/if}
      <div class="dim">{t("Skala {0}%", zoomPct)}</div>
      {#if edInfo}<div class="xfinfo">{edInfo}</div>{/if}
    {:else if !sourceImage && !blank}
      <div class="dim">{t("Brak obrazu")}</div>
    {:else}
      <div class="dim">{t("Skala {0}%", zoomPct)}</div>
    {/if}
  </div>
  {#if !sourceImage && !blank}
    <div class="empty">
      <Icon name="hoop" size={48} />
      <div>{t("Otwórz zdjęcie, logo albo plik SVG")}</div>
      <div class="dim small">{t("Ctrl+O · albo przeciągnij plik na ikonę programu")}</div>
    </div>
  {/if}
</div>

<style>
  .vp {
    position: relative;
    flex: 1;
    min-height: 0;
    min-width: 0;
    overflow: hidden;
  }
  canvas {
    /* Absolutnie: płótno nigdy nie rozpycha układu (inaczej panel nie da się zwęzić). */
    position: absolute;
    inset: 0;
    display: block;
    cursor: grab;
  }
  canvas.panning {
    cursor: grabbing;
  }
  canvas.pick {
    cursor: crosshair;
  }
  canvas.brush {
    cursor: none;
  }
  /* Edycja punktów i transformacje: zwykły kursor systemu (nie biała łapka). */
  /* Edycja punktów: krzyżyk czarny z białą obwódką — widoczny na każdym tle. */
  canvas.editing {
    cursor: url("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'><path d='M12 2v8M12 14v8M2 12h8M14 12h8' stroke='white' stroke-width='4' stroke-linecap='round'/><path d='M12 2v8M12 14v8M2 12h8M14 12h8' stroke='black' stroke-width='1.6' stroke-linecap='round'/></svg>") 12 12, crosshair;
  }
  canvas.texting {
    cursor: text;
  }
  .xfinfo {
    color: #ffa033;
    font-weight: 600;
  }
  .overlay {
    position: absolute;
    top: 8px;
    left: 12px;
    max-width: 360px;
    pointer-events: none;
    text-shadow: 0 1px 2px #000;
    line-height: 1.5;
    font-size: 12px;
  }
  .ovtitle {
    color: var(--text);
  }
  .empty {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: #9a9a9a;
    pointer-events: none;
    font-size: 14px;
  }
</style>
