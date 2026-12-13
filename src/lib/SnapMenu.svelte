<script lang="ts">
  // Przyciąganie jak w nagłówku widoku Blendera: magnes (włącz) + rozwijane ustawienia.
  import { t } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import Popup from "./Popup.svelte";
  import NumField from "./NumField.svelte";
  import type { SnapCfg, SnapTarget } from "./snap.ts";
  let { cfg = $bindable() }: { cfg: SnapCfg } = $props();
  let open = $state(false);
  let btn: HTMLElement | undefined = $state();
  const TARGETS: [SnapTarget, string, string][] = [
    ["increment", "s_inc", t("Przyrost")],
    ["grid", "s_grid", t("Siatka")],
    ["vertex", "s_vert", t("Punkt")],
    ["edge", "s_edge", t("Krawędź")],
    ["edge_center", "s_mid", t("Środek krawędzi")],
    ["perpendicular", "s_perp", t("Prostopadle")],
    ["center", "s_center", t("Środek obiektu")],
  ];
  // Klik = tylko ten cel, Shift+klik = dodaj / usuń (jak w Blenderze).
  function pick(e: MouseEvent, k: SnapTarget) {
    if (!e.shiftKey) cfg.targets = [k];
    else if (cfg.targets.includes(k)) cfg.targets = cfg.targets.length > 1 ? cfg.targets.filter((x) => x !== k) : cfg.targets;
    else cfg.targets = [...cfg.targets, k];
  }
  const mainIcon = $derived(TARGETS.find(([k]) => cfg.targets.includes(k))?.[1] ?? "s_vert");
</script>

<div class="snapbar">
  <button class="flat" class:on={cfg.on} onclick={() => (cfg.on = !cfg.on)} title={t("Przyciąganie (Shift+Tab) · Ctrl odwraca na chwilę")}><Icon name="magnet" size={15} /></button>
  <button class="flat drop" class:on={open} bind:this={btn} onclick={() => (open = !open)} title={t("Ustawienia przyciągania")}>
    <Icon name={mainIcon} size={15} /><Icon name="caret" size={10} />
  </button>
</div>
<Popup anchor={btn} bind:open minWidth={250}>
  {#snippet children()}
    <div class="sm">
      <div class="h">{t("Baza przyciągania")}</div>
      <div class="seg full">
        <button class:on={cfg.base === "closest"} onclick={() => (cfg.base = "closest")} title={t("Najbliższy punkt przesuwanego kształtu")}>{t("Najbliższy")}</button>
        <button class:on={cfg.base === "center"} onclick={() => (cfg.base = "center")} title={t("Środek przesuwanego kształtu")}>{t("Środek")}</button>
      </div>
      <div class="h">{t("Cel przyciągania")} <span class="dim">· {t("Shift = kilka")}</span></div>
      <div class="list">
        {#each TARGETS as [k, ic, label]}
          <button class="flat item" class:on={cfg.targets.includes(k)} onclick={(e) => pick(e, k)}><Icon name={ic} size={15} />{label}</button>
        {/each}
      </div>
      <NumField label={t("Krok siatki")} bind:value={cfg.grid} min={0.1} max={20} step={0.5} decimals={1} unit=" mm" />
      <div class="h">{t("Działa na")}</div>
      <div class="seg full">
        <button class:on={cfg.move} onclick={() => (cfg.move = !cfg.move)}>{t("Przesuń")}</button>
        <button class:on={cfg.rotate} onclick={() => (cfg.rotate = !cfg.rotate)}>{t("Obróć")}</button>
        <button class:on={cfg.scale} onclick={() => (cfg.scale = !cfg.scale)}>{t("Skaluj")}</button>
      </div>
      <div class="h">{t("Krok obrotu")}</div>
      <div class="seg full">
        {#each [1, 5, 15, 45] as r}<button class:on={cfg.rot === r} onclick={() => (cfg.rot = r)}>{r}°</button>{/each}
      </div>
    </div>
  {/snippet}
</Popup>

<style>
  .snapbar { display: flex; gap: 1px; background: var(--widget); border-radius: 5px; }
  .snapbar button { height: 24px; padding: 0 6px; gap: 2px; }
  .snapbar button.on { background: var(--accent); color: #fff; }
  .sm { display: flex; flex-direction: column; gap: 4px; padding: 4px 2px; }
  .h { font-size: 11.5px; color: var(--text-dim); margin-top: 4px; }
  .full { display: flex; }
  .full button { flex: 1; }
  .list { display: flex; flex-direction: column; background: var(--widget); border-radius: 5px; overflow: hidden; }
  .list .item { justify-content: flex-start; gap: 8px; border-radius: 0; height: 24px; padding: 0 8px; margin: 0; border: none; outline: none; text-align: left; }
  .list .item:hover:not(.on) { background: var(--line); }
  .list .item.on { background: var(--accent); color: #fff; }
  .sm :global(button:focus-visible) { outline: none; }
</style>
