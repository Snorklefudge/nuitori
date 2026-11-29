<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Modal from "./Modal.svelte";
  import NumField from "./NumField.svelte";
  import { DEFAULT_PX_MM, CARD_MM } from "./constants.ts";
  import type { Settings } from "./types.ts";
  let { oneToOne, saveSettings, settings = $bindable(), showCalib = $bindable() }: { oneToOne: number; saveSettings: () => void; settings: Settings; showCalib: boolean } = $props();
</script>

<Modal title={t("Kalibracja ekranu")} onclose={() => { showCalib = false; saveSettings(); }} width={520}>
  <div class="dim">{t("Przyłóż kartę płatniczą do ekranu i przeciągnij suwak, aż niebieski prostokąt będzie dokładnie jej wielkości. Potem „1:1” pokaże haft w rzeczywistym rozmiarze.")}</div>
  <NumField label={t("Skala")} value={settings.css_px_per_mm ?? DEFAULT_PX_MM} min={2} max={10} step={0.01} decimals={2} unit=" px/mm"
    onchange={(v) => (settings.css_px_per_mm = v)} />
  <div class="card" style="width:{CARD_MM[0] * oneToOne}px;height:{CARD_MM[1] * oneToOne}px;border-radius:{3.2 * oneToOne}px">85,6 × 54 mm</div>
</Modal>
