<script lang="ts">
  // Pasek boczny widoku (N) jak w Blenderze: pływające panele z pionowymi zakładkami przy prawej krawędzi.
  import { t, tb } from "./i18n.ts";
  import Panel from "./Panel.svelte";
  import NumField from "./NumField.svelte";
  import Check from "./Check.svelte";
  import * as C from "./curves.ts";
  import type { Obj, Hoop, Output, Vector } from "./types.ts";
  let { open = $bindable(), tab = $bindable(), width = $bindable(), obj, selected, hoop, out, split = $bindable(), showDensity = $bindable(),
    fabric = $bindable(), canSplit, moveObject, setVector, preview, fit, actual }: {
    open: boolean; tab: string; width: number; obj: Obj | null | undefined; selected: number | null; hoop: Hoop; out: Output | null;
    split: boolean; showDensity: boolean; fabric: string; canSplit: boolean;
    moveObject: (i: number, dx: number, dy: number) => void; setVector: (i: number, v: Vector) => void; preview: (v: Vector | null) => void; fit: () => void; actual: () => void;
  } = $props();
  // Szerokość przeciąganiem lewej krawędzi (jak region w Blenderze); zwężony poniżej minimum — chowa się.
  // Jak region w Blenderze: przeciąganie trwa do puszczenia LPM — zwężony poniżej progu chowa się,
  // ale dalsze przeciąganie w lewo pokazuje go znowu; dopiero puszczenie zatwierdza stan.
  const MIN = 180, HIDE = 110;
  function resize(e: PointerEvent, fromClosed = false) {
    const x0 = e.clientX, w0 = fromClosed ? 0 : width, keep = width;
    const maxW = Math.max(MIN, ((e.currentTarget as HTMLElement).closest(".split")?.clientWidth ?? 900) - 140);
    let moved = false;
    const move = (ev: PointerEvent) => {
      const w = w0 + x0 - ev.clientX;
      if (Math.abs(ev.clientX - x0) > 3) moved = true;
      if (!moved) return;
      if (w < HIDE) open = false;
      else {
        open = true;
        width = Math.min(maxW, Math.max(MIN, w));
      }
    };
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      if (!open) width = keep; // schowany — następne otwarcie w poprzedniej szerokości
      dragging = false;
      if (moved) {
        noClick = true; // klik po przeciągnięciu zakładki nie przełącza panelu
        setTimeout(() => (noClick = false));
      }
    };
    dragging = true;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  }
  let dragging = $state(false);
  let noClick = false;
  const TABS = [["item", t("Element")], ["view", t("Widok")]];
  const cx = $derived(obj ? (obj.bbox[0] + obj.bbox[2]) / 2 : 0);
  const cy = $derived(obj ? (obj.bbox[1] + obj.bbox[3]) / 2 : 0);

  // Obrót / skala / wymiary: tylko kształty wektorowe na warstwach haftu (jak G R S w widoku).
  const vec = $derived(obj?.vector && obj.layer !== 0 ? obj.vector : null);
  const letter = $derived(!!vec?.text?.font.startsWith("✿ ")); // napis czcionką haftu: obrót = kąt napisu, skala = wysokość liter (panel Obiekt)
  const rotV = $derived(vec ? (letter ? C.normDeg(-(vec.text!.angle ?? 0)) : (vec.rot ?? 0)) : 0);
  const sc = $derived(vec?.scale ?? [1, 1]);
  // Wymiary jak w Blenderze: w osiach obiektu (obrócony prostokąt 40 × 20 dalej ma 40 × 20).
  const box = $derived(obj && selected != null ? C.objectBox(obj, (out?.flat ?? []).filter((f) => f.obj === selected).flatMap((f) => f.rings)) : null);
  const bw = $derived(box?.w ?? (obj ? obj.bbox[2] - obj.bbox[0] : 0));
  const bh = $derived(box?.h ?? (obj ? obj.bbox[3] - obj.bbox[1] : 0));
  // Środek = średnia punktów kontrolnych — nie zmienia się przy obrocie i skali (obrót tam i z powrotem wraca w to samo miejsce).
  const pivot = (v: Vector) => {
    const ps = C.curves(v).flatMap((cv) => cv.pts);
    return ps.reduce((a, p) => [a[0] + p[0] / ps.length, a[1] + p[1] / ps.length], [0, 0]) as [number, number];
  };
  // live = w trakcie przeciągania pola: tylko podgląd w widoku (preview); puszczenie = zmiana w projekcie.
  function apply(m: number[], patch: (v: Vector) => void, live: boolean) {
    if (!vec || selected == null) return;
    const v = C.linearXf(vec, pivot(vec), m);
    patch(v);
    if (live) preview(v);
    else setVector(selected, v);
  }
  const noChange = (live: boolean) => { if (!live) preview(null); };
  function setLoc(axis: 0 | 1, val: number, live = false) {
    const d = val - (axis ? cy : cx);
    if (live) {
      if (vec) preview(C.linearXf(vec, [axis ? 0 : d, axis ? d : 0], [1, 0, 0, 1]));
    } else if (Math.abs(d) < 1e-6) noChange(live);
    else moveObject(selected!, axis ? 0 : d, axis ? d : 0);
  }
  function setRot(deg: number, live = false) {
    const a = (-(deg - rotV) * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a);
    if (Math.abs(deg - rotV) > 1e-6) apply([c, -s, s, c], (v) => (v.rot = C.normDeg(deg)), live);
    else noChange(live);
  }
  function setScale(i: number, val: number, live = false) {
    const ns = [...sc];
    ns[i] = val;
    if (Math.abs(val - sc[i]) < 1e-6 || !sc[i]) return noChange(live);
    apply(C.scaleInFrame(rotV, ns[0] / sc[0], ns[1] / sc[1]), (v) => (v.scale = ns.map((x) => +x.toFixed(4)) as [number, number]), live);
  }
  function setDim(axis: "x" | "y", val: number, live = false) {
    const old = axis === "x" ? bw : bh;
    if (old < 0.05 || val <= 0 || Math.abs(val - old) < 1e-6) return noChange(live);
    const i = axis === "x" ? 0 : 1;
    setScale(i, sc[i] * (val / old), live); // skala w osiach obiektu
  }
