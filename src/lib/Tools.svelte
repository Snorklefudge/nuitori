<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import type { Source } from "./types.ts";
  let { tool, source, noRaster, setTool }: { tool: string; source: Source | null; noRaster: boolean; setTool: (t: string) => void } = $props();
</script>

<nav class="area tools">
  <button class="tool" class:on={tool === "pick"} onclick={() => setTool("pick")} title={t("Zaznacz obiekt")}><Icon name="cursor" size={17} /></button>
  <button class="tool" class:on={tool === "pipette"} onclick={() => setTool("pipette")} title={t("Pipeta tła")} disabled={!source || source.blank}><Icon name="pipette" size={17} /></button>
  <button class="tool" class:on={tool === "wand"} onclick={() => setTool("wand")} title={t("Różdżka — zaznacz obszar do wyszycia")} disabled={noRaster}><Icon name="wand" size={17} /></button>
  <button class="tool" class:on={tool === "lasso"} onclick={() => setTool("lasso")} title={t("Lasso — obrysuj obszar do wyszycia")} disabled={noRaster}><Icon name="lasso" size={17} /></button>
  <div class="tsep"></div>
  <button class="tool" class:on={tool === "running"} onclick={() => setTool("running")} title={t("Ścieg prosty — klikaj punkty (Shift+1)")} disabled={!source}><Icon name="running" size={17} /></button>
  <button class="tool" class:on={tool === "satin"} onclick={() => setTool("satin")} title={t("Satyna — klikaj punkty osi (Shift+2)")} disabled={!source}><Icon name="satin" size={17} /></button>
  <button class="tool" class:on={tool === "rails"} onclick={() => setTool("rails")} title={t("Satyna szynowa — rysuj oś, potem edytuj obie szyny (Shift+3)")} disabled={!source}><Icon name="rails" size={17} /></button>
  <button class="tool" class:on={tool === "fill"} onclick={() => setTool("fill")} title={t("Wypełnienie — pióro, prostokąt, elipsa (Shift+4)")} disabled={!source}><Icon name="fill" size={17} /></button>
  <button class="tool" class:on={tool === "text"} onclick={() => setTool("text")} title={t("Tekst — kliknij na tamborku (Shift+5)")} disabled={!source}><Icon name="text" size={17} /></button>
  <div class="tsep"></div>
  <button class="tool" class:on={tool === "eraser"} onclick={() => setTool("eraser")} title={t("Gumka — wymaż piksele oryginału (Shift+E)")} disabled={noRaster}><Icon name="eraser" size={17} /></button>
</nav>
