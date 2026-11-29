<script lang="ts">
  // Menu „pływające” (position: fixed) przypięte pod elementem `anchor` — nie przycinają go panele z overflow.
  import type { Snippet } from "svelte";
  let { anchor, open = $bindable(), minWidth = 0, children }: { anchor: HTMLElement | undefined; open: boolean; minWidth?: number; children: Snippet } = $props();
  let pos: { left: number; top: number | null; bottom?: number | null; width: number; maxH: number } = $state({ left: 0, top: 0, width: 0, maxH: 300 });

  let box: HTMLElement | undefined = $state();
  // Pole wyszukiwania dostaje fokus od razu (autofocus nie działa w elemencie wstawionym po kliknięciu).
  $effect(() => {
    if (open && box) requestAnimationFrame(() => box?.querySelector<HTMLInputElement>("input")?.focus());
  });
  $effect(() => {
    if (!open || !anchor) return;
    const r = anchor.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 200 && above > below;
    pos = {
      left: Math.min(r.left, window.innerWidth - Math.max(r.width, minWidth) - 8),
      top: up ? null : r.bottom + 2,
      bottom: up ? window.innerHeight - r.top + 2 : null,
      width: Math.max(r.width, minWidth),
      maxH: Math.min(360, up ? above : below),
    };
  });
</script>

<svelte:window onpointerdown={() => (open = false)} onresize={() => (open = false)}
  onkeydowncapture={(e) => { if (open && e.code === "Escape") { e.preventDefault(); e.stopPropagation(); open = false; } }} />

{#if open}
  <div class="pop" bind:this={box} role="presentation" onpointerdown={(e) => e.stopPropagation()}
    style="left:{pos.left}px;{pos.top != null ? `top:${pos.top}px` : `bottom:${pos.bottom}px`};width:{pos.width}px;max-height:{pos.maxH}px">
    {@render children()}
  </div>
{/if}

<style>
  .pop {
    position: fixed;
    z-index: 200;
    background: var(--popup);
    border: 1px solid var(--line-2);
    border-radius: 6px;
    padding: 4px;
    box-shadow: 0 8px 24px #000a;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
</style>
