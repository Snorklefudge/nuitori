<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Snippet } from "svelte";
  // badge: liczba po prawej w nagłówku; actions: przyciski w nagłówku (poza przyciskiem zwijania).
  let { title, open = true, badge = "", actions, children }: { title: string; open?: boolean; badge?: string; actions?: Snippet; children: Snippet } = $props();
  let isOpen = $state(open);
</script>

<section class="panel">
  <div class="headrow">
    <button class="head flat" onclick={() => (isOpen = !isOpen)}>
      <span class="tri" class:open={isOpen}><Icon name="chevron" size={12} /></span>
      <span class="ttl">{title}</span>
      {#if badge}<span class="badge">{badge}</span>{/if}
    </button>
    {#if actions}<span class="acts">{@render actions()}</span>{/if}
  </div>
  {#if isOpen}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  .panel {
    background: var(--panel);
    border-radius: 6px;
    margin: 0 0 4px;
    overflow: hidden;
  }
  .headrow {
    display: flex;
    background: var(--panel-head);
  }
  .ttl {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .badge {
    margin-left: auto;
    font-weight: 400;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
  }
  .acts {
    display: flex;
    align-items: center;
    padding-right: 3px;
  }
  .head {
    flex: 1;
    min-width: 0;
    width: 100%;
    height: 26px;
    justify-content: flex-start;
    border-radius: 0;
    font-weight: 600;
    background: var(--panel-head);
    gap: 4px;
    padding: 0 6px;
  }
  .tri {
    display: inline-flex;
    transition: transform 0.12s;
    color: var(--text-dim);
  }
  .tri.open {
    transform: rotate(90deg);
  }
  .body {
    padding: 8px 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
</style>
