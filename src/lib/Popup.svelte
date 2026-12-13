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
  // Po narysowaniu: menu szersze niż przycisk nie może wyjść poza okno.
  $effect(() => {
    if (!open || !box) return;
    void pos.top;
    requestAnimationFrame(() => {
      if (!box) return;
      const w = box.getBoundingClientRect().width;
      const left = Math.max(8, Math.min(pos.left, window.innerWidth - w - 8));
      if (left !== pos.left) pos.left = left;
    });
  });
  $effect(() => {
    if (!open || !anchor) return;
    const r = anchor.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 200 && above > below;
    pos = {
      left: Math.max(8, Math.min(r.left, window.innerWidth - Math.max(r.width, minWidth) - 8)),
      top: up ? null : r.bottom + 2,
      bottom: up ? window.innerHeight - r.top + 2 : null,
      width: Math.max(r.width, minWidth),
      maxH: Math.min(360, up ? above : below),
    };
  });
</script>

<svelte:window onpointerdown={(e) => { if (!anchor?.contains(e.target as Node)) open = false; }} onresize={() => (open = false)}
  onkeydowncapture={(e) => { if (open && e.code === "Escape") { e.preventDefault(); e.stopPropagation(); open = false; } }} />

{#if open}
  <div class="pop" bind:this={box} role="presentation" onpointerdown={(e) => e.stopPropagation()}
    style="left:{pos.left}px;{pos.top != null ? `top:${pos.top}px` : `bottom:${pos.bottom}px`};min-width:{pos.width}px;max-width:min(calc(100vw - 16px), 460px);max-height:{pos.maxH}px">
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
    width: max-content;
    overflow-x: hidden;
    overflow-y: auto;
  }
  /* Pole wyszukiwania zostaje na górze przy przewijaniu listy */
  .pop > :global(input[type="search"]) {
    position: sticky;
    top: -4px;
    z-index: 1;
    flex: none;
  }
</style>
