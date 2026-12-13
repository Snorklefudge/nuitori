<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import type { Output, Layer, Source } from "./types.ts";
  let { out, layers, activeL, source, height, layerOp, toggleVisible, moveObj, selExtra = [], addSel, toggleLock, refSel = [], setRefs, pickRef, refLayer, tracing = null,
    selected = $bindable(), activeLayer = $bindable(), tab = $bindable() }: {
    out: Output | null; layers: Layer[]; activeL: Layer | undefined; source: Source | null; height: number;
    layerOp: (op: string, id?: number, name?: string | null) => void; toggleVisible: (i: number) => void;
    moveObj: (dir: number, i?: number | null) => void; selected: number | null; selExtra?: number[]; addSel?: (i: number) => void; toggleLock: (i: number) => void;
    refSel?: number[]; setRefs: (p: Record<string, unknown>[], remove?: number[]) => void; pickRef: (id: number, add: boolean) => void;
    refLayer: (r: { layer: number }) => number; tracing?: number | null; activeLayer: number; tab: string;
  } = $props();
  const objs = $derived(out?.objects ?? []);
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
  let rowDrag: { from: number; to: number; y0: number; moved: boolean } | null = $state(null);
  function rowDown(e, i) {
    if (e.button !== 0 || e.target.closest("button")) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    rowDrag = { from: i, to: i, y0: e.clientY, moved: false };
  }
  function rowMove(e) {
    if (!rowDrag) return;
    const dy = e.clientY - rowDrag.y0;
    if (Math.abs(dy) > 4) rowDrag.moved = true;
    if (!rowDrag.moved) return;
    // Tylko w obrębie warstwy przeciąganego obiektu.
    const l = objs[rowDrag.from].layer;
    const first = objs.findIndex((o) => o.layer === l);
    const last = objs.findLastIndex((o) => o.layer === l);
    rowDrag.to = Math.max(first, Math.min(last, rowDrag.from - Math.round(dy / ROW_H))); // lista odwrócona
  }
  function rowUp(i, e) {
    const d = rowDrag;
    rowDrag = null;
    if (!d) return;
    if (!d.moved && e.shiftKey && addSel) return addSel(i);
    if (!d.moved) {
      selected = i;
      activeLayer = objs[i].layer;
      tab = "obiekt";
    } else if (d.to !== d.from) {
      selected = d.from;
      moveObj(d.to - d.from, d.from);
    }
  }
</script>

<section class="area outliner" style="height:{height}px">
  <div class="ahead"><Icon name="layers" size={13} /> {t("Warstwy")} <span class="dim small">{t("· góra = szyte na końcu")}</span></div>
  <div class="olist">
    <div class="rows">
      {#each shownLayers as L (L.id)}
        <div class="row lrow" class:sel={selected == null && activeLayer === L.id} class:active={activeLayer === L.id} class:hidden={!L.visible}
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
          class:dragging={rowDrag?.moved && rowDrag.from === i}
          class:drop-above={rowDrag?.moved && rowDrag.to === i && rowDrag.to > rowDrag.from}
          class:drop-below={rowDrag?.moved && rowDrag.to === i && rowDrag.to < rowDrag.from}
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
      <button class="flat" onclick={outRemove} disabled={selected == null && (!activeL || activeL.raster)} title={t("Usuń zaznaczony obiekt albo aktywną warstwę (X)")}><Icon name="minus" size={13} /></button>
      <div class="osep"></div>
      <button class="flat" onclick={() => outMove(1)} disabled={!source} title={t("Wyżej — szyty później")}><Icon name="up" size={13} /></button>
      <button class="flat" onclick={() => outMove(-1)} disabled={!source} title={t("Niżej — szyty wcześniej")}><Icon name="down" size={13} /></button>
    </div>
  </div>
</section>
