<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import NumField from "./NumField.svelte";
  import Check from "./Check.svelte";
  import ThreadPicker from "./ThreadPicker.svelte";
  import FontPicker from "./FontPicker.svelte";
  import * as C from "./curves.ts";
  import { HANDLE_COLORS } from "./editor.ts";
  import { DRAW } from "./constants.ts";
  import type { CurveEditor, EditorState } from "./editor.ts";
  import type { Thread, Layer, Source, EditObj, Obj, TextSpec, Params } from "./types.ts";
  let { tool, drawT, usable, activeL, source, editObj, editMode, obj, ed, selImage,
    doEdit, doSelect, cutBackground, E, pointMenu, toggleEditMode, bake, editAfter, setEditAfter,
    selMode = $bindable(), wandTol = $bindable(), drawThread = $bindable(), drawWidth = $bindable(), fillShape = $bindable(), shapeOpts = $bindable(),
    txt = $bindable(), brushMode = $bindable(), brushR = $bindable(), params = $bindable() }: {
    tool: string; drawT: Thread | undefined; usable: Thread[]; activeL: Layer | undefined; source: Source | null;
    editObj: EditObj | null; editMode: boolean; obj: Obj | null | undefined; ed: EditorState | null; selImage: string | null;
    doEdit: (op: string) => void; doSelect: (op: string) => void; cutBackground: () => void; E: () => CurveEditor | undefined;
    pointMenu: (x: number, y: number) => void; toggleEditMode: () => void; bake: () => void;
    editAfter: boolean; setEditAfter: (v: boolean) => void;
    selMode: string; wandTol: number; drawThread: string | null; drawWidth: number; fillShape: string; shapeOpts: { sides: number; points: number; inner: number };
    txt: TextSpec; brushMode: string; brushR: number; params: Params;
  } = $props();
</script>

