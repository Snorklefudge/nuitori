<script lang="ts">
  // Pole liczbowe jak w Blenderze: przeciągnij w poziomie, żeby zmienić; kliknij, żeby wpisać.
  // Shift = precyzyjnie. Wypełnienie pokazuje położenie w zakresie.
  // slider = false: pole liczbowe bez paska (jak Location w Blenderze) — przeciąganie zmienia o krok na piksel.
  // oncommit: wartość końcowa (puszczenie myszy / wpisanie), bez wartości pośrednich.
  let { label, value = $bindable(), min = -1e6, max = 1e6, step = 1, decimals = 0, unit = "", slider = true, onchange, oncommit }: {
    label: string; value: number; min?: number; max?: number; step?: number; decimals?: number; unit?: string; slider?: boolean;
    onchange?: (v: number) => void; oncommit?: (v: number) => void;
  } = $props();

  let editing = $state(false);
  let text = $state("");
  let el: HTMLElement;
  let start: { x: number; v: number; moved: boolean } | null = null;

  const fill = $derived(Math.max(0, Math.min(1, (value - min) / (max - min))) * 100);

  // snap = false: wartość wpisana ręcznie — bez zaokrąglania do kroku (jak w Blenderze), tylko do `decimals`.
  function set(v, snap = true) {
    v = Math.max(min, Math.min(max, snap ? Math.round(v / step) * step : v));
    v = Number(v.toFixed(decimals));
    if (v !== value) {
      value = v;
      onchange?.(v);
    }
  }

  function down(e) {
    if (editing || e.button !== 0) return;
    el.setPointerCapture(e.pointerId);
    start = { x: e.clientX, v: value, moved: false };
  }

  function move(e) {
    if (!start) return;
    const dx = e.clientX - start.x;
    if (Math.abs(dx) > 2) start.moved = true;
    if (!start.moved) return;
    const width = el.getBoundingClientRect().width;
    const k = e.shiftKey ? 0.1 : 1;
    set(slider ? start.v + (dx / width) * (max - min) * k : start.v + dx * step * k);
  }

  function up() {
    if (start?.moved) oncommit?.(value);
    if (start && !start.moved) {
      editing = true;
      text = String(value);
      queueMicrotask(() => el.querySelector("input")?.select());
    }
    start = null;
  }

  function commit() {
    if (!editing) return;
    const v = parseFloat(text.replace(",", "."));
    if (!isNaN(v)) set(v, false);
    editing = false;
    oncommit?.(value);
  }
</script>

<div class="num" class:editing bind:this={el} onpointerdown={down} onpointermove={move} onpointerup={up} role="slider"
  aria-valuenow={value} aria-valuemin={min} aria-valuemax={max} tabindex="0">
  {#if editing}
    <!-- svelte-ignore a11y_autofocus -->
    <input type="text" bind:value={text} autofocus onblur={commit}
      onkeydown={(e) => { if (e.key === "Enter") commit(); if (e.key === "Escape") editing = false; }} />
  {:else}
    {#if slider}<div class="fill" style="width:{fill}%"></div>{/if}
    <span class="label">{label}</span>
    <span class="value">{value.toFixed(decimals)}{unit}</span>
  {/if}
</div>

<style>
  .num {
    flex: none; /* w kolumnie z przewijaniem (okno ustawień) nie może się zgniatać */
    position: relative;
    height: 22px;
    background: var(--widget);
    border-radius: var(--radius);
    overflow: hidden;
    cursor: ew-resize;
    display: flex;
    align-items: center;
    padding: 0 8px;
    gap: 8px;
  }
  .num:hover {
    background: var(--widget-hover);
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--accent);
    pointer-events: none;
  }
  .label,
  .value {
    position: relative;
    white-space: nowrap;
  }
  .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .editing {
    padding: 0;
    cursor: text;
  }
  .editing input {
    width: 100%;
    height: 100%;
    border: 1px solid var(--accent);
  }
</style>
