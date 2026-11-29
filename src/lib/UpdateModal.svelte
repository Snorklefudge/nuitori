<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { relaunch } from "@tauri-apps/plugin-process";
  import type { Update } from "@tauri-apps/plugin-updater";
  import { t } from "./i18n.ts";
  import Modal from "./Modal.svelte";
  let { update = $bindable() }: { update: Update | null } = $props();
  let progress = $state<number | null>(null);
  let error = $state("");

  async function install() {
    error = "";
    if (await invoke<boolean>("is_dirty")) return (error = t("Najpierw zapisz projekt — instalacja uruchomi program ponownie."));
    let total = 0, got = 0;
    progress = 0;
    try {
      await update!.downloadAndInstall((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? 0;
        else if (e.event === "Progress") { got += e.data.chunkLength; progress = total ? got / total : 0; }
      });
      await relaunch();
    } catch (e) {
      progress = null;
      error = String(e);
    }
  }
</script>

<Modal title={t("Nowa wersja Nuitori")} onclose={() => progress === null && (update = null)} width={460}>
  <div>{t("Dostępna jest wersja {0} (masz {1}).", update!.version, update!.currentVersion)}</div>
  {#if update!.body}<div class="dim" style="white-space:pre-wrap;max-height:240px;overflow:auto">{update!.body}</div>{/if}
  {#if error}<div style="color:#e66">{error}</div>{/if}
  {#if progress !== null}
    <div class="dim">{t("Pobieranie…")} {progress ? Math.round(progress * 100) + "%" : ""}</div>
  {:else}
    <div class="row-inline" style="justify-content:flex-end">
      <button class="primary" onclick={install}>{t("Zainstaluj i uruchom ponownie")}</button>
      <button class="flat" onclick={() => (update = null)}>{t("Później")}</button>
    </div>
  {/if}
</Modal>
