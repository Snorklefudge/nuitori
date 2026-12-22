<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import Popup from "./Popup.svelte";
  import type { Source, Output } from "./types.ts";
  let { source, out, projectFile, busy, noRaster, open, saveProject, save, doUndo, bake, convertId = null, traceRef = null, key1, checkUpdate, fmt = "pes", canSend = false,
    showSetup = $bindable(), showFeedback = $bindable(),
    showDensity = $bindable(), showThreads = $bindable(), showCalib = $bindable(), showPrefs = $bindable(), showSupport = $bindable() }: {
    source: Source | null; out: Output | null; projectFile: string | null; busy: boolean; noRaster: boolean;
    open: (path?: string | null, blank?: boolean, imp?: boolean) => void; saveProject: (saveAs: boolean) => void;
    save: (kind: string) => void; doUndo: (dir: number) => void; bake: () => void; convertId?: number | null; traceRef?: ((id: number) => void) | null; key1: (id: string) => string; checkUpdate: (quiet?: boolean) => void; fmt?: string;
    canSend?: boolean; showSetup: boolean; showFeedback: boolean;
    showDensity: boolean; showThreads: boolean; showCalib: boolean; showPrefs: boolean; showSupport: boolean;
  } = $props();
  let fileMenu = $state(false), editMenu = $state(false), helpMenu = $state(false);
  let fileBtn: HTMLElement | undefined = $state(), editBtn: HTMLElement | undefined = $state(), helpBtn: HTMLElement | undefined = $state();
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  // Okno bez systemowej belki: ten pasek jest belką tytułu (przeciąganie, dwuklik = maksymalizuj).
  const win = getCurrentWindow();
  let maximized = $state(false);
  $effect(() => {
    const sync = () => win.isMaximized().then((m) => (maximized = m));
    sync();
    const un = win.onResized(sync);
    return () => void un.then((f) => f());
  });
</script>

