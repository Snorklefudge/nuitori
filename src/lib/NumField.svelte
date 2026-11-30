<script lang="ts">
  // Pole liczbowe jak w Blenderze: przeciągnij w poziomie, żeby zmienić; kliknij, żeby wpisać.
  // Shift = precyzyjnie, Ctrl = co 10 kroków. Wypełnienie pokazuje położenie w zakresie.
  // slider = false: pole liczbowe bez paska (jak Location w Blenderze) — przeciąganie zmienia o krok na piksel, strzałki ◂ ▸.
  // Nad polem: Backspace = wartość domyślna (`def`), „-” = zmiana znaku, Ctrl+C / Ctrl+V = kopiuj / wklej, Enter = wpisz,
  // Ctrl+kółko = o krok. PPM = menu. Wpisywanie przyjmuje wyrażenia: 10+5, *2, (3+1)/2, 12 mm.
  // oncommit: wartość końcowa (puszczenie myszy / wpisanie), bez wartości pośrednich; onresetall: „przywróć całą grupę”.
  import { t } from "./i18n.ts";
  import { pretty } from "./constants.ts";
  let { label, value = $bindable(), min = -1e6, max = 1e6, step = 1, decimals = 0, unit = "", slider = true, def, onchange, oncommit, onresetall }: {
    label: string; value: number; min?: number; max?: number; step?: number; decimals?: number; unit?: string; slider?: boolean;
    def?: number; onchange?: (v: number) => void; oncommit?: (v: number) => void; onresetall?: () => void;
  } = $props();

  let editing = $state(false);
  let hover = $state(false);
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
  /// Ustaw i zatwierdź (strzałki, kółko, Backspace, wklejenie).
  function apply(v, snap = false) {
    set(v, snap);
    oncommit?.(value);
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
    let v = slider ? start.v + (dx / width) * (max - min) * k : start.v + dx * step * k;
    if (e.ctrlKey) v = Math.round(v / (step * 10)) * step * 10;
    set(v);
  }

  function up() {
    if (start?.moved) oncommit?.(value);
    if (start && !start.moved) edit();
    start = null;
  }

  function edit() {
    editing = true;
    text = String(value);
    queueMicrotask(() => el.querySelector("input")?.select());
  }

  /// Wyrażenie: + - * / ( ), przecinek dziesiętny, jednostki ignorowane; zaczyna się od operatora = względem obecnej wartości.
  function evaluate(src: string, cur: number): number | null {
    let s = src.replace(/,/g, ".").replace(/[a-zA-Z°%\s]+/g, "");
    if (/^[*/]/.test(s) || (/^[+]/.test(s) && s.length > 1)) s = cur + s;
    let i = 0;
    const num = (): number => {
      if (s[i] === "(") {
        i++;
        const v = expr();
        if (s[i++] !== ")") throw 0;
        return v;
      }
      if (s[i] === "-") return i++, -num();
      if (s[i] === "+") return i++, num();
      const m = /^\d*\.?\d+(e[+-]?\d+)?|^\d+\./.exec(s.slice(i));
      if (!m) throw 0;
      i += m[0].length;
      return parseFloat(m[0]);
    };
    const term = (): number => {
      let v = num();
      while (s[i] === "*" || s[i] === "/") v = s[i++] === "*" ? v * num() : v / num();
      return v;
    };
    const expr = (): number => {
      let v = term();
      while (s[i] === "+" || s[i] === "-") v = s[i++] === "+" ? v + term() : v - term();
      return v;
    };
    try {
      const v = expr();
      return i === s.length && isFinite(v) ? v : null;
    } catch {
      return null;
    }
  }

  function commit() {
    if (!editing) return;
    const v = evaluate(text, value);
    if (v != null) set(v, false);
    editing = false;
    oncommit?.(value);
  }

  const copy = () => navigator.clipboard?.writeText(value.toFixed(decimals));
  async function paste() {
    const v = evaluate((await navigator.clipboard?.readText()) ?? "", value);
    if (v != null) apply(v);
  }
  const reset = () => def != null && apply(def);

  // Klawisze nad polem (bez kliknięcia) — przed skrótami aplikacji (Backspace / Ctrl+C nie trafiają do widoku).
  function hoverKeys(e: KeyboardEvent) {
    if (!hover || editing || start) return;
    const k = e.key;
    let used = true;
    if (k === "Backspace" && def != null) reset();
    else if (k === "-" && !e.ctrlKey && min < 0) apply(-value);
    else if (k === "Enter") edit();
    else if (e.ctrlKey && e.code === "KeyC") copy();
    else if (e.ctrlKey && e.code === "KeyV") paste();
    else used = false;
    if (used) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  }
  $effect(() => {
    if (!hover) return;
    window.addEventListener("keydown", hoverKeys, true);
    return () => window.removeEventListener("keydown", hoverKeys, true);
  });

  function wheel(e: WheelEvent) {
    if (!e.ctrlKey || editing) return;
    e.preventDefault();
    apply(value + (e.deltaY < 0 ? step : -step) * (e.shiftKey ? 0.1 : 1), true);
  }

  // Menu PPM rysuje aplikacja (panele mają backdrop-filter, w którym position: fixed się psuje).
  function menu(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    window.dispatchEvent(new CustomEvent("nui-menu", { detail: { x: e.clientX, y: e.clientY, items: [
      { label: t("Przywróć domyślną wartość"), fn: reset, key: "Backspace", dis: def == null || value === def },
      ...(onresetall ? [{ label: t("Przywróć wszystkie w grupie"), fn: onresetall }] : []),
      null,
      { label: t("Kopiuj wartość"), fn: copy, key: pretty("Ctrl+C") },
      { label: t("Wklej wartość"), fn: paste, key: pretty("Ctrl+V") },
    ] } }));
  }
  const arrow = (e: PointerEvent, d: number) => {
    e.stopPropagation();
    if (e.button === 0) apply(value + d * step * (e.shiftKey ? 0.1 : 1), true);
  };
</script>

<div class="num" class:editing class:arrows={!slider} bind:this={el} onpointerdown={down} onpointermove={move} onpointerup={up}
  onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)} onwheel={wheel} oncontextmenu={menu}
  role="slider" aria-valuenow={value} aria-valuemin={min} aria-valuemax={max} tabindex="0">
  {#if editing}
    <!-- svelte-ignore a11y_autofocus -->
    <input type="text" bind:value={text} autofocus onblur={commit}
      onkeydown={(e) => { if (e.key === "Enter") commit(); if (e.key === "Escape") editing = false; }} />
  {:else}
    {#if slider}<div class="fill" style="width:{fill}%"></div>{/if}
    {#if !slider}<button class="arr l flat" tabindex="-1" aria-label="−" onpointerdown={(e) => arrow(e, -1)}>‹</button>{/if}
    <span class="label">{label}</span>
    <span class="value">{value.toFixed(decimals)}{unit}</span>
    {#if !slider}<button class="arr r flat" tabindex="-1" aria-label="+" onpointerdown={(e) => arrow(e, 1)}>›</button>{/if}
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
  /* Strzałki jak w Blenderze: widoczne po najechaniu, tekst nie skacze. */
  .arr {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 14px;
    padding: 0;
    height: auto;
    border: none;
    background: transparent;
    color: var(--text-dim);
    font-size: 14px;
    line-height: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
  }
  .arr.l {
    left: 0;
  }
  .arr.r {
    right: 0;
  }
  .num:hover .arr {
    opacity: 1;
  }
  .arr:hover {
    color: var(--text);
    background: #ffffff14;
  }
  .arrows {
    padding: 0 14px;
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
