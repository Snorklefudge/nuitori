<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import { lang, setLang, LANGS } from "./i18n.ts";
  import Modal from "./Modal.svelte";
  import NumField from "./NumField.svelte";
  import Dropdown from "./Dropdown.svelte";
  import Check from "./Check.svelte";
  import Icon from "./Icon.svelte";
  import { ACTIONS, pretty, MACHINES, HOOPS, KEY_PRESETS, presetKeymap } from "./constants.ts";
  import type { Settings } from "./types.ts";
  let { saveSettings, openThreads, settings = $bindable(), hoopIdx = $bindable(), capture = $bindable(), showPrefs = $bindable(), status = $bindable() }: {
    saveSettings: () => void; openThreads: () => void; settings: Settings; hoopIdx: number; capture: string | null; showPrefs: boolean; status: string;
  } = $props();
  const machine = $derived(MACHINES.find((x) => x.id === (settings.ui.machine ?? "brother")) ?? MACHINES[0]);
  const hoops = $derived(HOOPS.map((h, i) => ({ value: i, label: h.name, m: h.m })).filter((h) => h.m === machine.id));
  function setMachine(id: string) {
    settings.ui.machine = id;
    const own = HOOPS.map((h, i) => ({ ...h, i })).filter((h) => h.m === id);
    if (!own.some((h) => h.i === settings.ui.hoop)) setHoop(own[Math.min(1, own.length - 1)].i);
    saveSettings();
  }
  function setHoop(i: number) {
    settings.ui.hoop = hoopIdx = i;
    saveSettings();
  }
  function unbindKey(id: string, j: number) {
    settings.ui.keymap[id] = settings.ui.keymap[id].filter((_, i) => i !== j);
    saveSettings();
  }

  function resetKeys() {
    settings.ui.keymap = presetKeymap(settings.ui.keyPreset);
    saveSettings();
  }
</script>

<Modal title={t("Ustawienia")} onclose={() => { showPrefs = false; capture = null; }} width={620}>
  <div class="ptitle">{t("Język")}</div>
  <Dropdown value={lang} options={LANGS.map(([value, label]) => ({ value, label }))} onchange={(l) => { setLang(l); status = t("Zmiana języka działa po ponownym uruchomieniu programu."); }} />
  <div class="dim">{t("Zmiana języka działa po ponownym uruchomieniu programu.")}</div>
  <div class="ptitle">{t("Maszyna")}</div>
  <div class="field"><span class="dim">{t("Maszyna")}</span>
    <Dropdown value={machine.id} options={MACHINES.map((x) => ({ value: x.id, label: x.name }))} onchange={setMachine} /></div>
  <div class="dim">{t("Przycisk eksportu zapisze plik {0}.", machine.format.toUpperCase())}{machine.note ? " " + machine.note : ""}</div>
  <div class="field"><span class="dim">{t("Domyślny tamborek")}</span>
    <Dropdown value={settings.ui.hoop ?? hoopIdx} options={hoops} onchange={setHoop} /></div>
  <div class="field"><span class="dim">{t("Nici")}</span>
    <button onclick={() => { showPrefs = false; openThreads(); }}><Icon name="spool" size={13} /> {t("Moje nici…")}</button></div>
  <div class="ptitle">{t("Nawigacja")}</div>
  <Check bind:checked={settings.ui.zoomToMouse} label={t("Zoom do kursora (zamiast do środka widoku)")} onchange={saveSettings} />
  <Check bind:checked={settings.ui.invertWheel} label={t("Odwróć kierunek kółka")} onchange={saveSettings} />
  <Check bind:checked={settings.ui.lmbPan} label={t("Przeciąganie lewym przyciskiem przesuwa widok")} onchange={saveSettings} />
  <div class="dim">{t("Środkowy przycisk: przesuwanie · Ctrl + środkowy: zoom przeciąganiem.")}</div>
  <div class="ptitle">{t("Rysowanie")}</div>
  <Check bind:checked={settings.ui.editAfterDraw} label={t("Po narysowaniu obiektu od razu Edit Mode (punkty)")} onchange={saveSettings} />
  <div class="ptitle">{t("Wydajność")}</div>
  <Check checked={!!settings.ui.liveLight} label={t("Lżejszy podgląd na żywo (słabszy komputer): przy przeciąganiu pól tylko obrys, ściegi po puszczeniu")}
    onchange={(v) => { settings.ui.liveLight = v; saveSettings(); }} />
  <div class="ptitle">{t("Historia")}</div>
  <NumField label={t("Kroki cofania")} bind:value={settings.undo_steps} min={1} max={1000} onchange={saveSettings} />
  <div class="ptitle row-inline">{t("Skróty klawiszowe")} <span class="grow"></span>
    <button class="flat" onclick={resetKeys}>{t("Przywróć domyślne")}</button></div>
  <div class="field"><span class="dim">{t("Zestaw skrótów")}</span>
    <Dropdown value={settings.ui.keyPreset ?? "blender"} options={KEY_PRESETS.map((p) => ({ value: p.id, label: p.name }))}
      onchange={(id) => { settings.ui.keyPreset = id; resetKeys(); }} /></div>
  <div class="dim">{t("Zmiana zestawu zastępuje wszystkie skróty. Rzeczy, których dany program nie ma, zostają jak w Blenderze.")}</div>
  <div class="dim">{t("Kliknij skrót, żeby go usunąć. „+” i naciśnij klawisze, żeby dodać (Esc anuluje).")}</div>
  <div class="keys">
    {#each ACTIONS as a}
      <div class="krow">
        <span>{a.label}</span>
        <span class="kbtns">
          {#each settings.ui.keymap[a.id] as k, j}
            <button class="key" onclick={() => unbindKey(a.id, j)} title={t("Usuń skrót")}>{pretty(k)}</button>
          {/each}
          <button class="flat key" class:on={capture === a.id} onclick={() => (capture = capture === a.id ? null : a.id)}>
            {capture === a.id ? t("Naciśnij klawisze…") : "+"}</button>
        </span>
      </div>
    {/each}
  </div>
</Modal>
