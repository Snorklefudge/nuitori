<script lang="ts">
  import { t, tb } from "./i18n.ts";
  import { locale } from "./i18n.ts";
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "./Icon.svelte";
  import NumField from "./NumField.svelte";
  import Panel from "./Panel.svelte";
  import Dropdown from "./Dropdown.svelte";
  import Tiles from "./Tiles.svelte";
  import Check from "./Check.svelte";
  import ThreadPicker from "./ThreadPicker.svelte";
  import FontPicker from "./FontPicker.svelte";
  import type { Source, Output, Obj, Hoop, Thread, ObjPatch, TextSpec, Params, Settings, Underlay, Issue, Fix, RefInfo } from "./types.ts";
  import { hoopsFor, PRESETS, KIND_LABELS, KIND_SHORT, PATTERNS, MOTIFS, CURRENCIES } from "./constants.ts";
  let { source, out, obj, hoop, heightMm, fits, usable, editMode, price, currency, curSym, money,
    fitHoop, setTool, applyPreset, edit, setText, toggleEditMode, saveSettings, selectObj, xfStitches, refsSelected = [], setRefs, addRef, extra = 0, tracing = null, traceRef, endTrace, stitchesToShapes, optimizeOrder, fixDesign, selectObjs,
    tab = $bindable(), hoopIdx = $bindable(), preset = $bindable(), baste = $bindable(), basteFits, params = $bindable(), settings = $bindable() }: {
    source: Source | null; out: Output | null; obj: Obj | null | undefined; hoop: Hoop; heightMm: number; fits: boolean;
    usable: Thread[]; editMode: boolean; price: number; currency: string; curSym: string; money: (p: number) => string;
    fitHoop: () => void; setTool: (t: string) => void; applyPreset: (i: number) => void; edit: (patch: ObjPatch) => void;
    setText: (patch: Partial<TextSpec>) => void; toggleEditMode: () => void; saveSettings: () => void; selectObj: (i: number) => void; xfStitches: (m: number[]) => void; stitchesToShapes: () => void;
    extra?: number; refsSelected?: RefInfo[]; setRefs: (p: Record<string, unknown>[], remove?: number[]) => void; addRef: (fromSource?: boolean) => void;
    tracing?: number | null; traceRef: (id: number) => void; endTrace: (apply: boolean) => void; optimizeOrder: () => void; fixDesign: (codes: string[]) => void; selectObjs: (idx: number[]) => void;
    tab: string; hoopIdx: number; preset: number; baste: boolean; basteFits: boolean; params: Params; settings: Settings;
  } = $props();
  // Uwagi kontroli wzoru: tytuł grupy, wskazówka (raz na grupę), wartość przy obiekcie.
  const ISSUES: Record<Issue["code"], { title: string; hint: string; val: (v: number) => string }> = {
    wide_satin: { title: t("Satyna za szeroka (> 8 mm)"), hint: t("długie nitki zaczepiają się; zmień na wypełnienie"), val: (v) => `${v.toFixed(1)} mm` },
    thin_satin: { title: t("Satyna za wąska (< 0,6 mm)"), hint: t("nitki zbiją się w sznurek; poszerz albo zmień na ścieg prosty"), val: (v) => `${v.toFixed(2)} mm` },
    narrow_fill: { title: t("Wypełnienie za wąskie (< 1,5 mm)"), hint: t("wyjdzie poszarpane; zmień na satynę albo Auto"), val: (v) => `${v.toFixed(1)} mm` },
    small_text: { title: t("Napis za mały (< 5 mm)"), hint: t("litery się zaleją"), val: (v) => `${v.toFixed(1)} mm` },
    short_stitches: { title: t("Dużo bardzo krótkich ściegów (< 0,3 mm)"), hint: t("igła trafia prawie w tę samą dziurkę — nić się przeciera i rwie; zwykle za mały kształt na wypełnienie: zmień na satynę albo Auto"), val: (v) => `${v.toFixed(0)} %` },
  };
  // „Zaawansowane” zapamiętane w ustawieniach: kto raz rozwinie, ma rozwinięte zawsze.
  const toggleAdvanced = () => ((settings.ui.advanced = !settings.ui.advanced), saveSettings());
  /// Własne wartości obiektu schowane pod „Zaawansowane” — mają być widoczne także po zwinięciu.
  const ownValues = $derived(!!obj && (obj.opts.spacing != null || obj.opts.satin_spacing != null || obj.opts.pull_comp != null || obj.opts.start != null
    || obj.opts.run_len != null || !!obj.opts.bend || obj.opts.underlay !== "auto"));
  const issueGroups = $derived.by(() => {
    const g = new Map<Issue["code"], Issue[]>();
    for (const is of out?.issues ?? []) g.set(is.code, [...(g.get(is.code) ?? []), is]);
    return [...g];
  });
  let openIssue: Record<string, boolean> = $state({});
  // „Popraw projekt” (fixes.rs): liczone na bieżąco, gdy zakładka kontroli jest otwarta.
  const FIXES: Record<Fix["code"], { title: string; hint: string; val: (v: number) => string }> = {
    duplicate: { title: t("Duplikaty (ten sam kształt i nić)"), hint: t("szyte dwa razy — twarde, grube miejsce; usuwa późniejszą kopię"), val: () => "" },
    tiny_fill: { title: t("Drobinki wypełnień (< 2 mm²)"), hint: t("każda to rygle, obcięcie i puchate końcówki; usuwa je"), val: (v) => `${v.toFixed(1)} mm²` },
    hidden: { title: t("Zakryte części wypełnień"), hint: t("szyte pod innym kolorem — twardo i więcej ściegów; wycina je (zostaje zakładka 0,4 mm, pod paskami węższymi niż 2 mm podkład zostaje)"), val: (v) => `−${v.toFixed(0)} %` },
    thin_satin_comp: { title: t("Kompensacja na cienkich satynach (< 0,7 mm)"), hint: t("wąska kolumna prawie nie ściąga, a kompensacja ją podwaja; ustawia 0"), val: (v) => `${v.toFixed(2)} mm` },
    spacing_override: { title: t("Własny odstęp rzędów rzadszy niż materiał"), hint: t("zwykle stara wartość — prześwity; wraca do odstępu z materiału"), val: (v) => `${v.toFixed(2)} mm` },
  };
  let fixes: Fix[] = $state([]);
  let fixSeq = 0;
  $effect(() => {
    if (tab !== "opt" || !out) return;
    const p = $state.snapshot(params);
    const seq = ++fixSeq;
    const id = setTimeout(async () => {
      try {
        const f = await invoke<Fix[]>("fix_plan", { params: p });
        if (seq === fixSeq) fixes = f;
      } catch { /* bez wzoru */ }
    }, 250);
    return () => clearTimeout(id);
  });
  const fixGroups = $derived.by(() => {
    const g = new Map<Fix["code"], Fix[]>();
    for (const f of fixes) if (out?.objects[f.obj]) g.set(f.code, [...(g.get(f.code) ?? []), f]);
    return [...g];
  });
  let openFix: Record<string, boolean> = $state({});
  const RUN_REPEATS = [
    { value: 1, label: t("Pojedynczy") },
    { value: 3, label: t("Potrójny (bean) — jak satyna ~0,6 mm"), short: t("Potrójny") },
    { value: 5, label: t("Pięciokrotny — jak satyna ~0,9 mm"), short: t("Pięciokrotny") },
  ];
  const UNDERLAYS: { value: Underlay; label: string; short?: string }[] = [
    { value: "auto", label: t("Auto (jak w materiale)"), short: t("Auto") }, { value: "none", label: t("Brak") },
    { value: "light", label: t("Lekki") }, { value: "medium", label: t("Średni") }, { value: "heavy", label: t("Mocny") },
  ];
  const SATIN_INFO = t("Odstęp między kolejnymi ściegami satyny: mniej = gęściej i sztywniej. Wilcom, Hatch i Ink/Stitch liczą co drugi ścieg: ich 0,40 mm to tutaj 0,20 mm.");
  const tabs = [
    // Kolory jak ikony zakładek Properties w Blenderze (scena, świat, materiał, obiekt, wyjście).
    { id: "wzor", name: t("Rozmiar"), icon: "hoop", title: t("Rozmiar i tamborek"), color: "#c6c6c6" },
    { id: "obraz", name: t("Obraz"), icon: "palette", title: t("Kolory i tło"), color: "#e06666" },
    { id: "material", name: t("Materiał"), icon: "shirt", title: t("Materiał i ściegi"), color: "#e0719d" },
    { id: "obiekt", name: t("Obiekt"), icon: "object", title: t("Obiekt"), color: "#f0a14a" },
    { id: "opt", name: t("Kontrola"), icon: "check", title: t("Kontrola i optymalizacja"), color: "#7bc96f" },
    { id: "wynik", name: t("Wynik"), icon: "chart", title: t("Wynik i cena"), color: "#6ea6e6" },
  ];
