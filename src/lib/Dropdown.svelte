<script lang="ts" generics="V">
  import Icon from "./Icon.svelte";
  import Popup from "./Popup.svelte";
  let { value = $bindable(), options, onchange }: { value: V; options: { value: V; label: string; short?: string }[]; onchange?: (v: V) => void } = $props();
  let open = $state(false);
  let btn: HTMLElement | undefined = $state();
  const sel = $derived(options.find((o) => o.value === value));
  const current = $derived(sel?.short ?? sel?.label ?? "");

  function choose(v) {
    open = false;
    if (v !== value) {
      value = v;
      onchange?.(v);
    }
  }
</script>

<button class="btn" bind:this={btn} title={sel?.short ? sel.label : undefined} onpointerdown={(e) => e.stopPropagation()} onclick={() => (open = !open)}>
  <span class="cur">{current}</span>
  <Icon name="caret" size={12} />
</button>
<Popup anchor={btn} bind:open>
  <div class="list">
    {#each options as o}
      <button class="item flat" class:active={o.value === value} onclick={() => choose(o.value)}>{o.label}</button>
    {/each}
  </div>
</Popup>

<style>
  .btn {
    width: 100%;
    justify-content: space-between;
    background: var(--widget-dark);
  }
  .cur {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  .item {
    justify-content: flex-start;
    border-radius: 3px;
    flex: none;
  }
  .item.active {
    background: var(--accent);
  }
</style>
