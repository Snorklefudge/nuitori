<script lang="ts">
  // Zawsze na wierzchu: od materiału i tamborka zależy cały wynik haftu.
  import { t } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import Dropdown from "./Dropdown.svelte";
  import { HOOPS, PRESETS } from "./constants.ts";
  import type { Output } from "./types.ts";
  let { out, fits, machine, applyPreset, preset = $bindable(), hoopIdx = $bindable() }: {
    out: Output | null; fits: boolean; machine: string; applyPreset: (i: number) => void; preset: number; hoopIdx: number;
  } = $props();
</script>

<div class="always">
  <div class="chip" title={t("Materiał: ustawia gęstość, kompensację i podkład")}><Icon name="shirt" size={13} />
    <Dropdown bind:value={preset} options={PRESETS.map((p, i) => ({ value: i, label: p.name }))} onchange={applyPreset} /></div>
  <div class="chip" title={t("Tamborek")}><Icon name="hoop" size={13} />
    <Dropdown bind:value={hoopIdx} options={HOOPS.map((h, i) => ({ value: i, label: h.name, short: `${h.w} × ${h.h}`, m: h.m })).filter((h) => h.m === machine || h.value === hoopIdx)} /></div>
  {#if out?.stitches}
    <span class="size" class:bad={!fits} title={fits ? t("Rozmiar haftu po uszyciu") : t("Wzór nie mieści się w tamborku")}>{out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</span>
  {/if}
</div>

<style>
  .always { display: flex; align-items: center; gap: 6px; margin-left: 8px; min-width: 0; }
  .chip { display: flex; align-items: center; gap: 4px; color: var(--text-dim); max-width: 190px; min-width: 0; }
  .size { padding: 0 4px; white-space: nowrap; }
  .size.bad { color: #f07a5a; font-weight: 600; }
</style>
