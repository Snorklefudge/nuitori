<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import type { Thread } from "./types.ts";
  let { allThreads, closeThreads, owned = $bindable() }: { allThreads: Thread[]; closeThreads: () => void; owned: string[] } = $props();
  let threadQuery = $state("");
  function toggleOwned(code: string) {
    owned = owned.includes(code) ? owned.filter((c) => c !== code) : [...owned, code];
  }
</script>

<Modal title={t("Moje nici · Madeira Polyneon")} onclose={closeThreads} width={560}>
  <div class="dim">{t("Zaznacz szpulki, które masz — program dobierze kolory tylko z nich. Nic nie zaznaczone = cała paleta.")}</div>
  <div class="row-inline">
    <input type="search" placeholder={t("Szukaj…")} bind:value={threadQuery} style="flex:1" />
    <span class="dim">{t("{0} zaznaczonych", owned.length)}</span>
    <button onclick={() => (owned = [])}>{t("Wyczyść")}</button>
  </div>
  <div class="tgrid">
    {#each allThreads.filter((t) => !threadQuery || t.code.includes(threadQuery) || t.name.toLowerCase().includes(threadQuery.toLowerCase())) as t (t.code)}
      <button class="tcell flat" class:on={owned.includes(t.code)} onclick={() => toggleOwned(t.code)} title="{t.code} {t.name}">
        <span class="tsw" style="background:rgb({t.rgb})">{#if owned.includes(t.code)}<Icon name="check" size={12} />{/if}</span>
        <span class="tcode">{t.code}</span>
        <span class="tname">{t.name}</span>
      </button>
    {/each}
  </div>
</Modal>
