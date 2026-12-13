<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import NumField from "./NumField.svelte";
  import type { Output, Layer, Source } from "./types.ts";
  let { out, layers, activeL, source, height, layerOp, toggleVisible, moveObj, selExtra = [], addSel, selectSet, toggleLock, refSel = [], setRefs, pickRef, refLayer, tracing = null, setOpacity, setLayer,
    selected = $bindable(), activeLayer = $bindable(), tab = $bindable() }: {
    out: Output | null; layers: Layer[]; activeL: Layer | undefined; source: Source | null; height: number;
    layerOp: (op: string, id?: number, name?: string | null) => void; toggleVisible: (i: number) => void;
    moveObj: (dir: number, i?: number | null) => void; selected: number | null; selExtra?: number[]; addSel?: (i: number) => void; selectSet?: (active: number, extra: number[]) => void; toggleLock: (i: number) => void;
    refSel?: number[]; setRefs: (p: Record<string, unknown>[], remove?: number[]) => void; pickRef: (id: number, add: boolean) => void;
    refLayer: (r: { layer: number }) => number; tracing?: number | null; setOpacity: (v: number) => void; setLayer: (layer: number, idx?: number[]) => void; activeLayer: number; tab: string;
  } = $props();
  const objs = $derived(out?.objects ?? []);
  // Krycie zaznaczenia (jak nad listą warstw w Affinity / Photoshopie): obiekt albo obrazy podkładu.
  // Bez zaznaczenia: krycie aktywnej warstwy (grupy).
  const opacity = $derived(selected != null ? objs[selected]?.opacity ?? 1
    : refSel.length ? (out?.refs ?? []).find((r) => refSel.includes(r.id))?.opacity ?? null
    : activeL && !activeL.raster ? activeL.opacity ?? 1 : null);
  // Jak w programach graficznych: na górze listy to, co na wierzchu (szyte na końcu) — odwrotnie niż kolejność szycia.
  // Warstwa śledzenia obrazu (dawny Oryginał) widoczna tylko, gdy coś z niej jest: konwersja albo stary projekt.
  const shownLayers = $derived([...layers].filter((l) => !l.raster || (source && !source.blank) || objs.some((o) => o.layer === l.id)).reverse());
  const refsIn = (id: number, top: boolean) => [...(out?.refs ?? [])].reverse().filter((r) => refLayer(r) === id && !!r.top === top);
  const shownObjs = $derived(objs.map((o, i) => [o, i] as const).reverse());
  let collapsed: Record<number, boolean> = $state({}); // id warstwy → zwinięta
  let renaming: number | null = $state(null); // id warstwy w trakcie zmiany nazwy
  // Przyciski z boku listy: działają na zaznaczony obiekt, a bez niego na aktywną warstwę.
  function outRemove() {
    if (selected != null) moveObj(0);
    else if (activeL && !activeL.raster) layerOp("remove");
  }
  function outMove(dir) {
    if (selected != null) moveObj(dir);
    else layerOp(dir < 0 ? "up" : "down");
  }

  // Oczko jak w Blenderze: wciśnij i przeciągnij po innych oczkach tego samego rodzaju — dostają ten sam stan.
  let eyeDrag: { kind: string; on: boolean; done: Set<number> } | null = null;
  function eyeDown(e, kind: string, id: number, visible: boolean, toggle: () => void) {
    if (e.button !== 0) return;
    e.preventDefault();
    eyeDrag = { kind, on: !visible, done: new Set([id]) };
    toggle();
    window.addEventListener("pointerup", () => (eyeDrag = null), { once: true });
  }
  function eyeEnter(kind: string, id: number, visible: boolean, toggle: () => void) {
    if (!eyeDrag || eyeDrag.kind !== kind || eyeDrag.done.has(id)) return;
    eyeDrag.done.add(id);
    if (visible !== eyeDrag.on) toggle();
  }

  // Przeciąganie wierszy w Obiektach (pointer events — HTML5 drag&drop koliduje z upuszczaniem plików w Tauri).
  const ROW_H = 24;
  // toLayer: upuszczenie na inną warstwę (jej wiersz albo obiekty) przenosi tam obiekt (i resztę zaznaczenia).
  let rowDrag: { from: number; to: number; y0: number; moved: boolean; toLayer: number | null } | null = $state(null);
  function rowDown(e, i) {
    if (e.button !== 0 || e.target.closest("button")) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    rowDrag = { from: i, to: i, y0: e.clientY, moved: false, toLayer: null };
  }
  function rowMove(e) {
    if (!rowDrag) return;
    const dy = e.clientY - rowDrag.y0;
    if (Math.abs(dy) > 4) rowDrag.moved = true;
    if (!rowDrag.moved) return;
    const l = objs[rowDrag.from].layer;
    const over = Number((document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-layer]") as HTMLElement | null)?.dataset.layer ?? l);
    rowDrag.toLayer = over !== l && l !== 0 && layers.some((L) => L.id === over && !L.raster) ? over : null;
    if (rowDrag.toLayer != null) return;
    // Kolejność tylko w obrębie warstwy przeciąganego obiektu.
    const first = objs.findIndex((o) => o.layer === l);
    const last = objs.findLastIndex((o) => o.layer === l);
    rowDrag.to = Math.max(first, Math.min(last, rowDrag.from - Math.round(dy / ROW_H))); // lista odwrócona
  }
  // Jak w eksploratorze: Ctrl = dodaj / odejmij jeden, Shift = zakres od kotwicy (ostatni zwykły / Ctrl klik).
  let anchor: number | null = null;
  function rowUp(i, e) {
    const d = rowDrag;
    rowDrag = null;
    if (!d) return;
    if (!d.moved && (e.ctrlKey || e.metaKey) && addSel) return (anchor = i), addSel(i);
    const a = anchor ?? selected;
    if (!d.moved && e.shiftKey && selectSet && a != null && objs[a]) {
      const shown = new Set(shownLayers.map((l) => l.id));
      const [lo, hi] = [Math.min(a, i), Math.max(a, i)];
      const range = objs.map((o, k) => k).filter((k) => k >= lo && k <= hi && shown.has(objs[k].layer) && !collapsed[objs[k].layer]);
      return selectSet(i, range.filter((k) => k !== i));
    }
    if (!d.moved) {
      anchor = i;
      selected = i;
      activeLayer = objs[i].layer;
      tab = "obiekt";
    } else if (d.toLayer != null) {
      setLayer(d.toLayer, selected === d.from || selExtra.includes(d.from) ? undefined : [d.from]);
    } else if (d.to !== d.from) {
      selected = d.from;
      moveObj(d.to - d.from, d.from);
    }
  }
</script>

<section class="area outliner" style="height:{height}px">
  <div class="ahead" title={t("Góra listy = szyte na końcu")}><Icon name="layers" size={13} /> {t("Warstwy")}</div>
  <div class="obar">
    <span class="dim">{t("Krycie")}:</span>
    <div class="onum" class:off={opacity == null}>
      <NumField label="" value={Math.round((opacity ?? 1) * 100)} min={5} max={100} step={5} unit=" %" onchange={(v) => opacity != null && setOpacity(v / 100)} />
    </div>
  </div>
  <div class="olist">
    <div class="rows">
      {#each shownLayers as L (L.id)}
        <div class="row lrow" class:sel={selected == null && activeLayer === L.id} class:active={activeLayer === L.id} class:hidden={!L.visible}
          class:droptarget={rowDrag?.toLayer === L.id} data-layer={L.id}
          onclick={() => { activeLayer = L.id; selected = null; }} ondblclick={() => !L.raster && (renaming = L.id)}
          role="button" tabindex="0" onkeydown={() => {}}>
          <button class="flat eye" onclick={(e) => { e.stopPropagation(); collapsed[L.id] = !collapsed[L.id]; }}>
            <Icon name={collapsed[L.id] ? "chevron" : "caret"} size={12} />
          </button>
          <span style="display:flex;color:{L.raster ? '#e06666' : '#f0a14a'}"><Icon name={L.raster ? "image" : "layers"} size={13} /></span>
          {#if renaming === L.id}
            <!-- svelte-ignore a11y_autofocus -->
            <input class="rename" value={L.name} autofocus onclick={(e) => e.stopPropagation()}
              onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") { renaming = null; } e.stopPropagation(); }}
              onblur={(e) => { if (renaming === L.id && e.currentTarget.value !== L.name) layerOp("rename", L.id, e.currentTarget.value); renaming = null; }} />
          {:else}
            <span class="oname">{L.raster ? (tracing != null ? t("Konwersja obrazu") : t("Oryginał")) : tb(L.name)}</span>
          {/if}
          <span class="dim small">{objs.filter((o) => o.layer === L.id).length + (L.raster ? 0 : refsIn(L.id, true).length + refsIn(L.id, false).length)}</span>
          <button class="flat eye" onclick={(e) => { e.stopPropagation(); if (e.detail === 0) layerOp("visible", L.id); }}
            onpointerdown={(e) => eyeDown(e, "layer", L.id, L.visible, () => layerOp("visible", L.id))}
            onpointerenter={() => eyeEnter("layer", L.id, L.visible, () => layerOp("visible", L.id))} title={t("Pokaż / ukryj warstwę")}>
            <Icon name={L.visible ? "eye" : "eyeoff"} size={14} />
          </button>
        </div>
        {#if !collapsed[L.id]}
        {#snippet refRow(r)}
          <div class="row child" class:sel={refSel.includes(r.id)} class:hidden={!r.visible || !L.visible || r.id === tracing} role="button" tabindex="0" onkeydown={() => {}}
            onclick={(e) => pickRef(r.id, e.shiftKey)}>
            <span style="display:flex;color:#8ab4f8"><Icon name="image" size={13} /></span>
            <span class="oname">{r.name}</span>
            <span class="dim small">{r.id === tracing ? t("konwersja") : `${Math.round(r.opacity * 100)}%`}</span>
            <button class="flat eye" class:dim={!r.locked} onclick={(e) => { e.stopPropagation(); if (e.detail === 0) setRefs([{ id: r.id, locked: !r.locked }]); }}
              onpointerdown={(e) => eyeDown(e, "rlock", r.id, !r.locked, () => setRefs([{ id: r.id, locked: !r.locked }]))}
              onpointerenter={() => eyeEnter("rlock", r.id, !r.locked, () => setRefs([{ id: r.id, locked: !r.locked }]))} title={t("Zablokuj / odblokuj")}>
              <Icon name={r.locked ? "lock" : "unlock"} size={13} />
            </button>
            <button class="flat eye" onclick={(e) => { e.stopPropagation(); if (e.detail === 0) setRefs([{ id: r.id, visible: !r.visible }]); }}
              onpointerdown={(e) => eyeDown(e, "rvis", r.id, r.visible, () => setRefs([{ id: r.id, visible: !r.visible }]))}
              onpointerenter={() => eyeEnter("rvis", r.id, r.visible, () => setRefs([{ id: r.id, visible: !r.visible }]))} title={t("Pokaż / ukryj")}>
              <Icon name={r.visible ? "eye" : "eyeoff"} size={14} />
            </button>
          </div>
        {/snippet}
        {#each refsIn(L.id, true) as r (r.id)}{@render refRow(r)}{/each}
        {#each shownObjs as [o, i] (i)}
        {#if o.layer === L.id}
        <div class="row child" class:sel={selected === i} class:sel2={selExtra.includes(i)} class:hidden={!o.visible || !L.visible}
          data-layer={L.id} class:dragging={rowDrag?.moved && rowDrag.from === i}
          class:drop-above={rowDrag?.moved && rowDrag.toLayer == null && rowDrag.to === i && rowDrag.to > rowDrag.from}
          class:drop-below={rowDrag?.moved && rowDrag.toLayer == null && rowDrag.to === i && rowDrag.to < rowDrag.from}
          onpointerdown={(e) => rowDown(e, i)} onpointermove={rowMove} onpointerup={(e) => rowUp(i, e)}
          role="button" tabindex="0" onkeydown={() => {}}>
          <span style="display:flex;color:#7bc96f"><Icon name={o.kind === "running" ? "running" : o.kind === "satin" ? (o.vector?.rail ? "rails" : "satin") : o.vector?.text ? "text" : "fill"} size={13} /></span>
          <span class="swatch" style="background:rgb({o.thread.rgb})"></span>
          <span class="oname">{tb(o.name)}</span>
          <span class="dim small">{o.stitches}</span>
          <button class="flat eye" class:dim={!o.locked} onclick={(e) => { if (e.detail === 0) toggleLock(i); }}
            onpointerdown={(e) => eyeDown(e, "lock", i, !o.locked, () => toggleLock(i))}
            onpointerenter={() => eyeEnter("lock", i, !o.locked, () => toggleLock(i))} title={t("Zablokuj / odblokuj — zablokowanego nie da się kliknąć ani przesunąć w widoku")}>
            <Icon name={o.locked ? "lock" : "unlock"} size={13} />
          </button>
          <button class="flat eye" onclick={(e) => { if (e.detail === 0) toggleVisible(i); }}
            onpointerdown={(e) => eyeDown(e, "obj", i, o.visible, () => toggleVisible(i))}
            onpointerenter={() => eyeEnter("obj", i, o.visible, () => toggleVisible(i))} title={t("Pokaż / ukryj (H)")}>
            <Icon name={o.visible ? "eye" : "eyeoff"} size={14} />
          </button>
        </div>
        {/if}
        {/each}
        {#each refsIn(L.id, false) as r (r.id)}{@render refRow(r)}{/each}
        {#if L.raster && !objs.some((o) => o.layer === L.id)}<div class="dim child pad small">{t("Brak obiektów")}</div>{/if}
        {#if !L.raster && !objs.some((o) => o.layer === L.id) && !refsIn(L.id, true).length && !refsIn(L.id, false).length}<div class="dim child pad small">{t("Pusta — narysuj coś")}</div>{/if}
        {/if}
      {:else}
        <div class="dim pad">{t("Otwórz obraz albo SVG")}</div>
      {/each}
    </div>
    <!-- Kolumna przycisków jak w listach Blendera -->
    <div class="ocol">
      <button class="flat" onclick={() => layerOp("add")} disabled={!source} title={t("Nowa warstwa haftu (nad aktywną)")}><Icon name="plus" size={13} /></button>
      <button class="flat" onclick={() => layerOp("merge")} disabled={selected != null || !activeL || activeL.raster || layers.filter((l) => !l.raster).length < 2}
        title={t("Rozgrupuj — obiekty aktywnej warstwy przechodzą do warstwy niżej, warstwa znika")}><Icon name="ungroup" size={13} /></button>
      <button class="flat" onclick={outRemove} disabled={selected == null && (!activeL || activeL.raster)} title={t("Usuń zaznaczony obiekt albo aktywną warstwę (X)")}><Icon name="minus" size={13} /></button>
      <div class="osep"></div>
      <button class="flat" onclick={() => outMove(1)} disabled={!source} title={t("Wyżej — szyty później")}><Icon name="up" size={13} /></button>
      <button class="flat" onclick={() => outMove(-1)} disabled={!source} title={t("Niżej — szyty wcześniej")}><Icon name="down" size={13} /></button>
    </div>
  </div>
</section>

<style>
  .obar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px;
    border-bottom: 1px solid var(--line-2);
  }
  .onum {
    width: 110px;
  }
  .droptarget {
    outline: 1px solid var(--accent);
    outline-offset: -1px;
  }
  .onum.off {
    opacity: 0.4;
    pointer-events: none;
  }
</style>
