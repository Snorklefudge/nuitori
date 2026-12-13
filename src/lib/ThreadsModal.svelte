<script lang="ts">
  import { t } from "./i18n.ts";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import Dropdown from "./Dropdown.svelte";
  import type { Catalog } from "./types.ts";
  let { catalogs, closeThreads, onimport, owned = $bindable(), catalog = $bindable() }: {
    catalogs: Catalog[]; closeThreads: () => void; onimport: () => void; owned: string[]; catalog: string;
  } = $props();
  let threadQuery = $state("");
  const cat = $derived(catalogs.find((c) => c.name === catalog) ?? catalogs[0]);
  // Kody innych firm mają przedrostek katalogu („Isacord Polyester 0015”) — w siatce sam numer.
  const short = (code: string) => (cat && code.startsWith(cat.name + " ") ? code.slice(cat.name.length + 1) : code);
  const ownedHere = $derived(cat ? cat.threads.filter((th) => owned.includes(th.code)).length : 0);
  function toggleOwned(code: string) {
    owned = owned.includes(code) ? owned.filter((c) => c !== code) : [...owned, code];
  }
</script>

<Modal title={t("Moje nici")} onclose={closeThreads} width={560}>
  <div class="dim">{t("Zaznacz szpulki, które masz — program dobierze kolory tylko z nich (z różnych firm też). Nic nie zaznaczone = cały wybrany katalog.")}</div>
  <div class="row-inline">
    <div style="flex:1"><Dropdown bind:value={catalog} options={catalogs.map((c) => ({ value: c.name, label: `${c.name} (${c.threads.length})` }))} /></div>
    <button class="flat" onclick={onimport} title={t("Dodaj własną paletę nici (.gpl, np. z Ink/Stitch)")}><Icon name="folder" size={13} /> {t("Importuj .gpl")}</button>
    <button class="flat" onclick={() => invoke("open_palettes_dir")} title={t("Folder własnych palet — pliki .gpl wczytują się przy starcie")}><Icon name="file" size={13} /></button>
  </div>
  <div class="row-inline">
    <input type="search" placeholder={t("Szukaj…")} bind:value={threadQuery} style="flex:1" />
    <span class="dim">{t("{0} zaznaczonych", owned.length)}{ownedHere !== owned.length ? ` · ${t("{0} tutaj", ownedHere)}` : ""}</span>
    <button onclick={() => (owned = [])}>{t("Wyczyść")}</button>
  </div>
  <div class="tgrid">
    {#each (cat?.threads ?? []).filter((t) => !threadQuery || t.code.includes(threadQuery) || t.name.toLowerCase().includes(threadQuery.toLowerCase())) as t (t.code)}
      <button class="tcell flat" class:on={owned.includes(t.code)} onclick={() => toggleOwned(t.code)} title="{t.code} {t.name}">
        <span class="tsw" style="background:rgb({t.rgb})">{#if owned.includes(t.code)}<Icon name="check" size={12} />{/if}</span>
        <span class="tcode">{short(t.code)}</span>
        <span class="tname">{t.name}</span>
      </button>
    {/each}
  </div>
</Modal>
