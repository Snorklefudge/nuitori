<script>
  // Płótno w milimetrach: tamborek z materiałem, ściegi rysowane wektorowo (ostre przy każdym zoomie).
  // Nawigacja jak w Blenderze: kółko = zoom, środkowy = przesuwanie, Ctrl+środkowy = zoom przeciąganiem.
  // Haft i oryginał mają osobny zoom/przesunięcie (oryginał w pikselach podglądu).
  import Icon from "./Icon.svelte";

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
    nav = {}, // { zoomToMouse, invertWheel, lmbPan }
    onhover, // () – kursor wszedł nad ten widok
  } = $props();

  let canvas;
  let wrap;
  let w = $state(800);
  let h = $state(600);
  // Widok: zoom (px na jednostkę; null = dopasuj) i przesunięcie, osobno dla haftu i oryginału.
  let navs = $state({ hoop: { zoom: null, pan: { x: 0, y: 0 } }, orig: { zoom: null, pan: { x: 0, y: 0 } } });
  const isOrig = $derived(view === "original");
  const cur = $derived(navs[isOrig ? "orig" : "hoop"]);
  let paths = [];
  let flatImg = $state(null);
  let srcImg = $state(null);
  let selImg = $state(null);
  let lasso = null; // punkty lasso w trakcie rysowania (ułamki)
  let stroke = null; // pociągnięcie gumką w trakcie (ułamki)
  let hoverPt = null; // kursor nad oryginałem (px ekranu) — podgląd pędzla
  let checker = null;
  let draft = null; // rysowany obiekt: punkty w mm
  let hoverMm = null; // kursor nad haftem (mm) — podgląd następnego odcinka
  let lastClick = { t: 0, x: 0, y: 0 };
  let grabbing = null; // { bbox, start: [mm], at: [mm], done } — przesuwanie obiektu (G)
  const isDraw = $derived(!isOrig && ["running", "satin", "fill"].includes(tool));

  const fitZoom = $derived(isOrig
    ? (srcImg ? Math.min((w - 40) / srcImg.width, (h - 40) / srcImg.height) : 1)
    : Math.min((w - 40) / hoop.w, (h - 40) / hoop.h));
  const scale = $derived(cur.zoom ?? fitZoom);
  const center = $derived({ x: w / 2 + cur.pan.x, y: h / 2 + cur.pan.y });
  const dc = $derived.by(() => {
    const objs = out?.objects?.filter((o) => o.visible) ?? [];
    if (!objs.length) return { x: 0, y: 0 };
    const b = objs.reduce((a, o) => [Math.min(a[0], o.bbox[0]), Math.min(a[1], o.bbox[1]), Math.max(a[2], o.bbox[2]), Math.max(a[3], o.bbox[3])], [1e9, 1e9, -1e9, -1e9]);
    return { x: (b[0] + b[2]) / 2, y: (b[1] + b[3]) / 2 };
  });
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

  $effect(() => {
    const url = out?.flat?.url;
    if (!url) return (flatImg = null);
    const img = new Image();
    img.onload = () => (flatImg = img);
    img.src = url;
  });

  $effect(() => {
    if (!sourceImage) return (srcImg = null);
    const img = new Image();
    img.onload = () => (srcImg = img);
    img.src = sourceImage;
  });

  $effect(() => {
    if (!selImage) return (selImg = null);
    const img = new Image();
    img.onload = () => (selImg = img);
    img.src = selImage;
  });

  $effect(() => {
    // Zależności rysowania.
    void [w, h, scale, center, view, fabric, selected, flatImg, srcImg, selImg, hoop, dc];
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

  function draw() {
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext("2d");
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const g = ctx.createLinearGradient(0, 0, 0, h);
    g.addColorStop(0, "#3f3f3f");
    g.addColorStop(1, "#303030");
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);

    if (view === "original") {
      const r = origRect();
      if (!r) return;
      // Szachownica pod przezroczystością (wymazane tło).
      if (!checker) {
        const c = document.createElement("canvas");
        c.width = c.height = 16;
        const cc = c.getContext("2d");
        cc.fillStyle = "#555";
        cc.fillRect(0, 0, 16, 16);
        cc.fillStyle = "#777";
        cc.fillRect(0, 0, 8, 8);
        cc.fillRect(8, 8, 8, 8);
        checker = ctx.createPattern(c, "repeat");
      }
      ctx.fillStyle = checker;
      ctx.fillRect(r.x, r.y, r.w, r.h);
      ctx.imageSmoothingEnabled = scale < 2;
      ctx.drawImage(srcImg, r.x, r.y, r.w, r.h);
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

    if (view === "colors" && flatImg && out?.flat) {
      const f = out.flat;
      toMm();
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(flatImg, f.origin[0], f.origin[1], f.size_mm[0], f.size_mm[1]);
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
    ctx.restore();
    toPx();
    ctx.strokeStyle = "#8c8c8c";
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.roundRect(hx - 1.5, hy - 1.5, hw + 3, hh + 3, 10 * scale + 1.5);
    ctx.stroke();

    // Zaznaczony obiekt.
    const o = selected != null ? out?.objects?.[selected] : null;
    if (o) {
      const [x0, y0, x1, y1] = o.bbox;
      ctx.strokeStyle = "#ffa033";
      ctx.lineWidth = 1.5;
      ctx.setLineDash([5, 3]);
      ctx.strokeRect(tx + x0 * scale - 2, ty + y0 * scale - 2, (x1 - x0) * scale + 4, (y1 - y0) * scale + 4);
      ctx.setLineDash([]);
    }

    // Przesuwany obiekt: ramka w nowym miejscu.
    if (grabbing?.at) {
      const [x0, y0, x1, y1] = grabbing.bbox;
      const dx = grabbing.at[0] - grabbing.start[0], dy = grabbing.at[1] - grabbing.start[1];
      ctx.strokeStyle = "#fff";
      ctx.lineWidth = 1.5;
      ctx.setLineDash([4, 3]);
      ctx.strokeRect(tx + (x0 + dx) * scale, ty + (y0 + dy) * scale, (x1 - x0) * scale, (y1 - y0) * scale);
      ctx.setLineDash([]);
    }

    // Rysowany obiekt.
    if (draft?.length) {
      const pts = hoverMm ? [...draft, hoverMm] : draft;
      const S = ([x, y]) => [tx + x * scale, ty + y * scale];
      ctx.beginPath();
      for (const p of pts) ctx.lineTo(...S(p));
      ctx.lineCap = ctx.lineJoin = "round";
      if (tool === "fill") {
        ctx.closePath();
        ctx.fillStyle = "#ffa03333";
        ctx.fill();
      } else if (tool === "satin") {
        ctx.lineWidth = drawWidth * scale;
        ctx.strokeStyle = "#ffa03344";
        ctx.stroke();
      }
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = "#ffa033";
      ctx.setLineDash(tool === "running" ? [6, 4] : []);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = "#fff";
      for (const p of draft) {
        const [x, y] = S(p);
        ctx.fillRect(x - 3, y - 3, 6, 6);
      }
    }
  }

  // ---- interakcja ----
  let drag = $state(null);

  const pos = (e) => {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  const toWorld = (mx, my) => [(mx - center.x) / scale + wc.x, (my - center.y) / scale + wc.y];

  // Ustawia zoom tak, żeby punkt ekranu (mx, my) został w miejscu.
  function setZoom(z, mx = w / 2, my = h / 2) {
    z = Math.max(fitZoom * 0.2, Math.min(fitZoom * 64, z));
    const [wx, wy] = toWorld(mx, my);
    cur.pan = { x: mx - (wx - wc.x) * z - w / 2, y: my - (wy - wc.y) * z - h / 2 };
    cur.zoom = z;
  }

  function wheel(e) {
    e.preventDefault();
    const [mx, my] = nav.zoomToMouse ? pos(e) : [w / 2, h / 2];
    setZoom(scale * Math.exp(-e.deltaY * 0.0015 * (nav.invertWheel ? -1 : 1)), mx, my);
  }

  function down(e) {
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
  function frac(e) {
    const [mx, my] = pos(e), o = origRect();
    return o ? [(mx - o.x) / o.w, (my - o.y) / o.h] : [0, 0];
  }

  // Shift = dodaj, Alt/Ctrl = odejmij.
  const selMode = (e) => (e.shiftKey ? "add" : e.altKey || e.ctrlKey ? "sub" : "replace");

  function move(e) {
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
    if (drag && !drag.moved && isDraw && (drag.button === 0 || drag.button === 2)) {
      const right = drag.button === 2;
      drag = null;
      if (right) return finishDraw();
      const now = performance.now();
      const dbl = now - lastClick.t < 350 && Math.hypot(e.clientX - lastClick.x, e.clientY - lastClick.y) < 6;
      lastClick = { t: now, x: e.clientX, y: e.clientY };
      if (dbl) return finishDraw();
      (draft ??= []).push(toWorld(...pos(e)));
      hoverMm = null;
      return draw();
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

  export function drawing() {
    return !!draft;
  }

  export function popPoint() {
    draft?.pop();
    if (!draft?.length) draft = null;
    draw();
  }

  export function finishDraw() {
    const pts = draft;
    draft = hoverMm = null;
    draw();
    if (pts && pts.length >= (tool === "fill" ? 3 : 2)) ondraw?.(tool, pts);
  }

  export function cancel() {
    grabbing = null;
    draft = hoverMm = null;
    lasso = null;
    stroke = null;
    drag = null;
    draw();
  }

  const zoomPct = $derived(Math.round((scale / (isOrig ? 1 : oneToOne)) * 100));
</script>

<div class="vp" bind:this={wrap} onpointerenter={() => onhover?.()} onpointerleave={() => { hoverPt = null; draw(); }} role="presentation">
  <canvas bind:this={canvas} style="width:{w}px;height:{h}px" onwheel={wheel} onpointerdown={down} onpointermove={move}
    onpointerup={up} oncontextmenu={(e) => e.preventDefault()} class:pick={(isOrig && tool !== "pick") || isDraw} class:brush={isOrig && tool === "eraser"}
    class:panning={drag?.mode === "pan" && drag.moved}></canvas>
  <div class="overlay">
    <div>{view === "stitches" ? "Haft" : view === "colors" ? "Kolory" : "Oryginał"}</div>
    {#if view !== "original"}
      <div class="dim">{hoop.name}</div>
      {#if isDraw}<div class="dim">Klik dodaje punkt · Enter, dwuklik lub prawy kończy · Backspace cofa punkt · Esc anuluje</div>{/if}
      {#if out?.stitches}
        <div class="dim">Wzór {out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</div>
      {/if}
      <div class="dim">Skala {zoomPct}%</div>
    {:else if !sourceImage}
      <div class="dim">Brak obrazu</div>
    {:else}
      <div class="dim">Skala {zoomPct}%</div>
      <div class="dim">{tool === "wand" ? "Różdżka: kliknij obszar · Shift dodaj · Alt odejmij"
        : tool === "lasso" ? "Lasso: obrysuj obszar · Shift dodaj · Alt odejmij"
        : tool === "pipette" ? "Pipeta: kliknij tło, żeby go nie wyszywać"
        : tool === "eraser" ? "Gumka: przeciągnij, żeby wymazać piksele · Ctrl+Z cofa"
        : "Wybierz różdżkę lub lasso (W), żeby zaznaczyć obszar"}</div>
    {/if}
  </div>
  {#if !sourceImage}
    <div class="empty">
      <Icon name="hoop" size={48} />
      <div>Otwórz zdjęcie, logo albo plik SVG</div>
      <div class="dim small">Ctrl+O · albo przeciągnij plik na ikonę programu</div>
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
  .overlay {
    position: absolute;
    top: 10px;
    left: 12px;
    pointer-events: none;
    text-shadow: 0 1px 2px #000;
    line-height: 1.5;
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