</script>

<section class="area props">
  {#snippet advanced(what: string, own: boolean)}
    <button class="adv flat" onclick={toggleAdvanced}>
      <span class="tri" class:open={settings.ui?.advanced}><Icon name="chevron" size={12} /></span>{t("Zaawansowane")}
      <span class="what" class:own>{own ? t("własne wartości") : what}</span>
    </button>
  {/snippet}
  <div class="tabs">
    {#each tabs as tabItem}
      <button class="tab" class:on={tab === tabItem.id} title={tabItem.title} style="color:{tabItem.color}" onclick={() => (tab = tabItem.id)}><Icon name={tabItem.icon} size={16} /><span>{tabItem.name}</span></button>
    {/each}
  </div>
  <div class="pcontent">
    {#if tab === "wzor"}
      <Panel title={t("Tamborek")}>
        <!-- Tamborki wybranej maszyny (kreator startowy) + aktualny, jeśli z innej listy. -->
        <Dropdown bind:value={hoopIdx} options={hoopsFor(settings.ui?.machine ?? "brother", hoopIdx)} />
      </Panel>
      <Panel title={t("Rozmiar wzoru")}>
        {#if out?.stitches}
          <div class="kv"><span class="dim">{t("Haft po uszyciu")}</span><b>{out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</b></div>
        {/if}
        {#if source && !source.blank}
        <NumField label={t("Szerokość oryginału")} bind:value={params.width_mm} min={10} max={Math.max(hoop.w, hoop.h)} step={1} unit=" mm" />
        <div class="kv"><span class="dim">{t("Wysokość")}</span><span>{heightMm.toFixed(0)} mm</span></div>
        <button onclick={fitHoop}><Icon name="fit" size={13} /> {t("Dopasuj do tamborka")}</button>
        {:else if out?.stitches}
          <div class="dim small">{t("Zmiana rozmiaru: zaznacz wszystko (A), potem S i przeciągnij.")}</div>
        {/if}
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
        {#if PRESETS[preset] && params.spacing > PRESETS[preset].spacing * 1.35}
          <div class="warn">{t("Rzadko — materiał będzie prześwitywał. Standard dla tego materiału: {0} mm.", PRESETS[preset].spacing.toFixed(2))}
            <button class="flat" onclick={() => applyPreset(preset)}>{t("Ustaw standard")}</button></div>
        {/if}
        <Check bind:checked={baste} label={t("Fastryga dookoła wzoru")} />
        {#if baste && !basteFits}<div class="warn">{t("Fastryga się nie zmieści. Wybierz większy tamborek albo zmniejsz wzór.")}</div>
        {:else if baste && PRESETS[preset]?.holes}<div class="warn">{t("Na tym materiale po fastrydze zostaną dziurki.")}</div>
        {:else if baste}<div class="dim small">{t("Luźny prostokąt szyty przed haftem, trzyma materiał i flizelinę. Po hafcie rozetnij go od spodu i wyciągnij.")}</div>{/if}
      </Panel>
      {@render advanced(t("gęstość, podkład…"), false)}
      {#if settings.ui?.advanced}
      <Panel title={t("Ściegi")}>
        <div class="row-inline fullrow">
          <NumField label={t("Odstęp rzędów")} bind:value={params.spacing} min={0.12} max={1} step={0.01} decimals={2} unit=" mm" />
          <span class="info" title={t("Odstęp między sąsiednimi rzędami. Wilcom, Hatch i Bernina podają wartość dwa razy większą (co drugi rząd): ich 0,40 mm to tutaj 0,20 mm.")}>ⓘ</span>
        </div>
        <div class="row-inline fullrow">
          <NumField label={t("Odstęp satyny")} bind:value={params.satin_spacing} min={0.12} max={0.5} step={0.01} decimals={2} unit=" mm" />
          <span class="info" title={SATIN_INFO}>ⓘ</span>
        </div>
        <NumField label={t("Długość ściegu")} bind:value={params.stitch_len} min={2} max={6} step={0.1} decimals={1} unit=" mm" />
        <NumField label={t("Kompensacja")} bind:value={params.pull_comp} min={0} max={0.8} step={0.05} decimals={2} unit=" mm" />
        <div class="row-inline fullrow">
          <NumField label={t("Cofnięcie startu")} bind:value={params.push_comp} min={0} max={1.5} step={0.05} decimals={2} unit=" mm" />
          <span class="info" title={t("Kolejne rzędy rozpychają dzianinę w stronę, od której zaczęło się szycie, i wypełnienie wychodzi tam za brzeg. Tyle cofamy ten brzeg.")}>ⓘ</span>
        </div>
        <div class="field"><span class="dim">{t("Podkład")}</span>
          <Dropdown value={params.underlay ? params.underlay_level ?? "auto" : "none"} options={UNDERLAYS}
            onchange={(v: Underlay) => { params.underlay = v !== "none"; params.underlay_level = v; }} /></div>
      </Panel>
      {/if}
    {:else if tab === "obiekt"}
      {#if obj}
        {@const help = obj.vector?.text?.font.startsWith("✿ ") ? t("Czcionka haftu: gotowe satyny liter, generowane od nowa po każdej zmianie.")
          : obj.kind === "satin" && obj.vector?.rail ? t("Kierunek ściegu wyznaczają szczeble (punkty o tym samym numerze na obu szynach) — przesuń punkty w Edit Mode.")
          : obj.kind === "applique" ? t("Maszyna zatrzyma się dwa razy: 1) po linii położenia — połóż kawałek materiału, 2) po przyszyciu — wytnij nadmiar tuż przy ściegu. Potem satyna obszyje brzeg (3 mm).")
          : obj.kind === "stitches" ? t("Ściegi wczytane z pliku — szyte bez zmian. Można je przesuwać, obracać, skalować, zmieniać nić i kolejność.") : ""}
        <Panel title={extra ? `${tb(obj.name)} + ${extra}` : tb(obj.name)} badge={obj.stitches.toLocaleString(locale)}>
          {#snippet actions()}
            {#if obj.vector && obj.layer !== 0 && !obj.vector.text?.font.startsWith("✿ ")}
              <button class="flat hbtn" class:on={editMode} title={editMode ? t("Zakończ edycję punktów") : t("Edytuj punkty (Tab)")} onclick={toggleEditMode}><Icon name="pen" size={14} /></button>
            {/if}
          {/snippet}
          <div class="thread">
            <ThreadPicker thread={obj.thread} threads={usable} onchange={(code) => edit({ thread_code: code })} />
            {#if help}<span class="info" title={help}>ⓘ</span>{/if}
          </div>
          {#if obj.kinds.length > 1}
            <Tiles value={obj.kind} options={obj.kinds.map((k) => ({ value: k, label: KIND_LABELS[k], short: KIND_SHORT[k] }))} onchange={(k) => edit(k === "motif" ? { kind: k, angle: 0 } : { kind: k })} />
          {/if}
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
              <span class="info" title={t("Zmiana tekstu odrzuca ręczne zmiany punktów")}>ⓘ</span>
            </div>{/if}
          {/if}
          {#if obj.kind === "stitches"}
            <button title={t("Plik maszyny ma tylko wkłucia igły. Kształty odtwarzane są z wyglądu ściegów (jak „Rozpoznaj obiekty” w Wilcom / Hatch) — potem można je edytować jak narysowane. Ściegi zostają ukryte.")}
              onclick={stitchesToShapes}><Icon name="v_stitch" size={13} /> {t("Zamień na edytowalne kształty…")}</button>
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
            <div class="row-inline fullrow" title={t("Skalowanie nie dodaje ściegów — powyżej ~120 % haft robi się rzadki, poniżej ~80 % za gęsty.")}>
              <NumField label={t("Skaluj")} value={100} min={20} max={300} unit=" %" onchange={(v) => v !== 100 && xfStitches([v / 100, 0, 0, v / 100])} />
              <span class="info">ⓘ</span>
            </div>
          {:else if obj.width == null && obj.kind !== "contour"}
            <NumField label={obj.kind === "gradient" ? t("Kierunek") : t("Kąt")} value={obj.angle} min={0} max={180} unit="°" onchange={(v) => edit({ angle: v })} />
          {:else if obj.kind === "satin"}
            <NumField label={t("Szerokość")} value={obj.width!} min={0.8} max={8} step={0.1} decimals={1} unit=" mm" onchange={(v) => edit({ width: v })} />
          {/if}
          {#if obj.kind === "motif"}
            <div class="dim">{t("Wzorek")}</div>
            <Tiles cols={5} value={obj.opts.motif ?? "scales"} options={MOTIFS} onchange={(v) => edit({ motif: v })} />
            <NumField label={t("Wielkość wzorka")} value={obj.opts.motif_size ?? 6} min={3} max={30} step={0.5} decimals={1} unit=" mm" onchange={(v) => edit({ motif_size: v })} />
          {/if}
          {#if obj.width == null && (obj.kind === "tatami" || obj.kind === "gradient")}
            <div class="dim" title={t("Układ wkłuć na powierzchni. Krycie bez zmian; romby mają ok. 20% więcej ściegów.")}>{t("Faktura")}</div>
            <Tiles cols={5} value={obj.opts.pattern ?? "plain"} options={PATTERNS} onchange={(v) => edit({ pattern: v })} />
          {/if}
          {#if obj.kind === "running" && obj.width != null}
            <div class="field"><span class="dim">{t("Grubość")}</span>
              <Dropdown value={obj.opts.repeats ?? 1} options={RUN_REPEATS} onchange={(v: number) => edit({ repeats: v })} /></div>
          {/if}
          {#if obj.kind !== "stitches" && obj.kind !== "applique" && obj.kind !== "cross" && obj.kind !== "motif" && !(obj.kind === "running" && obj.width == null)}
            {@render advanced(obj.kind === "running" ? t("długość ściegu") : t("podkład, gęstość…"), ownValues)}
            {#if settings.ui?.advanced}
          {#if obj.kind === "satin" && obj.width != null}
            {#if obj.vector?.closed && !obj.vector.rail}
              <div class="row-inline fullrow">
                <NumField label={obj.opts.start == null ? t("Początek pętli (auto)") : t("Początek pętli")} value={Math.round((obj.opts.start ?? 0) * 100)} min={0} max={100} step={1} unit=" %"
                  onchange={(v) => edit({ start: v / 100 })} />
                {#if obj.opts.start != null}<button class="flat" title={t("Automatycznie")} onclick={() => edit({ start: -1 })}>↺</button>{/if}
                <span class="info" title={t("Gdzie zaczyna i kończy się satyna dookoła kształtu (zielony znacznik w widoku). Auto omija narożniki.")}>ⓘ</span>
              </div>
            {/if}
          {/if}
          {#if obj.width == null && (obj.kind === "tatami" || obj.kind === "gradient" || obj.kind === "fur")}
            <div class="row-inline fullrow" title={t("Rzędy idą łukiem zamiast prosto. Mocniejszy łuk = krótsze ściegi, więc jest ich więcej.")}>
              <NumField label={t("Wygięcie rzędów")} value={obj.opts.bend ?? 0} min={-100} max={100} step={5} unit=" %" onchange={(v) => edit({ bend: v })} />
              {#if obj.opts.bend}<button class="flat" title={t("Proste rzędy")} onclick={() => edit({ bend: 0 })}>↺</button>{/if}
            </div>
            {#if obj.opts.bend}
              <NumField label={t("Liczba łuków")} value={obj.opts.waves || 1} min={1} max={12} step={1} onchange={(v) => edit({ waves: v })} />
            {/if}
          {/if}
          {#if obj.kind === "running" && obj.width != null}
            <div class="row-inline fullrow">
              <NumField label={t("Długość ściegu")} value={obj.opts.run_len ?? 2.5} min={0.8} max={6} step={0.1} decimals={1} unit=" mm" onchange={(v) => edit({ run_len: v })} />
              {#if obj.opts.run_len != null}<button class="flat" title={t("Domyślnie (2,5 mm)")} onclick={() => edit({ run_len: 0 })}>↺</button>{/if}
              <span class="info" title={t("Krótszy ścieg lepiej trzyma się łuków i drobnych detali; poniżej ~1,5 mm nić może się rwać.")}>ⓘ</span>
            </div>
          {/if}
          {#if obj.kind !== "running" && obj.kind !== "cross" && obj.kind !== "motif" && obj.kind !== "stitches" && obj.kind !== "applique"}
            <div class="field"><span class="dim">{t("Podkład")}</span>
              <Dropdown value={obj.opts.underlay} options={UNDERLAYS} onchange={(v: Underlay) => edit({ underlay: v })} /></div>
            {#if obj.width == null && obj.kind !== "auto" && (obj.kind !== "satin" || obj.vector?.text)}
              <div class="row-inline fullrow">
                <NumField label={t("Odstęp rzędów")} value={obj.opts.spacing ?? params.spacing} min={0.12} max={1.5} step={0.01} decimals={2} unit=" mm" onchange={(v) => edit({ spacing: v })} />
                {#if obj.opts.spacing != null}<button class="flat" title={t("Jak w materiale")} onclick={() => edit({ spacing: 0 })}>↺</button>{/if}
              </div>
            {/if}
            {#if obj.kind === "satin"}
              <div class="row-inline fullrow">
                <NumField label={t("Odstęp satyny")} value={obj.opts.satin_spacing ?? params.satin_spacing} min={0.12} max={0.5} step={0.01} decimals={2} unit=" mm" onchange={(v) => edit({ satin_spacing: v })} />
                {#if obj.opts.satin_spacing != null}<button class="flat" title={t("Jak w materiale")} onclick={() => edit({ satin_spacing: 0 })}>↺</button>{/if}
                <span class="info" title={SATIN_INFO}>ⓘ</span>
              </div>
            {/if}
            <div class="row-inline fullrow">
              <NumField label={t("Kompensacja")} value={obj.opts.pull_comp ?? params.pull_comp} min={0} max={0.8} step={0.05} decimals={2} unit=" mm" onchange={(v) => edit({ pull_comp: v })} />
              {#if obj.opts.pull_comp != null}<button class="flat" title={t("Jak w materiale")} onclick={() => edit({ pull_comp: -1 })}>↺</button>{/if}
            </div>
          {/if}
            {/if}
          {/if}
        </Panel>
      {:else if refsSelected.length}
        <div class="dim pad">{t("Obraz: położenie, obrót, wymiary i krycie są w panelu N (klawisz N, zakładka Element).")}</div>
      {:else}
        <div class="dim pad">{t("Kliknij obiekt na liście albo na podglądzie.")}</div>
      {/if}
    {:else if tab === "opt"}
      {#if out}
        <Panel title={t("Kontrola wzoru")}>
          {#if !fits}<div class="issue">{t("Wzór nie mieści się w tamborku")} ({hoop.w}×{hoop.h} mm)</div>{/if}
          {#each issueGroups as [code, list] (code)}
            {@const objs = list.filter((is) => is.obj != null && out.objects[is.obj])}
            <div class="igroup">
              <div class="ihead">
                {#if objs.length}<button class="flat eye" onclick={() => (openIssue[code] = !openIssue[code])}><Icon name={openIssue[code] ? "caret" : "chevron"} size={12} /></button>{/if}
                <span class="issue grow">{ISSUES[code].title}{objs.length ? ` · ${objs.length}` : ` · ${ISSUES[code].val(list[0].value)}`}</span>
                {#if code === "thin_satin" && objs.length}<button class="flat small" onclick={() => { selectObjs(objs.map((is) => is.obj!)); edit({ kind: "running", repeats: 3, run_len: 2 }); }}
                  title={t("Zamienia wszystkie za wąskie satyny na ścieg potrójny (bean, 2 mm) — gruba, równa linia zamiast zbitej satyny")}>{t("Na potrójny")}</button>{/if}
                {#if objs.length}<button class="flat small" onclick={() => selectObjs(objs.map((is) => is.obj!))} title={t("Zaznacz wszystkie z tej grupy — np. żeby zmienić im rodzaj ściegu naraz")}>{t("Zaznacz")}</button>{/if}
              </div>
              <div class="dim small">{ISSUES[code].hint}</div>
              {#if openIssue[code]}
                <div class="ilist">
                  {#each objs as is (is.obj)}
                    <button class="flat iobj" onclick={() => selectObj(is.obj!)}><span class="grow">{tb(out.objects[is.obj!].name)}</span><span class="dim">{ISSUES[code].val(is.value)}</span></button>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
          {#if fits && !out.issues?.length}<div class="dim">✓ {t("Bez uwag")}</div>{/if}
          <div class="dim small">{t("Sprawdzane na bieżąco po każdej zmianie.")}</div>
        </Panel>
        <Panel title={t("Popraw projekt")}>
          {#each fixGroups as [code, list] (code)}
            <div class="igroup">
              <div class="ihead">
                <button class="flat eye" onclick={() => (openFix[code] = !openFix[code])}><Icon name={openFix[code] ? "caret" : "chevron"} size={12} /></button>
                <span class="issue grow">{FIXES[code].title} · {list.length}</span>
                <button class="flat small" onclick={() => selectObjs(list.map((f) => f.obj))} title={t("Zaznacz wszystkie z tej grupy")}>{t("Zaznacz")}</button>
                <button class="flat small" onclick={() => fixDesign([code])} title={t("Poprawia całą grupę (Ctrl+Z cofa)")}>{t("Napraw")}</button>
              </div>
              <div class="dim small">{FIXES[code].hint}</div>
              {#if openFix[code]}
                <div class="ilist">
                  {#each list as f (f.obj)}
                    <button class="flat iobj" onclick={() => selectObj(f.obj)}><span class="grow">{tb(out.objects[f.obj].name)}</span>
                      <span class="dim">{code === "duplicate" ? `= ${tb(out.objects[f.value]?.name ?? "")}` : FIXES[code].val(f.value)}</span></button>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
          {#if fixGroups.length}
            <button onclick={() => fixDesign(fixGroups.map(([c]) => c))} title={t("Wszystkie poprawki naraz — jeden krok cofania (Ctrl+Z)")}>{t("Napraw wszystko")}</button>
          {:else}
            <div class="dim">✓ {t("Nic do poprawienia")}</div>
          {/if}
          <div class="dim small">{t("Obiekty warstwy Oryginał są pomijane (przeliczane z obrazu). Ściegi i obcięcia przed i po — na pasku stanu.")}</div>
        </Panel>
        <Panel title={t("Zmiany nici")}>
          <div class="kv"><span class="dim">{t("Zmiany nici")}</span><span>{Math.max(0, out.colors - 1)}</span></div>
          <button onclick={optimizeOrder} disabled={out.colors < 1} title={t("Zbiera obiekty tej samej nici i szyje po kolei najbliższe; nachodzące na siebie zostają w swojej kolejności, warstwy też")}>{t("Mniej zmian nici i obcięć")}</button>
        </Panel>
        {#if out.threads?.length}
          <Panel title={t("Kolejność nici")}>
            {#each out.threads as th, i}
              <div class="trow"><span class="dim">{i + 1}.</span><span class="swatch" style="background:rgb({th.rgb})"></span>{th.code} {th.name}
                {#if i > 0 && out.threads[i - 1].code === th.code}<span class="dim small">— {t("stop, ta sama nić")}</span>{/if}</div>
            {/each}
          </Panel>
        {/if}
      {:else}
        <div class="dim" style="padding:8px">{t("Brak wzoru")}</div>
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
  /* Nić i rodzaj ściegu w jednym wierszu; ⓘ = pomoc w podpowiedzi zamiast akapitu. */
  .info {
    color: var(--text-dim);
    cursor: help;
    padding: 0 2px;
  }
  .adv {
    width: 100%;
    margin-top: 4px;
    padding: 0 2px;
    border-top: 1px solid var(--line-2);
    border-radius: 0;
    height: 26px;
    gap: 6px;
  }
  .adv .tri { display: flex; transition: transform 0.1s; }
  .adv .tri.open { transform: rotate(90deg); }
  .adv .what { margin-left: auto; font-size: 11.5px; color: var(--text-dim); overflow: hidden; text-overflow: ellipsis; }
  .thread { display: grid; grid-auto-flow: column; grid-template-columns: minmax(0, 1fr); gap: 4px; align-items: center; }
  .adv .what.own { color: #f0a14a; }
  .hbtn {
    width: 22px;
    height: 20px;
    padding: 0;
  }
  .hbtn.on {
    background: var(--accent);
  }
  .fullrow > :global(:first-child) { flex: 1; }
  .issue { display: block; text-align: left; font-size: 12px; color: #e8a94a; padding: 3px 0; white-space: normal; height: auto; }
  .igroup { padding: 3px 0 5px; border-bottom: 1px solid var(--line-2); }
  .ihead { display: flex; align-items: center; gap: 4px; }
  .ihead .issue, .iobj .grow { flex: 1; min-width: 0; }
  .ihead .eye { width: 18px; padding: 0; justify-content: center; }
  .iobj .grow { overflow: hidden; text-overflow: ellipsis; text-align: left; }
  .ilist { display: flex; flex-direction: column; margin-top: 3px; max-height: 180px; overflow-y: auto; }
  .iobj { justify-content: space-between; height: 20px; font-size: 12px; padding: 0 6px; }
</style>
