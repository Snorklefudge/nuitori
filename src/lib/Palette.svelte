<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import type { Settings, Thread, Output } from "./types.ts";
  let { settings, allThreads, usable, out, paletteCur, setPalette, pickColor }: {
    settings: Settings; allThreads: Thread[]; usable: Thread[]; out: Output | null; paletteCur: string | undefined;
    setPalette: (m: "owned" | "all") => void; pickColor: (code: string, drawOnly?: boolean) => void;
  } = $props();
  let palHover: Thread | null = $state(null);
  // Kolory jak w kole barw (szarości na końcu, od jasnych).
  const hueKey = ({ rgb: [r, g, b] }: Thread) => {
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    if (d < 24) return 1000 - (mx + mn) / 2;
    const h = mx === r ? ((g - b) / d + 6) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return h * 60 + (1 - (mx + mn) / 510) * 0.5;
  };
  const paletteList = $derived([...(settings.ui?.palette === "all" ? allThreads : usable)].sort((a, b) => hueKey(a) - hueKey(b)));
  const usedThreads = $derived([...new Map((out?.objects ?? []).map((o) => [o.thread.code, o.thread])).values()]);
  const paletteThread = $derived(allThreads.find((th) => th.code === paletteCur));
  const shown = $derived(palHover ?? paletteThread);
</script>

<div class="palette">
  <div class="seg pmode" title={t("Paleta")}>
    <button class:on={settings.ui?.palette !== "all"} onclick={() => setPalette("owned")}>{t("Moje")}</button>
    <button class:on={settings.ui?.palette === "all"} onclick={() => setPalette("all")}>{t("Wszystkie")}</button>
  </div>
  {#if usedThreads.length}
    <div class="pgroup" title={t("Nici użyte w projekcie")}>
      {#each usedThreads as th (th.code)}
        <button class="pcell" class:on={paletteCur === th.code} style="background:rgb({th.rgb})"
          onpointerenter={() => (palHover = th)} aria-label={th.name} onpointerleave={() => (palHover = null)} onclick={(e) => pickColor(th.code, e.shiftKey)}></button>
      {/each}
    </div>
    <div class="psep"></div>
  {/if}
  <div class="pscroll" onwheel={(e) => { e.currentTarget.scrollLeft += e.deltaY + e.deltaX; e.preventDefault(); }}>
    {#each paletteList as th (th.code)}
      <button class="pcell" class:on={paletteCur === th.code} style="background:rgb({th.rgb})"
        onpointerenter={() => (palHover = th)} aria-label={th.name} onpointerleave={() => (palHover = null)} onclick={(e) => pickColor(th.code, e.shiftKey)}></button>
    {/each}
  </div>
  <span class="pname">{#if shown}{@const th = shown}<span class="swatch" style="background:rgb({th.rgb})"></span> {th.code} {th.name}{/if}</span>
</div>
