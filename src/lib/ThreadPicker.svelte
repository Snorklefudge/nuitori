<script lang="ts">
  import { t, tb } from "./i18n.ts";
  // Wybór nici z wyszukiwarką.
  import Icon from "./Icon.svelte";
  import Popup from "./Popup.svelte";
  import type { Thread } from "./types.ts";
  let { thread, threads, onchange }: { thread: Thread; threads: Thread[]; onchange: (code: string) => void } = $props();
  let open = $state(false);
  let q = $state("");
  let btn: HTMLElement | undefined = $state();
  const list = $derived(
    threads.filter((t) => !q || t.code.includes(q) || t.name.toLowerCase().includes(q.toLowerCase())),
  );
</script>

<button class="btn" bind:this={btn} onpointerdown={(e) => e.stopPropagation()} onclick={() => (open = !open)}>
  <span class="swatch" style="background:rgb({thread.rgb})"></span>
  <span class="cur">{thread.code} {thread.name}</span>
  <Icon name="caret" size={12} />
</button>
<Popup anchor={btn} bind:open minWidth={260}>
  <!-- svelte-ignore a11y_autofocus -->
  <input type="search" placeholder={t("Szukaj koloru lub numeru…")} bind:value={q} autofocus />
  <div class="list">
    {#each list as t (t.code)}
      <button class="item flat" class:active={t.code === thread.code} onclick={() => { open = false; onchange(t.code); }}>
        <span class="swatch" style="background:rgb({t.rgb})"></span>
        <span class="code">{t.code}</span>
        <span class="name">{t.name}</span>
      </button>
    {/each}
  </div>
</Popup>

<style>
  .btn {
    width: 100%;
    background: var(--widget-dark);
  }
  .cur {
    flex: 1;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  input {
    margin-bottom: 4px;
    flex: none;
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
  .code {
    width: 38px;
    color: var(--text-dim);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
