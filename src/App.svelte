<script>
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Icon from "./lib/Icon.svelte";
  import NumField from "./lib/NumField.svelte";
  import Panel from "./lib/Panel.svelte";
  import Dropdown from "./lib/Dropdown.svelte";
  import Check from "./lib/Check.svelte";
  import Viewport from "./lib/Viewport.svelte";
  import ThreadPicker from "./lib/ThreadPicker.svelte";
  import Modal from "./lib/Modal.svelte";

  const HOOPS = [
    { name: "EF74 · 100 × 100 mm", w: 100, h: 100 },
    { name: "EF75 · 130 × 180 mm", w: 130, h: 180 },
    { name: "EF81 · 160 × 260 mm", w: 160, h: 260 },
  ];
  const PRESETS = [
    { name: "Koszulka (dzianina)", spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3 },
    { name: "Bluza / polo", spacing: 0.42, stitch_len: 3.5, pull_comp: 0.25 },
    { name: "Tkanina (płótno, jeans)", spacing: 0.4, stitch_len: 4.0, pull_comp: 0.2 },
  ];
  const KIND_LABELS = {
    auto: "Auto — satyna dla napisów i linii",
    tatami: "Tatami (pełne wypełnienie)",
    contour: "Konturowe (wzdłuż brzegu)",
    gradient: "Gradient (cieniowanie)",
    fur: "Sierść (postrzępione)",
    cross: "Kratka (lekkie tło)",
    satin: "Satyna",
    running: "Ścieg prosty",
  };
  const CARD_MM = [85.6, 53.98];

  // Akcje ze skrótami. Domyślne klawisze jak w Blenderze (edytor obrazów / Object Mode).
  const ACTIONS = [
    { id: "open", label: "Otwórz plik", keys: ["Ctrl+O"] },
    { id: "save", label: "Zapisz projekt", keys: ["Ctrl+S"] },
    { id: "save_as", label: "Zapisz projekt jako…", keys: ["Ctrl+Shift+S"] },
    { id: "export_pes", label: "Eksport PES", keys: ["F5"] },
    { id: "undo", label: "Cofnij", keys: ["Ctrl+Z"] },
    { id: "redo", label: "Ponów", keys: ["Ctrl+Shift+Z"] },
    { id: "prefs", label: "Ustawienia", keys: ["Ctrl+Comma"] },
    { id: "fit", label: "Dopasuj widok", keys: ["Home"] },
    { id: "selected", label: "Pokaż zaznaczony obiekt", keys: ["NumpadDecimal"] },
    { id: "zoom_in", label: "Przybliż", keys: ["NumpadAdd"] },
    { id: "zoom_out", label: "Oddal", keys: ["NumpadSubtract"] },
    { id: "ratio1", label: "Skala 1:1", keys: ["Numpad1"] },
    { id: "ratio2", label: "Skala 2:1", keys: ["Numpad2"] },
    { id: "ratio4", label: "Skala 4:1", keys: ["Numpad4"] },
    { id: "ratio8", label: "Skala 8:1", keys: ["Numpad8"] },
    { id: "view_cycle", label: "Następny widok (Haft / Kolory / Oryginał)", keys: ["Tab"] },
    { id: "split", label: "Oryginał obok haftu", keys: ["Ctrl+Space"] },
    { id: "tool_cycle", label: "Następne narzędzie (wybór / różdżka / lasso)", keys: ["W"] },
    { id: "tool_pick", label: "Narzędzie: wybór obiektu", keys: [] },
    { id: "tool_wand", label: "Narzędzie: różdżka", keys: [] },
    { id: "tool_lasso", label: "Narzędzie: lasso", keys: [] },
    { id: "tool_pipette", label: "Narzędzie: pipeta tła", keys: ["E"] },
    { id: "tool_eraser", label: "Narzędzie: gumka (oryginał)", keys: ["Shift+E"] },
    { id: "tool_running", label: "Rysuj: ścieg prosty", keys: ["Shift+1"] },
    { id: "tool_satin", label: "Rysuj: satyna", keys: ["Shift+2"] },
    { id: "tool_fill", label: "Rysuj: wypełnienie", keys: ["Shift+3"] },
    { id: "sel_all", label: "Wyczyść zaznaczenie (cały obraz)", keys: ["A", "Alt+A"] },
    { id: "sel_invert", label: "Odwróć zaznaczenie", keys: ["Ctrl+I"] },
    { id: "grab", label: "Przesuń obiekt (warstwy haftu)", keys: ["G"] },
    { id: "duplicate", label: "Duplikuj obiekt (warstwy haftu)", keys: ["Shift+D"] },
    { id: "hide", label: "Ukryj obiekt", keys: ["H"] },
    { id: "hide_others", label: "Ukryj pozostałe obiekty", keys: ["Shift+H"] },
    { id: "unhide", label: "Pokaż wszystkie obiekty", keys: ["Alt+H"] },
    { id: "delete", label: "Usuń obiekt / wymaż zaznaczony obszar oryginału", keys: ["X", "Delete"] },
  ];
  // Nawigacja jak w Twoim Blenderze: zoom do środka widoku, kółko nieodwrócone.
  const UI_DEFAULTS = { zoomToMouse: false, invertWheel: false, lmbPan: true };
  const KEY_NAMES = { Comma: ",", Period: ".", NumpadDecimal: "Num .", NumpadAdd: "Num +", NumpadSubtract: "Num −",
    Delete: "Del", Escape: "Esc", Space: "Spacja", ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓" };
  const MOD_CODES = ["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight"];
  const combo = (e) => MOD_CODES.includes(e.code) ? null
    : [e.ctrlKey && "Ctrl", e.shiftKey && "Shift", e.altKey && "Alt", e.code.replace(/^Key|^Digit/, "")].filter(Boolean).join("+");
  const pretty = (c) => c.split("+").map((p) => KEY_NAMES[p] ?? p.replace(/^Numpad(\d)$/, "Num $1")).join(" + ");
  const DEFAULT_PX_MM = 96 / 25.4;

  let params = $state({
    width_mm: 90, colors: 5, remove_bg: false, bg_rgb: [255, 255, 255], bg_tol: 12, detail_mm: 1.5,
    spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, underlay: true,
  });
  let hoopIdx = $state(2);
  let preset = $state(0);
  let fabric = $state("#ffffff");
  let source = $state(null); // { name, is_svg, image, bg_rgb, project }
  let projectFile = $state(null); // nazwa otwartego/zapisanego pliku .sfg
  let out = $state(null);
  let aspect = $state(1);
  let selected = $state(null);
  let view = $state("stitches");
  let tool = $state("pick"); // "pick" | "pipette" | "wand" | "lasso" | "eraser" | "running" | "satin" | "fill"
  let drawThread = $state(null); // kod nici do rysowania (null = pierwsza dostępna)
  let drawWidth = $state(3); // szerokość satyny, mm
  let selImage = $state(null); // nakładka zaznaczenia
  let wandTol = $state(15);
  let brushR = $state(3); // promień gumki w % szerokości obrazu
  let brushMode = $state("erase"); // "erase" | "restore"
  let selMode = $state("replace"); // tryb z paska narzędzia; Shift/Alt go nadpisują
  let split = $state(false); // oryginał obok haftu
  let tab = $state("wzor");
  let busy = $state(false);
  let status = $state("Gotowy.");
  let allThreads = $state([]);
  let owned = $state([]);
  let settings = $state({ rate_per_1000: 2, base_price: 15, css_px_per_mm: null, undo_steps: 256, ui: null });
  let showPrefs = $state(false);
  let capture = $state(null); // id akcji czekającej na nowy skrót
  let hoverOrig = false; // kursor nad oryginałem w trybie „Obok”
  let vpOrig;
  let nextStatus = null;
  let showThreads = $state(false);
  let showCalib = $state(false);
  let threadQuery = $state("");
  let rightW = $state(340);
  let outlinerH = $state(260);
  let vp;

  const hoop = $derived(HOOPS[hoopIdx]);
  const heightMm = $derived(params.width_mm * aspect);
  const fits = $derived(params.width_mm <= hoop.w && heightMm <= hoop.h);
  const usable = $derived(owned.length ? allThreads.filter((t) => owned.includes(t.code)) : allThreads);
  const price = $derived(out ? settings.base_price + (out.stitches / 1000) * settings.rate_per_1000 : 0);
  const oneToOne = $derived(settings.css_px_per_mm ?? DEFAULT_PX_MM);
  const obj = $derived(selected != null ? out?.objects?.[selected] : null);
  const snap = () => $state.snapshot(params);
  const keyIndex = $derived(Object.fromEntries(Object.entries(settings.ui?.keymap ?? {}).flatMap(([id, ks]) => ks.map((k) => [k, id]))));

  // ---- kolejka wywołań backendu: po kolei, kolejne zmiany tego samego rodzaju się scalają ----
  let queue = [];
  let running = false;
  function enqueue(key, fn) {
    const q = queue.find((q) => q.key === key);
    if (q) q.fn = fn;
    else queue.push({ key, fn });
    pump();
  }
  async function pump() {
    if (running) return;
    running = busy = true;
    while (queue.length) {
      const { fn } = queue.shift();
      try {
        const r = await fn();
        if (r) {
          out = r;
          aspect = r.aspect;
          if (selected != null && selected >= r.objects.length) selected = null;
          status = nextStatus ?? (r.stitches ? `Gotowe · ${r.objects.length} obiektów` : "Brak ściegów — zmniejsz tolerancję tła?");
          nextStatus = null;
        }
      } catch (e) {
        status = "Błąd: " + e;
      }
    }
    running = busy = false;
  }

  // Każda zmiana ustawień → przeliczenie (po 150 ms spokoju).
  let timer;
  let synced = ""; // ustawienia ostatnio wysłane do backendu
  $effect(() => {
    const j = JSON.stringify(params);
    if (!source || j === synced) return;
    clearTimeout(timer);
    timer = setTimeout(requestUpdate, 150);
  });

  function requestUpdate() {
    synced = JSON.stringify(params);
    enqueue("update", () => invoke("update", { params: snap() }));
  }

  // ---- plik ----
  async function open(path = null) {
    try {
      const info = await invoke("open_file", { path });
      if (!info) return;
      source = info;
      selImage = null;
      tool = "pick";
      activeLayer = 0;
      out = null;
      selected = null;
      view = "stitches";
      const pr = info.project;
      projectFile = pr?.file ?? null;
      if (pr) {
        Object.assign(params, pr.params);
        const u = pr.ui ?? {};
        if (u.hoopIdx != null) hoopIdx = u.hoopIdx;
        if (u.preset != null) preset = u.preset;
        if (u.fabric) fabric = u.fabric;
        if (u.wandTol != null) wandTol = u.wandTol;
        selImage = pr.overlay;
        status = `Otwarto projekt ${pr.file}`;
      } else {
        params.bg_rgb = info.bg_rgb;
        params.remove_bg = false;
        status = `Wczytano ${info.name}`;
        await fitHoop();
      }
      vp?.fit();
      vpOrig?.fit();
      requestUpdate();
    } catch (e) {
      status = "Nie udało się otworzyć: " + e;
    }
  }

  async function fitHoop() {
    if (!source) return;
    aspect = await invoke("get_aspect", { params: snap() });
    params.width_mm = Math.floor(Math.min(hoop.w - 4, (hoop.h - 4) / aspect));
  }

  // Projekt .sfg — w kolejce, żeby zapisać stan po wszystkich oczekujących zmianach.
  function saveProject(saveAs) {
    if (!source) return;
    const ui = { hoopIdx, preset, fabric, wandTol };
    enqueue(`project:${Math.random()}`, async () => {
      try {
        const name = await invoke("save_project", { params: snap(), ui, saveAs });
        if (name) {
          projectFile = name;
          status = `Zapisano projekt ${name}`;
        }
      } catch (e) {
        status = "Błąd zapisu projektu: " + e;
      }
      return null;
    });
  }

  async function save(kind) {
    try {
      const rgb = [1, 3, 5].map((i) => parseInt(fabric.slice(i, i + 2), 16));
      const path = await invoke("save", { kind, fabric: rgb });
      if (path) status = `Zapisano ${path}`;
    } catch (e) {
      status = "Błąd zapisu: " + e;
    }
  }

  // ---- obiekty ----
  function edit(patch) {
    const i = selected;
    if (i == null) return;
    const o = out.objects[i];
    if ("visible" in patch) o.visible = patch.visible;
    if ("angle" in patch) o.angle = patch.angle;
    if ("width" in patch) o.width = patch.width;
    if ("kind" in patch) o.kind = patch.kind;
    enqueue(`edit:${i}:${Object.keys(patch)}`, () => invoke("edit_object", { params: snap(), index: i, patch }));
  }

  function toggleVisible(i) {
    const v = !out.objects[i].visible;
    out.objects[i].visible = v;
    enqueue(`vis:${i}`, () => invoke("edit_object", { params: snap(), index: i, patch: { visible: v } }));
  }

  function moveObj(dir, i = selected) {
    if (i == null || !out?.objects) return;
    enqueue(`move:${Math.random()}`, () => invoke("move_object", { params: snap(), index: i, dir }));
    selected = dir === 0 ? null : Math.max(0, Math.min(out.objects.length - 1, i + dir));
  }

  // ---- warstwy ----
  let activeLayer = $state(0); // id aktywnej warstwy (tam trafią nowe obiekty)
  let collapsed = $state({}); // id warstwy → zwinięta
  let renaming = $state(null); // id warstwy w trakcie zmiany nazwy
  const layers = $derived(out?.layers ?? []);
  const activeL = $derived(layers.find((l) => l.id === activeLayer));

  function layerOp(op, id = activeLayer, name = null) {
    if (!source) return;
    enqueue(`layer:${Math.random()}`, async () => {
      const r = await invoke("layer_op", { params: snap(), op, id, name });
      if (op === "add") activeLayer = Math.max(...r.layers.map((l) => l.id));
      if (op === "remove") activeLayer = r.layers.find((l) => l.raster)?.id ?? 0;
      return r;
    });
  }

  // Przyciski z boku listy: działają na zaznaczony obiekt, a bez niego na aktywną warstwę.
  function outRemove() {
    if (selected != null) moveObj(0);
    else if (activeL && !activeL.raster) layerOp("remove");
  }
  function outMove(dir) {
    if (selected != null) moveObj(dir);
    else layerOp(dir < 0 ? "up" : "down");
  }

  // Przeciąganie wierszy w Obiektach (pointer events — HTML5 drag&drop koliduje z upuszczaniem plików w Tauri).
  const ROW_H = 24;
  let rowDrag = $state(null); // { from, to, y0, moved }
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
    const l = out.objects[rowDrag.from].layer;
    const first = out.objects.findIndex((o) => o.layer === l);
    const last = out.objects.findLastIndex((o) => o.layer === l);
    rowDrag.to = Math.max(first, Math.min(last, rowDrag.from + Math.round(dy / ROW_H)));
  }
  function rowUp(i) {
    const d = rowDrag;
    rowDrag = null;
    if (!d) return;
    if (!d.moved) {
      selected = i;
      activeLayer = out.objects[i].layer;
      tab = "obiekt";
    } else if (d.to !== d.from) {
      selected = d.from;
      moveObj(d.to - d.from, d.from);
    }
  }

  async function pick(x, y) {
    selected = await invoke("pick", { x, y });
    if (selected != null) tab = "obiekt";
  }

  async function sample(fx, fy) {
    if (fx < 0 || fy < 0 || fx > 1 || fy > 1) return;
    params.bg_rgb = await invoke("sample_color", { fx, fy });
    params.remove_bg = true;
    status = "Wybrano kolor tła";
  }

  // ---- zaznaczenie ----
  const DRAW = ["running", "satin", "fill"];
  function setTool(t) {
    if (t !== "pick" && (!source || (source.is_svg && t !== "pipette" && !DRAW.includes(t)))) return;
    vp?.cancel();
    tool = t;
    if (t === "pick" || DRAW.includes(t)) view = view === "original" ? "stitches" : view;
    else if (!split) view = "original";
  }

  // ---- przesuwanie (G) i duplikowanie (Shift+D) ----
  function startGrab(copy) {
    const o = obj;
    if (!o) return;
    if (o.layer === 0) return (status = "Obiekty Oryginału tworzą się z obrazu — przesuwać można obiekty z warstw haftu");
    if (view === "original" && !split) view = "stitches";
    vp?.grab(o.bbox, (dx, dy) => {
      const i = selected;
      enqueue(`grab:${Math.random()}`, async () => {
        const r = await invoke("transform_object", { params: snap(), index: i, dx, dy, copy });
        selected = r.index;
        return r.output;
      });
    });
    status = "Przesuwanie: ruch myszy · klik lub Enter zatwierdza · Esc / prawy anuluje";
  }

  // ---- rysowanie obiektów (mm) ----
  const drawT = $derived(usable.find((t) => t.code === drawThread) ?? usable[0]);
  function addObject(kind, pts) {
    enqueue(`add:${Math.random()}`, async () => {
      const r = await invoke("add_object", { params: snap(), layer: activeLayer, kind, pts, width: drawWidth, thread: drawT?.code ?? "" });
      activeLayer = r.layer;
      selected = r.index;
      nextStatus = "Dodano obiekt";
      return r.output;
    });
  }

  function doSelect(op, pts = [], mode = "replace") {
    if (!source || source.is_svg) return;
    if (mode === "replace") mode = selMode;
    enqueue(`sel:${Math.random()}`, async () => {
      const r = await invoke("select", { params: snap(), op, pts, tol: wandTol, mode });
      selImage = r.overlay;
      nextStatus = selImage ? "Zaznaczenie zmienione" : "Bez zaznaczenia — cały obraz";
      return r.output;
    });
  }

  // ---- edycja oryginału (wymazywanie pikseli) ----
  function doEdit(op, pts = [], mode = brushMode) {
    if (!source || source.is_svg) return;
    enqueue(`edit_img:${Math.random()}`, async () => {
      const r = await invoke("edit_image", { params: snap(), op, pts, radius: brushR / 100, mode });
      source.image = r.image;
      selImage = r.overlay;
      nextStatus = "Obraz zmieniony";
      return r.output;
    });
  }

  function cutBackground() {
    doEdit("erase_color");
    params.remove_bg = false; // tło już wymazane na stałe
  }

  // ---- cofanie ----
  function doUndo(dir) {
    if (!source) return;
    enqueue(`undo:${Math.random()}`, async () => {
      const r = await invoke("undo", { dir });
      if (!r) {
        status = dir < 0 ? "Nie ma czego cofnąć" : "Nie ma czego ponowić";
        return null;
      }
      Object.assign(params, r.params);
      synced = JSON.stringify(params);
      selImage = r.overlay;
      if (r.image) source.image = r.image;
      nextStatus = `${dir < 0 ? "Cofnięto" : "Ponowiono"}: ${r.label}`;
      return r.output;
    });
  }

  function setVisibility(fn) {
    if (!out?.objects?.length) return;
    const vis = out.objects.map(fn);
    out.objects.forEach((o, i) => (o.visible = vis[i]));
    enqueue(`vis:${Math.random()}`, () => invoke("set_visibility", { params: snap(), visible: vis }));
  }

  // ---- skróty ----
  const target = () => (split && hoverOrig && vpOrig ? vpOrig : vp);
  const VIEWS = ["stitches", "colors", "original"];
  const TOOLS = ["pick", "wand", "lasso", "eraser"];

  function run(id) {
    const sel = selected;
    switch (id) {
      case "open": return open();
      case "save": return saveProject(false);
      case "save_as": return saveProject(true);
      case "export_pes": return out?.stitches && save("pes");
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
      case "tool_cycle": {
        const i = TOOLS.indexOf(tool);
        return setTool(source?.is_svg ? "pick" : TOOLS[(i + 1) % TOOLS.length]);
      }
      case "tool_pick": return setTool("pick");
      case "tool_wand": return setTool("wand");
      case "tool_lasso": return setTool("lasso");
      case "tool_pipette": return setTool("pipette");
      case "tool_eraser": return setTool("eraser");
      case "tool_running": return setTool("running");
      case "tool_satin": return setTool("satin");
      case "tool_fill": return setTool("fill");
      case "sel_all": return selImage && doSelect("clear");
      case "sel_invert": return doSelect("invert");
      case "grab": return startGrab(false);
      case "duplicate": return startGrab(true);
      case "hide": return sel != null && setVisibility((o, i) => (i === sel ? false : o.visible));
      case "hide_others": return sel != null && setVisibility((o, i) => i === sel);
      case "unhide": return setVisibility(() => true);
      case "delete":
        if (selImage && (view === "original" || split)) return doEdit("erase_sel");
        return sel != null && moveObj(0);
    }
  }

  function bindKey(id, c) {
    const km = settings.ui.keymap;
    const other = Object.keys(km).find((k) => k !== id && km[k].includes(c));
    if (other) {
      km[other] = km[other].filter((k) => k !== c);
      status = `Skrót ${pretty(c)} zabrany z: ${ACTIONS.find((a) => a.id === other).label}`;
    }
    if (!km[id].includes(c)) km[id] = [...km[id], c];
    saveSettings();
  }

  function unbindKey(id, j) {
    settings.ui.keymap[id] = settings.ui.keymap[id].filter((_, i) => i !== j);
    saveSettings();
  }

  function resetKeys() {
    settings.ui.keymap = Object.fromEntries(ACTIONS.map((a) => [a.id, [...a.keys]]));
    saveSettings();
  }

  // ---- nici i ustawienia ----
  function toggleOwned(code) {
    owned = owned.includes(code) ? owned.filter((c) => c !== code) : [...owned, code];
  }

  async function closeThreads() {
    showThreads = false;
    await invoke("set_owned", { codes: $state.snapshot(owned) });
    if (source) requestUpdate();
  }

  let settingsTimer;
  function saveSettings() {
    clearTimeout(settingsTimer);
    settingsTimer = setTimeout(() => invoke("set_settings", { settings: $state.snapshot(settings) }), 400);
  }

  function applyPreset(i) {
    const p = PRESETS[i];
    Object.assign(params, { spacing: p.spacing, stitch_len: p.stitch_len, pull_comp: p.pull_comp, underlay: true });
  }

  // ---- start ----
  $effect(() => {
    (async () => {
      const t = await invoke("get_threads");
      allThreads = t.all;
      owned = t.owned;
      const s = await invoke("get_settings");
      s.ui = { ...UI_DEFAULTS, ...(s.ui ?? {}) };
      s.ui.keymap = Object.fromEntries(ACTIONS.map((a) => [a.id, s.ui.keymap?.[a.id] ?? [...a.keys]]));
      settings = s;
      const f = await invoke("startup_file");
      if (f) open(f);
    })();
    const un = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "drop" && e.payload.paths?.length) open(e.payload.paths[0]);
    });
    return () => un.then((f) => f());
  });

  function keys(e) {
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
    if (vp?.grabbing_() && (e.code === "Enter" || e.code === "NumpadEnter")) {
      e.preventDefault();
      return vp.grabConfirm();
    }
    if (vp?.drawing() && (e.code === "Enter" || e.code === "NumpadEnter" || e.code === "Backspace")) {
      e.preventDefault();
      return e.code === "Backspace" ? vp.popPoint() : vp.finishDraw();
    }
    const c = combo(e);
    const id = c && keyIndex[c];
    if (!id) return;
    if ((showThreads || showCalib || showPrefs) && id !== "prefs") return;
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
  const tabs = [
    { id: "wzor", icon: "hoop", title: "Rozmiar i tamborek" },
    { id: "obraz", icon: "palette", title: "Kolory i tło" },
    { id: "material", icon: "shirt", title: "Materiał i ściegi" },
    { id: "obiekt", icon: "object", title: "Obiekt" },
    { id: "wynik", icon: "chart", title: "Wynik i cena" },
  ];
</script>

<svelte:window onkeydown={keys} />

<div class="app">
  <!-- Górny pasek -->
  <header class="topbar">
    <div class="brand"><Icon name="hoop" size={16} /> Stitchforge</div>
    <button class="flat" onclick={() => open()} title="Ctrl+O"><Icon name="folder" /> Otwórz</button>
    <button class="flat" onclick={() => saveProject(false)} disabled={!source} title="Zapisz projekt .sfg (Ctrl+S) · Zapisz jako: Ctrl+Shift+S"><Icon name="save" /> Zapisz</button>
    <button class="primary" onclick={() => save("pes")} disabled={!out?.stitches} title="Eksport do maszyny (F5)"><Icon name="file" /> Eksport PES</button>
    <button class="flat" onclick={() => save("png")} disabled={!out?.stitches}><Icon name="image" /> Podgląd PNG</button>
    <button class="flat" onclick={() => save("card")} disabled={!out?.stitches}><Icon name="file" /> Karta haftu</button>
    <button class="flat" onclick={() => save("cutout")} disabled={!source || source.is_svg} title="Oryginał po edycji, z przezroczystym tłem"><Icon name="image" /> PNG bez tła</button>
    <div class="sep"></div>
    <button class="flat" onclick={() => (showThreads = true)}><Icon name="spool" /> Moje nici</button>
    <button class="flat" onclick={() => (showCalib = true)}><Icon name="ruler" /> Kalibracja ekranu</button>
    <button class="flat" onclick={() => (showPrefs = true)} title="Ctrl+,"><Icon name="sliders" /> Ustawienia</button>
    <div class="sep"></div>
    <button class="flat" onclick={() => doUndo(-1)} disabled={!source} title="Cofnij (Ctrl+Z)"><Icon name="undo" /></button>
    <button class="flat" onclick={() => doUndo(1)} disabled={!source} title="Ponów (Ctrl+Shift+Z)"><Icon name="redo" /></button>
    <div class="grow"></div>
    {#if busy}<div class="spinner"></div>{/if}
    <span class="dim">{projectFile ?? source?.name ?? ""}</span>
  </header>

  <main>
    <!-- Narzędzia -->
    <nav class="area tools">
      <button class="tool" class:on={tool === "pick"} onclick={() => setTool("pick")} title="Zaznacz obiekt"><Icon name="cursor" size={17} /></button>
      <button class="tool" class:on={tool === "pipette"} onclick={() => setTool("pipette")} title="Pipeta tła" disabled={source?.is_svg}><Icon name="pipette" size={17} /></button>
      <button class="tool" class:on={tool === "wand"} onclick={() => setTool("wand")} title="Różdżka — zaznacz obszar do wyszycia" disabled={!source || source.is_svg}><Icon name="wand" size={17} /></button>
      <button class="tool" class:on={tool === "lasso"} onclick={() => setTool("lasso")} title="Lasso — obrysuj obszar do wyszycia" disabled={!source || source.is_svg}><Icon name="lasso" size={17} /></button>
      <div class="tsep"></div>
      <button class="tool" class:on={tool === "running"} onclick={() => setTool("running")} title="Ścieg prosty — klikaj punkty (Shift+1)" disabled={!source}><Icon name="running" size={17} /></button>
      <button class="tool" class:on={tool === "satin"} onclick={() => setTool("satin")} title="Satyna — klikaj punkty osi (Shift+2)" disabled={!source}><Icon name="satin" size={17} /></button>
      <button class="tool" class:on={tool === "fill"} onclick={() => setTool("fill")} title="Wypełnienie — klikaj wierzchołki (Shift+3)" disabled={!source}><Icon name="fill" size={17} /></button>
      <div class="tsep"></div>
      <button class="tool" class:on={tool === "eraser"} onclick={() => setTool("eraser")} title="Gumka — wymaż piksele oryginału (Shift+E)" disabled={!source || source.is_svg}><Icon name="eraser" size={17} /></button>
      <div class="tsep"></div>
      <button class="tool" onclick={() => vp?.fit()} title="Dopasuj (Home)"><Icon name="fit" size={17} /></button>
      <button class="tool txt" onclick={() => vp?.actual()} title="Rzeczywisty rozmiar">1:1</button>
    </nav>

    <!-- Viewport -->
    <section class="area center">
      <div class="ahead">
        <div class="seg">
          <button class:on={view === "stitches"} onclick={() => (view = "stitches")}>Haft</button>
          <button class:on={view === "colors"} onclick={() => (view = "colors")}>Kolory</button>
          <button class:on={view === "original"} onclick={() => (view = "original")}>Oryginał</button>
        </div>
        <button class="flat" class:on={split} onclick={() => (split = !split)} disabled={!source?.image}
          title="Oryginał obok haftu">Obok</button>
        <div class="grow"></div>
        <span class="dim">Materiał</span>
        <input type="color" class="color" bind:value={fabric} />
        <button class="flat" onclick={() => vp?.fit()}><Icon name="fit" size={13} /> Dopasuj</button>
        <button class="flat" onclick={() => vp?.actual()}>1:1</button>
      </div>
      <!-- Ustawienia narzędzia (jak Tool Settings w Blenderze) -->
      <div class="ahead toolbar">
        <Icon name={tool === "pick" ? "cursor" : tool} size={14} />
        <span class="tname">{{ pick: "Wybór", pipette: "Pipeta tła", wand: "Różdżka", lasso: "Lasso", eraser: "Gumka", running: "Ścieg prosty", satin: "Satyna", fill: "Wypełnienie" }[tool]}</span>
        {#if tool === "wand" || tool === "lasso"}
          <div class="seg">
            {#each [["replace", "Nowe"], ["add", "Dodaj"], ["sub", "Odejmij"]] as [m, l]}
              <button class:on={selMode === m} onclick={() => (selMode = m)} title="Shift dodaje · Alt odejmuje">{l}</button>
            {/each}
          </div>
          {#if tool === "wand"}<div class="tnum"><NumField label="Tolerancja" bind:value={wandTol} min={1} max={60} /></div>{/if}
        {:else if DRAW.includes(tool)}
          {#if drawT}<div class="tthread"><ThreadPicker thread={drawT} threads={usable} onchange={(code) => (drawThread = code)} /></div>{/if}
          {#if tool === "satin"}<div class="tnum"><NumField label="Szerokość" bind:value={drawWidth} min={1.2} max={8} step={0.1} decimals={1} unit=" mm" /></div>{/if}
          <span class="dim">→ {activeL && !activeL.raster ? activeL.name : "nowa warstwa"}</span>
        {:else if tool === "eraser"}
          <div class="seg">
            <button class:on={brushMode === "erase"} onclick={() => (brushMode = "erase")}>Wymaż</button>
            <button class:on={brushMode === "restore"} onclick={() => (brushMode = "restore")}>Przywróć</button>
          </div>
          <div class="tnum"><NumField label="Rozmiar" bind:value={brushR} min={0.2} max={20} step={0.1} decimals={1} unit="%" /></div>
          <button class="flat" onclick={() => doEdit("reset")} title="Cofa całą edycję oryginału">Przywróć oryginał</button>
        {:else if tool === "pipette"}
          <Check bind:checked={params.remove_bg} label="Usuń tło" />
          <span class="swatch" style="background:rgb({params.bg_rgb})"></span>
          <div class="tnum"><NumField label="Tolerancja tła" bind:value={params.bg_tol} min={1} max={60} /></div>
          <button class="flat" onclick={cutBackground} disabled={!source || source.is_svg} title="Wymazuje ten kolor z oryginału — jak gumka, da się cofnąć">Wytnij tło na stałe</button>
        {:else}
          <span class="dim">Kliknij obiekt na hafcie</span>
        {/if}
        {#if source?.image && !source.is_svg}
          <div class="sep"></div>
          <button class="flat" onclick={() => doEdit("erase_sel")} disabled={!selImage} title="Wymaż zaznaczony obszar z oryginału (Delete)">Wymaż zaznaczone</button>
          <button class="flat" onclick={() => doEdit("restore_sel")} disabled={!selImage} title="Przywróć wymazane piksele w zaznaczeniu">Przywróć zaznaczone</button>
          <button class="flat" onclick={() => doSelect("invert")} title="Ctrl+I">Odwróć</button>
          <button class="flat" onclick={() => doSelect("clear")} disabled={!selImage} title="A · Alt+A"><Icon name="close" size={13} /> Wyczyść zaznaczenie</button>
        {/if}
      </div>
      <div class="split">
        {#if split && source?.image}
          <Viewport bind:this={vpOrig} out={null} view="original" {hoop} {fabric} sourceImage={source.image} {oneToOne} onsample={sample}
            nav={settings.ui ?? {}} onhover={() => (hoverOrig = true)}
            {tool} {selImage} onwand={(fx, fy, m) => doSelect("wand", [[fx, fy]], m)} onlasso={(pts, m) => doSelect("lasso", pts, m)}
            brush={brushR / 100} onbrush={(pts) => doEdit("brush", pts)} />
          <div class="splitbar"></div>
        {/if}
        <Viewport bind:this={vp} {out} view={split && view === "original" ? "stitches" : view} {hoop} {fabric}
          sourceImage={source?.image} {selected} {oneToOne} onpick={pick} onsample={sample} {drawWidth} ondraw={addObject}
          nav={settings.ui ?? {}} onhover={() => (hoverOrig = false)}
          {tool} {selImage} onwand={(fx, fy, m) => doSelect("wand", [[fx, fy]], m)} onlasso={(pts, m) => doSelect("lasso", pts, m)}
            brush={brushR / 100} onbrush={(pts) => doEdit("brush", pts)} />
      </div>
    </section>

    <div class="gutter col" onpointerdown={resizeRight} role="separator"></div>

    <!-- Prawa kolumna -->
    <aside class="right" style="width:{rightW}px">
      <section class="area outliner" style="height:{outlinerH}px">
        <div class="ahead"><Icon name="layers" size={13} /> Warstwy <span class="dim small">· kolejność szycia</span></div>
        <div class="olist">
          <div class="rows">
            {#each layers as L (L.id)}
              <div class="row lrow" class:sel={selected == null && activeLayer === L.id} class:active={activeLayer === L.id} class:hidden={!L.visible}
                onclick={() => { activeLayer = L.id; selected = null; }} ondblclick={() => !L.raster && (renaming = L.id)}
                role="button" tabindex="0" onkeydown={() => {}}>
                <button class="flat eye" onclick={(e) => { e.stopPropagation(); collapsed[L.id] = !collapsed[L.id]; }}>
                  <Icon name={collapsed[L.id] ? "chevron" : "caret"} size={12} />
                </button>
                <Icon name={L.raster ? "image" : "hoop"} size={13} />
                {#if renaming === L.id}
                  <!-- svelte-ignore a11y_autofocus -->
                  <input class="rename" value={L.name} autofocus onclick={(e) => e.stopPropagation()}
                    onkeydown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); if (e.key === "Escape") { renaming = null; } e.stopPropagation(); }}
                    onblur={(e) => { if (renaming === L.id && e.currentTarget.value !== L.name) layerOp("rename", L.id, e.currentTarget.value); renaming = null; }} />
                {:else}
                  <span class="oname">{L.name}</span>
                {/if}
                <span class="dim small">{out.objects.filter((o) => o.layer === L.id).length}</span>
                <button class="flat eye" onclick={(e) => { e.stopPropagation(); layerOp("visible", L.id); }} title="Pokaż / ukryj warstwę">
                  <Icon name={L.visible ? "eye" : "eyeoff"} size={14} />
                </button>
              </div>
              {#if !collapsed[L.id]}
              {#each out.objects as o, i}
              {#if o.layer === L.id}
              <div class="row child" class:sel={selected === i} class:hidden={!o.visible || !L.visible}
                class:dragging={rowDrag?.moved && rowDrag.from === i}
                class:drop-above={rowDrag?.moved && rowDrag.to === i && rowDrag.to < rowDrag.from}
                class:drop-below={rowDrag?.moved && rowDrag.to === i && rowDrag.to > rowDrag.from}
                onpointerdown={(e) => rowDown(e, i)} onpointermove={rowMove} onpointerup={() => rowUp(i)}
                role="button" tabindex="0" onkeydown={() => {}}>
                <span class="swatch" style="background:rgb({o.thread.rgb})"></span>
                <span class="oname">{o.name}</span>
                <span class="dim small">{o.stitches}</span>
                <button class="flat eye" onclick={() => toggleVisible(i)} title="Pokaż / ukryj (H)">
                  <Icon name={o.visible ? "eye" : "eyeoff"} size={14} />
                </button>
              </div>
              {/if}
              {/each}
              {#if L.raster && !out.objects.some((o) => o.layer === L.id)}<div class="dim child pad small">Brak obiektów</div>{/if}
              {#if !L.raster && !out.objects.some((o) => o.layer === L.id)}<div class="dim child pad small">Pusta — rysowanie wkrótce</div>{/if}
              {/if}
            {:else}
              <div class="dim pad">Otwórz obraz albo SVG</div>
            {/each}
          </div>
          <!-- Kolumna przycisków jak w listach Blendera -->
          <div class="ocol">
            <button class="flat" onclick={() => layerOp("add")} disabled={!source} title="Nowa warstwa haftu (pod aktywną)"><Icon name="plus" size={13} /></button>
            <button class="flat" onclick={outRemove} disabled={selected == null && (!activeL || activeL.raster)} title="Usuń zaznaczony obiekt albo aktywną warstwę (X)"><Icon name="minus" size={13} /></button>
            <div class="osep"></div>
            <button class="flat" onclick={() => outMove(-1)} disabled={!source} title="Wyżej — szyty wcześniej"><Icon name="up" size={13} /></button>
            <button class="flat" onclick={() => outMove(1)} disabled={!source} title="Niżej — szyty później"><Icon name="down" size={13} /></button>
          </div>
        </div>
      </section>

      <div class="gutter row" onpointerdown={resizeOutliner} role="separator"></div>

      <section class="area props">
        <div class="tabs">
          {#each tabs as t}
            <button class="tab" class:on={tab === t.id} title={t.title} onclick={() => (tab = t.id)}><Icon name={t.icon} size={16} /></button>
          {/each}
        </div>
        <div class="pcontent">
          {#if tab === "wzor"}
            <Panel title="Tamborek">
              <Dropdown bind:value={hoopIdx} options={HOOPS.map((h, i) => ({ value: i, label: h.name }))} />
            </Panel>
            <Panel title="Rozmiar wzoru">
              <NumField label="Szerokość" bind:value={params.width_mm} min={10} max={Math.max(hoop.w, hoop.h)} step={1} unit=" mm" />
              <div class="kv"><span class="dim">Wysokość</span><span>{heightMm.toFixed(0)} mm</span></div>
              <button onclick={fitHoop} disabled={!source}><Icon name="fit" size={13} /> Dopasuj do tamborka</button>
              {#if source && !fits}<div class="warn">Wzór nie mieści się w tamborku</div>{/if}
            </Panel>
          {:else if tab === "obraz"}
            {#if source?.is_svg}
              <Panel title="SVG">
                <div class="dim">Kolory i kształty pochodzą z pliku. Zakryte części są wycinane, obrysy szyte satyną albo ściegiem prostym.</div>
              </Panel>
            {:else}
              <Panel title="Kolory">
                <NumField label="Liczba kolorów" bind:value={params.colors} min={1} max={12} />
                <NumField label="Min. detal" bind:value={params.detail_mm} min={0.5} max={5} step={0.1} decimals={1} unit=" mm" />
              </Panel>
              <Panel title="Tło">
                <Check bind:checked={params.remove_bg} label="Usuń tło (nie wyszywaj)" />
                {#if params.remove_bg}
                  <div class="kv">
                    <span class="dim">Kolor tła</span>
                    <span class="row-inline"><span class="swatch" style="background:rgb({params.bg_rgb})"></span>
                      <button class="flat" onclick={() => setTool("pipette")}><Icon name="pipette" size={13} /> Wskaż</button></span>
                  </div>
                  <NumField label="Tolerancja" bind:value={params.bg_tol} min={1} max={60} />
                {/if}
              </Panel>
            {/if}
          {:else if tab === "material"}
            <Panel title="Materiał">
              <Dropdown bind:value={preset} options={PRESETS.map((p, i) => ({ value: i, label: p.name }))} onchange={applyPreset} />
            </Panel>
            <Panel title="Ściegi">
              <NumField label="Odstęp rzędów" bind:value={params.spacing} min={0.3} max={1} step={0.01} decimals={2} unit=" mm" />
              <NumField label="Długość ściegu" bind:value={params.stitch_len} min={2} max={6} step={0.1} decimals={1} unit=" mm" />
              <NumField label="Kompensacja" bind:value={params.pull_comp} min={0} max={0.8} step={0.05} decimals={2} unit=" mm" />
              <Check bind:checked={params.underlay} label="Podkład (underlay)" />
            </Panel>
          {:else if tab === "obiekt"}
            {#if obj}
              <Panel title={obj.name}>
                <div class="kv"><span class="dim">Ściegi</span><span>{obj.stitches}</span></div>
                <div class="field"><span class="dim">Nić</span>
                  <ThreadPicker thread={obj.thread} threads={usable} onchange={(code) => edit({ thread_code: code })} />
                </div>
                <div class="field"><span class="dim">Ścieg</span>
                  <Dropdown value={obj.kind} options={obj.kinds.map((k) => ({ value: k, label: KIND_LABELS[k] }))} onchange={(k) => edit({ kind: k })} />
                </div>
                {#if obj.width == null && obj.kind !== "contour"}
                  <NumField label={obj.kind === "gradient" ? "Kierunek" : "Kąt"} value={obj.angle} min={0} max={180} unit="°" onchange={(v) => edit({ angle: v })} />
                {:else if obj.kind === "satin"}
                  <NumField label="Szerokość" value={obj.width} min={0.8} max={8} step={0.1} decimals={1} unit=" mm" onchange={(v) => edit({ width: v })} />
                {/if}
                <Check checked={obj.visible} label="Widoczny" onchange={(v) => edit({ visible: v })} />
              </Panel>
            {:else}
              <div class="dim pad">Kliknij obiekt na liście albo na podglądzie.</div>
            {/if}
          {:else if tab === "wynik"}
            <Panel title="Wynik">
              {#if out}
                <div class="kv"><span class="dim">Rozmiar</span><span>{out.width_mm.toFixed(0)} × {out.height_mm.toFixed(0)} mm</span></div>
                <div class="kv"><span class="dim">Ściegi</span><span>{out.stitches.toLocaleString("pl")}</span></div>
                <div class="kv"><span class="dim">Zmiany nici</span><span>{Math.max(0, out.colors - 1)}</span></div>
                <div class="kv"><span class="dim">Obcięcia</span><span>{out.trims}</span></div>
                <div class="kv"><span class="dim">Czas haftu</span><span>~{out.minutes.toFixed(0)} min</span></div>
                <div class="kv price"><span>Cena</span><span>{price.toFixed(2)} zł</span></div>
              {:else}
                <div class="dim">Brak wzoru</div>
              {/if}
            </Panel>
            {#if out?.threads?.length}
              <Panel title="Kolejność nici">
                {#each out.threads as t, i}
                  <div class="trow"><span class="dim">{i + 1}.</span><span class="swatch" style="background:rgb({t.rgb})"></span>{t.code} {t.name}</div>
                {/each}
              </Panel>
            {/if}
            <Panel title="Cennik" open={false}>
              <NumField label="Opłata stała" bind:value={settings.base_price} min={0} max={200} step={0.5} decimals={2} unit=" zł" onchange={saveSettings} />
              <NumField label="Za 1000 ściegów" bind:value={settings.rate_per_1000} min={0} max={20} step={0.1} decimals={2} unit=" zł" onchange={saveSettings} />
            </Panel>
          {/if}
        </div>
      </section>
    </aside>
  </main>

  <footer class="status">
    <span>{status}</span>
    <div class="grow"></div>
    {#if out?.stitches}
      <span class="dim">{out.stitches.toLocaleString("pl")} ściegów · {out.colors} nici · ~{out.minutes.toFixed(0)} min · {price.toFixed(2)} zł</span>
    {/if}
  </footer>
</div>

{#if showThreads}
  <Modal title="Moje nici · Madeira Polyneon" onclose={closeThreads} width={560}>
    <div class="dim">Zaznacz szpulki, które masz — program dobierze kolory tylko z nich. Nic nie zaznaczone = cała paleta.</div>
    <div class="row-inline">
      <input type="search" placeholder="Szukaj…" bind:value={threadQuery} style="flex:1" />
      <span class="dim">{owned.length} zaznaczonych</span>
      <button onclick={() => (owned = [])}>Wyczyść</button>
    </div>
    <div class="tgrid">
      {#each allThreads.filter((t) => !threadQuery || t.code.includes(threadQuery) || t.name.toLowerCase().includes(threadQuery.toLowerCase())) as t (t.code)}
        <button class="tcell flat" class:on={owned.includes(t.code)} onclick={() => toggleOwned(t.code)} title="{t.code} {t.name}">
          <span class="tsw" style="background:rgb({t.rgb})">{#if owned.includes(t.code)}<Icon name="check" size={12} />{/if}</span>
          <span class="tcode">{t.code}</span>
          <span class="tname">{t.name}</span>
        </button>
      {/each}
    </div>
  </Modal>
{/if}

{#if showPrefs}
  <Modal title="Ustawienia" onclose={() => { showPrefs = false; capture = null; }} width={620}>
    <div class="ptitle">Nawigacja</div>
    <Check bind:checked={settings.ui.zoomToMouse} label="Zoom do kursora (zamiast do środka widoku)" onchange={saveSettings} />
    <Check bind:checked={settings.ui.invertWheel} label="Odwróć kierunek kółka" onchange={saveSettings} />
    <Check bind:checked={settings.ui.lmbPan} label="Przeciąganie lewym przyciskiem przesuwa widok" onchange={saveSettings} />
    <div class="dim">Środkowy przycisk: przesuwanie · Ctrl + środkowy: zoom przeciąganiem.</div>
    <div class="ptitle">Historia</div>
    <NumField label="Kroki cofania" bind:value={settings.undo_steps} min={1} max={1000} onchange={saveSettings} />
    <div class="ptitle row-inline">Skróty klawiszowe <span class="grow"></span>
      <button class="flat" onclick={resetKeys}>Przywróć domyślne (Blender)</button></div>
    <div class="dim">Kliknij skrót, żeby go usunąć. „+” i naciśnij klawisze, żeby dodać (Esc anuluje).</div>
    <div class="keys">
      {#each ACTIONS as a}
        <div class="krow">
          <span>{a.label}</span>
          <span class="kbtns">
            {#each settings.ui.keymap[a.id] as k, j}
              <button class="key" onclick={() => unbindKey(a.id, j)} title="Usuń skrót">{pretty(k)}</button>
            {/each}
            <button class="flat key" class:on={capture === a.id} onclick={() => (capture = capture === a.id ? null : a.id)}>
              {capture === a.id ? "Naciśnij klawisze…" : "+"}</button>
          </span>
        </div>
      {/each}
    </div>
  </Modal>
{/if}

{#if showCalib}
  <Modal title="Kalibracja ekranu" onclose={() => { showCalib = false; saveSettings(); }} width={520}>
    <div class="dim">Przyłóż kartę płatniczą do ekranu i przeciągnij suwak, aż niebieski prostokąt będzie dokładnie jej wielkości. Potem „1:1” pokaże haft w rzeczywistym rozmiarze.</div>
    <NumField label="Skala" value={settings.css_px_per_mm ?? DEFAULT_PX_MM} min={2} max={10} step={0.01} decimals={2} unit=" px/mm"
      onchange={(v) => (settings.css_px_per_mm = v)} />
    <div class="card" style="width:{CARD_MM[0] * oneToOne}px;height:{CARD_MM[1] * oneToOne}px;border-radius:{3.2 * oneToOne}px">85,6 × 54 mm</div>
  </Modal>
{/if}

<style>
  .app {
    display: grid;
    grid-template-rows: 32px minmax(0, 1fr) 24px;
    grid-template-columns: minmax(0, 1fr);
    height: 100%;
  }
  .topbar {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 8px;
    background: var(--header);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 700;
    margin-right: 10px;
    color: #fff;
  }
  .brand :global(svg) {
    color: var(--accent);
  }
  .sep {
    width: 1px;
    height: 16px;
    background: #4a4a4a;
    margin: 0 6px;
  }
  .grow {
    flex: 1;
  }
  main {
    display: flex;
    min-height: 0;
    min-width: 0;
    padding: 2px;
    gap: 0;
  }
  .area {
    background: var(--area);
    border-radius: 6px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .ahead {
    height: 30px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
    background: var(--header);
  }
  .tools {
    width: 40px;
    margin-right: 2px;
    padding: 6px 4px;
    gap: 4px;
    align-items: center;
  }
  .tool {
    width: 30px;
    height: 30px;
    padding: 0;
    justify-content: center;
    background: transparent;
    border-color: transparent;
  }
  .tool.on {
    background: var(--accent);
  }
  .tool.txt {
    font-size: 11px;
    font-weight: 600;
  }
  .toolbar {
    height: 28px;
    background: var(--area);
    border-bottom: 1px solid var(--widget-dark);
  }
  .tname {
    font-weight: 600;
    margin-right: 6px;
  }
  .tnum {
    width: 150px;
  }
  .tthread {
    width: 200px;
  }
  .tsep {
    width: 22px;
    height: 1px;
    background: #444;
    margin: 4px 0;
  }
  .center {
    flex: 1;
    min-width: 0;
  }
  .split {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .splitbar {
    width: 2px;
    background: var(--widget-dark);
  }
  .flat.on,
  .btns button.on {
    background: var(--accent);
  }
  .seg {
    display: flex;
    background: var(--widget-dark);
    border-radius: var(--radius);
    padding: 1px;
  }
  .seg button {
    background: transparent;
    border: none;
    height: 20px;
  }
  .seg button.on {
    background: var(--accent);
  }
  .color {
    width: 34px;
    height: 20px;
    padding: 0;
    border: 1px solid #555;
    border-radius: var(--radius);
    background: none;
    cursor: pointer;
  }
  .color::-webkit-color-swatch-wrapper {
    padding: 0;
  }
  .color::-webkit-color-swatch {
    border: none;
    border-radius: 3px;
  }
  .gutter {
    flex: none;
    border-radius: 2px;
    touch-action: none;
  }
  .gutter:hover {
    background: var(--accent);
  }
  .gutter.col {
    width: 5px;
    cursor: col-resize;
  }
  .gutter.row {
    height: 5px;
    cursor: row-resize;
  }
  .right {
    display: flex;
    flex-direction: column;
    flex: none;
    min-width: 0;
  }
  .outliner {
    flex: none;
  }
  .olist {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .rows {
    overflow-y: auto;
    flex: 1;
  }
  .ocol {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px;
  }
  .ocol button {
    width: 22px;
    height: 20px;
    padding: 0;
    justify-content: center;
  }
  .osep {
    height: 6px;
  }
  .row.child {
    padding-left: 22px;
  }
  .lrow {
    font-weight: 600;
  }
  .lrow.active:not(.sel) {
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .rename {
    flex: 1;
    min-width: 0;
    height: 20px;
  }
  .row.dragging {
    opacity: 0.5;
  }
  .row.drop-above {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .row.drop-below {
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 8px 0 2px;
    cursor: pointer;
  }
  .row:nth-child(even) {
    background: var(--row-alt);
  }
  .row:hover {
    background: #3a3a3a;
  }
  .row.sel {
    background: var(--row-sel);
  }
  .row.hidden .oname,
  .row.hidden .swatch {
    opacity: 0.4;
  }
  .eye {
    padding: 0 4px;
    height: 20px;
    color: var(--text-dim);
  }
  .oname {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .props {
    flex: 1;
    flex-direction: row;
    min-height: 0;
  }
  .tabs {
    width: 34px;
    flex: none;
    background: var(--header);
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 3px;
  }
  .tab {
    width: 28px;
    height: 28px;
    padding: 0;
    justify-content: center;
    background: transparent;
    border-color: transparent;
    color: var(--text-dim);
  }
  .tab.on {
    background: var(--panel);
    color: var(--text);
  }
  .pcontent {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 22px;
  }
  .kv.price {
    margin-top: 4px;
    padding-top: 6px;
    border-top: 1px solid #4a4a4a;
    font-weight: 700;
    font-size: 14px;
  }
  .field {
    display: grid;
    grid-template-columns: 44px 1fr;
    align-items: center;
    gap: 6px;
  }
  .row-inline {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .warn {
    color: #fff;
    background: #8a3a3a;
    padding: 4px 8px;
    border-radius: var(--radius);
  }
  .ptitle {
    font-weight: 600;
    margin-top: 6px;
  }
  .keys {
    max-height: 340px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .krow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 2px 4px;
    border-radius: var(--radius);
  }
  .krow:hover {
    background: var(--widget-dark);
  }
  .kbtns {
    display: flex;
    gap: 4px;
  }
  .key {
    min-width: 28px;
    padding: 2px 8px;
    font-size: 12px;
  }
  .btns {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .danger:hover {
    background: var(--danger) !important;
  }
  .trow {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 20px;
  }
  .pad {
    padding: 12px;
  }
  .status {
    display: flex;
    align-items: center;
    padding: 0 10px;
    background: var(--header);
    font-size: 11.5px;
  }
  .spinner {
    width: 14px;
    height: 14px;
    border: 2px solid #ffffff30;
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
    margin-right: 8px;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .tgrid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 2px;
    max-height: 56vh;
    overflow-y: auto;
  }
  .tcell {
    justify-content: flex-start;
    height: 26px;
    border-radius: 3px;
  }
  .tcell.on {
    background: #334d80;
  }
  .tsw {
    width: 18px;
    height: 18px;
    border-radius: 3px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    filter: drop-shadow(0 0 1px #000);
    flex: none;
  }
  .tcode {
    width: 34px;
    color: var(--text-dim);
    flex: none;
  }
  .tname {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .card {
    background: linear-gradient(135deg, #4772b3, #2c4f86);
    display: flex;
    align-items: flex-end;
    padding: 8px;
    color: #ffffffb0;
    font-size: 11px;
    align-self: center;
  }
</style>
