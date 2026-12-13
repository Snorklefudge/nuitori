<script lang="ts">
  import Icon from "./Icon.svelte";
  let { checked = $bindable(), label, onchange }: { checked: boolean; label: string; onchange?: (v: boolean) => void } = $props();
</script>

<button class="check flat" onclick={() => { checked = !checked; onchange?.(checked); }}>
  <span class="box" class:on={checked}>{#if checked}<Icon name="check" size={11} />{/if}</span>
  {label}
</button>

<style>
  .check {
    justify-content: flex-start;
    padding: 3px 2px;
    gap: 8px;
    height: auto;
    min-height: 22px;
    white-space: normal;
    text-align: left;
  }
  .box {
    flex: none;
    width: 15px;
    height: 15px;
    border-radius: 3px;
    background: var(--widget);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .box.on {
    background: var(--accent);
  }
</style>
