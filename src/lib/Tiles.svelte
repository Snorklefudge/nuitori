<script lang="ts" generics="V extends string">
  // Wybór ściegu z obrazków zamiast listy rozwijanej.
  import { SWATCHES } from "./swatches.ts";
  let { value, options, cols = 4, onchange }: { value: V; options: { value: V; label: string; short?: string }[]; cols?: number; onchange: (v: V) => void } = $props();
</script>

<div class="tiles" style="grid-template-columns: repeat({cols}, minmax(0, 1fr))">
  {#each options as o (o.value)}
    <button class="tile" class:on={o.value === value} title={o.label} onclick={() => o.value !== value && onchange(o.value)}>
      <svg viewBox="0 0 56 32" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">{@html SWATCHES[o.value] ?? ""}</svg>
      <span>{o.short ?? o.label}</span>
    </button>
  {/each}
</div>

<style>
  .tiles { display: grid; gap: 4px; }
  .tile { display: flex; flex-direction: column; align-items: stretch; gap: 3px; height: auto; padding: 4px 4px 3px; background: var(--widget-dark); border: 1px solid #0000; border-radius: 5px; font-size: 10.5px; line-height: 1.2; color: var(--text); }
  .tile:hover { background: #292929; }
  .tile.on { background: var(--row-sel); border-color: #b4b4b4; }
  svg { width: 100%; display: block; border-radius: 2px; color: #c9ced6; }
  .tile.on svg { color: #fff; }
  span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: center; margin: 0 -3px; font-size: 10px; }
</style>
