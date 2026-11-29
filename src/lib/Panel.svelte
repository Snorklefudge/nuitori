<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Snippet } from "svelte";
  let { title, open = true, children }: { title: string; open?: boolean; children: Snippet } = $props();
  let isOpen = $state(open);
</script>

<section class="panel">
  <button class="head flat" onclick={() => (isOpen = !isOpen)}>
    <span class="tri" class:open={isOpen}><Icon name="chevron" size={12} /></span>
    {title}
  </button>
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
  .head {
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
