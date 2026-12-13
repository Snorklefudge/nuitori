<script lang="ts">
  // Pasek boczny widoku (N) jak w Blenderze: pływające panele z pionowymi zakładkami przy prawej krawędzi.
  import { t, tb } from "./i18n.ts";
  import Panel from "./Panel.svelte";
  import NumField from "./NumField.svelte";
  import Check from "./Check.svelte";
  import * as C from "./curves.ts";
  import * as X from "./transform.ts";
  import Icon from "./Icon.svelte";
  import { specOf, respec } from "./shape.ts";
  import { closedShape, type BoolOp } from "./boolean.ts";
  import type { Obj, Hoop, Output, Vector, RefInfo } from "./types.ts";
  let { open = $bindable(), tab = $bindable(), width = $bindable(), obj, selected, selExtra = [], boolApply, hoop, out, split = $bindable(), showDensity = $bindable(),
    fabric = $bindable(), canSplit, moveObject, setVector, preview, fit, actual, refsSelected = [], setRefs, traceRef, full = true }: {
    full?: boolean;
    refsSelected?: RefInfo[]; setRefs: (p: Record<string, unknown>[], remove?: number[]) => void; traceRef: (id: number) => void;
    open: boolean; tab: string; width: number; obj: Obj | null | undefined; selected: number | null; hoop: Hoop; out: Output | null;
    selExtra?: number[]; boolApply: (op: BoolOp, keep: boolean) => void;
    split: boolean; showDensity: boolean; fabric: string; canSplit: boolean;
    moveObject: (i: number, dx: number, dy: number) => void; setVector: (i: number, v: Vector) => void; preview: (v: Vector | { translate: number[] } | null) => void; fit: () => void; actual: () => void;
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
  const TABS = [["item", t("Element")], ["view", t("Widok")], ["bool", t("Logiczne")]];
  const cx = $derived(obj ? (obj.bbox[0] + obj.bbox[2]) / 2 : 0);
  const cy = $derived(obj ? (obj.bbox[1] + obj.bbox[3]) / 2 : 0);

  // Obrót / skala / wymiary: tylko kształty wektorowe na warstwach haftu (jak G R S w widoku).
  const vec = $derived(obj?.vector && obj.layer !== 0 ? obj.vector : null);
  const rotV = $derived(X.rotOf(vec));
  const sc = $derived(X.scaleOf(vec));
  // Wymiary jak w Blenderze: w osiach obiektu (obrócony prostokąt 40 × 20 dalej ma 40 × 20).
  const box = $derived(obj && selected != null ? C.objectBox(obj, (out?.flat ?? []).filter((f) => f.obj === selected).flatMap((f) => f.rings)) : null);
  const bw = $derived(box?.w ?? (obj ? obj.bbox[2] - obj.bbox[0] : 0));
  const bh = $derived(box?.h ?? (obj ? obj.bbox[3] - obj.bbox[1] : 0));
  // live = w trakcie przeciągania pola. Pełny tryb: ściegi przeliczane na bieżąco (jeden krok cofania);
  // lekki (słabszy komputer, Ustawienia): w trakcie tylko obrys w widoku, ściegi po puszczeniu.
  // Stan z początku przeciągania (d0): położenie i wymiary z wyniku przychodzą z opóźnieniem — liczymy od niego.
  let d0: { v: Vector | null; cx: number; cy: number; bw: number; bh: number; sc: number[] } | null = null;
  const base = () => (d0 ??= { v: vec ? C.clone(vec) : null, cx, cy, bw, bh, sc: [...sc] });
  $effect(() => {
    void selected;
    d0 = null;
  });
  function put(v: Vector | null, live: boolean) {
    const b = d0;
    if (!live) d0 = null;
    if (live && !full) return preview(v);
    preview(null);
    // null = wartość jak na początku przeciągania: w pełnym trybie wracamy do stanu z początku.
    const target = v ?? (full ? b?.v : null);
    if (target && selected != null) setVector(selected, target);
  }
  function moved(v: Vector, dx: number, dy: number): Vector {
    const c = C.clone(v), sh = (p: number[]) => ((p[0] += dx), (p[1] += dy));
    c.pts.forEach(sh);
    c.rail?.pts.forEach(sh);
    c.subs?.forEach((s) => s.pts.forEach(sh));
    return c;
  }
  function setLoc(x: number | null, y: number | null, live = false) {
    const b = base(), dx = x == null ? 0 : x - b.cx, dy = y == null ? 0 : y - b.cy;
    if (b.v && !b.v.text) return put(moved(b.v, dx, dy), live);
    if (!live) d0 = null;
    if (live) preview({ translate: [dx, dy] });
    else if (Math.hypot(dx, dy) < 1e-6) preview(null);
    else moveObject(selected!, dx, dy);
  }
  const setRot = (deg: number, live = false) => vec && put(X.rotated(base().v ?? vec, deg), live);
  function setScale(i: number, val: number, live = false) {
    if (!vec) return;
    const ns = [...base().sc];
    ns[i] = val;
    put(X.scaled(base().v ?? vec, ns), live);
  }
  // Bryła: zmiana parametrów na żywo (przeciąganie pola = podgląd, puszczenie = zmiana).
  const spec = $derived(specOf(vec));
  const setSpec = (patch, live = false) => vec && put(respec(base().v ?? vec, patch), live);
  // Operacje logiczne: aktywny (zamknięty kształt) + pozostałe zaznaczone zamknięte kształty.
  const boolOthers = $derived(vec && closedShape(vec) ? selExtra.filter((i) => closedShape(out?.objects[i]?.vector)) : []);
  let boolKeep = $state(false);
  const BOOL_UI: [BoolOp, string, string][] = [
    ["union", "b_union", t("Suma — połącz w jeden kształt")],
    ["difference", "b_diff", t("Różnica — wytnij pozostałe zaznaczone z aktywnego")],
    ["intersection", "b_inter", t("Część wspólna — zostaw tylko nakładanie")],
    ["xor", "b_xor", t("Wykluczenie — wszystko poza nakładaniem")],
  ];
  function setDim(axis: "x" | "y", val: number, live = false) {
    const b = base(), old = axis === "x" ? b.bw : b.bh;
    if (old < 0.05 || val <= 0) return put(null, live);
    const i = axis === "x" ? 0 : 1;
    setScale(i, b.sc[i] * (val / old), live); // skala w osiach obiektu
  }
</script>

{#if open}
  <div class="sb" style:width="{width}px">
   <div class="sbin" role="presentation" onpointerdown={(e) => e.stopPropagation()}>
    <!-- Uchwyt szerokości tylko przy panelach — pusty obszar pod nimi należy do widoku -->
    <div class="grip" role="separator" onpointerdown={(e) => { e.stopPropagation(); if (e.button === 0) resize(e); }}></div>
    {#if tab === "item"}
      {#if obj && selected != null}
        <Panel title={t("Transformacja")}>
          <div class="kv small"><span class="dim">{tb(obj.name)}</span><span class="dim">{obj.stitches} {t("ściegów")}</span></div>
          <div class="grp">{t("Położenie")}</div>
          <NumField label="X" value={cx} def={0} slider={false} step={0.1} decimals={1} unit=" mm" onchange={(v) => setLoc(v, null, true)} oncommit={(v) => setLoc(v, null)} onresetall={() => setLoc(0, 0)} />
          <NumField label="Y" value={cy} def={0} slider={false} step={0.1} decimals={1} unit=" mm" onchange={(v) => setLoc(null, v, true)} oncommit={(v) => setLoc(null, v)} onresetall={() => setLoc(0, 0)} />
          {#if vec}
            <div class="grp">{t("Obrót")}</div>
            <NumField label="Z" value={rotV} def={0} slider={false} step={1} decimals={1} unit="°" onchange={(v) => setRot(v, true)} oncommit={(v) => setRot(v)} />
            <div class="grp">{t("Skala")}</div>
            <NumField label="X" value={sc[0]} def={1} slider={false} min={0.01} max={100} step={0.01} decimals={3} onchange={(v) => setScale(0, v, true)} oncommit={(v) => setScale(0, v)} onresetall={() => put(X.scaled(vec!, [1, 1]), false)} />
            <NumField label="Y" value={sc[1]} def={1} slider={false} min={0.01} max={100} step={0.01} decimals={3} onchange={(v) => setScale(1, v, true)} oncommit={(v) => setScale(1, v)} onresetall={() => put(X.scaled(vec!, [1, 1]), false)} />
          {/if}
          <div class="grp">{t("Wymiary")}</div>
          {#if vec}
            <NumField label="X" value={bw} slider={false} min={0.1} max={1000} step={0.1} decimals={1} unit=" mm" onchange={(v) => setDim("x", v, true)} oncommit={(v) => setDim("x", v)} />
            <NumField label="Y" value={bh} slider={false} min={0.1} max={1000} step={0.1} decimals={1} unit=" mm" onchange={(v) => setDim("y", v, true)} oncommit={(v) => setDim("y", v)} />
          {:else}
            <div class="kv"><span class="dim">X</span><span>{bw.toFixed(1)} mm</span></div>
            <div class="kv"><span class="dim">Y</span><span>{bh.toFixed(1)} mm</span></div>
          {/if}
        </Panel>
        {#if spec}
          <Panel title={spec.kind === "star" ? t("Gwiazda") : t("Wielokąt")}>
            {#if spec.kind === "star"}
              <NumField label={t("Ramiona")} value={spec.points} min={3} max={24} onchange={(v) => setSpec({ points: v }, true)} oncommit={(v) => setSpec({ points: v })} />
              <NumField label={t("Wcięcie")} value={spec.inner} min={5} max={95} unit=" %" onchange={(v) => setSpec({ inner: v }, true)} oncommit={(v) => setSpec({ inner: v })} />
            {:else}
              <NumField label={t("Boki")} value={spec.sides} min={3} max={24} onchange={(v) => setSpec({ sides: v }, true)} oncommit={(v) => setSpec({ sides: v })} />
            {/if}
            <div class="dim small">{t("Przeciągnij pole — kształt zmienia się na żywo.")}</div>
          </Panel>
        {/if}
      {:else if refsSelected.length}
        {@const r = refsSelected[refsSelected.length - 1]}
        {@const all = (p: Record<string, unknown>) => setRefs(refsSelected.map((q) => ({ id: q.id, ...p })))}
        <Panel title={t("Obraz")}>
          <div class="kv small"><span class="dim">{refsSelected.length > 1 ? t("Obrazy ({0})", String(refsSelected.length)) : r.name}</span></div>
          {#if refsSelected.length === 1}
            <div class="grp">{t("Położenie")}</div>
            <NumField label="X" value={r.x} slider={false} step={0.1} decimals={1} unit=" mm" onchange={(v) => setRefs([{ id: r.id, x: v }])} />
            <NumField label="Y" value={r.y} slider={false} step={0.1} decimals={1} unit=" mm" onchange={(v) => setRefs([{ id: r.id, y: v }])} />
            <div class="grp">{t("Obrót")}</div>
            <NumField label="Z" value={r.rot} def={0} slider={false} step={1} decimals={1} unit="°" onchange={(v) => setRefs([{ id: r.id, rot: v }])} />
            <div class="grp">{t("Wymiary")}</div>
            <NumField label="X" value={r.w} slider={false} min={1} max={2000} step={0.5} decimals={1} unit=" mm" onchange={(v) => setRefs([{ id: r.id, w: v }])} />
            <NumField label="Y" value={r.h} slider={false} min={1} max={2000} step={0.5} decimals={1} unit=" mm" onchange={(v) => setRefs([{ id: r.id, w: (r.w * v) / r.h }])} />
          {/if}
          <div class="grp">{t("Wygląd")}</div>
          <NumField label={t("Krycie")} value={Math.round(r.opacity * 100)} min={5} max={100} step={5} unit=" %" onchange={(v) => all({ opacity: v / 100 })} />
          <Check checked={r.top} label={t("Nad haftem")} onchange={(v) => all({ top: v })} />
          <Check checked={r.locked} label={t("Zablokowany")} onchange={(v) => all({ locked: v })} />
          <div class="btns">
            {#if refsSelected.length === 1}<button onclick={() => traceRef(r.id)}><Icon name="v_stitch" size={14} />{t("Konwertuj na haft…")}</button>{/if}
            <button onclick={() => setRefs([], refsSelected.map((q) => q.id))}><Icon name="trash" size={14} />{t("Usuń")}</button>
          </div>
        </Panel>
      {:else}
        <div class="dim pad small">{t("Nic nie zaznaczono")}</div>
      {/if}
    {:else if tab === "bool"}
      <Panel title={t("Operacje logiczne")}>
        {#if boolOthers.length}
          <div class="kv small"><span class="dim">{t("Aktywny")}</span><span>{tb(obj!.name)}</span></div>
          <div class="dim small">{t("+ {0} zaznaczonych", String(boolOthers.length))}</div>
          <div class="bools">
            {#each BOOL_UI as [op, icon, tip]}
              <button class="bool" title={tip} onclick={() => boolApply(op, boolKeep)}><Icon name={icon} size={22} /><span class="small">{tip.split(" — ")[0]}</span></button>
            {/each}
          </div>
          <Check bind:checked={boolKeep} label={t("Zostaw pozostałe obiekty")} />
        {:else}
          <div class="dim small">{t("Zaznacz zamknięty kształt, potem Shift+klik kolejne (w widoku albo na liście). Wynik trafia do aktywnego — ostatnio klikniętego.")}</div>
        {/if}
      </Panel>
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
  .sbin {
    position: relative;
    pointer-events: auto;
    display: flex;
    flex-direction: column;
    gap: var(--gs);
    min-width: 0;
  }
  .sb :global(.panel) {
    min-width: 0;
  }
  .btns { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
  .btns button { flex: 1 1 auto; min-width: 0; }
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
  .bools { display: grid; grid-template-columns: repeat(auto-fill, minmax(62px, 1fr)); gap: 4px; margin: 4px 0; }
  .bool { flex-direction: column; height: auto; padding: 6px 2px; gap: 3px; white-space: normal; line-height: 1.1; min-width: 0; overflow-wrap: anywhere; text-align: center; }
  .grp {
    font-size: 11.5px;
    color: var(--text-dim);
    margin: 4px 0 -2px;
  }
  .grip {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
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
