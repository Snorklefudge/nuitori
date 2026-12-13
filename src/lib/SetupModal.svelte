<script lang="ts">
  import { t, lang, setLang, LANGS } from "./i18n.ts";
  import Modal from "./Modal.svelte";
  import Dropdown from "./Dropdown.svelte";
  import Icon from "./Icon.svelte";
  import { MACHINES, HOOPS, KEY_PRESETS, presetKeymap } from "./constants.ts";
  import type { Settings } from "./types.ts";
  // Kreator przy pierwszym uruchomieniu (i z menu Pomoc): język, maszyna (format eksportu), tamborek, nici.
  let { saveSettings, openThreads, settings = $bindable(), hoopIdx = $bindable(), showSetup = $bindable() }: {
    saveSettings: () => void; openThreads: () => void; settings: Settings; hoopIdx: number; showSetup: boolean;
  } = $props();
  let machine = $state(settings.ui.machine ?? "brother");
  const m = $derived(MACHINES.find((x) => x.id === machine) ?? MACHINES[0]);
  const hoops = $derived(HOOPS.map((h, i) => ({ ...h, i })).filter((h) => h.m === machine));
  let hoop = $state(settings.ui.hoop ?? hoopIdx);
  let keyPreset = $state(settings.ui.keyPreset ?? "blender");
  $effect(() => {
    // Inna maszyna: tamborek z jej listy (największy, który się zwykle ma — środkowy).
    if (!hoops.some((h) => h.i === hoop)) hoop = hoops[Math.min(1, hoops.length - 1)].i;
  });
  function finish() {
    if (keyPreset !== (settings.ui.keyPreset ?? "blender")) settings.ui.keymap = presetKeymap(keyPreset);
    Object.assign(settings.ui, { machine, hoop, keyPreset, setupDone: true });
    hoopIdx = hoop;
    saveSettings();
    showSetup = false;
  }
</script>

<Modal title={t("Witaj w Nuitori")} onclose={finish} width={500}>
  <div class="dim">{t("Kilka szybkich ustawień — zmienisz je później w Ustawieniach.")}</div>
  <div class="field"><span class="dim">{t("Język")}</span>
    <Dropdown value={lang} options={LANGS.map(([value, label]) => ({ value, label }))}
      onchange={(l) => { setLang(l); location.reload(); }} /></div>
  <div class="field"><span class="dim">{t("Maszyna")}</span>
    <Dropdown bind:value={machine} options={MACHINES.map((x) => ({ value: x.id, label: x.name }))} /></div>
  <div class="dim small">{t("Przycisk eksportu zapisze plik {0}.", m.format.toUpperCase())}{m.note ? " " + m.note : ""}</div>
  <div class="field"><span class="dim">{t("Tamborek")}</span>
    <Dropdown bind:value={hoop} options={hoops.map((h) => ({ value: h.i, label: h.name }))} /></div>
  <div class="field"><span class="dim">{t("Skróty jak w")}</span>
    <Dropdown bind:value={keyPreset} options={KEY_PRESETS.map((p) => ({ value: p.id, label: p.name }))} /></div>
  <div class="row-inline">
    <span class="dim grow">{t("Masz konkretne szpulki? Program dobierze kolory tylko z nich (72 katalogi firm).")}</span>
    <button onclick={() => { finish(); openThreads(); }}><Icon name="spool" size={13} /> {t("Moje nici…")}</button>
  </div>
  <div class="row-inline" style="justify-content:flex-end">
    <button class="primary" onclick={finish}><Icon name="check" size={14} /> {t("Gotowe")}</button>
  </div>
</Modal>

<style>
  .grow {
    flex: 1;
  }
</style>