<div class="ahead toolbar">
  <Icon name={tool === "pick" ? "cursor" : tool === "fill" ? "shapes" : tool} size={14} />
  <span class="toolname">{{ pick: t("Wybór"), pipette: t("Pipeta tła"), wand: t("Różdżka"), lasso: "Lasso", eraser: t("Gumka"), running: t("Ścieg prosty"), satin: t("Satyna"), rails: t("Satyna szynowa"), fill: t("Bryły"), pen: t("Pióro"), text: t("Tekst") }[tool]}</span>
  {#if tool === "wand" || tool === "lasso"}
    <div class="seg">
      {#each [["replace", t("Nowe")], ["add", t("Dodaj")], ["sub", t("Odejmij")]] as [m, l]}
        <button class:on={selMode === m} onclick={() => (selMode = m)} title={t("Shift dodaje · Alt odejmuje")}>{l}</button>
      {/each}
    </div>
    {#if tool === "wand"}<div class="tnum"><NumField label={t("Tolerancja")} bind:value={wandTol} min={1} max={60} /></div>{/if}
  {:else if DRAW.includes(tool)}
    {#if drawT}<div class="tthread"><ThreadPicker thread={drawT} threads={usable} onchange={(code) => (drawThread = code)} /></div>{/if}
    {#if tool === "satin" || tool === "rails"}<div class="tnum"><NumField label={t("Szerokość")} bind:value={drawWidth} min={0.3} max={8} step={0.1} decimals={1} unit=" mm" /></div>{/if}
    {#if tool === "fill"}
      <div class="seg">
        {#each [["rect", "rect", t("Prostokąt (Shift = kwadrat)")], ["ellipse", "ellipse", t("Elipsa (Shift = koło)")], ["polygon", "polygon", t("Wielokąt foremny")], ["star", "star", t("Gwiazda")]] as [m, ic, tt]}
          <button class:on={fillShape === m} onclick={() => (fillShape = m)} title={tt}><Icon name={ic} size={14} /></button>
        {/each}
      </div>
      {#if fillShape === "polygon"}<div class="tnum"><NumField label={t("Boki")} bind:value={shapeOpts.sides} min={3} max={24} /></div>{/if}
      {#if fillShape === "star"}
        <div class="tnum"><NumField label={t("Ramiona")} bind:value={shapeOpts.points} min={3} max={24} /></div>
        <div class="tnum"><NumField label={t("Wcięcie")} bind:value={shapeOpts.inner} min={10} max={95} step={5} unit=" %" /></div>
      {/if}
    {/if}
    <span class="dim">{tool === "fill" ? t("przeciągnij od rogu · Shift = foremny") : tool === "pen" ? t("klik = róg · przeciągnij = łuk · pierwszy punkt zamyka · Enter = linia") : t("klik = punkt · przeciągnij = łuk")}</span>
    <span class="dim">→ {activeL && !activeL.raster ? activeL.name : t("nowa warstwa")}</span>
    <Check checked={editAfter} label={t("Potem edycja punktów")} onchange={setEditAfter} />
  {:else if tool === "text"}
    {#if drawT}<div class="tthread"><ThreadPicker thread={drawT} threads={usable} onchange={(code) => (drawThread = code)} /></div>{/if}
    <input class="ttext" bind:value={txt.text} placeholder={t("Tekst…")} />
    <div class="tfont"><FontPicker value={txt.font} onchange={(f) => (txt.font = f)} /></div>
    {@const stitchFont = txt.font.startsWith("✿ ")}

    <div class="tnum"><NumField label={t("Wysokość")} bind:value={txt.size} min={3} max={150} step={0.5} decimals={1} unit=" mm" /></div>
    {#if !stitchFont}
      <button class="flat" class:on={txt.bold} onclick={() => (txt.bold = !txt.bold)} title={t("Pogrubienie")}><b>B</b></button>
      <button class="flat" class:on={txt.italic} onclick={() => (txt.italic = !txt.italic)} title={t("Kursywa")}><i>I</i></button>
    {/if}
    <div class="tnum wide"><NumField label={t("Odstęp liter")} bind:value={txt.spacing} min={-5} max={20} step={0.1} decimals={1} unit=" mm" /></div>
    <span class="dim">{stitchFont ? t("kliknij na tamborku · wysokość = wielkie litery") : t("kliknij na tamborku · małe litery (< 6 mm) szyj satyną")}</span>
  {:else if tool === "eraser"}
    <div class="seg">
      <button class:on={brushMode === "erase"} onclick={() => (brushMode = "erase")}>{t("Wymaż")}</button>
      <button class:on={brushMode === "restore"} onclick={() => (brushMode = "restore")}>{t("Przywróć")}</button>
    </div>
    <div class="tnum"><NumField label={t("Rozmiar")} bind:value={brushR} min={0.2} max={20} step={0.1} decimals={1} unit="%" /></div>
    <button class="flat" onclick={() => doEdit("reset")} title={t("Cofa całą edycję oryginału")}>{t("Przywróć oryginał")}</button>
  {:else if tool === "pipette"}
    <Check bind:checked={params.remove_bg} label={t("Usuń tło")} />
    <span class="swatch" style="background:rgb({params.bg_rgb})"></span>
    <div class="tnum"><NumField label={t("Tolerancja tła")} bind:value={params.bg_tol} min={1} max={60} /></div>
    <button class="flat" onclick={cutBackground} disabled={!source || source.is_svg} title={t("Wymazuje ten kolor z oryginału — jak gumka, da się cofnąć")}>{t("Wytnij tło na stałe")}</button>
  {:else if editObj && editMode}
    <span class="mode on">Edit Mode</span>
    <span class="dim">{tb(obj!.name)} · {ed?.count ?? 0}/{ed?.total ?? 0}{t(" pkt")}</span>
    <div class="seg" title={t("Typ uchwytów zaznaczonych punktów (V)")}>
      {#each C.HANDLE_NAMES as n, t}
        <button class="hbtn" class:on={ed?.types?.[0] === t && ed?.types?.[1] === t} disabled={!ed?.count} onclick={() => E()?.setHandleType(t)}
          title={n} style="color:{HANDLE_COLORS[t]}"><Icon name={C.HANDLE_ICONS[t]} size={15} /></button>
      {/each}
    </div>
    {#if ed?.satin && ed?.width != null}
      <div class="tnum"><NumField label={t("Szer. punktu")} value={ed.width} min={0} max={8} step={0.05} decimals={2} unit=" mm" onchange={(w) => E()?.setWidth(w)} /></div>
    {/if}
    <button class="flat" onclick={(e) => pointMenu(e.clientX, e.clientY + 12)} title={t("Menu punktów (PPM na hafcie)")}>{t("Punkty ▾")}</button>
  {:else if editObj}
    <span class="mode">Object Mode</span>
    <span class="dim">{tb(obj!.name)}</span>
    {#if editObj.vector.text?.font.startsWith("✿ ")}
      <span class="dim">{t("G / R / S — przesuń, obróć, skaluj")}</span>
    {:else}
      <button class="flat" onclick={toggleEditMode} title="Tab">{t("Edytuj punkty (Tab)")}</button>
    {/if}
  {:else if obj?.layer === 0}
    <span class="dim">{tb(obj!.name)}{t(" · obiekt z obrazu")}</span>
    <button class="flat" onclick={bake} title={t("Kopiuje obiekty z obrazu do nowej warstwy jako edytowalne kształty")}><Icon name="bake" size={13} /> {t("Wypal do edycji")}</button>
  {:else}
    <span class="dim">{t("Kliknij obiekt na hafcie")}</span>
  {/if}
  {#if source?.image && !source.is_svg && ["wand", "lasso", "pipette", "eraser"].includes(tool)}
    <div class="vsep"></div>
    <button class="flat" onclick={() => doEdit("erase_sel")} disabled={!selImage} title={t("Wymaż zaznaczony obszar z oryginału (Delete)")}>{t("Wymaż zaznaczone")}</button>
    <button class="flat" onclick={() => doEdit("restore_sel")} disabled={!selImage} title={t("Przywróć wymazane piksele w zaznaczeniu")}>{t("Przywróć zaznaczone")}</button>
    <button class="flat" onclick={() => doSelect("invert")} title="Ctrl+I">{t("Odwróć")}</button>
    <button class="flat" onclick={() => doSelect("clear")} disabled={!selImage} title="A · Alt+A"><Icon name="close" size={13} /> {t("Wyczyść zaznaczenie")}</button>
  {/if}
</div>
