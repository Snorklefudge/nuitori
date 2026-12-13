<script lang="ts">
  // Symulator szycia: odtwarza wzór wkłucie po wkłuciu w kolejności szycia.
  import { t } from "./i18n.ts";
  import Icon from "./Icon.svelte";
  import Dropdown from "./Dropdown.svelte";
  import type { Output } from "./types.ts";

  let { out, pos = $bindable(null) }: { out: Output | null; pos: number | null } = $props();

  const SPEEDS = [100, 300, 1000, 3000, 10000].map((v) => ({ value: v, label: `${v}/s` }));
  let speed = $state(300);
  let playing = $state(false);

  // Granice kolorów (początek każdego bloku) i łączna liczba wkłuć.
  const starts = $derived.by(() => {
    let n = 0;
    return (out?.blocks ?? []).map((b) => {
      const s = n;
      n += b.runs.reduce((a, r) => a + r.length / 2, 0);
      return s;
    });
  });
  const total = $derived((out?.blocks ?? []).reduce((a, b) => a + b.runs.reduce((c, r) => c + r.length / 2, 0), 0));
  const color = $derived(pos == null ? 0 : starts.filter((s) => s < Math.max(1, pos!)).length);

  /** Spacja: otwiera symulator i startuje, potem pauza / wznowienie. */
  export function toggle() {
    if (pos == null || pos >= total) pos = 0;
    playing = !playing;
  }
  export function close() {
    playing = false;
    pos = null;
  }

  $effect(() => {
    if (!playing) return;
    let last = performance.now();
    let frame = requestAnimationFrame(function step(now) {
      pos = Math.min(total, (pos ?? 0) + Math.max(1, Math.round(((now - last) / 1000) * speed)));
      last = now;
      if (pos >= total) playing = false;
      else frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  });
  $effect(() => {
    if (pos != null && pos > total) pos = total;
  });

  const jump = (dir: number) => {
    const p = pos ?? 0;
    pos = dir < 0 ? ([...starts].reverse().find((s) => s < p) ?? 0) : (starts.find((s) => s > p) ?? total);
  };
</script>

{#if pos != null}
  <div class="simbar" role="presentation" onpointerdown={(e) => e.stopPropagation()}>
    <button class="flat" onclick={() => jump(-1)} title={t("Poprzedni kolor")}>⏮</button>
    <button class="flat" onclick={toggle} title={t("Odtwórz / pauza (Spacja)")}>{playing ? "⏸" : "▶"}</button>
    <button class="flat" onclick={() => jump(1)} title={t("Następny kolor")}>⏭</button>
    <input type="range" min="0" max={total} bind:value={pos} oninput={() => (playing = false)} />
    <span class="dim small">{pos.toLocaleString()} / {total.toLocaleString()} · {t("kolor")} {color}/{starts.length}</span>
    <Dropdown bind:value={speed} options={SPEEDS} />
    <button class="flat" onclick={close} title={t("Zamknij symulator")}><Icon name="close" size={12} /></button>
  </div>
{/if}

<style>
  .simbar {
    position: absolute;
    left: 50%;
    bottom: 12px;
    transform: translateX(-50%);
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: 8px;
    background: #1d1d1de8;
    box-shadow: 0 2px 10px #0006;
  }
  input[type="range"] {
    width: min(40vw, 420px);
  }
  .small {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
</style>
