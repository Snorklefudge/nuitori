<script lang="ts">
  // Pasek boczny widoku (N) jak w Blenderze: pływające panele z pionowymi zakładkami przy prawej krawędzi.
  import { t, tb } from "./i18n.ts";
  import Panel from "./Panel.svelte";
  import NumField from "./NumField.svelte";
  import Check from "./Check.svelte";
  import type { Obj, Hoop, Output } from "./types.ts";
  let { open = $bindable(), tab = $bindable(), width = $bindable(), obj, selected, hoop, out, split = $bindable(), showDensity = $bindable(),
    fabric = $bindable(), canSplit, moveObject, fit, actual }: {
    open: boolean; tab: string; width: number; obj: Obj | null | undefined; selected: number | null; hoop: Hoop; out: Output | null;
    split: boolean; showDensity: boolean; fabric: string; canSplit: boolean;
    moveObject: (i: number, dx: number, dy: number) => void; fit: () => void; actual: () => void;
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
</script>

{#if open}
  <div class="grip" style:right="{26 + width - 3}px" role="separator" onpointerdown={(e) => { e.stopPropagation(); if (e.button === 0) resize(e); }}></div>
  <div class="sb" style:width="{width}px" role="presentation" onpointerdown={(e) => e.stopPropagation()}>
    {#if tab === "item"}
      {#if obj && selected != null}
        <Panel title={t("Położenie")}>
          <div class="dim small">{tb(obj.name)}</div>
          <NumField label="X" value={cx} slider={false} step={0.1} decimals={1} unit=" mm" oncommit={(v) => moveObject(selected!, v - cx, 0)} />
          <NumField label="Y" value={cy} slider={false} step={0.1} decimals={1} unit=" mm" oncommit={(v) => moveObject(selected!, 0, v - cy)} />
        </Panel>
        <Panel title={t("Wymiary")}>
          <div class="kv"><span class="dim">{t("Szerokość")}</span><span>{(obj.bbox[2] - obj.bbox[0]).toFixed(1)} mm</span></div>
          <div class="kv"><span class="dim">{t("Wysokość")}</span><span>{(obj.bbox[3] - obj.bbox[1]).toFixed(1)} mm</span></div>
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
