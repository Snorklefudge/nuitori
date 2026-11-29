<script lang="ts">
  // Pole liczbowe jak w Blenderze: przeciągnij w poziomie, żeby zmienić; kliknij, żeby wpisać.
  // Shift = precyzyjnie. Wypełnienie pokazuje położenie w zakresie.
  let { label, value = $bindable(), min, max, step = 1, decimals = 0, unit = "", onchange }: {
    label: string; value: number; min: number; max: number; step?: number; decimals?: number; unit?: string; onchange?: (v: number) => void;
  } = $props();

  let editing = $state(false);
  let text = $state("");
  let el: HTMLElement;
  let start: { x: number; v: number; moved: boolean } | null = null;

  const fill = $derived(Math.max(0, Math.min(1, (value - min) / (max - min))) * 100);

  function set(v) {
    v = Math.max(min, Math.min(max, Math.round(v / step) * step));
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
    set(start.v + (dx / width) * (max - min) * k);
  }

  function up() {
    if (start && !start.moved) {
      editing = true;
      text = String(value);
      queueMicrotask(() => el.querySelector("input")?.select());
    }
    start = null;
  }

  function commit() {
    const v = parseFloat(text.replace(",", "."));
    if (!isNaN(v)) set(v);
    editing = false;
  }
</script>

<div class="num" class:editing bind:this={el} onpointerdown={down} onpointermove={move} onpointerup={up} role="slider"
  aria-valuenow={value} aria-valuemin={min} aria-valuemax={max} tabindex="0">
  {#if editing}
    <!-- svelte-ignore a11y_autofocus -->
    <input type="text" bind:value={text} autofocus onblur={commit}
      onkeydown={(e) => { if (e.key === "Enter") commit(); if (e.key === "Escape") editing = false; }} />
  {:else}
    <div class="fill" style="width:{fill}%"></div>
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
