<script lang="ts">
  // Menu kontekstowe w miejscu kursora (jak PPM w Blenderze). Pozycje: { label, key?, fn?, dis?, sub? } albo null (separator).
  import type { MenuItem } from "./types.ts";
  let { x, y, title = "", items, onclose }: { x: number; y: number; title?: string; items: MenuItem[]; onclose: () => void } = $props();
  let open: number | null = $state(null); // indeks pozycji z otwartym podmenu
  let el: HTMLElement | undefined = $state();
  let pos = $state({ left: 0, top: 0 });

  $effect(() => {
    // Nie wychodzi poza okno.
    const r = el?.getBoundingClientRect();
    if (!r) return;
    pos = { left: Math.min(x, window.innerWidth - r.width - 6), top: Math.min(y, window.innerHeight - r.height - 6) };
  });

  function pick(it: NonNullable<MenuItem>) {
    if (it.dis || it.sub) return;
    onclose();
    it.fn?.();
  }
</script>

<svelte:window onpointerdown={onclose} />

<div class="menu" bind:this={el} style="left:{pos.left}px;top:{pos.top}px" role="menu" tabindex="-1"
  onpointerdown={(e) => e.stopPropagation()} oncontextmenu={(e) => e.preventDefault()}>
  {#if title}<div class="title">{title}</div>{/if}
  {#each items as it, i}
    {#if it}
      <div class="wrap" role="presentation" onpointerenter={() => (open = it.sub ? i : null)}>
        <button class="flat item" disabled={it.dis} onclick={() => pick(it)}>
          <span>{it.label}</span>
          <span class="dim small">{it.sub ? "▸" : (it.key ?? "")}</span>
        </button>
        {#if it.sub && open === i}
          <div class="menu sub">
            {#each it.sub as s}
              {#if s}
                <button class="flat item" disabled={s.dis} onclick={() => pick(s)}><span>{s.label}</span><span class="dim small">{s.key ?? ""}</span></button>
              {:else}<div class="sep"></div>{/if}
            {/each}
          </div>
        {/if}
      </div>
    {:else}<div class="sep"></div>{/if}
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 300;
    min-width: 220px;
    background: var(--popup);
    border: 1px solid var(--line-2);
    border-radius: 6px;
    padding: 4px;
    box-shadow: 0 8px 24px #000a;
  }
  .sub {
    position: absolute;
    left: 100%;
    top: -4px;
    margin-left: 2px;
  }
  .wrap {
    position: relative;
  }
  .title {
    padding: 3px 8px 5px;
    font-weight: 600;
    color: var(--text-dim);
    font-size: 11px;
  }
  .item {
    width: 100%;
    justify-content: space-between;
    gap: 24px;
    height: 24px;
    padding: 0 8px;
  }
  .sep {
    height: 1px;
    background: var(--line);
    margin: 3px 4px;
  }
</style>
