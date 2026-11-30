<script lang="ts">
  import { untrack } from "svelte";
  import { t, tb } from "./i18n.ts";
  // Płótno w milimetrach: tamborek z materiałem, ściegi rysowane wektorowo (ostre przy każdym zoomie).
  // Nawigacja jak w Blenderze: kółko = zoom, środkowy = przesuwanie, Ctrl+środkowy = zoom przeciąganiem.
  // Haft i oryginał mają osobny zoom/przesunięcie (oryginał w pikselach podglądu).
  import Icon from "./Icon.svelte";
  import { CurveEditor, shapePath } from "./editor.ts";
  import * as C from "./curves.ts";
  import { dashRect } from "./editor.ts";
  import type { EditorState } from "./editor.ts";
  import type { Output, Hoop, Pt, Vector, EditObj, UiSettings } from "./types.ts";
  type Frac = [number, number]; // punkt jako ułamek szerokości / wysokości oryginału

  let {
    out, // wynik z backendu (blocks, flat, objects…)
    view, // "stitches" | "colors" | "original"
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
  }: {
    out: Output | null; view: string; hoop: Hoop; fabric: string; sourceImage?: string | null; selected?: number | null;
    oneToOne: number; onpick?: (x: number, y: number) => void; onsample?: (fx: number, fy: number) => void;
    tool?: string; selImage?: string | null; onwand?: (fx: number, fy: number, mode: string) => void;
    onlasso?: (pts: Frac[], mode: string) => void; brush?: number; onbrush?: (pts: Frac[]) => void; drawWidth?: number;
    ondraw?: (kind: string, v: { pts: Pt[]; handles: number[][]; types: number[][]; rail?: unknown }) => void;
    editObj?: EditObj | null; editMode?: boolean; onvector?: (index: number, v: Vector) => void;
    onedit?: (st: EditorState) => void; oncontext?: (x: number, y: number) => void; shape?: string;
    ontext?: (x: number, y: number) => void; density?: { cells: [number, number, number][] } | null;
    onmove?: (index: number, dx: number, dy: number) => void; onmoveimage?: (dx: number, dy: number) => void;
    blank?: boolean; nav?: Partial<UiSettings>; onhover?: () => void; toolbarW?: number; onhint?: (h: string) => void;
  } = $props();

  let canvas: HTMLCanvasElement;
  let wrap: HTMLElement;
  let w = $state(800);
  let h = $state(600);
  // Widok: zoom (px na jednostkę; null = dopasuj) i przesunięcie, osobno dla haftu i oryginału.
  let navs = $state<Record<"hoop" | "orig", { zoom: number | null; pan: { x: number; y: number } }>>({ hoop: { zoom: null, pan: { x: 0, y: 0 } }, orig: { zoom: null, pan: { x: 0, y: 0 } } });
  const isOrig = $derived(view === "original");
  const cur = $derived(navs[isOrig ? "orig" : "hoop"]);
  let paths: { p: Path2D; base: string; light: string }[] = [];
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
  let moveDrag: any = null; // przeciąganie obiektu lewym: { index, x, y, start (mm), moved, ed }
  const isDraw = $derived(!isOrig && ["running", "satin", "rails", "fill"].includes(tool));
  // Edycja krzywej (Object / Edit Mode) — logika w editor.js, tu tylko podpięcie do płótna.
  let edInfo = $state<string | null>(null);
  const ed = new CurveEditor({
    commit: (v) => onvector?.(ed.index!, v),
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
  const vw = () => ({ pos, toWorld, toScreen, scale, w, h });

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
      const p = new Path2D();
      for (const r of b.runs) {
        p.moveTo(r[0], r[1]);
        for (let i = 2; i < r.length; i += 2) p.lineTo(r[i], r[i + 1]);
      }
      const [R, G, B] = b.rgb;
      return {
        p,
        base: `rgb(${R * 0.72 | 0},${G * 0.72 | 0},${B * 0.72 | 0})`,
        light: `rgb(${Math.min(255, R + 45)},${Math.min(255, G + 45)},${Math.min(255, B + 45)})`,
      };
    });
    draw();
  });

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
    void [w, h, scale, center, view, fabric, selected, srcImg, selImg, hoop, dc, edOn, editMode, density];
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

    if (view === "colors") {
      toMm();
      for (const f of flatPaths) {
        ctx.fillStyle = f.fill;
        ctx.fill(f.p, f.rule);
      }
    } else {
      toMm();
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      for (const p of paths) {
        ctx.strokeStyle = p.base;
        ctx.lineWidth = 0.4;
        ctx.stroke(p.p);
        ctx.strokeStyle = p.light;
        ctx.lineWidth = 0.16;
        ctx.stroke(p.p);
      }
    }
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
    const key = [cw, ch, dpr, scale, center.x, center.y, view, fabric, hoop.w, hoop.h, dataVer].join();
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

    // Zaznaczony obiekt.
    const o = selected != null ? out?.objects?.[selected] : null;
    if (o) {
      // Ramka w osiach obiektu (obrócona razem z nim), odsunięta o 2 px na zewnątrz; w trakcie G / R / S / pola N — w nowym położeniu.
      const box = C.objectBox(o, (out?.flat ?? []).filter((f) => f.obj === selected).flatMap((f) => f.rings));
      const pm = panelPrev?.m ?? (edOn && ed.xf && !editMode ? affineOf(ed.xf.v0.pts, ed.xf.v.pts) : null);
      if (box) {
        const at = ([x, y]: number[]) => (pm ? [pm[0] * x + pm[2] * y + pm[4], pm[1] * x + pm[3] * y + pm[5]] : [x, y]);
        const cs = box.corners.map(at).map(([x, y]) => [tx + x * scale, ty + y * scale]);
        const mx = cs.reduce((a, p) => a + p[0] / 4, 0), my = cs.reduce((a, p) => a + p[1] / 4, 0);
        const pad = cs.map(([x, y]) => { const d = Math.hypot(x - mx, y - my) || 1; return [x + ((x - mx) / d) * 2.8, y + ((y - my) / d) * 2.8]; });
        const poly = () => { ctx.beginPath(); pad.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y))); ctx.closePath(); ctx.stroke(); };
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = "#0009";
        poly();
        ctx.strokeStyle = "#ffa033";
        ctx.setLineDash([5, 3]);
        poly();
        ctx.setLineDash([]);
      }
    }

    // G / R / S całego obiektu albo pole panelu N: podgląd prawdziwego kształtu (litery, wypełnienie) w nowym położeniu.
    const xfm = panelPrev?.m ?? (edOn && ed.xf && !editMode ? affineOf(ed.xf.v0.pts, ed.xf.v.pts) : null);
    const xfIndex = panelPrev?.index ?? ed.index;
    {
      const m = xfm;
      if (m) {
        ctx.save();
        ctx.translate(tx, ty);
        ctx.scale(scale, scale);
        ctx.transform(...m);
        ctx.globalAlpha = 0.85;
        for (const f of flatPaths) if (f.obj === xfIndex) {
          ctx.fillStyle = f.fill;
          ctx.fill(f.p, f.rule);
        }
        ctx.restore();
      }
    }

    // Edycja krzywej zaznaczonego obiektu.
    if (edOn) ed.draw(ctx, vw());

    // Przesuwany obiekt: ramka w nowym miejscu.
    if (grabbing?.at) {
      const [x0, y0, x1, y1] = grabbing.bbox;
      const dx = grabbing.at[0] - grabbing.start[0], dy = grabbing.at[1] - grabbing.start[1];
      dashRect(ctx, tx + (x0 + dx) * scale, ty + (y0 + dy) * scale, (x1 - x0) * scale, (y1 - y0) * scale);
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
  function draftShape(hover) {
    const d = C.clone(draft);
    if (hover && hoverMm && !penDrag) {
      d.pts.push(hoverMm);
      d.handles.push([0, 0, 0, 0]);
      d.types.push([C.AUTO, C.AUTO]);
    }
    const v = { ...d, closed: tool === "fill", smooth: true, widths: tool === "satin" ? d.pts.map(() => drawWidth) : [] };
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
  export function imageBox() {
    return (out?.objects ?? []).filter((o) => o.layer === 0 && o.visible)
      .reduce((a, o) => [Math.min(a[0], o.bbox[0]), Math.min(a[1], o.bbox[1]), Math.max(a[2], o.bbox[2]), Math.max(a[3], o.bbox[3])], [1e9, 1e9, -1e9, -1e9]);
  }

  /// Obiekt warstwy haftu pod kursorem (ramka): najpierw zaznaczony, potem najwyżej leżący.
  function hitObject([x, y]) {
    const objs = out?.objects ?? [];
    const inside = (o) => o.visible && x >= o.bbox[0] && x <= o.bbox[2] && y >= o.bbox[1] && y <= o.bbox[3];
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
      const hit = hitObject(m);
      if (hit != null) {
        moveDrag = { index: hit, x: e.clientX, y: e.clientY, start: m, moved: false, ed: edOn && hit === editObj!.index };
        canvas.setPointerCapture(e.pointerId);
        return;
      }
    }
    // Prostokąt / elipsa: przeciągnij od rogu (Shift = kwadrat / koło).
    if (isDraw && tool === "fill" && shape !== "pen" && e.button === 0 && !draft) {
      prim = { a: toWorld(...mouse), b: null, v: null };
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
      draft ??= { pts: [], handles: [], types: [] };
      draft.pts.push(toWorld(...mouse));
      draft.handles.push([0, 0, 0, 0]);
      draft.types.push([C.AUTO, C.AUTO]);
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
    if (edOn && ed.move(e, vw())) return;
    if (moveDrag && !moveDrag.moved && Math.hypot(e.clientX - moveDrag.x, e.clientY - moveDrag.y) > 3) {
      const md = moveDrag;
      md.moved = true;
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
        grabbing = { bbox: o.bbox, start: md.start, at: toWorld(...mouse), done: (dx, dy) => onmove?.(md.index, dx, dy) };
        draw();
      }
      return;
    }
    if (prim) {
      let b = toWorld(...mouse);
      if (e.shiftKey) {
        const d = Math.max(Math.abs(b[0] - prim.a[0]), Math.abs(b[1] - prim.a[1]));
        b = [prim.a[0] + Math.sign(b[0] - prim.a[0] || 1) * d, prim.a[1] + Math.sign(b[1] - prim.a[1] || 1) * d];
      }
      prim.b = b;
      prim.v = C.primitive(shape, prim.a, b);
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
      grabbing.at = p;
      if (!drag) return draw();
    }
    if (isDraw && draft) {
      hoverMm = toWorld(...pos(e));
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
    if (moveDrag) {
      const md = moveDrag;
      moveDrag = null;
      if (!md.moved) return onpick?.(md.start[0], md.start[1]);
      if (md.ed) return ed.confirm();
      return grabConfirm();
    }
    if (edOn && ed.up(e, vw())) return;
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
        onpick?.(...toWorld(...pos(e)));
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
  export function grab(bbox, done) {
    grabbing = { bbox, start: null, at: null, done };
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
      if (!panelPrev) return;
      panelPrev = null;
      draw();
    });
  });

  /// G / R / S / Alt+S: Object Mode — cały kształt, Edit Mode — zaznaczone punkty.
  export function xf(type) {
    return edOn && ed.start(type, vw());
  }

  /// Klawisze w trakcie transformacji (cyfry, X/Y, Enter). true = obsłużony.
  export function edKey(e) {
    return edOn && ed.key(e);
  }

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

  export function finishDraw() {
    const ok = draft && draft.pts.length >= (tool === "fill" ? 3 : 2);
    const v = ok ? draftShape(false) : null;
    draft = hoverMm = penDrag = null;
    draw();
    if (v) ondraw?.(tool, v);
  }

  export function cancel() {
    ed.cancel();
    penDrag = prim = moveDrag = null;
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
      ? (isDraw && tool === "fill" && shape !== "pen" ? t("Przeciągnij od rogu · Shift = kwadrat / koło")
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
    <div class="ovtitle">{view === "stitches" ? t("Haft") : view === "colors" ? t("Kolory") : t("Oryginał")}</div>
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
