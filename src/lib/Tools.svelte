<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import type { Source } from "./types.ts";
  let { tool, source, noRaster, setTool }: { tool: string; source: Source | null; noRaster: boolean; setTool: (t: string) => void } = $props();
</script>

<nav class="ftools" onpointerdown={(e) => e.stopPropagation()} role="toolbar">
  <div class="fgroup">
  <button class="ftool" class:on={tool === "pick"} onclick={() => setTool("pick")} title={t("Zaznacz obiekt")}><Icon name="cursor" size={20} /></button>
  <button class="ftool" class:on={tool === "pipette"} onclick={() => setTool("pipette")} title={t("Pipeta tła")} disabled={!source || source.blank}><Icon name="pipette" size={20} /></button>
  <button class="ftool" class:on={tool === "wand"} onclick={() => setTool("wand")} title={t("Różdżka — zaznacz obszar do wyszycia")} disabled={noRaster}><Icon name="wand" size={20} /></button>
  <button class="ftool" class:on={tool === "lasso"} onclick={() => setTool("lasso")} title={t("Lasso — obrysuj obszar do wyszycia")} disabled={noRaster}><Icon name="lasso" size={20} /></button>
  </div><div class="fgroup">
  <button class="ftool" class:on={tool === "running"} onclick={() => setTool("running")} title={t("Ścieg prosty — klikaj punkty (Shift+1)")} disabled={!source}><Icon name="running" size={20} /></button>
  <button class="ftool" class:on={tool === "satin"} onclick={() => setTool("satin")} title={t("Satyna — klikaj punkty osi (Shift+2)")} disabled={!source}><Icon name="satin" size={20} /></button>
  <button class="ftool" class:on={tool === "rails"} onclick={() => setTool("rails")} title={t("Satyna szynowa — rysuj oś, potem edytuj obie szyny (Shift+3)")} disabled={!source}><Icon name="rails" size={20} /></button>
  <button class="ftool" class:on={tool === "pen"} onclick={() => setTool("pen")} title={t("Pióro — klik = róg, przeciągnij = łuk; zamknij w pierwszym punkcie = wypełnienie, Enter = linia (Shift+6)")} disabled={!source}><Icon name="pen" size={20} /></button>
  <button class="ftool" class:on={tool === "fill"} onclick={() => setTool("fill")} title={t("Bryły — prostokąt, elipsa, wielokąt, gwiazda (Shift+4)")} disabled={!source}><Icon name="shapes" size={20} /></button>
  <button class="ftool" class:on={tool === "text"} onclick={() => setTool("text")} title={t("Tekst — kliknij na tamborku (Shift+5)")} disabled={!source}><Icon name="text" size={20} /></button>
  </div><div class="fgroup">
  <button class="ftool" class:on={tool === "eraser"} onclick={() => setTool("eraser")} title={t("Gumka — wymaż piksele oryginału (Shift+E)")} disabled={noRaster}><Icon name="eraser" size={20} /></button>
  </div>
</nav>
