<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n.ts";
  import Modal from "./Modal.svelte";
  import type { Settings } from "./types.ts";
  let { saveSettings, settings = $bindable(), showSupport = $bindable() }: { saveSettings: () => void; settings: Settings; showSupport: boolean } = $props();
  const close = () => (showSupport = false);
  function supported() {
    settings.ui.supported = true;
    saveSettings();
    close();
  }
</script>

<Modal title={t("Wesprzyj Nuitori")} onclose={close} width={440}>
  <div>{t("Nuitori jest darmowe i zostanie darmowe — bez subskrypcji i płatnych funkcji.")}</div>
  <div class="dim">{t("Jeśli program Ci się przydaje, możesz dobrowolnie wesprzeć jego rozwój. Każda kwota pomaga.")}</div>
  <div class="row-inline" style="justify-content:flex-end">
    <button class="primary" onclick={() => { invoke("open_link", { which: "sponsors" }); close(); }}>♥ {t("Wesprzyj")}</button>
    <button onclick={supported}>{t("Już wspieram")}</button>
    <button class="flat" onclick={close}>{t("Nie teraz")}</button>
  </div>
</Modal>
