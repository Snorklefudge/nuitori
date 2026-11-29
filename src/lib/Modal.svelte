<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Snippet } from "svelte";
  let { title, onclose, children, width = 520 }: { title: string; onclose: () => void; children: Snippet; width?: number } = $props();
</script>

<!-- Esc zamyka okno (chyba że ktoś już obsłużył klawisz, np. przypisywanie skrótu). -->
<svelte:window onkeydown={(e) => { if (e.code === "Escape" && !e.defaultPrevented) { e.preventDefault(); onclose(); } }} />

<div class="back" onpointerdown={onclose} role="presentation">
  <div class="win" style="width:{width}px" onpointerdown={(e) => e.stopPropagation()} role="dialog" tabindex="-1">
    <header>
      <span>{title}</span>
      <button class="flat" onclick={onclose}><Icon name="close" size={14} /></button>
    </header>
    <div class="content">{@render children()}</div>
  </div>
</div>

<style>
  .back {
    position: fixed;
    inset: 0;
    background: #0008;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
  }
  .win {
    background: var(--area);
    border: 1px solid var(--line-2);
    border-radius: 8px;
    box-shadow: 0 16px 48px #000c;
    max-height: 86vh;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 6px 6px 12px;
    background: var(--header);
    border-radius: 8px 8px 0 0;
    font-weight: 600;
  }
  .content {
    padding: 12px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
</style>
