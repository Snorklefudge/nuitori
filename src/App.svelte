<script lang="ts">
  import { untrack } from "svelte";
  import { t, tb, locale } from "./lib/i18n.ts";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Icon from "./lib/Icon.svelte";
  import Viewport from "./lib/Viewport.svelte";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import * as X from "./lib/transform.ts";
  import Modal from "./lib/Modal.svelte";
  import { realisticPng } from "./lib/realistic.ts";
  import { booleanOp, closedShape, type BoolOp } from "./lib/boolean.ts";
  import SnapMenu from "./lib/SnapMenu.svelte";
  import SetupChips from "./lib/SetupChips.svelte";
  import { SNAP_DEFAULT, type SnapCfg } from "./lib/snap.ts";
  import TopBar from "./lib/TopBar.svelte";
  import Tools from "./lib/Tools.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import SimBar from "./lib/SimBar.svelte";
  import Popup from "./lib/Popup.svelte";
  import ToolOptions from "./lib/ToolOptions.svelte";
  import Outliner from "./lib/Outliner.svelte";
  import PropsPanel from "./lib/PropsPanel.svelte";
  import Palette from "./lib/Palette.svelte";
  import ThreadsModal from "./lib/ThreadsModal.svelte";
  import PrefsModal from "./lib/PrefsModal.svelte";
  import SetupModal from "./lib/SetupModal.svelte";
  import FeedbackModal from "./lib/FeedbackModal.svelte";
  import SupportModal from "./lib/SupportModal.svelte";
  import UpdateModal from "./lib/UpdateModal.svelte";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import CalibModal from "./lib/CalibModal.svelte";
  import * as C from "./lib/curves.ts";
  import type { Params, Source, Output, TextSpec, Thread, Settings, MenuItem, Pt, AddResult, SelResult, EditResult, UndoResult, ThreadsInfo, Catalog, Vector, RGB, ObjPatch, EditObj, Obj } from "./lib/types.ts";
  import type { EditorState } from "./lib/editor.ts";
  import { computeDensity } from "./lib/density.ts";
  import { HOOPS, MACHINES, PRESETS, ACTIONS, ACTION_CTX, UI_DEFAULTS, combo, pretty, DEFAULT_PX_MM, CURRENCIES, DRAW } from "./lib/constants.ts";

  let params = $state<Params>({
    width_mm: 90, colors: 5, remove_bg: false, bg_rgb: [255, 255, 255], bg_tol: 12, detail_mm: 1.0,
    spacing: 0.2, satin_spacing: 0.2, stitch_len: 4.0, pull_comp: 0.35, push_comp: 0.6, underlay: true, underlay_level: "medium", img_x: 0, img_y: 0, image_ref: false, img_rot: 0, full_frame: false,
  });
  let hoopIdx = $state(2);
  let preset = $state(0);
  let baste = $state(false); // fastryga dookoła wzoru w pliku maszyny
  let fabric = $state("#ffffff");
  let source = $state<Source | null>(null);
  let projectFile = $state<string | null>(null); // nazwa otwartego/zapisanego pliku .nui
  // Reaktywne w środku są tylko obiekty (panel zmienia je od razu, przed odpowiedzią backendu);
  // ściegi to dziesiątki tysięcy liczb, więc bez proxy.
  let out = $state.raw<Output | null>(null);
  function setOut(r: Output) {
    const objects = $state(r.objects);
    out = { ...r, objects };
  }
  let aspect = $state(1);
  let selected = $state<number | null>(null);
  let refSel = $state<number[]>([]); // zaznaczone obrazy-podkłady (id)
  // Obrazy podkładów: pobierane raz (data URL), w pamięci po id.
  let refImgs = $state<Record<number, HTMLImageElement>>({});
  $effect(() => {
    for (const r of out?.refs ?? []) {
      if (refImgs[r.id]) continue;
      invoke<string>("ref_data", { id: r.id }).then((url) => {
        const img = new Image();
        img.onload = () => (refImgs = { ...refImgs, [r.id]: img });
        img.src = url;
      });
    }
  });
  let tracing = $state<number | null>(null); // podkład w trakcie konwersji na haft (Image Trace)
  /// Warstwa podkładu (stare projekty / usunięta warstwa → pierwsza warstwa haftu).
  const refLayer = (r: { layer: number }) => (layers.some((l) => l.id === r.layer && !l.raster) ? r.layer : (layers.find((l) => !l.raster)?.id ?? 1));
  const refViews = $derived((out?.refs ?? [])
    .filter((r) => r.visible && refImgs[r.id] && r.id !== tracing && layers.find((l) => l.id === refLayer(r))?.visible !== false)
    .map((r) => ({ ...r, img: refImgs[r.id] })));
  const refsSelected = $derived((out?.refs ?? []).filter((r) => refSel.includes(r.id)));
  // Podkład: oryginał obok haftu nie ma sensu, widok zdjęcia → haft.
  $effect(() => {
    if (params.image_ref) {
      split = false;
      if (view === "original") view = "stitches";
    }
  });
  $effect(() => { if (selected != null && !keepExtra) refSel = []; });
  let view = $state("stitches");
  let tool = $state("pick"); // "pick" | "pipette" | "wand" | "lasso" | "eraser" | "running" | "satin" | "fill"
  let drawThread = $state<string | null>(null); // kod nici do rysowania (null = pierwsza dostępna)
  let drawWidth = $state(3); // szerokość satyny, mm
  let fillShape = $state("rect"); // bryły: "rect" | "ellipse" | "polygon" | "star"
  let shapeOpts = $state({ sides: 6, points: 5, inner: 45 });
  // Przyciąganie (lib/snap.ts) — ustawienia pamiętane między uruchomieniami.
  let snapCfg = $state<SnapCfg>({ ...SNAP_DEFAULT, ...JSON.parse(localStorage.getItem("snap") ?? "{}") });
  $effect(() => localStorage.setItem("snap", JSON.stringify(snapCfg)));
  let selExtra = $state<number[]>([]); // pozostałe zaznaczone (Shift+klik); selected = aktywny
  let keepExtra = false;
  $effect(() => {
    void selected;
    if (!keepExtra) selExtra = [];
    keepExtra = false;
  });
  // Tylko przy zmianie liczby obiektów (dodanie / usunięcie) — nie przy każdym nowym wyniku (edycja wielu naraz).
  const objCount = $derived(out?.objects.length ?? 0);
  $effect(() => {
    void objCount;
    untrack(() => (selExtra = []));
  });
  let txt = $state<TextSpec>({ text: t("Tekst"), font: "Arial", size: 10, bold: false, italic: false, spacing: 0 });
  let showDensity = $state(false);
  let simPos = $state<number | null>(null); // symulator szycia: liczba uszytych wkłuć
  let simBar = $state<SimBar | undefined>();
  let editMode = $state(false); // Edit Mode (punkty krzywej) — Tab
  let ed = $state<EditorState | null>(null); // stan edytora krzywej (liczba zaznaczonych, szerokość, typ uchwytów…)
  let ctxMenu = $state<{ x: number; y: number; title?: string; items: MenuItem[] } | null>(null); // menu PPM
  let mouseXY: Pt = [0, 0];
  let selImage = $state<string | null>(null); // nakładka zaznaczenia
  let wandTol = $state(15);
  let brushR = $state(3); // promień gumki w % szerokości obrazu
  let brushMode = $state("erase"); // "erase" | "restore"
  let selMode = $state("replace"); // tryb z paska narzędzia; Shift/Alt go nadpisują
  let split = $state(false); // oryginał obok haftu
  // Obrysy i punkty wszystkich obiektów nad haftem (jak wireframe w Blenderze) — pomaga przy przyciąganiu.
  let wire = $state(localStorage.getItem("wire") === "1");
  $effect(() => localStorage.setItem("wire", wire ? "1" : "0"));
  // Układ widoku jak w Blenderze: pasek narzędzi (T) i panel boczny (N), zapamiętane między uruchomieniami.
  let showToolbar = $state(localStorage.getItem("toolbar") !== "0");
  let sidebar = $state(localStorage.getItem("sidebar") === "1");
  let sidebarTab = $state(localStorage.getItem("sidebarTab") ?? "item");
  let sidebarW = $state(+(localStorage.getItem("sidebarW") ?? 250));
  let viewMenu = $state(false);
  let selMenu = $state(false);
  let selBtn: HTMLElement | undefined = $state();
  let hintMain = $state(""), hintOrig = $state(""); // podpowiedź narzędzia (pasek stanu)
  let viewBtn: HTMLElement | undefined = $state();
  $effect(() => {
    localStorage.setItem("toolbar", showToolbar ? "1" : "0");
    localStorage.setItem("sidebar", sidebar ? "1" : "0");
    localStorage.setItem("sidebarTab", sidebarTab);
    localStorage.setItem("sidebarW", String(sidebarW));
  });
  let tab = $state("wzor");
  let busy = $state(false);
  let status = $state(t("Gotowy."));
  let catalogs = $state<Catalog[]>([]);
  let catalog = $state(""); // aktywny katalog nici (firma / seria)
  let owned = $state<string[]>([]);
  let settings = $state<Settings>({ rate_per_1000: 2, base_price: 15, css_px_per_mm: null, undo_steps: 256, ui: { ...UI_DEFAULTS, keymap: {} } });
  let showPrefs = $state(false);
  let showSupport = $state(false);
  let showSetup = $state(false);
  let showFeedback = $state(false);
  // Format eksportu wybranej maszyny (kreator startowy); bez wyboru PES jak dotąd.
  const exportFmt = $derived(MACHINES.find((m) => m.id === settings.ui?.machine)?.format ?? "pes");
  let update = $state<Update | null>(null);
  /// Sprawdza GitHub Releases; `quiet` = przy starcie, bez komunikatu gdy brak nowej wersji / brak sieci.
  async function checkUpdate(quiet = false) {
    try {
      const u = await check();
      if (u) update = u;
      else if (!quiet) status = t("Masz najnowszą wersję");
    } catch (e) {
      if (!quiet) status = t("Nie udało się sprawdzić aktualizacji: {0}", String(e));
    }
  }
  let capture = $state<string | null>(null); // id akcji czekającej na nowy skrót
  let hoverOrig = $state(false); // kursor nad oryginałem w trybie „Obok”
  const hint = $derived(split && hoverOrig ? hintOrig : hintMain);
  let vpOrig = $state<Viewport | undefined>();
  let nextStatus: string | null = null;
  let nextAfter: (() => void) | null = null; // wywołanie po wczytaniu wyniku (np. wejście w Edit Mode po rysowaniu)
  let showThreads = $state(false);
  let showCalib = $state(false);
  let rightW = $state(340);
  let outlinerH = $state(260);
  let vp = $state<Viewport | undefined>();

  const currency = $derived(settings.ui?.currency ?? "EUR");
  const curSym = $derived(CURRENCIES.find((c) => c[0] === currency)?.[1] ?? currency);
  const money = (p: number) => new Intl.NumberFormat(locale, { style: "currency", currency }).format(p);
  const hoop = $derived(HOOPS[hoopIdx]);
  // Fastryga 5 mm od wzoru, w ciasnym tamborku bliżej; poniżej 2 mm wchodziłaby pod haft, więc jej nie ma.
  const basteRoom = $derived(out?.stitches ? Math.min(5, (hoop.w - out.width_mm) / 2, (hoop.h - out.height_mm) / 2) : 0);
  const basteMm = $derived(baste && basteRoom >= 2 ? basteRoom : 0);
  const noRaster = $derived(!source || source.is_svg || source.blank || params.image_ref); // brak zdjęcia do edycji (podkład: nie konwertujemy)
  const heightMm = $derived(params.width_mm * aspect);
  // Obraz jako podkład: półprzezroczysty pod haftem, w miejscu i rozmiarze wzoru (mm).
  // Rozmiar samego haftu, nie obrazu (rysowane projekty i SVG obrazu nie mają).
  const fits = $derived(!out?.stitches || (out.width_mm <= hoop.w && out.height_mm <= hoop.h));
  const catThreads = $derived(catalogs.find((c) => c.name === catalog)?.threads ?? catalogs[0]?.threads ?? []);
  const ownedThreads = $derived(catalogs.flatMap((c) => c.threads).filter((t) => owned.includes(t.code)));
  // „Wszystkie” w palecie: aktywny katalog + posiadane nici z innych firm.
  const allThreads = $derived([...catThreads, ...ownedThreads.filter((t) => !catThreads.includes(t))]);
  const usable = $derived(owned.length ? ownedThreads : catThreads);
  const price = $derived(out ? settings.base_price + (out.stitches / 1000) * settings.rate_per_1000 : 0);
  const oneToOne = $derived(settings.css_px_per_mm ?? DEFAULT_PX_MM);
  const obj = $derived(selected != null ? out?.objects?.[selected] : null);
  const snap = () => $state.snapshot(params);
  const keyIndex = $derived.by(() => {
    const idx = { global: {}, edit: {} };
    for (const [id, ks] of Object.entries(settings.ui?.keymap ?? {})) for (const k of ks) idx[ACTION_CTX[id] ?? "global"][k] = id;
    return idx;
  });

  // ---- kolejka wywołań backendu: po kolei, kolejne zmiany tego samego rodzaju się scalają ----
  // now: ta sama zmiana od razu w interfejsie. Powtarzana po odpowiedziach na wcześniejsze zadania, bo niosą starszy stan
  // (bez tego przeciągane pole wracało do wartości pośredniej i taka się zapisywała).
  let queue: { key: string; fn: () => Promise<Output | null | undefined>; now?: () => void }[] = [];
  let running = false;
  function enqueue(key, fn, now?: () => void) {
    now?.();
    const q = queue.find((q) => q.key === key);
    if (q) (q.fn = fn), (q.now = now);
    else queue.push({ key, fn, now });
    pump();
  }
  async function pump() {
    if (running) return;
    running = busy = true;
    while (queue.length) {
      const { key, fn } = queue.shift()!;
      try {
        const t0 = performance.now();
        const r = await fn();
        const pl = (window as any).__pumpLog; // pomiary scripts/uitest
        if (pl) pl.push([key.split(":")[0], performance.now() - t0], ...(r ? Object.entries(r).map(([k, v]) => ["size." + k, JSON.stringify(v ?? null).length / 1000]) : []));
        if (r) {
          setOut(r);
          for (const q of queue) q.now?.();
          aspect = r.aspect;
          if (selected != null && selected >= r.objects.length) selected = null;
          status = nextStatus ?? (r.stitches ? t("Gotowe · {0} obiektów", r.objects.length)
            : source?.blank ? t("Pusty projekt — rysuj narzędziami po lewej") : t("Brak ściegów — zmniejsz tolerancję tła?"));
          nextStatus = null;
          const after = nextAfter;
          nextAfter = null;
          after?.();
        }
      } catch (e) {
        status = t("Błąd: ") + e;
      }
    }
    running = busy = false;
  }

  // Każda zmiana ustawień → przeliczenie (po 150 ms spokoju).
  let timer: ReturnType<typeof setTimeout> | undefined;
  let synced = ""; // ustawienia ostatnio wysłane do backendu
  $effect(() => {
    const j = JSON.stringify(params);
    if (!source || j === synced) return;
    clearTimeout(timer);
    timer = setTimeout(requestUpdate, 150);
  });

  function requestUpdate() {
    synced = JSON.stringify(params);
    enqueue("update", () => invoke<Output>("update", { params: snap() }));
  }

  // ---- plik ----
  async function open(path: string | null = null, blank = false, imp = false, rec = false) {
    if (!imp && !(await confirmDiscard())) return;
    // Obraz rastrowy do otwartego projektu = nowy obiekt-obraz w aktywnej warstwie.
    if (imp && source && (!path || /\.(png|jpe?g|bmp|webp|gif)$/i.test(path))) return addRef(false, path);
    if (imp && source && path && /\.svg$/i.test(path)) {
      // SVG na otwarty projekt: nowe warstwy z edytowalnymi kształtami i obrazami.
      try {
        setOut(await invoke<Output>("import_svg", { params: snap(), path, fit: [hoop.w - 4, hoop.h - 4] }));
        status = t("Zaimportowano {0}", path.split(/[\\/]/).pop()!);
      } catch (err) {
        status = String(err);
      }
      return;
    }
    if (imp && source && path && /\.(pes|dst|jef|exp)$/i.test(path)) {
      // Plik maszyny upuszczony na otwarty projekt: nowa warstwa ze ściegami.
      try {
        setOut(await invoke<Output>("import_stitches", { params: snap(), path }));
        status = t("Zaimportowano ściegi {0}", path.split(/[\\/]/).pop()!);
      } catch (err) {
        status = String(err);
      }
      return;
    }
    try {
      const info = await (rec ? invoke<Source | null>("recover", { path, open: true })
        : invoke<Source | null>(blank ? "new_file" : "open_file", blank ? {} : { path, import: imp, fit: [hoop.w - 4, hoop.h - 4] }));
      if (!info) return;
      if (imp && source) {
        // SVG do otwartego projektu: nowy Oryginał, warstwy haftu zostają.
        source = { ...info, project: null };
        params.bg_rgb = info.bg_rgb;
        selImage = null;
        status = t("Zaimportowano obraz {0} — warstwy haftu bez zmian", info.name);
        requestUpdate();
        return;
      }
      source = info;
      selImage = null;
      refImgs = {};
      refSel = [];
      tracing = null;
      tool = "pick";
      activeLayer = 0;
      out = null;
      selected = null;
      view = "stitches";
      const pr = info.project;
      projectFile = pr?.file || null;
      baste = !!pr?.ui?.baste;
      if (pr) {
        Object.assign(params, pr.params);
        const u = pr.ui ?? {};
        if (u.hoopIdx != null) hoopIdx = u.hoopIdx;
        if (u.preset != null) preset = u.preset;
        if (u.fabric) fabric = u.fabric;
        if (u.wandTol != null) wandTol = u.wandTol;
        selImage = pr.overlay;
        status = rec ? t("Odzyskano projekt. Zapisz go (Ctrl+S).") : t("Otwarto projekt {0}", pr.file);
        refImgs = {};
        // Starszy tryb „obraz jako podkład”: zamiana na obiekt-podkład.
        if (pr.params.image_ref && !info.blank && !(pr as any).refs?.length) addRef(true);
      } else if (info.blank) {
        activeLayer = 1;
        status = /\.svg$/i.test(info.name) ? t("Wczytano {0}", info.name) : t("Nowy projekt — rysuj narzędziami po lewej");
      } else if (!info.is_svg) {
        // Obraz = obiekt-obraz w pustym projekcie (konwersja na haft z panelu Obiekt).
        status = t("Wczytano {0}", info.name);
        addRef(true);
        activeLayer = 1;
        return;
      } else {
        params.bg_rgb = info.bg_rgb;
        params.remove_bg = !!info.bg_plain;
        params.full_frame = false;
        status = t("Wczytano {0}", info.name);
        await fitHoop();
      }
      vp?.fit();
      vpOrig?.fit();
      requestUpdate();
    } catch (e) {
      status = t("Nie udało się otworzyć: ") + e;
    }
  }

  async function fitHoop() {
    if (!source) return;
    aspect = await invoke<number>("get_aspect", { params: snap() });
    params.width_mm = Math.floor(Math.min(hoop.w - 4, (hoop.h - 4) / aspect));
  }

  const projectUi = () => ({ hoopIdx, preset, fabric, wandTol, baste });

  // Projekt .nui — w kolejce, żeby zapisać stan po wszystkich oczekujących zmianach.
  function saveProject(saveAs, path?: string) {
    if (!source) return;
    const ui = projectUi();
    enqueue(`project:${Math.random()}`, async () => {
      try {
        const name = await invoke<string | null>("save_project", { params: snap(), ui, saveAs, path });
        if (name) {
          projectFile = name;
          status = t("Zapisano projekt {0}", name);
        }
      } catch (e) {
        status = t("Błąd zapisu projektu: ") + e;
      }
      return null;
    });
  }

  /// Eksport w kolejce, po wszystkich oczekujących zmianach — inaczej do maszyny trafiał wzór sprzed ostatniej zmiany.
  function save(kind) {
    clearTimeout(timer);
    if (source && JSON.stringify(params) !== synced) requestUpdate();
    enqueue(`save:${kind}`, () => saveNow(kind));
  }
  async function saveNow(kind): Promise<null> {
    try {
      const rgb = [1, 3, 5].map((i) => parseInt(fabric.slice(i, i + 2), 16));
      const texts = kind !== "template" ? null : { up: t("GÓRA"), scale: t("Drukuj w skali 100%: ta kreska ma mieć dokładnie 50 mm."), steps: [
        t("1. Wytnij po ramce i zrób dziurkę w kółku. 2. Przyłóż do materiału, zaznacz środek i oba końce pionowej kreski."),
        t("3. Na maszynie ustaw wskaźnik igły na środek, potem sprawdź kreskę. Jeśli schodzi z kreski, obróć wzór."),
      ] };
      // Obrazek jak w widoku realistycznym (ta sama połowa kompensacji); „png_clear” bez tła, do sklepu i na koszulkę.
      const image = out && kind.startsWith("png") ? realisticPng(out.blocks, kind === "png" ? fabric : null, params.pull_comp / 2) : null;
      const path = await invoke<string | null>("save", { path: (window as any).__nuiSaveTo, image, kind, baste: basteMm, fabric: rgb, price: out ? money(price) : null, texts });
      if (path) status = kind === "wifi" ? t("Zapisano {0}. W Design Database Transfer wybierz ten folder i kliknij Transfer.", path) : t("Zapisano {0}", path);
    } catch (e) {
      status = t("Błąd zapisu: ") + e;
    }
    return null;
  }

  // ---- obiekty ----
  /// Zmiana właściwości: aktywny obiekt i wszystkie pozostałe zaznaczone (jak w Blenderze z Alt / w Illustratorze).
  function edit(patch: ObjPatch) {
    const i = selected;
    if (i == null || !out) return;
    const more = selExtra.filter((k) => out!.objects[k]);
    const now = () => { for (const k of [i, ...more]) {
      const o = out?.objects[k];
      if (!o) continue;
      if (patch.visible !== undefined) o.visible = patch.visible;
      if (patch.angle !== undefined) o.angle = patch.angle;
      if (patch.width !== undefined && o.width != null) o.width = patch.width;
      if (patch.kind !== undefined && o.kinds.includes(patch.kind)) o.kind = patch.kind;
    } };
    enqueue(`edit:${i}:${more}:${Object.keys(patch)}`, () => invoke<Output>("edit_object", { params: snap(), index: i, patch, more }), now);
  }

  function toggleVisible(i: number) {
    if (!out) return;
    const v = !out.objects[i].visible;
    out.objects[i].visible = v;
    enqueue(`vis:${i}`, () => invoke<Output>("edit_object", { params: snap(), index: i, patch: { visible: v } }));
  }

  /// Blokada: obiektu nie da się kliknąć ani przesunąć w widoku (na liście dalej się zaznacza).
  function toggleLock(i: number) {
    if (!out) return;
    const v = !out.objects[i].locked;
    out.objects[i].locked = v;
    enqueue(`lock:${i}`, () => invoke<Output>("edit_object", { params: snap(), index: i, patch: { locked: v } }));
  }

  function moveObj(dir, i = selected) {
    if (i == null || !out?.objects) return;
    enqueue(`move:${Math.random()}`, () => invoke<Output>("move_object", { params: snap(), index: i, dir }));
    selected = dir === 0 ? null : Math.max(0, Math.min(out.objects.length - 1, i + dir));
  }

  // ---- warstwy ----
  let activeLayer = $state(0); // id aktywnej warstwy (tam trafią nowe obiekty)
  const layers = $derived(out?.layers ?? []);
  const activeL = $derived(layers.find((l) => l.id === activeLayer));

  function layerOp(op: string, id = activeLayer, name: string | null = null, value: number | null = null) {
    if (!source) return;
    enqueue(`layer:${Math.random()}`, async () => {
      const r = await invoke<Output>("layer_op", { params: snap(), op, id, name, value });
      if (op === "add") activeLayer = Math.max(...r.layers.map((l) => l.id));
      if (op === "remove") activeLayer = r.layers.find((l) => l.raster)?.id ?? 0;
      if (op === "merge") {
        (selected = null), (selExtra = []);
        if (!r.layers.some((l) => l.id === activeLayer)) activeLayer = r.layers.find((l) => !l.raster)?.id ?? 0;
      }
      return r;
    });
  }

  /// Kolejność szycia pod mniej zmian nici; indeksy obiektów się zmieniają, więc zaznaczenie znika.
  function optimizeOrder() {
    if (!out) return;
    const [before, trims] = [Math.max(0, out.colors - 1), out.trims];
    (selected = null), (selExtra = []);
    enqueue("optimize", async () => {
      const r = await invoke<Output>("optimize_order", { params: snap() });
      nextStatus = t("Zmiany nici: {0} → {1}, obcięcia: {2} → {3}", before, Math.max(0, r.colors - 1), trims, r.trims);
      return r;
    });
  }

  /// „Popraw projekt”: poprawki o podanych kodach (fixes.rs); obiekty mogą zniknąć, więc zaznaczenie znika.
  function fixDesign(codes: string[]) {
    if (!out || !codes.length) return;
    const [st, tr] = [out.stitches, out.trims];
    (selected = null), (selExtra = []);
    enqueue("fix", async () => {
      const r = await invoke<Output>("fix_design", { params: snap(), codes });
      nextStatus = t("Poprawione · ściegi {0} → {1}, obcięcia {2} → {3}", st, r.stitches, tr, r.trims);
      return r;
    });
  }

  /// Zaznaczone obiekty (aktywny + Shift) na inną warstwę haftu — trafiają na jej wierzch.
  function setLayer(layer: number, all = [selected, ...selExtra]) {
    const idx = all.filter((i): i is number => i != null && !!out?.objects[i] && out.objects[i].layer !== 0).sort((a, b) => a - b);
    if (!idx.length) return;
    const act = selected;
    enqueue(`setlayer:${Math.random()}`, async () => {
      const r = await invoke<Output>("set_layer", { params: snap(), indices: idx, layer });
      // Przeniesione są teraz ostatnimi obiektami warstwy, w tej samej kolejności.
      const last = r.objects.findLastIndex((o) => o.layer === layer);
      const moved = idx.map((_, k) => last - idx.length + 1 + k);
      activeLayer = layer;
      selected = act != null && idx.includes(act) ? moved[idx.indexOf(act)] : null;
      selExtra = moved.filter((k) => k !== selected);
      return r;
    });
  }

  /// Shift+klik (widok, lista): dodaj do zaznaczenia i zrób aktywnym; klik w aktywny — odznacz go.
  function addSel(hit: number | null) {
    if (hit == null) return;
    keepExtra = true;
    if (hit === selected) {
      selected = selExtra.at(-1) ?? null;
      selExtra = selExtra.slice(0, -1);
    } else {
      selExtra = [...selExtra.filter((i) => i !== hit), ...(selected != null ? [selected] : [])];
      selected = hit;
      tab = "obiekt";
    }
  }

  /// Zaznaczenie z listy (zakres Shiftem): aktywny + pozostałe.
  function selectSet(active: number, extra: number[]) {
    keepExtra = active !== selected;
    selected = active;
    selExtra = extra;
    tab = "obiekt";
  }

  async function pick(x, y, add = false) {
    const hit = await invoke<number | null>("pick", { x, y });
    const r = hit == null ? (vp?.hitRef([x, y]) ?? null) : null;
    if (add) {
      if (r != null) return (refSel = refSel.includes(r) ? refSel.filter((i) => i !== r) : [...refSel, r]);
      return addSel(hit);
    }
    selected = hit;
    refSel = r != null ? [r] : [];
    if (selected != null) tab = "obiekt";
    if (r != null) sidebarTab = "item";
  }
  // ---- obrazy-podkłady ----
  /// Nowy podkład z pliku (okno wyboru) albo z oryginału projektu (obraz przestaje być źródłem haftu).
  function addRef(fromSource = false, path: string | null = null) {
    enqueue(`ref:${performance.now()}`, async () => {
      try {
        const o = await invoke<Output>("add_ref", { params: snap(), path, fromSource, fit: [hoop.w - 4, hoop.h - 4], layer: activeLayer || null });
        if (fromSource) {
          params.image_ref = false;
          source = source ? { ...source, blank: true, image: "", is_svg: false } : source;
          view = "stitches";
          split = false;
        }
        keepExtra = true;
        selected = null;
        refSel = [o.refs.at(-1)!.id];
        tab = "obiekt";
        return o;
      } catch (e) {
        if (String(e) !== "cancelled") status = String(e);
        return out!;
      }
    });
  }
  function setRefs(patches: Record<string, unknown>[], remove: number[] = []) {
    enqueue(`refs:${performance.now()}`, () => invoke<Output>("set_refs", { params: snap(), patches, remove }));
    if (remove.length) refSel = refSel.filter((i) => !remove.includes(i));
  }
  const refScale = (id: number, x: number, y: number, w: number) => setRefs([{ id, x, y, w }]);
  /// Konwersja obrazu na haft: obraz na chwilę staje się źródłem, ustawienia w zakładce Obraz, potem Zastosuj / Anuluj.
  async function traceRef(id: number) {
    const r = out?.refs.find((q) => q.id === id);
    if (!r) return;
    if (tracing != null) await endTrace(false);
    try {
      const info = await invoke<Source>("trace_ref", { id });
      source = { ...info, project: null };
      Object.assign(params, { width_mm: +r.w.toFixed(1), img_x: r.x, img_y: r.y, bg_rgb: info.bg_rgb, remove_bg: !!info.bg_plain, image_ref: false, full_frame: true });
      tracing = id;
      selImage = null;
      selected = null;
      refSel = [];
      view = "stitches";
      split = false;
      tab = "obraz";
      if (r.rot) status = t("Obrót obrazu jest pomijany przy konwersji — obróć wynik (R) po zastosowaniu");
      requestUpdate();
    } catch (e) {
      status = String(e);
    }
  }
  /// Wczytane ściegi → edytowalne kształty: cały plik (ściegi tej warstwy) jako obraz płaskich kolorów, potem zwykła konwersja.
  function stitchesToShapes() {
    const o = selected != null ? out?.objects[selected] : null;
    if (!o) return;
    const idx = out!.objects.flatMap((q, i) => (q.kind === "stitches" && q.layer === o.layer ? [i] : []));
    const n = new Set(idx.map((i) => out!.objects[i].thread.rgb.join())).size;
    enqueue(`s2r:${performance.now()}`, async () => {
      try {
        const [r, id] = await invoke<[Output, number]>("stitches_to_ref", { params: snap(), idx });
        setTimeout(() => {
          params.colors = Math.max(2, n);
          traceRef(id);
        });
        return r;
      } catch (e) {
        status = String(e);
        return out!;
      }
    });
  }
  function endTrace(apply: boolean) {
    const id = tracing;
    if (id == null) return;
    return enqueue(`trace:${performance.now()}`, async () => {
      try {
        const r = await invoke<AddResult>("end_trace", { params: snap(), id, apply });
        tracing = null;
        source = source ? { ...source, blank: true, image: "", is_svg: false } : source;
        selImage = null;
        if (apply) (activeLayer = r.layer), (selected = r.index), (tab = "obiekt"), (nextStatus = t("Obraz zamieniony na haft — nowa warstwa, obraz ukryty"));
        return r.output;
      } catch (e) {
        status = String(e);
        return out!;
      }
    });
  }

  /// G / R / S zaznaczenia: kształty wektorowe liczone tu (z obrotem kąta wypełnienia), reszta w backendzie; podkład w ustawieniach.
  function groupApply({ idx, refs, pivot, M, d, rot }) {
    const A = (p: number[]): Pt => [pivot[0] + M[0] * (p[0] - pivot[0]) + M[1] * (p[1] - pivot[1]) + d[0], pivot[1] + M[2] * (p[0] - pivot[0]) + M[3] * (p[1] - pivot[1]) + d[1]];
    const vectors: { index: number; vector: Vector; angle: number | null }[] = [], moves: { index: number; m: number[]; d: number[] }[] = [];
    const diag = Math.abs(M[1]) < 1e-9 && Math.abs(M[2]) < 1e-9;
    for (const i of idx) {
      const o = out!.objects[i];
      if (o.vector && !X.isLettering(o.vector)) {
        const v = C.affineVector(o.vector, A, M) as Vector;
        if (rot) v.rot = C.normDeg((v.rot ?? 0) + rot);
        if (diag && (M[0] !== 1 || M[3] !== 1)) v.scale = [(v.scale?.[0] ?? 1) * M[0], (v.scale?.[1] ?? 1) * M[3]];
        vectors.push({ index: i, vector: v, angle: rot ? X.angleRotated(o.angle, rot) : null });
      } else {
        const c = [(o.bbox[0] + o.bbox[2]) / 2, (o.bbox[1] + o.bbox[3]) / 2], c2 = A(c);
        moves.push({ index: i, m: o.kind === "stitches" ? M : [1, 0, 0, 1], d: [c2[0] - c[0], c2[1] - c[1]] });
      }
    }
    const k = Math.sqrt(Math.abs(M[0] * M[3] - M[1] * M[2]));
    const refPatches = (out?.refs ?? []).filter((r) => refs.includes(r.id)).map((r) => {
      const c2 = A([r.x, r.y]);
      return { id: r.id, x: c2[0], y: c2[1], w: r.w * k, rot: C.normDeg(r.rot + rot) };
    });
    if (vectors.length || moves.length || refPatches.length)
      enqueue(`group:${performance.now()}`, () => invoke<Output>("group_apply", { params: snap(), vectors, moves, refs: refPatches }));
    if (!idx.length && refs.length && !refSel.length) refSel = refs;
  }
  /// Kilka zaznaczonych (albo podkład, albo obiekt bez kształtu wektorowego przy R / S) → przekształcenie grupy.
  function useGroup(type: string) {
    if (editMode) return false;
    const single = selected != null && !selExtra.length && !refSel.length;
    if (single && (type === "grab" || obj?.vector)) return false;
    return !!vp?.startGroup(type);
  }
  /// Ramka: bez Shifta zastępuje zaznaczenie, z Shiftem dodaje.
  function boxSelect(idx: number[], refs: number[], add: boolean) {
    keepExtra = true;
    const prev = add ? [...selExtra, ...(selected != null ? [selected] : [])] : [];
    const all = [...new Set([...prev, ...idx])];
    selected = idx.at(-1) ?? (add ? selected : null);
    selExtra = all.filter((i) => i !== selected);
    refSel = [...new Set([...(add ? refSel : []), ...refs])];
    if (selected != null || refSel.length) tab = "obiekt";
  }
  /// A: zaznacz wszystkie widoczne, niezablokowane obiekty warstw haftu; gdy coś jest zaznaczone — odznacz.
  function selectAllObjects() {
    if (selected != null || refSel.length) {
      selected = null;
      refSel = [];
      return;
    }
    const all = (out?.objects ?? []).map((o, i) => [o, i] as const).filter(([o]) => o.visible && !o.locked && o.layer !== 0).map(([, i]) => i);
    keepExtra = true;
    selected = all.at(-1) ?? null;
    selExtra = all.slice(0, -1);
  }

  function selectInvertObjects() {
    const was = new Set([selected, ...selExtra]);
    selectWhere((o, i) => o.layer !== 0 && !was.has(i));
  }
  /// Zaznacza obiekty spełniające warunek (widoczne, niezablokowane); aktywny zostaje, jeśli pasuje.
  function selectWhere(pred: (o: Obj, i: number) => boolean) {
    const idx = (out?.objects ?? []).map((o, i) => [o, i] as const).filter(([o, i]) => o.visible && !o.locked && pred(o, i)).map(([, i]) => i);
    keepExtra = true;
    refSel = [];
    selected = selected != null && idx.includes(selected) ? selected : (idx.at(-1) ?? null);
    selExtra = idx.filter((i) => i !== selected);
    if (selected != null) tab = "obiekt";
    status = t("Zaznaczono: {0}", idx.length);
  }
  /// Jak „Select Similar” w Blenderze: to samo co aktywny obiekt.
  function selectSimilar(by: "thread" | "kind" | "layer") {
    const a = obj;
    if (!a) return;
    selectWhere((o) => (by === "thread" ? o.thread.code === a.thread.code : by === "kind" ? o.kind === a.kind : o.layer === a.layer));
  }
  const SIMILAR_ITEMS = () => [
    { label: t("Ta sama nić (kolor)"), fn: () => selectSimilar("thread"), key: "C", hot: "C", dis: !obj },
    { label: t("Ten sam rodzaj ściegu"), fn: () => selectSimilar("kind"), key: "T", hot: "T", dis: !obj },
    { label: t("Ta sama warstwa"), fn: () => selectSimilar("layer"), key: "L", hot: "L", dis: !obj },
  ];

  async function sample(fx, fy) {
    if (fx < 0 || fy < 0 || fx > 1 || fy > 1) return;
    params.bg_rgb = await invoke<RGB>("sample_color", { fx, fy });
    params.remove_bg = true;
    status = t("Wybrano kolor tła");
  }

  // ---- zaznaczenie ----
  function setTool(t) {
    if (t !== "pick" && (!source || ((source.is_svg || source.blank) && (source.blank || t !== "pipette") && t !== "text" && !DRAW.includes(t)))) return;
    vp?.cancel();
    tool = t;
    if (t === "pick" || t === "text" || DRAW.includes(t)) view = view === "original" ? "stitches" : view;
    else if (!split) view = "original";
  }

  // ---- przesuwanie (G) i duplikowanie (Shift+D) ----
  /// Przesunięcie obrazu (wszystkie obiekty Oryginału) — ustawienie, przeliczane jak inne.
  function moveImage(dx, dy) {
    params.img_x = +(params.img_x + dx).toFixed(2);
    params.img_y = +(params.img_y + dy).toFixed(2);
  }

  function startGrab(copy) {
    const o = obj;
    if (!o) return;
    if (o.locked) return (status = t("Obiekt jest zablokowany — odblokuj kłódką na liście"));
    if (o.layer === 0) {
      if (copy) return copyObj().then(pasteObj);
      vp?.grab(vp.imageBox(), moveImage);
      return (status = t("Przesuwanie obrazu: ruch myszy · klik lub Enter zatwierdza · Esc / prawy anuluje"));
    }
    if (view === "original" && !split) view = "stitches";
    vp?.grab(o.bbox, (dx, dy) => {
      const i = selected;
      enqueue(`grab:${Math.random()}`, async () => {
        const r = await invoke<{ index: number; output: Output }>("transform_object", { params: snap(), index: i, dx, dy, copy });
        selected = r.index;
        return r.output;
      });
    });
    status = t("Przesuwanie: ruch myszy · klik lub Enter zatwierdza · Esc / prawy anuluje");
  }

  // ---- schowek ----
  async function copyObj() {
    if (selected == null) return;
    const n = await invoke<number>("copy_objects", { indices: [selected] });
    status = t("Skopiowano obiekt — Ctrl+V wkleja pod kursorem");
    return n;
  }
  function pasteObj() {
    if (!source) return;
    const at = vp?.mouseWorld();
    enqueue(`paste:${Math.random()}`, async () => {
      const r = await invoke<AddResult>("paste_objects", { params: snap(), layer: activeLayer, at });
      activeLayer = r.layer;
      selected = r.index;
      nextStatus = t("Wklejono");
      return r.output;
    });
  }

  // ---- niezapisane zmiany ----
  let askSave: { resolve: (ok: boolean) => void } | null = $state(null); // { resolve } — okno „Zapisać zmiany?”
  async function confirmDiscard() {
    if (!(await invoke<boolean>("is_dirty"))) return true;
    return new Promise((resolve) => (askSave = { resolve }));
  }
  async function answerSave(choice) {
    const r = askSave?.resolve;
    askSave = null;
    if (choice === "save") {
      saveProject(false);
      // Zapis idzie przez kolejkę — czekamy, aż się wykona (albo zostanie anulowany).
      while (running || queue.length) await new Promise((ok) => setTimeout(ok, 50));
      return r?.(!(await invoke<boolean>("is_dirty")));
    }
    if (choice === "discard") await invoke("discard_recovery");
    r?.(choice === "discard");
  }

  // ---- autozapis: co minutę kopia niezapisanego projektu, po awarii pytanie o odzyskanie ----
  let canSend = $state(false); // zainstalowany program Brothera do wysyłania po Wi-Fi
  let recovered: { path: string; name: string; minutes: number }[] = $state([]);
  async function autosave() {
    // Zmiany w toku: ten zapis przepada, następny za minutę.
    if (!source || running || queue.length) return;
    try {
      await invoke("autosave", { params: snap(), ui: projectUi() });
    } catch (e) {
      status = t("Błąd autozapisu: ") + e;
    }
  }
  async function answerRecovery(r: { path: string }, take: boolean) {
    recovered = take ? [] : recovered.filter((x) => x !== r);
    if (take) await open(r.path, false, false, true);
    else await invoke("recover", { path: r.path, open: false }).catch((e) => (status = String(e)));
  }

  /// Obiekt przeciągnięty lewym przyciskiem (Object Mode).
  /// Operacja logiczna: zaznaczony obiekt dostaje wynik, drugi znika (chyba że keep).
  function boolApply(op: BoolOp, keep: boolean) {
    const a = selected, A = obj?.vector;
    const others = selExtra.filter((i) => closedShape(out?.objects[i]?.vector));
    if (a == null || !A || !others.length) return;
    let v: Vector | null = A;
    for (const i of others) v = v && booleanOp(op, v, out!.objects[i].vector!);
    if (!v) return (status = t("Wynik operacji jest pusty"));
    enqueue(`bool:${performance.now()}`, async () => {
      const r = await invoke<{ index: number; output: Output }>("boolean_apply", { params: snap(), index: a, vector: v, remove: keep ? [] : others });
      selected = r.index;
      return r.output;
    });
  }

  function moveObject(index, dx, dy) {
    selected = index;
    enqueue(`grab:${Math.random()}`, async () => {
      const r = await invoke<{ index: number; output: Output }>("transform_object", { params: snap(), index, dx, dy, copy: false });
      selected = r.index;
      return r.output;
    });
  }

  // ---- edycja kształtów wektorowych ----
  const editObj = $derived(obj?.vector && obj.layer !== 0 ? { index: selected!, vector: obj.vector } : null);
  // Edit Mode tylko dla obiektu wektorowego; zmiana obiektu / narzędzia kończy edycję.
  $effect(() => {
    if (editMode && (!editObj || tool !== "pick")) editMode = false;
  });
  /// angle: kąt wypełnienia; bez niego obraca się razem z obiektem (jak tekstura w Blenderze).
  function setVector(index, vector, angle?: number) {
    const o = out!.objects[index];
    if (angle == null && !X.isLettering(o.vector)) {
      const d = (vector.rot ?? 0) - (o.vector?.rot ?? 0);
      if (Math.abs(d) > 1e-6) angle = X.angleRotated(o.angle, d);
    }
    enqueue(`vec:${index}`, () => invoke<Output>("set_vector", { params: snap(), index, vector, angle: angle ?? null }), () => {
      const o = out?.objects[index];
      if (!o) return;
      o.vector = vector;
      if (angle != null) o.angle = angle;
    });
  }
  const E = () => vp?.editor();

  function toggleEditMode() {
    if (editMode) return (editMode = false);
    if (obj?.vector?.text?.font.startsWith("✿ ")) return (status = t("Napis czcionką haftu jest zawsze edytowalny w panelu Obiekt (tekst, czcionka, wysokość) — punktów się nie edytuje"));
    if (!editObj) return (status = obj ? t("Edycja punktów: tylko obiekty narysowane na warstwach haftu") : t("Zaznacz narysowany obiekt, żeby edytować punkty"));
    if (tool !== "pick") setTool("pick");
    if (view === "original") view = "stitches";
    editMode = true;
  }

  // Menu PPM w Edit Mode (jak w Blenderze) i V — typ uchwytów.
  const HANDLE_ITEMS = () => [
    { label: t("Automatyczny"), fn: () => E()?.setHandleType(C.AUTO), dis: !ed?.count },
    { label: t("Wektor (prosto)"), fn: () => E()?.setHandleType(C.VECTOR), dis: !ed?.count },
    { label: t("Wyrównany"), fn: () => E()?.setHandleType(C.ALIGNED), dis: !ed?.count },
    { label: t("Wolny"), fn: () => E()?.setHandleType(C.FREE), dis: !ed?.count },
    null,
    { label: t("Przełącz wolny / wyrównany"), fn: () => E()?.toggleFreeAligned(), dis: !ed?.count },
  ];
  const key1 = (id) => pretty(settings.ui?.keymap?.[id]?.[0] ?? "");

  // Menu PPM pól liczbowych (NumField wysyła zdarzenie).
  $effect(() => {
    const f = (e: Event) => (ctxMenu = (e as CustomEvent).detail);
    window.addEventListener("nui-menu", f);
    return () => window.removeEventListener("nui-menu", f);
  });

  /// Alt+G / Alt+R / Alt+S (jak w Blenderze): położenie → środek tamborka, obrót → 0, skala → 1.
  function clearXf(what: "loc" | "rot" | "scale") {
    const o = obj, i = selected;
    if (!o || i == null) return;
    if (what === "loc") {
      const [cx, cy] = [(o.bbox[0] + o.bbox[2]) / 2, (o.bbox[1] + o.bbox[3]) / 2];
      if (Math.hypot(cx, cy) > 1e-6) moveObject(i, -cx, -cy);
      return;
    }
    const v = o.vector && o.layer !== 0 ? (what === "rot" ? X.rotated(o.vector, 0) : X.scaled(o.vector, [1, 1])) : null;
    if (v) setVector(i, v);
  }

  /// Ctrl+M: lustro w osi obiektu; Ctrl+A: zastosuj obrót / skalę (kształt zostaje, wartości wracają do 0° / 1).
  const plainVec = () => (obj?.vector && obj.layer !== 0 && !X.isLettering(obj.vector) && selected != null ? obj.vector : null);
  function mirror(axis: "x" | "y") {
    const v = plainVec();
    if (v) setVector(selected!, X.mirrored(v, axis), X.angleMirrored(obj!.angle, X.rotOf(v)));
  }
  function applyXf(what: "rot" | "scale" | "all") {
    const v = plainVec(), r = v && X.applied(v, what);
    if (r) setVector(selected!, r, obj!.angle);
  }
  const MIRROR_ITEMS = () => {
    const dis = !plainVec();
    return [
      { label: t("Lustro X (lokalnie)"), fn: () => mirror("x"), key: "X", hot: "X", dis },
      { label: t("Lustro Y (lokalnie)"), fn: () => mirror("y"), key: "Y", hot: "Y", dis },
    ];
  };
  const APPLY_ITEMS = () => {
    const v = plainVec(), noRot = !v?.rot, noSc = !v?.scale;
    return [
      { label: t("Obrót"), fn: () => applyXf("rot"), key: "R", hot: "R", dis: noRot },
      { label: t("Skala"), fn: () => applyXf("scale"), key: "S", hot: "S", dis: noSc },
      { label: t("Obrót i skala"), fn: () => applyXf("all"), key: "A", hot: "A", dis: noRot && noSc },
    ];
  };
  function xfMenu(kind: "mirror" | "apply") {
    if (!obj || selected == null || editMode) return;
    if (!plainVec()) return (status = t("Lustro / zastosuj: tylko narysowane kształty (napis czcionką haftu — skala i obrót w panelu N)"));
    ctxMenu = kind === "mirror" ? { x: mouseXY[0], y: mouseXY[1], title: t("Lustro"), items: MIRROR_ITEMS() } : { x: mouseXY[0], y: mouseXY[1], title: t("Zastosuj"), items: APPLY_ITEMS() };
  }

  /// PPM w widoku: Edit Mode — menu punktów, Object Mode — menu obiektu (jak w Blenderze).
  function rmbMenu(x, y) {
    if (editMode) return pointMenu(x, y);
    if (selected == null || !obj) return;
    const canXf = !!obj.vector && obj.layer !== 0;
    ctxMenu = {
      x, y, title: t("Obiekt"),
      items: [
        { label: t("Duplikuj"), fn: () => run("duplicate"), key: key1("duplicate") },
        { label: t("Kopiuj"), fn: () => run("copy"), key: key1("copy") },
        { label: t("Wklej"), fn: () => run("paste"), key: key1("paste") },
        null,
        { label: t("Wyczyść położenie"), fn: () => clearXf("loc"), key: key1("clear_loc") },
        { label: t("Wyczyść obrót"), fn: () => clearXf("rot"), key: key1("clear_rot"), dis: !canXf || !X.rotOf(obj.vector) },
        { label: t("Wyczyść skalę"), fn: () => clearXf("scale"), key: key1("clear_scale"), dis: !canXf || X.scaleOf(obj.vector).every((s) => s === 1) },
        { label: t("Lustro"), sub: MIRROR_ITEMS(), dis: !plainVec() },
        { label: t("Zastosuj"), sub: APPLY_ITEMS(), dis: !plainVec() },
        null,
        ...(canXf && !obj.vector!.text?.font.startsWith("✿ ") ? [{ label: t("Edycja punktów"), fn: () => toggleEditMode(), key: key1("edit_mode") }, null] : []),
        { label: t("Zaznacz podobne"), sub: SIMILAR_ITEMS(), key: key1("sel_similar") },
        { label: t("Przenieś do warstwy"), dis: obj.layer === 0, sub: layers.filter((l) => !l.raster).map((l) => ({ label: tb(l.name), fn: () => setLayer(l.id), dis: l.id === obj.layer })) },
        { label: t("Ukryj"), fn: () => run("hide"), key: key1("hide") },
        { label: t("Usuń"), fn: () => run("delete"), key: key1("delete") },
      ],
    };
  }
  function pointMenu(x, y) {
    ctxMenu = {
      x, y, title: t("Punkty"),
      items: [
        { label: t("Typ uchwytów"), sub: HANDLE_ITEMS(), key: key1("handles") },
        null,
        { label: t("Podziel odcinki"), fn: () => E()?.subdivide(), dis: (ed?.count ?? 0) < 2 },
        { label: ed?.rails ? t("Wyciągnij (koniec / szczebel)") : t("Wyciągnij od końca"), fn: () => vp?.extrude(), key: key1("extrude"), dis: !ed?.canExtrude },
        null,
        { label: t("Usuń punkty"), fn: () => E()?.remove(false), key: key1("pt_delete"), dis: !ed?.count },
        { label: t("Rozpuść punkty"), fn: () => E()?.remove(true), key: key1("dissolve"), dis: !ed?.count },
        null,
        { label: ed?.closed ? t("Otwórz kształt") : t("Zamknij kształt"), fn: () => E()?.toggleCyclic(), key: key1("cyclic"), dis: ed?.rails || (ed?.subs ?? 0) > 0 },
        { label: t("Odwróć kierunek"), fn: () => E()?.reverse() },
        ...(ed?.satin ? [null, ...(ed.closed ? [] : [{ label: t("Zwęź końce satyny"), fn: () => E()?.taper() }]), { label: t("Wyrównaj szerokość"), fn: () => E()?.evenWidth() }] : []),
        null,
        { label: t("Zaznacz wszystko"), fn: () => E()?.selectAll(), key: key1("pt_all") },
      ],
    };
  }

  const density = $derived(showDensity && out?.blocks ? computeDensity(out) : null);

  // ---- paleta nici na dole (jak w Inkscape) ----
  // Klik: nić zaznaczonego obiektu (i do rysowania); Shift+klik: tylko do rysowania.
  function pickColor(code, drawOnly = false) {
    drawThread = code;
    if (!drawOnly && obj && !DRAW.includes(tool) && tool !== "text") edit({ thread_code: code });
  }
  function setPalette(m) {
    settings.ui.palette = m;
    saveSettings();
  }

  // ---- tekst ----
  async function addText(x, y) {
    if (!txt.text.trim()) return (status = t("Wpisz tekst na pasku narzędzia"));
    enqueue(`text:${Math.random()}`, async () => {
      const r = await invoke<AddResult>("add_text", { params: snap(), layer: activeLayer, spec: $state.snapshot(txt), x, y, thread: drawT?.code ?? "" });
      activeLayer = r.layer;
      selected = r.index;
      nextStatus = txt.font.startsWith("✿ ") ? t("Dodano napis — tekst, czcionkę i wysokość zmienisz w panelu Obiekt · G R S przesuwa, obraca, skaluje") : t("Dodano tekst — Tab edytuje punkty liter");
      return r.output;
    });
  }

  /// Zmiana treści / czcionki obiektu tekstowego — kształt generowany od nowa.
  function setText(patch) {
    const i = selected, o = obj;
    if (!o?.vector?.text) return;
    const spec = { ...$state.snapshot(o.vector.text), ...patch };
    o.vector.text = spec;
    enqueue(`settext:${i}`, () => invoke<Output>("set_text", { params: snap(), index: i, spec }));
  }

  // ---- wypalanie obrazu do edytowalnych obiektów ----
  function bake() {
    if (!source) return;
    enqueue(`bake:${Math.random()}`, async () => {
      const r = await invoke<AddResult>("bake", { params: snap() });
      activeLayer = r.layer;
      selected = r.index;
      nextStatus = t("Obraz wypalony do warstwy — obiekty edytujesz jak narysowane (Tab), Oryginał ukryty");
      return r.output;
    });
  }

  // ---- rysowanie obiektów (mm) ----
  const drawT = $derived(usable.find((t) => t.code === drawThread) ?? usable[0]);
  const paletteCur = $derived(obj && !DRAW.includes(tool) && tool !== "text" ? obj.thread.code : drawT?.code);
  function addObject(kind, v) {
    enqueue(`add:${Math.random()}`, async () => {
      const r = await invoke<AddResult>("add_object", {
        params: snap(), layer: activeLayer, kind, pts: v.pts, width: drawWidth, thread: drawT?.code ?? "",
        handles: v.handles, types: v.types, rail: v.rail ?? null, shape: v.shape ?? null,
      });
      activeLayer = r.layer;
      selected = r.index;
      nextStatus = t("Dodano obiekt");
      // Od razu edycja punktów (ustawienie „Po narysowaniu: Edit Mode”).
      if (settings.ui?.editAfterDraw !== false) nextAfter = () => {
        setTool("pick");
        editMode = true;
      };
      return r.output;
    });
  }

  function doSelect(op: string, pts: number[][] = [], mode = "replace") {
    if (!source || source.is_svg) return;
    if (mode === "replace") mode = selMode;
    enqueue(`sel:${Math.random()}`, async () => {
      const r = await invoke<SelResult>("select", { params: snap(), op, pts, tol: wandTol, mode });
      selImage = r.overlay;
      nextStatus = selImage ? t("Zaznaczenie zmienione") : t("Bez zaznaczenia — cały obraz");
      return r.output;
    });
  }

  // ---- edycja oryginału (wymazywanie pikseli) ----
  function doEdit(op: string, pts: number[][] = [], mode = brushMode) {
    if (!source || source.is_svg) return;
    enqueue(`edit_img:${Math.random()}`, async () => {
      const r = await invoke<EditResult>("edit_image", { params: snap(), op, pts, radius: brushR / 100, mode });
      source!.image = r.image;
      selImage = r.overlay;
      nextStatus = t("Obraz zmieniony");
      return r.output;
    });
  }

  function cutBackground() {
    doEdit("erase_color");
    params.remove_bg = false; // tło już wymazane na stałe
  }

  // ---- cofanie ----
  function doUndo(dir) {
    // Rysowanie w toku: Ctrl+Z cofa ostatni punkt, nie krok projektu.
    if (dir < 0 && vp?.drawing()) return vp.popPoint();
    // W trakcie konwersji obrazu Ctrl+Z ją anuluje (stany pośrednie nie są w historii).
    if (tracing != null) return endTrace(false);
    if (!source) return;
    enqueue(`undo:${Math.random()}`, async () => {
      const r = await invoke<UndoResult | null>("undo", { dir });
      if (!r) {
        status = dir < 0 ? t("Nie ma czego cofnąć") : t("Nie ma czego ponowić");
        return null;
      }
      Object.assign(params, r.params);
      synced = JSON.stringify(params);
      selImage = r.overlay;
      if (r.image) source!.image = r.image;
      nextStatus = `${dir < 0 ? t("Cofnięto") : t("Ponowiono")}: ${tb(r.label)}`;
      return r.output;
    });
  }

  function setVisibility(fn: (o: Obj, i: number) => boolean) {
    if (!out?.objects?.length) return;
    const vis = out.objects.map(fn);
    out.objects.forEach((o, i) => (o.visible = vis[i]));
    enqueue(`vis:${Math.random()}`, () => invoke<Output>("set_visibility", { params: snap(), visible: vis }));
  }

  // ---- skróty ----
  const target = () => (split && hoverOrig && vpOrig ? vpOrig : vp);
  const VIEWS = $derived(source?.image && !source.blank ? ["stitches", "real", "colors", "original"] : ["stitches", "real", "colors"]);
  const TOOLS = ["pick", "wand", "lasso", "eraser"];

  function run(id) {
    const sel = selected;
    switch (id) {
      case "new": return open(null, true);
      case "open": return open();
      case "save": return saveProject(false);
      case "save_as": return saveProject(true);
      case "export_pes": return out?.stitches && save(exportFmt);
      case "undo": return doUndo(-1);
      case "redo": return doUndo(1);
      case "prefs": return (showPrefs = !showPrefs);
      case "fit": return target()?.fit();
      case "selected": return target()?.viewSelected();
      case "zoom_in": return target()?.zoomBy(1.25);
      case "zoom_out": return target()?.zoomBy(0.8);
      case "ratio1": case "ratio2": case "ratio4": case "ratio8": return target()?.ratio(+id.slice(5));
      case "view_cycle": return (view = VIEWS[(VIEWS.indexOf(view) + 1) % VIEWS.length]);
      case "split": return source?.image && (split = !split);
      case "simulate": return out?.stitches && simBar?.toggle();
      case "tool_cycle": {
        const i = TOOLS.indexOf(tool);
        return setTool(noRaster ? "pick" : TOOLS[(i + 1) % TOOLS.length]);
      }
      case "tool_pick": return setTool("pick");
      case "tool_wand": return setTool("wand");
      case "tool_lasso": return setTool("lasso");
      case "tool_pipette": return setTool("pipette");
      case "tool_eraser": return setTool("eraser");
      case "tool_running": return setTool("running");
      case "tool_satin": return setTool("satin");
      case "tool_rails": return setTool("rails");
      case "tool_fill": return setTool("fill");
      case "tool_text": return setTool("text");
      case "tool_pen": return setTool("pen");
      case "snap": return (snapCfg.on = !snapCfg.on);
      case "density": return (showDensity = !showDensity);
      case "toolbar": return (showToolbar = !showToolbar);
      case "sidebar": return (sidebar = !sidebar);
      case "sel_all": return selImage && (view === "original" || split) ? doSelect("clear") : selectAllObjects();
      case "sel_invert": return selImage && (view === "original" || split) ? doSelect("invert") : selectInvertObjects();
      case "sel_similar": return obj && (ctxMenu = { x: mouseXY[0], y: mouseXY[1], title: t("Zaznacz podobne"), items: SIMILAR_ITEMS() });
      case "edit_mode": return toggleEditMode();
      case "grab": return useGroup("grab") || vp?.xf("grab") || (!editMode && startGrab(false));
      case "rotate": return useGroup("rotate") || vp?.xf("rotate");
      // Satyna w Edit Mode: S = szerokość punktów, Alt+S = skala (odwrotnie niż w innych kształtach).
      case "scale": return useGroup("scale") || vp?.xf(editMode && ed?.satin ? "width" : "scale");
      case "width": return vp?.xf(editMode && ed?.satin ? "scale" : "width");
      case "handles": return (ctxMenu = { x: mouseXY[0], y: mouseXY[1], title: t("Typ uchwytów"), items: HANDLE_ITEMS() });
      case "pt_all": return E()?.selectAll();
      case "pt_none": return E()?.selectAll(true);
      case "extrude": return vp?.extrude();
      case "pt_delete": return E()?.remove(false);
      case "dissolve": return E()?.remove(true);
      case "cyclic": return E()?.toggleCyclic();
      case "subdivide": return E()?.subdivide();
      case "reverse": return E()?.reverse();
      case "clear_loc": return clearXf("loc");
      case "clear_rot": return clearXf("rot");
      case "clear_scale": return clearXf("scale");
      case "mirror": return xfMenu("mirror");
      case "apply_xf": return xfMenu("apply");
      case "duplicate": return startGrab(true);
      case "copy": return copyObj();
      case "paste": return pasteObj();
      case "hide": return sel != null && setVisibility((o, i) => (i === sel ? false : o.visible));
      case "hide_others": return sel != null && setVisibility((o, i) => i === sel);
      case "unhide": return setVisibility(() => true);
      case "delete":
        if (selImage && (view === "original" || split)) return doEdit("erase_sel");
        if (refSel.length && sel == null) return setRefs([], refSel);
        return sel != null && moveObj(0);
    }
  }

  function bindKey(id, c) {
    const km = settings.ui.keymap;
    // Ten sam klawisz może być w Edit Mode i poza nim — konflikt tylko w tym samym kontekście.
    const other = Object.keys(km).find((k) => k !== id && km[k].includes(c) && ACTION_CTX[k] === ACTION_CTX[id]);
    if (other) {
      km[other] = km[other].filter((k) => k !== c);
      status = t("Skrót {0} zabrany z: {1}", pretty(c), ACTIONS.find((a) => a.id === other)!.label);
    }
    if (!km[id].includes(c)) km[id] = [...km[id], c];
    saveSettings();
  }

  // ---- nici i ustawienia ----
  async function closeThreads() {
    showThreads = false;
    await invoke("set_owned", { codes: $state.snapshot(owned) });
    await invoke("set_catalog", { name: catalog });
    if (source) requestUpdate();
  }

  let settingsTimer: ReturnType<typeof setTimeout> | undefined;
  function saveSettings() {
    clearTimeout(settingsTimer);
    settingsTimer = setTimeout(() => invoke("set_settings", { settings: $state.snapshot(settings) }), 400);
  }

  function applyPreset(i) {
    const p = PRESETS[i];
    Object.assign(params, { spacing: p.spacing, satin_spacing: p.satin_spacing, stitch_len: p.stitch_len, pull_comp: p.pull_comp, push_comp: p.push_comp, underlay: true, underlay_level: p.underlay });
  }

  (window as any).__nuiSave = (path: string) => saveProject(false, path);

  // ---- start ----
  $effect(() => {
    (async () => {
      const t = await invoke<ThreadsInfo>("get_threads");
      (catalogs = t.catalogs), (catalog = t.catalog), (owned = t.owned);
      const s = await invoke<Settings>("get_settings");
      s.ui = { ...UI_DEFAULTS, ...(s.ui ?? {}) };
      // Migracja skrótów: Tab przechodzi na tryb edycji (jak w Blenderze), widoki na Ctrl+Tab;
      // wypełnienie z Shift+3 na Shift+4 (Shift+3 = satyna szynowa).
      const km0 = s.ui.keymap ?? {};
      if ((s.ui.keymapVer ?? 1) < 2) {
        if (km0.view_cycle?.includes("Tab")) km0.view_cycle = km0.view_cycle.map((k) => (k === "Tab" ? "Ctrl+Tab" : k));
        if (km0.tool_fill?.includes("Shift+3")) km0.tool_fill = km0.tool_fill.map((k) => (k === "Shift+3" ? "Shift+4" : k));
        if (km0.delete) km0.delete = km0.delete.filter((k) => true);
        s.ui.keymapVer = 2;
      }
      s.ui.keymap = Object.fromEntries(ACTIONS.map((a) => [a.id, km0[a.id] ?? [...a.keys]]));
      settings = s;
      if (s.ui.hoop != null && HOOPS[s.ui.hoop]) hoopIdx = s.ui.hoop;
      if (!s.ui.setupDone) showSetup = true;
      // Okno wsparcia jak w Fork: od 3. uruchomienia co 5 uruchomień, aż ktoś kliknie „Już wspieram”.
      const n = (s.ui.launches = (s.ui.launches ?? 0) + 1);
      checkUpdate(true);
      saveSettings();
      if (!s.ui.supported && n >= 3 && (n - 3) % 5 === 0) setTimeout(() => (showSupport = true), 1500);
      const f = await invoke<string | null>("startup_file");
      if (f) open(f);
      canSend = await invoke("can_send");
      recovered = await invoke("recoveries");
    })();
    const saver = setInterval(autosave, 60_000);
    (window as any).__nuiAutosave = autosave;
    // Upuszczony projekt otwiera się; obraz / SVG na otwarty projekt trafia do niego jako Oryginał.
    const un = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type !== "drop" || !e.payload.paths?.length) return;
      const p = e.payload.paths[0];
      const isProject = /\.(nui|sfg|haft)$/i.test(p);
      open(p, false, !!source && !isProject);
    });
    const win = getCurrentWindow();
    const unClose = win.onCloseRequested(async (e) => {
      e.preventDefault();
      if (await confirmDiscard()) win.destroy();
    });
    return () => {
      clearInterval(saver);
      un.then((f) => f());
      unClose.then((f) => f());
    };
  });

  function keys(e) {
    // Przeładowanie strony skasowałoby interfejs projektu (Ctrl+R, Ctrl+Shift+R, F5 przeglądarki).
    if ((e.ctrlKey && e.code === "KeyR") || e.code === "F5" || e.code === "BrowserRefresh") e.preventDefault();
    if (capture) {
      e.preventDefault();
      if (e.code === "Escape") return (capture = null);
      const c = combo(e);
      if (c) {
        bindKey(capture, c);
        capture = null;
      }
      return;
    }
    if (e.code === "Escape") {
      vp?.cancel();
      vpOrig?.cancel();
    }
    const t = e.target;
    if ((t.tagName === "INPUT" && !["checkbox", "color", "range"].includes(t.type)) || t.tagName === "TEXTAREA") return;
    // Rysowanie w toku: Enter kończy, Backspace cofa punkt.
    if (ctxMenu && e.code === "Escape") return (ctxMenu = null);
    // Menu otwarte: litera = pozycja (Ctrl+M → X / Y, jak w Blenderze).
    const hot = ctxMenu && !e.ctrlKey && !e.altKey && ctxMenu.items.find((it) => it?.hot === e.key.toUpperCase() && !it?.dis);
    if (hot) {
      e.preventDefault();
      ctxMenu = null;
      return hot.fn?.();
    }
    // Transformacja w toku: cyfry / X / Y / Enter idą do edytora (Esc anuluje wyżej).
    if (e.code !== "Escape" && vp?.edKey(e)) return e.preventDefault();
    if (vp?.grabbing_() && (e.code === "Enter" || e.code === "NumpadEnter")) {
      e.preventDefault();
      return vp.grabConfirm();
    }
    if (vp?.drawing() && (e.code === "Enter" || e.code === "NumpadEnter" || e.code === "Backspace")) {
      e.preventDefault();
      return e.code === "Backspace" ? vp.popPoint() : vp.finishDraw();
    }
    const c = combo(e);
    const id = c && ((editMode && keyIndex.edit[c]) || keyIndex.global[c]);
    if (!id) return;
    if ((showThreads || showCalib || showPrefs || showSupport || update) && id !== "prefs") return;
    e.preventDefault();
    run(id);
  }

  // ---- przeciąganie granic paneli (pointer capture na samej granicy) ----
  function startResize(e, apply) {
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const sx = e.clientX, sy = e.clientY;
    el.onpointermove = (m) => apply(m.clientX - sx, m.clientY - sy);
    el.onpointerup = el.onlostpointercapture = () => (el.onpointermove = null);
  }
  const resizeRight = (e) => {
    const w0 = rightW;
    startResize(e, (dx) => (rightW = Math.max(260, Math.min(window.innerWidth - 400, w0 - dx))));
  };
  const resizeOutliner = (e) => {
    const h0 = outlinerH;
    startResize(e, (_, dy) => (outlinerH = Math.max(80, Math.min(window.innerHeight - 250, h0 + dy))));
  };
