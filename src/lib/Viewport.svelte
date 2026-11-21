<script>
  // Płótno w milimetrach: tamborek z materiałem, ściegi rysowane wektorowo (ostre przy każdym zoomie).
  // Kółko = zoom wokół kursora, przeciąganie = przesuwanie, klik = wybór obiektu, Home = dopasuj.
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
  } = $props();

  let canvas;
  let wrap;
  let w = $state(800);
  let h = $state(600);
  let zoom = $state(null); // px/mm; null = dopasuj
  let pan = $state({ x: 0, y: 0 });
  let paths = [];
  let flatImg = $state(null);
  let srcImg = $state(null);

  const fitZoom = $derived(Math.min((w - 40) / hoop.w, (h - 40) / hoop.h));
  const scale = $derived(zoom ?? fitZoom);
  const center = $derived({ x: w / 2 + pan.x, y: h / 2 + pan.y });
  const dc = $derived.by(() => {
    const objs = out?.objects?.filter((o) => o.visible) ?? [];
    if (!objs.length) return { x: 0, y: 0 };
    const b = objs.reduce((a, o) => [Math.min(a[0], o.bbox[0]), Math.min(a[1], o.bbox[1]), Math.max(a[2], o.bbox[2]), Math.max(a[3], o.bbox[3])], [1e9, 1e9, -1e9, -1e9]);
    return { x: (b[0] + b[2]) / 2, y: (b[1] + b[3]) / 2 };
  });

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
    // Zależności rysowania.
    void [w, h, scale, center, view, fabric, selected, flatImg, srcImg, hoop, dc];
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
    const s = Math.min((w - 40) / srcImg.width, (h - 40) / srcImg.height);
    const rw = srcImg.width * s, rh = srcImg.height * s;
    return { x: (w - rw) / 2, y: (h - rh) / 2, w: rw, h: rh };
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
      if (r) ctx.drawImage(srcImg, r.x, r.y, r.w, r.h);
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
  }

  // ---- interakcja ----
  let drag = null;

  function wheel(e) {
    e.preventDefault();
    if (view === "original") return;
    const r = canvas.getBoundingClientRect();
    const mx = e.clientX - r.left, my = e.clientY - r.top;
    const z = Math.max(0.5, Math.min(80, scale * Math.exp(-e.deltaY * 0.0015)));
    const mmx = (mx - center.x) / scale + dc.x, mmy = (my - center.y) / scale + dc.y;
    pan = { x: mx - (mmx - dc.x) * z - w / 2, y: my - (mmy - dc.y) * z - h / 2 };
    zoom = z;
  }

  function down(e) {
    canvas.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, px: pan.x, py: pan.y, moved: false, button: e.button };
  }

  function move(e) {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (Math.hypot(dx, dy) > 3) drag.moved = true;
    if (drag.moved && view !== "original") pan = { x: drag.px + dx, y: drag.py + dy };
  }

  function up(e) {
    if (drag && !drag.moved && drag.button === 0) {
      const r = canvas.getBoundingClientRect();
      const mx = e.clientX - r.left, my = e.clientY - r.top;
      if (view === "original") {
        const o = origRect();
        if (o) onsample?.((mx - o.x) / o.w, (my - o.y) / o.h);
      } else {
        onpick?.((mx - center.x) / scale + dc.x, (my - center.y) / scale + dc.y);
      }
    }
    drag = null;
  }

  export function fit() {
    zoom = null;
    pan = { x: 0, y: 0 };
  }

  export function actual() {
    zoom = oneToOne;
    pan = { x: 0, y: 0 };
  }

  const zoomPct = $derived(Math.round((scale / oneToOne) * 100));
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Home") fit(); }} />

<div class="vp" bind:this={wrap}>
  <canvas bind:this={canvas} style="width:{w}px;height:{h}px" onwheel={wheel} onpointerdown={down} onpointermove={move}
    onpointerup={up} oncontextmenu={(e) => e.preventDefault()} class:pick={view === "original"}></canvas>
  <div class="overlay">
    <div>{view === "stitches" ? "Haft" : view === "colors" ? "Kolory" : "Oryginał"}</div>
    {#if view !== "original"}
      <div class="dim">{hoop.name}</div>
      {#if out?.stitches}
        <div class="dim">Wzór {out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</div>
      {/if}
      <div class="dim">Skala {zoomPct}%</div>
    {:else if !sourceImage}
      <div class="dim">Brak obrazu</div>
    {:else}
      <div class="dim">Kliknij tło, żeby go nie wyszywać</div>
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
  canvas:active {
    cursor: grabbing;
  }
  canvas.pick {
    cursor: crosshair;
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
