<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import { locale } from "./i18n.ts";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import NumField from "./NumField.svelte";
  import Panel from "./Panel.svelte";
  import Dropdown from "./Dropdown.svelte";
  import Check from "./Check.svelte";
  import ThreadPicker from "./ThreadPicker.svelte";
  import FontPicker from "./FontPicker.svelte";
  import type { Source, Output, Obj, Hoop, Thread, ObjPatch, TextSpec, Params, Settings, Underlay, Issue, RefInfo } from "./types.ts";
  import { HOOPS, PRESETS, KIND_LABELS, CURRENCIES } from "./constants.ts";
  let { source, out, obj, hoop, heightMm, fits, usable, editMode, price, currency, curSym, money,
    fitHoop, setTool, applyPreset, edit, setText, toggleEditMode, saveSettings, selectObj, xfStitches, refsSelected = [], setRefs, addRef, tracing = null, traceRef, endTrace,
    tab = $bindable(), hoopIdx = $bindable(), preset = $bindable(), params = $bindable(), settings = $bindable() }: {
    source: Source | null; out: Output | null; obj: Obj | null | undefined; hoop: Hoop; heightMm: number; fits: boolean;
    usable: Thread[]; editMode: boolean; price: number; currency: string; curSym: string; money: (p: number) => string;
    fitHoop: () => void; setTool: (t: string) => void; applyPreset: (i: number) => void; edit: (patch: ObjPatch) => void;
    setText: (patch: Partial<TextSpec>) => void; toggleEditMode: () => void; saveSettings: () => void; selectObj: (i: number) => void; xfStitches: (m: number[]) => void;
    refsSelected?: RefInfo[]; setRefs: (p: Record<string, unknown>[], remove?: number[]) => void; addRef: (fromSource?: boolean) => void;
    tracing?: number | null; traceRef: (id: number) => void; endTrace: (apply: boolean) => void;
    tab: string; hoopIdx: number; preset: number; params: Params; settings: Settings;
  } = $props();
  const ISSUE_TEXT: Record<Issue["code"], (v: number) => string> = {
    wide_satin: (v) => `${t("Satyna za szeroka")} (${v.toFixed(1)} mm > 8) — ${t("długie nitki zaczepiają się; zmień na wypełnienie")}`,
    narrow_fill: (v) => `${t("Wypełnienie za wąskie")} (${v.toFixed(1)} mm) — ${t("wyjdzie poszarpane; zmień na satynę albo Auto")}`,
    small_text: (v) => `${t("Napis za mały")} (${v.toFixed(1)} mm < 5) — ${t("litery się zaleją")}`,
    short_stitches: (v) => `${v.toFixed(0)} ${t("bardzo krótkich ściegów (< 0,3 mm) — ryzyko zrywania nici")}`,
  };
  const UNDERLAYS: { value: Underlay; label: string }[] = [
    { value: "auto", label: t("Auto (jak w materiale)") }, { value: "none", label: t("Brak") },
    { value: "light", label: t("Lekki") }, { value: "medium", label: t("Średni") }, { value: "heavy", label: t("Mocny") },
  ];
  const tabs = [
    // Kolory jak ikony zakładek Properties w Blenderze (scena, świat, materiał, obiekt, wyjście).
    { id: "wzor", icon: "hoop", title: t("Rozmiar i tamborek"), color: "#c6c6c6" },
    { id: "obraz", icon: "palette", title: t("Kolory i tło"), color: "#e06666" },
    { id: "material", icon: "shirt", title: t("Materiał i ściegi"), color: "#e0719d" },
    { id: "obiekt", icon: "object", title: t("Obiekt"), color: "#f0a14a" },
    { id: "wynik", icon: "chart", title: t("Wynik i cena"), color: "#6ea6e6" },
  ];
</script>