</script>

{#if open}
  <div class="grip" style:right="{26 + width - 3}px" role="separator" onpointerdown={(e) => { e.stopPropagation(); if (e.button === 0) resize(e); }}></div>
  <div class="sb" style:width="{width}px" role="presentation" onpointerdown={(e) => e.stopPropagation()}>
    {#if tab === "item"}
      {#if obj && selected != null}
        <Panel title={t("Transformacja")}>
          <div class="dim small">{tb(obj.name)}</div>
          <div class="grp">{t("Położenie")}</div>
          <NumField label="X" value={cx} slider={false} step={0.1} decimals={1} unit=" mm" onchange={(v) => setLoc(0, v, true)} oncommit={(v) => setLoc(0, v)} />
          <NumField label="Y" value={cy} slider={false} step={0.1} decimals={1} unit=" mm" onchange={(v) => setLoc(1, v, true)} oncommit={(v) => setLoc(1, v)} />
          {#if vec}
            <div class="grp">{t("Obrót")}</div>
            <NumField label="Z" value={rotV} slider={false} step={1} decimals={1} unit="°" onchange={(v) => setRot(v, true)} oncommit={(v) => setRot(v)} />
            {#if !letter}
              <div class="grp">{t("Skala")}</div>
              <NumField label="X" value={sc[0]} slider={false} min={0.01} max={100} step={0.01} decimals={3} onchange={(v) => setScale(0, v, true)} oncommit={(v) => setScale(0, v)} />
              <NumField label="Y" value={sc[1]} slider={false} min={0.01} max={100} step={0.01} decimals={3} onchange={(v) => setScale(1, v, true)} oncommit={(v) => setScale(1, v)} />
            {/if}
          {/if}
        </Panel>
        <Panel title={t("Wymiary")}>
          {#if vec && !letter}
            <NumField label="X" value={bw} slider={false} min={0.1} max={1000} step={0.1} decimals={1} unit=" mm" onchange={(v) => setDim("x", v, true)} oncommit={(v) => setDim("x", v)} />
            <NumField label="Y" value={bh} slider={false} min={0.1} max={1000} step={0.1} decimals={1} unit=" mm" onchange={(v) => setDim("y", v, true)} oncommit={(v) => setDim("y", v)} />
          {:else}
            <div class="kv"><span class="dim">{t("Szerokość")}</span><span>{bw.toFixed(1)} mm</span></div>
            <div class="kv"><span class="dim">{t("Wysokość")}</span><span>{bh.toFixed(1)} mm</span></div>
          {/if}
          <div class="kv"><span class="dim">{t("Ściegi")}</span><span>{obj.stitches}</span></div>
        </Panel>
      {:else}
        <div class="dim pad small">{t("Nic nie zaznaczono")}</div>
      {/if}
    {:else}
      <Panel title={t("Widok")}>
        <div class="kv"><span class="dim">{t("Tamborek")}</span><span>{hoop.name}</span></div>
        <div class="kv"><span class="dim">{t("Materiał")}</span><input type="color" class="color" bind:value={fabric} /></div>
        <div class="row-inline"><button onclick={fit} style="flex:1">{t("Dopasuj")}</button><button onclick={actual} style="flex:1">1:1</button></div>
      </Panel>
      <Panel title={t("Nakładki")}>
        <Check bind:checked={showDensity} label={t("Za gęste miejsca")} />
        {#if canSplit}<Check bind:checked={split} label={t("Oryginał obok haftu")} />{/if}
      </Panel>
      {#if out?.stitches}
        <Panel title={t("Wzór")}>
          <div class="kv"><span class="dim">{t("Rozmiar")}</span><span>{out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</span></div>
          <div class="kv"><span class="dim">{t("Ściegi")}</span><span>{out.stitches}</span></div>
        </Panel>
      {/if}
    {/if}
  </div>
{/if}
{#if dragging}<div class="dragcover"></div>{/if}
<div class="sbtabs" role="presentation" onpointerdown={(e) => { e.stopPropagation(); if (!open && e.button === 0) resize(e, true); }}>
  {#each TABS as [id, label]}
    <button class="sbtab" class:on={open && tab === id} onclick={() => { if (noClick) return; tab = id; open = true; }}>{label}</button>
  {/each}
</div>

<style>
  .sb {
    position: absolute;
    top: 6px;
    right: 26px;
    bottom: 6px;
    overflow-y: auto;
    z-index: 5;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--gs);
    pointer-events: none; /* pusty obszar pod panelami przepuszcza kliknięcia do widoku */
  }
  .sb > :global(*) {
    pointer-events: auto;
  }
  .sb :global(.panel) {
    margin: 0;
    background: var(--float);
    backdrop-filter: blur(4px);
    flex: none;
  }
  .sb :global(.panel .head) {
    background: transparent;
  }
  .sb .pad {
    background: var(--float);
    border-radius: 6px;
  }
  .grp {
    font-size: 11.5px;
    color: var(--text-dim);
    margin: 4px 0 -2px;
  }
  .grip {
    position: absolute;
    top: 6px;
    bottom: 6px;
    width: 6px;
    z-index: 6;
    cursor: ew-resize;
    border-radius: 3px;
  }
  .grip:hover {
    background: #ffffff22;
  }
  .dragcover {
    position: fixed;
    inset: 0;
    z-index: 50;
    cursor: ew-resize;
  }
  .sbtabs {
    position: absolute;
    top: 6px;
    right: 2px;
    z-index: 5;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .sbtab {
    writing-mode: vertical-rl;
    height: auto;
    width: 21px;
    padding: 10px 0;
    font-size: 11.5px;
    justify-content: center;
    background: var(--area);
    border: none;
    border-radius: 0 4px 4px 0;
    color: var(--text-dim);
  }
  .sbtab.on {
    background: var(--panel);
    color: var(--text);
    box-shadow: inset 2px 0 0 var(--accent);
  }
</style>