</script>

<svelte:window onkeydown={keys} onpointermove={(e) => (mouseXY = [e.clientX, e.clientY])} />

<div class="app">
  <!-- Górny pasek -->
  <TopBar {canSend} {source} {out} {projectFile} {busy} {noRaster} {open} {saveProject} {save} {doUndo} {bake} {key1} {traceRef}
    convertId={tracing == null ? (refSel.length === 1 ? refSel[0] : (out?.refs?.length === 1 ? out.refs[0].id : null)) : null} fmt={exportFmt} bind:showSetup bind:showFeedback
    bind:showDensity bind:showThreads bind:showCalib bind:showPrefs bind:showSupport {checkUpdate} />

  <main>
    <!-- Widok 3D Blendera: nagłówek, ustawienia narzędzia, obszar z pływającym paskiem narzędzi i panelem N -->
    <section class="area center">
      <div class="ahead vhead">
        <button class="flat mbtn" class:on={viewMenu} bind:this={viewBtn} onpointerdown={(e) => e.stopPropagation()} onclick={() => (viewMenu = !viewMenu)}>{t("Widok")}</button>
        <Popup anchor={viewBtn} bind:open={viewMenu} minWidth={230}>
          {#each [
            [t("Pasek narzędzi"), key1("toolbar"), () => (showToolbar = !showToolbar), false, showToolbar],
            [t("Panel boczny"), key1("sidebar"), () => (sidebar = !sidebar), false, sidebar],
            null,
            [t("Dopasuj widok"), key1("fit"), () => vp?.fit(), false, null],
            [t("Skala 1:1"), key1("ratio1"), () => vp?.actual(), false, null],
            [t("Pokaż zaznaczony obiekt"), key1("selected"), () => vp?.viewSelected(), selected == null, null],
            null,
            [t("Oryginał obok haftu"), key1("split"), () => (split = !split), !source?.image, split],
            [t("Pokaż za gęste miejsca"), key1("density"), () => (showDensity = !showDensity), !out?.stitches, showDensity],
            [t("Symulator szycia"), key1("simulate"), () => (simPos == null ? simBar?.toggle() : simBar?.close()), !out?.stitches, simPos != null],
          ] as it}
            {#if it}
              <button class="flat mitem" disabled={it[3]} onclick={() => { viewMenu = false; it[2](); }}>
                <span class="mcheck">{#if it[4] === true}<Icon name="check" size={12} />{/if}</span><span class="grow">{it[0]}</span><span class="dim small">{it[1]}</span></button>
            {:else}<div class="msep"></div>{/if}
          {/each}
        </Popup>
        <button class="flat mbtn" class:on={selMenu} bind:this={selBtn} onpointerdown={(e) => e.stopPropagation()} onclick={() => (selMenu = !selMenu)}>{t("Zaznacz")}</button>
        <Popup anchor={selBtn} bind:open={selMenu} minWidth={230}>
          {#each [
            [t("Wszystko"), "A", () => { (selected = null), (refSel = []), selectAllObjects(); }, !out?.objects.length],
            [t("Nic"), "Alt+A", () => { (selected = null), (selExtra = []), (refSel = []); }, selected == null && !refSel.length],
            [t("Odwróć"), key1("sel_invert"), selectInvertObjects, !out?.objects.length],
            null,
            [t("Podobne: ta sama nić (kolor)"), key1("sel_similar"), () => selectSimilar("thread"), !obj],
            [t("Podobne: ten sam rodzaj ściegu"), "", () => selectSimilar("kind"), !obj],
            [t("Podobne: ta sama warstwa"), "", () => selectSimilar("layer"), !obj],
          ] as it}
            {#if it}
              <button class="flat mitem" disabled={it[3]} onclick={() => { selMenu = false; it[2](); }}>
                <span class="mcheck"></span><span class="grow">{it[0]}</span><span class="dim small">{it[1]}</span></button>
            {:else}<div class="msep"></div>{/if}
          {/each}
        </Popup>
        <SetupChips {out} {fits} machine={settings.ui?.machine ?? "brother"} {applyPreset} bind:preset bind:hoopIdx />
        <div class="grow"></div>
        <SnapMenu bind:cfg={snapCfg} />
        <div class="grow"></div>
        <div class="seg">
          <button class:on={showDensity} onclick={() => (showDensity = !showDensity)} disabled={!out?.stitches}
            title={t("Za gęste miejsca: pomarańczowe — dużo nici, czerwone — za dużo (zrywanie nici, sztywny haft) · Shift+G")}><Icon name="density" size={14} />
            {#if density && showDensity}{density.bad + density.warn ? `${density.bad} / ${density.warn}` : "OK"}{/if}</button>
          <button class:on={split} onclick={() => (split = !split)} disabled={!source?.image || params.image_ref} title={t("Oryginał obok haftu")}><Icon name="split" size={14} /></button>
        </div>
        <input type="color" class="color" bind:value={fabric} title={t("Materiał")} />
        <div class="seg vmodes">
          {#each [["stitches", "v_stitch", t("Haft")], ["real", "v_real", t("Realistyczny")], ["colors", "v_solid", t("Kolory")], ...(source?.image && !source.blank ? [["original", "v_image", t("Oryginał")]] : [])] as [v, ic, l]}
            <button class:on={view === v} onclick={() => (view = v)} title="{l} · Ctrl+Tab"><Icon name={ic} size={16} /></button>
          {/each}
        </div>
        <div class="seg">
          <button class:on={wire} onclick={() => (wire = !wire)} title={t("Obrysy i punkty wszystkich obiektów (pomaga przy przyciąganiu)")}><Icon name="wire" size={16} /></button>
        </div>
      </div>
      <!-- Ustawienia narzędzia (jak Tool Settings w Blenderze) -->
      <ToolOptions {tool} {drawT} {usable} {activeL} {source} {editObj} {editMode} {obj} {ed} {selImage}
        {doEdit} {doSelect} {cutBackground} {E} {pointMenu} {toggleEditMode} {bake}
        editAfter={settings.ui?.editAfterDraw !== false} setEditAfter={(v) => ((settings.ui.editAfterDraw = v), saveSettings())}
        bind:selMode bind:wandTol bind:drawThread bind:drawWidth bind:fillShape bind:shapeOpts bind:txt bind:brushMode bind:brushR bind:params />
      <div class="split">
        {#if split && source?.image}
          <Viewport bind:this={vpOrig} out={null} view="original" {hoop} {fabric} sourceImage={source.image} {oneToOne} onsample={sample}
            nav={settings.ui ?? {}} onhover={() => (hoverOrig = true)} onhint={(h) => (hintOrig = h)} toolbarW={showToolbar ? 52 : 0}
            {tool} {selImage} onwand={(fx, fy, m) => doSelect("wand", [[fx, fy]], m)} onlasso={(pts, m) => doSelect("lasso", pts, m)}
            brush={brushR / 100} onbrush={(pts) => doEdit("brush", pts)} />
          <div class="splitbar"></div>
        {/if}
        <Viewport bind:this={vp} {out} baste={basteMm} view={split && view === "original" ? "stitches" : view} {hoop} {fabric}
          sourceImage={source?.image} refs={refViews} {selected} {oneToOne} onpick={pick} onsample={sample} {drawWidth} ondraw={addObject}
          shape={fillShape} {shapeOpts} snap={snapCfg} {selExtra} ontext={addText} {density} blank={!!source?.blank} onmove={moveObject} onmoveimage={moveImage} {refSel} onrefscale={refScale} ongroup={groupApply} onboxselect={boxSelect}
          {editObj} {editMode} onvector={setVector} onedit={(st) => (ed = st)} oncontext={rmbMenu}
          nav={settings.ui ?? {}} onhover={() => (hoverOrig = false)} onhint={(h) => (hintMain = h)} toolbarW={showToolbar && !(split && source?.image) ? 52 : 0}
          {tool} {selImage} onwand={(fx, fy, m) => doSelect("wand", [[fx, fy]], m)} onlasso={(pts, m) => doSelect("lasso", pts, m)}
            brush={brushR / 100} onbrush={(pts) => doEdit("brush", pts)} sim={view === "original" && !split ? null : simPos} {wire} pull={params.pull_comp} />
        <SimBar bind:this={simBar} {out} bind:pos={simPos} />
        {#if showToolbar}<Tools {tool} {source} {noRaster} {setTool} />{/if}
        <div class="navgz" style:right="{sidebar ? sidebarW + 34 : 30}px" role="presentation" onpointerdown={(e) => e.stopPropagation()}>
          <button class="gz" onclick={() => vp?.zoomBy(1.25)} title={t("Przybliż")}><Icon name="zoom" size={16} /></button>
          <button class="gz" onclick={() => vp?.fit()} title={t("Dopasuj widok")}><Icon name="fit" size={16} /></button>
          <button class="gz txt" onclick={() => vp?.actual()} title={t("Skala 1:1")}>1:1</button>
        </div>
        <Sidebar bind:open={sidebar} bind:tab={sidebarTab} bind:width={sidebarW} {obj} {selected} {selExtra} {boolApply} {hoop} {out} bind:split bind:showDensity bind:fabric
          canSplit={!!source?.image} {moveObject} {setVector} {refsSelected} {setRefs} {traceRef} full={!settings.ui?.liveLight} preview={(v) => vp?.preview(v)} fit={() => vp?.fit()} actual={() => vp?.actual()} />
      </div>
    </section>

    <div class="gutter col" onpointerdown={resizeRight} role="separator"></div>

    <!-- Prawa kolumna -->
    <aside class="right" style="width:{rightW}px">
      <Outliner {out} {layers} {activeL} {source} height={outlinerH} {layerOp} {toggleVisible} {moveObj} {selExtra} {addSel} {selectSet} {toggleLock}
        {refSel} {setRefs} {refLayer} {tracing}
        setOpacity={(v) => (selected != null ? edit({ opacity: v }) : refSel.length ? setRefs(refSel.map((id) => ({ id, opacity: v }))) : layerOp("opacity", activeLayer, null, v))} {setLayer} pickRef={(id, add) => {
          keepExtra = true;
          if (add) refSel = refSel.includes(id) ? refSel.filter((i) => i !== id) : [...refSel, id];
          else (selected = null), (refSel = [id]), (sidebarTab = "item");
        }}
        bind:selected bind:activeLayer bind:tab />

      <div class="gutter row" onpointerdown={resizeOutliner} role="separator"></div>

      <PropsPanel extra={selExtra.length} {source} {out} {obj} {hoop} {heightMm} {fits} {usable} {editMode} {price} {currency} {curSym} {money}
        {fitHoop} {setTool} {applyPreset} {edit} {setText} {toggleEditMode} {saveSettings}
        selectObj={(i) => { selected = i; tab = "obiekt"; }}
        xfStitches={(m) => selected != null && enqueue(`xfs:${performance.now()}`, () => invoke<Output>("transform_stitches", { params: snap(), index: selected, m }))}
        {refsSelected} {setRefs} {addRef} {tracing} {traceRef} {endTrace} {stitchesToShapes} {optimizeOrder} {fixDesign} selectObjs={(idx) => idx.length && selectSet(idx.at(-1)!, idx.slice(0, -1))}
        bind:tab bind:hoopIdx bind:preset bind:baste basteFits={!out?.stitches || basteRoom >= 2} bind:params bind:settings />
    </aside>
  </main>

  <Palette {settings} {allThreads} {usable} {out} {paletteCur} {setPalette} {pickColor} />

  <footer class="status">
    <span class="stmsg">{status}</span>
    {#if hint}<span class="dim sthint">{hint}</span>{/if}
    <div class="grow"></div>
    {#if out?.stitches}
      <span class="dim">{t("{0} ściegów · {1} nici · ~{2} min · {3}", out.stitches.toLocaleString(locale), out.colors, out.minutes.toFixed(0), money(price))}</span>
    {/if}
  </footer>
</div>

{#if showThreads}
  <ThreadsModal {catalogs} {closeThreads} bind:owned bind:catalog
    onimport={async () => {
      try {
        const ti = await invoke<ThreadsInfo | null>("import_palette");
        if (ti) (catalogs = ti.catalogs), (catalog = ti.catalog), (status = t("Dodano paletę: {0}", ti.catalog));
      } catch (e) {
        status = String(e);
      }
    }} />
{/if}

{#if showPrefs}
  <PrefsModal {saveSettings} openThreads={() => (showThreads = true)} bind:settings bind:hoopIdx bind:capture bind:showPrefs bind:status />
{/if}




{#if recovered.length}
  <Modal title={t("Odzyskiwanie projektu")} onclose={() => (recovered = [])} width={460}>
    <div>{t("Program nie zamknął się poprawnie. Zostały kopie niezapisanych projektów:")}</div>
    {#each recovered as r (r.path)}
      <div class="row-inline" style="margin-top:8px">
        <span style="flex:1">{r.name || t("Projekt bez nazwy")} <span class="dim">· {r.minutes < 90 ? t("{0} min temu", r.minutes) : t("{0} godz. temu", Math.round(r.minutes / 60))}</span></span>
        <button class="primary" onclick={() => answerRecovery(r, true)}>{t("Odzyskaj")}</button>
        <button class="flat" onclick={() => answerRecovery(r, false)}>{t("Usuń kopię")}</button>
      </div>
    {/each}
  </Modal>
{/if}

{#if askSave}
  <Modal title={t("Niezapisane zmiany")} onclose={() => answerSave("cancel")} width={420}>
    <div>{t("Projekt ma niezapisane zmiany. Zapisać przed zamknięciem?")}</div>
    <div class="row-inline" style="justify-content:flex-end">
      <button class="primary" onclick={() => answerSave("save")}>{t("Zapisz")}</button>
      <button onclick={() => answerSave("discard")}>{t("Nie zapisuj")}</button>
      <button class="flat" onclick={() => answerSave("cancel")}>{t("Anuluj")}</button>
    </div>
  </Modal>
{/if}

{#if ctxMenu}
  <ContextMenu {...ctxMenu} onclose={() => (ctxMenu = null)} />
{/if}

{#if update}
  <UpdateModal bind:update />
{:else if showSupport}
  <SupportModal {saveSettings} bind:settings bind:showSupport />
{/if}
{#if showSetup}<SetupModal {saveSettings} openThreads={() => (showThreads = true)} bind:settings bind:hoopIdx bind:showSetup />{/if}
{#if showFeedback}<FeedbackModal machine={MACHINES.find((m) => m.id === settings.ui?.machine)?.name ?? "?"} bind:showFeedback />{/if}

{#if showCalib}
  <CalibModal {oneToOne} {saveSettings} bind:settings bind:showCalib />
{/if}

