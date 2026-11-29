<script module lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  // Lista czcionek ładowana raz na całą aplikację.
  let cache: Promise<string[]> | null = null;
  const loadFonts = () => (cache ??= invoke<string[]>("list_fonts"));
</script>

<script lang="ts">
  import { t } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import Popup from "./Popup.svelte";
  let { value, onchange, stitch = true }: { value: string; onchange: (f: string) => void; stitch?: boolean } = $props();
  const P = "✿ ";
  let open = $state(false);
  let q = $state("");
  let fonts = $state<string[]>([]);
  let btn: HTMLElement | undefined = $state();
  const match = (f: string) => !q || f.toLowerCase().includes(q.toLowerCase());
  const ink = $derived(stitch ? fonts.filter((f) => f.startsWith(P) && match(f)) : []);
  const sys = $derived(fonts.filter((f) => !f.startsWith(P) && match(f)));
  const hasInk = $derived(fonts.some((f) => f.startsWith(P)));

  function toggle() {
    open = !open;
    q = "";
    if (open && !fonts.length) loadFonts().then((f) => (fonts = f));
  }
  function choose(f: string) {
    open = false;
    if (f !== value) onchange(f);
  }
</script>

<button class="btn" bind:this={btn} onpointerdown={(e) => e.stopPropagation()} onclick={toggle}
  title={t("Czcionka: ✿ = czcionki haftu Ink/Stitch (gotowe satyny), reszta to czcionki systemowe")}>
  {#if value.startsWith(P)}<span class="badge" title={t("Czcionki digitalizowane")}>✿</span>{/if}
  <span class="cur" style:font-family={value.startsWith(P) ? null : value}>{value.startsWith(P) ? value.slice(P.length) : value}</span>
  <Icon name="caret" size={12} />
</button>
<Popup anchor={btn} bind:open minWidth={260}>
  <!-- svelte-ignore a11y_autofocus -->
  <input type="search" placeholder={t("Szukaj czcionki…")} bind:value={q} autofocus />
  <div class="list">
    {#if stitch}
      <div class="grp"><span class="badge">✿</span>{t("Czcionki digitalizowane")} <span class="sub">· {t("gotowe satyny")}</span></div>
      {#each ink as f (f)}
        <button class="item flat" class:active={f === value} onclick={() => choose(f)}><span class="badge">✿</span>{f.slice(P.length)}</button>
      {:else}
        {#if fonts.length && !hasInk}
          <button class="item flat hint" onclick={() => invoke("open_link", { which: "inkstitch" })}>
            {t("Zainstaluj Ink/Stitch, żeby dostać 100+ czcionek haftu")}</button>
        {/if}
      {/each}
      <div class="grp">{t("Czcionki konturowe")} <span class="sub">· {t("wypełniane automatycznie")}</span></div>
    {/if}
    {#each sys as f (f)}
      <button class="item flat" class:active={f === value} style:font-family={f} onclick={() => choose(f)}>{f}</button>
    {/each}
    {#if !fonts.length}<div class="grp">{t("Wczytywanie…")}</div>{/if}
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
  .grp {
    color: var(--text-dim);
    font-size: 11px;
    padding: 6px 8px 2px;
  }
  .badge {
    color: var(--accent-hover);
    margin-right: 4px;
    flex: none;
  }
  .sub {
    opacity: 0.7;
  }
  .item {
    justify-content: flex-start;
    border-radius: 3px;
    flex: none;
  }
  .item.active {
    background: var(--accent);
  }
  .hint {
    color: var(--text-dim);
    white-space: normal;
    height: auto;
  }
</style>