<header class="topbar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region><span class="hanko" data-tauri-drag-region>縫</span> Nuitori</div>
  <!-- Menu jak w Blenderze -->
  <button class="flat mbtn" class:on={fileMenu} onpointerenter={() => { if ((fileMenu || editMenu || helpMenu) && !fileMenu) { fileMenu = true; editMenu = helpMenu = false; } }} bind:this={fileBtn} onpointerdown={(e) => e.stopPropagation()} onclick={() => { fileMenu = !fileMenu; editMenu = helpMenu = false; }}>{t("Plik")}</button>
  <button class="flat mbtn" class:on={editMenu} onpointerenter={() => { if ((fileMenu || editMenu || helpMenu) && !editMenu) { editMenu = true; fileMenu = helpMenu = false; } }} bind:this={editBtn} onpointerdown={(e) => e.stopPropagation()} onclick={() => { editMenu = !editMenu; fileMenu = helpMenu = false; }}>{t("Edycja")}</button>
  <button class="flat mbtn" class:on={helpMenu} onpointerenter={() => { if ((fileMenu || editMenu || helpMenu) && !helpMenu) { helpMenu = true; fileMenu = editMenu = false; } }} bind:this={helpBtn} onpointerdown={(e) => e.stopPropagation()} onclick={() => { helpMenu = !helpMenu; fileMenu = editMenu = false; }}>{t("Pomoc")}</button>
  <Popup anchor={helpBtn} bind:open={helpMenu} minWidth={220}>
    {#each [
      [t("Kreator startowy (maszyna, tamborek)…"), () => (showSetup = true)],
      [t("Sprawdź aktualizacje"), () => checkUpdate()],
      [t("Wyślij opinię / zgłoś problem…"), () => (showFeedback = true)],
      [t("Strona projektu"), () => invoke("open_link", { which: "repo" })],
      null,
      ["♥ " + t("Wesprzyj Nuitori…"), () => (showSupport = true)],
    ] as it}
      {#if it}<button class="flat mitem" onclick={() => { helpMenu = false; it[1](); }}><span>{it[0]}</span></button>
      {:else}<div class="msep"></div>{/if}
    {/each}
  </Popup>
  <Popup anchor={fileBtn} bind:open={fileMenu} minWidth={240}>
    {#snippet children()}
      {@const item = (label, key, fn, dis = false) => ({ label, key, fn, dis })}
      {#each [
        item(t("Nowy projekt"), "Ctrl N", () => open(null, true)),
        item(t("Otwórz…"), "Ctrl O", () => open()),
        item(t("Importuj obraz do projektu…"), "", () => open(null, false, true)),
        item(t("Zapisz projekt"), "Ctrl S", () => saveProject(false), !source),
        item(t("Zapisz projekt jako…"), "Ctrl Shift S", () => saveProject(true), !source),
        null,
        item(t("Eksport {0} (maszyna)", fmt.toUpperCase()), "F5", () => save(fmt), !out?.stitches),
        ...(canSend ? [item(t("Wyślij do maszyny (Wi-Fi)"), "", () => save("wifi"), !out?.stitches)] : []),
        item(t("Eksport do innej maszyny (DST, JEF, EXP)…"), "", () => save("machine"), !out?.stitches),
        item(t("Realistyczny obrazek (PNG)"), "", () => save("png"), !out?.stitches),
        item(t("Realistyczny obrazek bez tła (PNG)"), "", () => save("png_clear"), !out?.stitches),
        item(t("Eksport oryginału PNG bez tła"), "", () => save("cutout"), noRaster),
        item(t("Szablon 1:1 do wydruku (PDF)"), "", () => save("template"), !out?.stitches),
        item(t("Karta haftu (TXT)"), "", () => save("card"), !out?.stitches),
      ] as it}
        {#if it}
          <button class="flat mitem" disabled={it.dis} onclick={() => { fileMenu = false; it.fn(); }}><span>{it.label}</span><span class="dim small">{it.key}</span></button>
        {:else}<div class="msep"></div>{/if}
      {/each}
    {/snippet}
  </Popup>
  <Popup anchor={editBtn} bind:open={editMenu} minWidth={240}>
    {#snippet children()}
      {@const item = (label, key, fn, dis = false) => ({ label, key, fn, dis })}
      {#each [
        item(t("Cofnij"), "Ctrl Z", () => doUndo(-1), !source),
        item(t("Ponów"), "Ctrl Shift Z", () => doUndo(1), !source),
        null,
        item(t("Konwertuj obraz na haft…"), "", () => traceRef?.(convertId!), convertId == null),
        item(t("Wypal obraz do edytowalnych obiektów"), "", bake, !out?.objects?.some((o) => o.layer === 0 && o.visible)),
        item(t("Pokaż za gęste miejsca"), key1("density"), () => (showDensity = !showDensity), !out?.stitches),
        null,
        item(t("Moje nici…"), "", () => (showThreads = true)),
        item(t("Kalibracja ekranu…"), "", () => (showCalib = true)),
        item(t("Ustawienia…"), "Ctrl ,", () => (showPrefs = true)),
      ] as it}
        {#if it}
          <button class="flat mitem" disabled={it.dis} onclick={() => { editMenu = false; it.fn(); }}><span>{it.label}</span><span class="dim small">{it.key}</span></button>
        {:else}<div class="msep"></div>{/if}
      {/each}
    {/snippet}
  </Popup>
  <div class="vsep"></div>
  <button class="flat" onclick={() => doUndo(-1)} disabled={!source} title={t("Cofnij (Ctrl+Z)")}><Icon name="undo" /></button>
  <button class="flat" onclick={() => doUndo(1)} disabled={!source} title={t("Ponów (Ctrl+Shift+Z)")}><Icon name="redo" /></button>
  <div class="grow" data-tauri-drag-region></div>
  <span class="dim" data-tauri-drag-region>{projectFile ?? source?.name ?? ""}</span>
  {#if busy}<div class="spinner"></div>{/if}
  <div class="grow" data-tauri-drag-region></div>
  <button class="flat" onclick={() => (showThreads = true)} title={t("Moje nici")}><Icon name="spool" /></button>
  <button class="primary" onclick={() => save(fmt)} disabled={!out?.stitches} title={t("Eksport do maszyny (F5) — format ustawisz w Pomoc → Kreator startowy")}><Icon name="export" /> {t("Eksport {0}", fmt.toUpperCase())}</button>
  <div class="winctl">
    <button class="flat" onclick={() => win.minimize()} title={t("Minimalizuj")}><svg viewBox="0 0 10 10"><path d="M1 5h8" /></svg></button>
    <button class="flat" onclick={() => win.toggleMaximize()} title={maximized ? t("Przywróć") : t("Maksymalizuj")}>
      {#if maximized}<svg viewBox="0 0 10 10"><path d="M1 3h6v6H1zM3 3V1h6v6H7" /></svg>{:else}<svg viewBox="0 0 10 10"><path d="M1 1h8v8H1z" /></svg>{/if}
    </button>
    <button class="flat close" onclick={() => win.close()} title={t("Zamknij")}><svg viewBox="0 0 10 10"><path d="M1 1l8 8M9 1L1 9" /></svg></button>
  </div>
</header>

<style>
  .winctl {
    display: flex;
    align-self: stretch;
    margin: 0 -8px 0 6px;
  }
  .winctl button {
    width: 46px;
    height: 100%;
    border-radius: 0;
  }
  .winctl svg {
    width: 10px;
    height: 10px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
  }
  .winctl .close:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