<section class="area props">
  <div class="tabs">
    {#each tabs as tabItem}
      <button class="tab" class:on={tab === tabItem.id} title={tabItem.title} style="color:{tabItem.color}" onclick={() => (tab = tabItem.id)}><Icon name={tabItem.icon} size={16} /></button>
    {/each}
  </div>
  <div class="pcontent">
    {#if tab === "wzor"}
      <Panel title={t("Tamborek")}>
        <Dropdown bind:value={hoopIdx} options={HOOPS.map((h, i) => ({ value: i, label: h.name }))} />
      </Panel>
      <Panel title={t("Rozmiar wzoru")}>
        <NumField label={t("Szerokość")} bind:value={params.width_mm} min={10} max={Math.max(hoop.w, hoop.h)} step={1} unit=" mm" />
        <div class="kv"><span class="dim">{t("Wysokość")}</span><span>{heightMm.toFixed(0)} mm</span></div>
        <button onclick={fitHoop} disabled={!source}><Icon name="fit" size={13} /> {t("Dopasuj do tamborka")}</button>
        {#if source && !fits}<div class="warn">{t("Wzór nie mieści się w tamborku")}</div>{/if}
      </Panel>
    {:else if tab === "obraz"}
      {#if tracing != null}
        <Panel title={t("Konwersja obrazu na haft")}>
          <div class="dim small">{t("Ustaw kolory, detal i tło poniżej — wynik widać na żywo. Zastosuj tworzy nową warstwę z obiektami, obraz zostaje ukryty.")}</div>
          <div class="btnrow">
            <button class="primary" onclick={() => endTrace(true)}><Icon name="check" size={14} />{t("Zastosuj")}</button>
            <button class="flat" onclick={() => endTrace(false)}>{t("Anuluj")}</button>
          </div>
        </Panel>
      {:else if source && !source.blank}
        <Panel title={t("Podkład do odrysowania")}>
          <div class="dim small">{t("Zamiast zamieniać zdjęcie na haft, możesz zrobić z niego obraz-podkład: półprzezroczysty obiekt pod haftem do odrysowania piórem i bryłami.")}</div>
          <button onclick={() => addRef(true)}><Icon name="image" size={15} />{t("Zamień ten obraz w podkład")}</button>
        </Panel>
      {/if}
      {#if source?.is_svg}
        <Panel title="SVG">
          <div class="dim">{t("Kolory i kształty pochodzą z pliku. Zakryte części są wycinane, obrysy szyte satyną albo ściegiem prostym.")}</div>
        </Panel>
      {:else}
        <Panel title={t("Kolory")}>
          <NumField label={t("Liczba kolorów")} bind:value={params.colors} min={1} max={12} />
          <NumField label={t("Min. detal")} bind:value={params.detail_mm} min={0.5} max={5} step={0.1} decimals={1} unit=" mm" />
        </Panel>
        <Panel title={t("Tło")}>
          <Check bind:checked={params.remove_bg} label={t("Usuń tło (nie wyszywaj)")} />
          {#if params.remove_bg}
            <div class="kv">
              <span class="dim">{t("Kolor tła")}</span>
              <span class="row-inline"><span class="swatch" style="background:rgb({params.bg_rgb})"></span>
                <button class="flat" onclick={() => setTool("pipette")}><Icon name="pipette" size={13} /> {t("Wskaż")}</button></span>
            </div>
            <NumField label={t("Tolerancja")} bind:value={params.bg_tol} min={1} max={60} />
          {/if}
        </Panel>
      {/if}
    {:else if tab === "material"}
      <Panel title={t("Materiał")}>
        <Dropdown bind:value={preset} options={PRESETS.map((p, i) => ({ value: i, label: p.name }))} onchange={applyPreset} />
        {#if PRESETS[preset]?.stabilizer}<div class="dim small">{t("Flizelina")}: {PRESETS[preset].stabilizer}</div>{/if}
      </Panel>
      <Panel title={t("Ściegi")}>
        <NumField label={t("Odstęp rzędów")} bind:value={params.spacing} min={0.3} max={1} step={0.01} decimals={2} unit=" mm" />
        <NumField label={t("Długość ściegu")} bind:value={params.stitch_len} min={2} max={6} step={0.1} decimals={1} unit=" mm" />
        <NumField label={t("Kompensacja")} bind:value={params.pull_comp} min={0} max={0.8} step={0.05} decimals={2} unit=" mm" />
        <Check bind:checked={params.underlay} label={t("Podkład (underlay)")} />
      </Panel>
    {:else if tab === "obiekt"}
      {#if obj}
        <Panel title={tb(obj.name)}>
          <div class="kv"><span class="dim">{t("Ściegi")}</span><span>{obj.stitches}</span></div>
          <div class="field"><span class="dim">{t("Nić")}</span>
            <ThreadPicker thread={obj.thread} threads={usable} onchange={(code) => edit({ thread_code: code })} />
          </div>
          <div class="field"><span class="dim">{t("Ścieg")}</span>
            <Dropdown value={obj.kind} options={obj.kinds.map((k) => ({ value: k, label: KIND_LABELS[k] }))} onchange={(k) => edit({ kind: k })} />
          </div>
          {#if obj.vector?.text}
            {@const ts = obj.vector.text}
            {@const digi = ts.font.startsWith("✿ ")}
            <div class="field"><span class="dim">{t("Tekst")}</span>
              <input value={ts.text} onchange={(e) => setText({ text: e.currentTarget.value })} /></div>
            <div class="field"><span class="dim">{t("Czcionka")}</span>
              <FontPicker value={ts.font} onchange={(f) => setText({ font: f })} /></div>
            <NumField label={t("Wysokość")} value={ts.size} min={3} max={150} step={0.5} decimals={1} unit=" mm" onchange={(v) => setText({ size: v })} />
            <NumField label={t("Odstęp liter")} value={ts.spacing ?? 0} min={-5} max={20} step={0.1} decimals={1} unit=" mm" onchange={(v) => setText({ spacing: v })} />
            {#if obj.multicolor}
              <Check checked={!ts.mono} label={t("Kolory czcionki")} onchange={(v) => setText({ mono: !v })} />
            {/if}
            {#if !digi}<div class="row-inline">
              <button class="flat" class:on={ts.bold} onclick={() => setText({ bold: !ts.bold })}><b>B</b></button>
              <button class="flat" class:on={ts.italic} onclick={() => setText({ italic: !ts.italic })}><i>I</i></button>
              <span class="dim small">{t("Zmiana tekstu odrzuca ręczne zmiany punktów")}</span>
            </div>{/if}
          {/if}
          {#if obj.vector?.text?.font.startsWith("✿ ")}
            <div class="dim small">{t("Czcionka haftu: gotowe satyny liter, generowane od nowa po każdej zmianie.")}</div>
          {:else if obj.kind === "satin" && obj.vector?.rail}
            <div class="dim small">{t("Kierunek ściegu wyznaczają szczeble (punkty o tym samym numerze na obu szynach) — przesuń punkty w Edit Mode.")}</div>
          {:else if obj.kind === "applique"}
            <div class="dim small">{t("Maszyna zatrzyma się dwa razy: 1) po linii położenia — połóż kawałek materiału, 2) po przyszyciu — wytnij nadmiar tuż przy ściegu. Potem satyna obszyje brzeg (3 mm).")}</div>
          {:else if obj.kind === "stitches"}
            <div class="dim small">{t("Ściegi wczytane z pliku — szyte bez zmian. Można je przesuwać, obracać, skalować, zmieniać nić i kolejność.")}</div>
            <div class="btnrow">
              <button class="flat" title={t("Obróć o 90° w lewo")} onclick={() => xfStitches([0, 1, -1, 0])}>⟲ 90°</button>
              <button class="flat" title={t("Obróć o 90° w prawo")} onclick={() => xfStitches([0, -1, 1, 0])}>⟳ 90°</button>
              <button class="flat" onclick={() => xfStitches([-1, 0, 0, 1])}>{t("Lustro X")}</button>
              <button class="flat" onclick={() => xfStitches([1, 0, 0, -1])}>{t("Lustro Y")}</button>
            </div>
            <NumField label={t("Obróć o")} value={0} min={-180} max={180} unit="°" onchange={(v) => {
              const a = (v * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a);
              if (v) xfStitches([c, -s, s, c]);
            }} />
            <NumField label={t("Skaluj")} value={100} min={20} max={300} unit=" %" onchange={(v) => v !== 100 && xfStitches([v / 100, 0, 0, v / 100])} />
            <div class="dim small">{t("Skalowanie nie dodaje ściegów — powyżej ~120 % haft robi się rzadki, poniżej ~80 % za gęsty.")}</div>
          {:else if obj.width == null && obj.kind !== "contour"}
            <NumField label={obj.kind === "gradient" ? t("Kierunek") : t("Kąt")} value={obj.angle} min={0} max={180} unit="°" onchange={(v) => edit({ angle: v })} />
          {:else if obj.kind === "satin"}
            <NumField label={t("Szerokość")} value={obj.width!} min={0.8} max={8} step={0.1} decimals={1} unit=" mm" onchange={(v) => edit({ width: v })} />
            {#if obj.vector?.closed && !obj.vector.rail}
              <div class="row-inline fullrow">
                <NumField label={obj.opts.start == null ? t("Początek pętli (auto)") : t("Początek pętli")} value={Math.round((obj.opts.start ?? 0) * 100)} min={0} max={100} step={1} unit=" %"
                  onchange={(v) => edit({ start: v / 100 })} />
                {#if obj.opts.start != null}<button class="flat" title={t("Automatycznie")} onclick={() => edit({ start: -1 })}>↺</button>{/if}
              </div>
              <div class="dim small">{t("Gdzie zaczyna i kończy się satyna dookoła kształtu (zielony znacznik w widoku). Auto omija narożniki.")}</div>
            {/if}
          {/if}
          {#if obj.kind !== "running" && obj.kind !== "cross" && obj.kind !== "stitches" && obj.kind !== "applique"}
            <div class="field"><span class="dim">{t("Podkład")}</span>
              <Dropdown value={obj.opts.underlay} options={UNDERLAYS} onchange={(v: Underlay) => edit({ underlay: v })} /></div>
            {#if obj.width == null && obj.kind !== "auto"}
              <div class="row-inline fullrow">
                <NumField label={t("Odstęp rzędów")} value={obj.opts.spacing ?? params.spacing} min={0.3} max={1.5} step={0.01} decimals={2} unit=" mm" onchange={(v) => edit({ spacing: v })} />
                {#if obj.opts.spacing != null}<button class="flat" title={t("Jak w materiale")} onclick={() => edit({ spacing: 0 })}>↺</button>{/if}
              </div>
            {/if}
            <div class="row-inline fullrow">
              <NumField label={t("Kompensacja")} value={obj.opts.pull_comp ?? params.pull_comp} min={0} max={0.8} step={0.05} decimals={2} unit=" mm" onchange={(v) => edit({ pull_comp: v })} />
              {#if obj.opts.pull_comp != null}<button class="flat" title={t("Jak w materiale")} onclick={() => edit({ pull_comp: -1 })}>↺</button>{/if}
            </div>
          {/if}
          {#if obj.vector && obj.layer !== 0 && !obj.vector.text?.font.startsWith("✿ ")}
            <button onclick={toggleEditMode}>{editMode ? t("Zakończ edycję punktów") : t("Edytuj punkty (Tab)")}</button>
          {/if}
          <NumField label={t("Krycie w podglądzie")} value={Math.round((obj.opacity ?? 1) * 100)} min={5} max={100} step={5} unit=" %" onchange={(v) => edit({ opacity: v / 100 })} />
        </Panel>
      {:else if refsSelected.length}
        <div class="dim pad">{t("Obraz: położenie, obrót, wymiary i krycie są w panelu N (klawisz N, zakładka Element).")}</div>
      {:else}
        <div class="dim pad">{t("Kliknij obiekt na liście albo na podglądzie.")}</div>
      {/if}
    {:else if tab === "wynik"}
      <Panel title={t("Wynik")}>
        {#if out}
          <div class="kv"><span class="dim">{t("Rozmiar")}</span><span>{out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</span></div>
          <div class="kv"><span class="dim">{t("Ściegi")}</span><span>{out.stitches.toLocaleString(locale)}</span></div>
          <div class="kv"><span class="dim">{t("Zmiany nici")}</span><span>{Math.max(0, out.colors - 1)}</span></div>
          <div class="kv"><span class="dim">{t("Obcięcia")}</span><span>{out.trims}</span></div>
          <div class="kv"><span class="dim">{t("Czas haftu")}</span><span>~{out.minutes.toFixed(0)} min</span></div>
        {:else}
          <div class="dim">{t("Brak wzoru")}</div>
        {/if}
      </Panel>
      {#if out}
        <Panel title={t("Kontrola wzoru")}>
          {#if !fits}<div class="issue">{t("Wzór nie mieści się w tamborku")} ({hoop.w}×{hoop.h} mm)</div>{/if}
          {#each out.issues ?? [] as is}
            {#if is.obj != null}
              <button class="flat issue" onclick={() => selectObj(is.obj!)}>
                <b>{out.objects[is.obj]?.name ?? ""}</b>: {ISSUE_TEXT[is.code](is.value)}
              </button>
            {:else}
              <div class="issue">{ISSUE_TEXT[is.code](is.value)}</div>
            {/if}
          {/each}
          {#if fits && !out.issues?.length}<div class="dim">✓ {t("Bez uwag")}</div>{/if}
        </Panel>
      {/if}
      {#if out?.threads?.length}
        <Panel title={t("Kolejność nici")}>
          {#each out.threads as th, i}
            <div class="trow"><span class="dim">{i + 1}.</span><span class="swatch" style="background:rgb({th.rgb})"></span>{th.code} {th.name}
              {#if i > 0 && out.threads[i - 1].code === th.code}<span class="dim small">— {t("stop, ta sama nić")}</span>{/if}</div>
          {/each}
        </Panel>
      {/if}
      <Panel title={t("Cennik")}>
        <div class="kv price"><span>{t("Cena")}</span><span>{out ? money(price) : "—"}</span></div>
        <div class="field"><span class="dim">{t("Waluta")}</span>
          <Dropdown value={currency} options={CURRENCIES.map(([c, sy]) => ({ value: c, label: `${c} (${sy})` }))}
            onchange={(c) => { settings.ui.currency = c; saveSettings(); }} /></div>
        <NumField label={t("Opłata stała")} bind:value={settings.base_price} min={0} max={200} step={0.5} decimals={2} unit={" " + curSym} onchange={saveSettings} />
        <NumField label={t("Za 1000 ściegów")} bind:value={settings.rate_per_1000} min={0} max={20} step={0.1} decimals={2} unit={" " + curSym} onchange={saveSettings} />
      </Panel>
    {/if}
  </div>
</section>

<style>
  .fullrow > :global(:first-child) { flex: 1; }
  .issue { display: block; width: 100%; text-align: left; font-size: 12px; color: #e8a94a; padding: 3px 0; white-space: normal; }
</style>
