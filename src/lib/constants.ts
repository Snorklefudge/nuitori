import { t } from "./i18n.ts";
import type { UiSettings } from "./types.ts";

// Maszyny: format pliku i typowe tamborki (pole haftu, mm). Indeksy HOOPS zapisują się w projektach —
// nowe tamborki tylko na końcu listy.
export type MachineId = "brother" | "janome" | "bernina" | "viking" | "commercial" | "other";
export const MACHINES: { id: MachineId; name: string; format: "pes" | "dst" | "jef" | "exp"; note?: string }[] = [
  { id: "brother", name: "Brother / Baby Lock", format: "pes" },
  { id: "janome", name: "Janome / Elna", format: "jef" },
  { id: "bernina", name: "Bernina / Melco", format: "exp" },
  { id: "viking", name: "Husqvarna Viking / Pfaff", format: "dst", note: t("Te maszyny używają formatu VP3, którego Nuitori jeszcze nie zapisuje. Część modeli czyta DST — sprawdź w instrukcji maszyny.") },
  { id: "commercial", name: t("Wieloigłowa / przemysłowa (Tajima, Ricoma, SWF…)"), format: "dst" },
  { id: "other", name: t("Inna"), format: "dst", note: t("DST czyta prawie każda maszyna. Inny format wybierzesz w Plik → Eksport do innej maszyny.") },
];
export const HOOPS: { name: string; w: number; h: number; m: MachineId }[] = [
  { name: "EF74 · 100 × 100 mm", w: 100, h: 100, m: "brother" },
  { name: "EF75 · 130 × 180 mm", w: 130, h: 180, m: "brother" },
  { name: "EF81 · 160 × 260 mm", w: 160, h: 260, m: "brother" },
  { name: "200 × 200 mm", w: 200, h: 200, m: "brother" },
  { name: "200 × 300 mm", w: 200, h: 300, m: "brother" },
  { name: "SQ14 · 140 × 140 mm", w: 140, h: 140, m: "janome" },
  { name: "RE20 · 170 × 200 mm", w: 170, h: 200, m: "janome" },
  { name: "SQ20 · 200 × 200 mm", w: 200, h: 200, m: "janome" },
  { name: "RE28 · 200 × 280 mm", w: 200, h: 280, m: "janome" },
  { name: "100 × 130 mm", w: 100, h: 130, m: "bernina" },
  { name: "145 × 255 mm", w: 145, h: 255, m: "bernina" },
  { name: "260 × 400 mm", w: 260, h: 400, m: "bernina" },
  { name: "120 × 120 mm", w: 120, h: 120, m: "viking" },
  { name: "240 × 150 mm", w: 240, h: 150, m: "viking" },
  { name: "360 × 200 mm", w: 360, h: 200, m: "viking" },
  { name: "120 × 120 mm", w: 120, h: 120, m: "commercial" },
  { name: "150 × 150 mm", w: 150, h: 150, m: "commercial" },
  { name: "210 × 210 mm", w: 210, h: 210, m: "commercial" },
  { name: "300 × 300 mm", w: 300, h: 300, m: "commercial" },
  { name: "100 × 100 mm", w: 100, h: 100, m: "other" },
  { name: "130 × 180 mm", w: 130, h: 180, m: "other" },
  { name: "200 × 200 mm", w: 200, h: 200, m: "other" },
  { name: "200 × 300 mm", w: 200, h: 300, m: "other" },
  { name: "150 × 150 mm", w: 150, h: 150, m: "brother" }, // w zestawie z NV880E
];
/** Tamborki maszyny od najmniejszego; `keep` zostaje na liście, nawet gdy jest od innej maszyny. */
export const hoopsFor = (machine: string, keep = -1) =>
  HOOPS.map((h, i) => ({ value: i, label: h.name, short: `${h.w} × ${h.h}`, m: h.m, area: h.w * h.h }))
    .filter((h) => h.m === machine || h.value === keep).sort((a, b) => a.area - b.area);
// Materiał → parametry ściegów + flizelina (podpowiedź jak w Hatch „Auto Fabric”).
// Odstęp = między SĄSIEDNIMI rzędami (jak w Ink/Stitch, domyślnie 0,25). Wilcom / Hatch / Bernina podają odstęp między rzędami
// w tę samą stronę, czyli dwa razy większy: ich standard 0,40 mm to tutaj 0,20 mm. Zmierzone pliki komercyjne: 0,17–0,28.
// Ścieg 4 mm, pull comp na stronę wg tabeli Wilcom (koszulka 0,35, polar/sweter 0,40, bawełna 0,20).
// push_comp: cofnięcie brzegu startu wypełnień; na dzianinie zmierzone 0,9 mm wypchnięcia (próbnik 22.12), reszta materiałów niezmierzona = 0.
export const PRESETS = [
  { name: t("Koszulka (dzianina)"), spacing: 0.2, satin_spacing: 0.2, stitch_len: 4.0, pull_comp: 0.35, push_comp: 0.6, underlay: "medium" as const,
    stabilizer: t("Flizelina do wycinania (cutaway / no-show mesh), najlepiej termo. Nie używaj odrywanej — dzianina się rozciąga.") },
  { name: t("Bluza / polo"), spacing: 0.2, satin_spacing: 0.2, stitch_len: 4.0, pull_comp: 0.4, push_comp: 0.6, underlay: "medium" as const,
    stabilizer: t("Flizelina do wycinania, średnia (ok. 75 g/m²). Na polar i grubą pętelkę dodaj na wierzch folię rozpuszczalną w wodzie.") },
  { name: t("Tkanina (płótno, jeans)"), spacing: 0.2, satin_spacing: 0.2, stitch_len: 4.0, pull_comp: 0.2, push_comp: 0, underlay: "auto" as const,
    stabilizer: t("Flizelina odrywana (tearaway), średnia. Przy gęstym wzorze dwie warstwy.") },
  { name: t("Ręcznik (frotte)"), spacing: 0.18, satin_spacing: 0.2, stitch_len: 4.0, pull_comp: 0.35, push_comp: 0, underlay: "heavy" as const,
    stabilizer: t("Pod spód flizelina odrywana, na wierzch folia rozpuszczalna w wodzie — pętelki nie przebijają ściegu. Ustaw mocny podkład.") },
  { name: t("Skóra / winyl"), holes: true, spacing: 0.25, satin_spacing: 0.2, stitch_len: 4.0, pull_comp: 0.1, push_comp: 0, underlay: "light" as const,
    stabilizer: t("Flizelina odrywana, bez szpilek (zostają dziury). Rzadziej i bez gęstego podkładu — każde wkłucie to dziura w materiale.") },
];
export const KIND_LABELS = {
  auto: t("Auto — satyna dla napisów i linii"),
  tatami: t("Tatami (pełne wypełnienie)"),
  contour: t("Konturowe (wzdłuż brzegu)"),
  gradient: t("Gradient (cieniowanie)"),
  fur: t("Sierść (postrzępione)"),
  cross: t("Kratka (lekkie tło)"),
  motif: t("Wzorki (serca, łuski, gwiazdy…)"),
  satin: t("Satyna"),
  running: t("Ścieg prosty"),
  stitches: t("Gotowe ściegi (z pliku maszyny)"),
  applique: t("Aplikacja (naszywany materiał)"),
};
/// Faktura pełnego wypełnienia (układ wkłuć) i motywy wzorków.
export const PATTERNS = [
  { value: "plain", label: t("Gładka") }, { value: "brick", label: t("Cegiełki") }, { value: "zigzag", label: t("Jodełka") },
  { value: "wave", label: t("Fale") }, { value: "diamond", label: t("Romby") },
];
export const MOTIFS = [
  { value: "scales", label: t("Łuski") }, { value: "diamonds", label: t("Romby") }, { value: "waves", label: t("Fale") },
  { value: "hearts", label: t("Serca") }, { value: "stars", label: t("Gwiazdy") },
];
/// Krótkie nazwy na przycisku listy (pełne w rozwinięciu i w podpowiedzi).
export const KIND_SHORT = {
  auto: t("Auto"), tatami: t("Tatami"), contour: t("Konturowe"), gradient: t("Gradient"), fur: t("Sierść"), cross: t("Kratka"), motif: t("Wzorki"),
  satin: t("Satyna"), running: t("Ścieg prosty"), stitches: t("Z pliku"), applique: t("Aplikacja"),
};
export const CARD_MM = [85.6, 53.98];

// Akcje ze skrótami. Domyślne klawisze jak w Blenderze (edytor obrazów / Object Mode).
export const ACTIONS = [
  { id: "new", label: t("Nowy projekt (tylko rysowanie)"), keys: ["Ctrl+N"] },
  { id: "open", label: t("Otwórz plik"), keys: ["Ctrl+O"] },
  { id: "save", label: t("Zapisz projekt"), keys: ["Ctrl+S"] },
  { id: "save_as", label: t("Zapisz projekt jako…"), keys: ["Ctrl+Shift+S"] },
  { id: "export_pes", label: t("Eksport do maszyny"), keys: ["F5"] },
  { id: "undo", label: t("Cofnij"), keys: ["Ctrl+Z"] },
  { id: "redo", label: t("Ponów"), keys: ["Ctrl+Shift+Z"] },
  { id: "prefs", label: t("Ustawienia"), keys: ["Ctrl+Comma"] },
  { id: "fit", label: t("Dopasuj widok"), keys: ["Home"] },
  { id: "selected", label: t("Pokaż zaznaczony obiekt"), keys: ["NumpadDecimal"] },
  { id: "zoom_in", label: t("Przybliż"), keys: ["NumpadAdd"] },
  { id: "zoom_out", label: t("Oddal"), keys: ["NumpadSubtract"] },
  { id: "ratio1", label: t("Skala 1:1"), keys: ["Numpad1"] },
  { id: "ratio2", label: t("Skala 2:1"), keys: ["Numpad2"] },
  { id: "ratio4", label: t("Skala 4:1"), keys: ["Numpad4"] },
  { id: "ratio8", label: t("Skala 8:1"), keys: ["Numpad8"] },
  { id: "edit_mode", label: t("Tryb edycji punktów (Object / Edit Mode)"), keys: ["Tab"] },
  { id: "view_cycle", label: t("Następny widok (Haft / Kolory / Oryginał)"), keys: ["Ctrl+Tab"] },
  { id: "split", label: t("Oryginał obok haftu"), keys: ["Ctrl+Space"] },
  { id: "simulate", label: t("Symulator szycia: start / pauza"), keys: ["Space"] },
  { id: "tool_cycle", label: t("Następne narzędzie (wybór / różdżka / lasso)"), keys: ["W"] },
  { id: "tool_pick", label: t("Narzędzie: wybór obiektu"), keys: [] },
  { id: "tool_wand", label: t("Narzędzie: różdżka"), keys: [] },
  { id: "tool_lasso", label: t("Narzędzie: lasso"), keys: [] },
  { id: "tool_pipette", label: t("Narzędzie: pipeta tła"), keys: ["E"] },
  { id: "tool_eraser", label: t("Narzędzie: gumka (oryginał)"), keys: ["Shift+E"] },
  { id: "tool_running", label: t("Rysuj: ścieg prosty"), keys: ["Shift+1"] },
  { id: "tool_satin", label: t("Rysuj: satyna"), keys: ["Shift+2"] },
  { id: "tool_rails", label: t("Rysuj: satyna szynowa"), keys: ["Shift+3"] },
  { id: "tool_fill", label: t("Rysuj: bryły (prostokąt, elipsa, wielokąt, gwiazda)"), keys: ["Shift+4"] },
  { id: "tool_pen", label: t("Rysuj: pióro"), keys: ["Shift+6"] },
  { id: "snap", label: t("Przyciąganie (siatka i punkty)"), keys: ["Shift+Tab"] },
  { id: "tool_text", label: t("Tekst"), keys: ["Shift+5"] },
  { id: "density", label: t("Pokaż za gęste miejsca"), keys: ["Shift+G"] },
  { id: "toolbar", label: t("Pasek narzędzi"), keys: ["T"] },
  { id: "sidebar", label: t("Panel boczny"), keys: ["N"] },
  { id: "sel_all", label: t("Wyczyść zaznaczenie (cały obraz)"), keys: ["A", "Alt+A"] },
  { id: "sel_invert", label: t("Odwróć zaznaczenie"), keys: ["Ctrl+I"] },
  { id: "sel_similar", label: t("Zaznacz podobne (nić, rodzaj ściegu, warstwa)"), keys: ["Shift+L"] },
  { id: "grab", label: t("Przesuń (obiekt / zaznaczone punkty)"), keys: ["G"] },
  { id: "rotate", label: t("Obróć (obiekt / punkty; jeden punkt — uchwyty)"), keys: ["R"] },
  { id: "scale", label: t("Skaluj (satyna w Edit Mode: szerokość punktów)"), keys: ["S"] },
  { id: "width", label: t("Skaluj punkty satyny (zamiast szerokości)"), keys: ["Alt+S"], ctx: "edit" },
  { id: "clear_loc", label: t("Wyczyść położenie (środek tamborka)"), keys: ["Alt+G"] },
  { id: "clear_rot", label: t("Wyczyść obrót"), keys: ["Alt+R"] },
  { id: "clear_scale", label: t("Wyczyść skalę"), keys: ["Alt+S"] },
  { id: "mirror", label: t("Lustro obiektu (X / Y)"), keys: ["Ctrl+M"] },
  { id: "apply_xf", label: t("Zastosuj obrót / skalę"), keys: ["Ctrl+A"] },
  // Edit Mode — te same klawisze co gdzie indziej, ale tylko podczas edycji punktów (mają pierwszeństwo).
  { id: "pt_all", label: t("Edit: zaznacz wszystkie punkty"), keys: ["A"], ctx: "edit" },
  { id: "pt_none", label: t("Edit: odznacz punkty"), keys: ["Alt+A"], ctx: "edit" },
  { id: "handles", label: t("Edit: menu typu uchwytów"), keys: ["V"], ctx: "edit" },
  { id: "extrude", label: t("Edit: wyciągnij od końca"), keys: ["E"], ctx: "edit" },
  { id: "pt_delete", label: t("Edit: usuń punkty"), keys: ["X", "Delete"], ctx: "edit" },
  { id: "dissolve", label: t("Edit: rozpuść punkty"), keys: ["Ctrl+X"], ctx: "edit" },
  { id: "cyclic", label: t("Edit: zamknij / otwórz kształt"), keys: ["Alt+C"], ctx: "edit" },
  { id: "subdivide", label: t("Edit: podziel odcinki"), keys: [], ctx: "edit" },
  { id: "reverse", label: t("Edit: odwróć kierunek"), keys: [], ctx: "edit" },
  { id: "copy", label: t("Kopiuj obiekt"), keys: ["Ctrl+C"] },
  { id: "paste", label: t("Wklej obiekt (pod kursorem)"), keys: ["Ctrl+V"] },
  { id: "duplicate", label: t("Duplikuj obiekt (warstwy haftu)"), keys: ["Shift+D"] },
  { id: "hide", label: t("Ukryj obiekt"), keys: ["H"] },
  { id: "hide_others", label: t("Ukryj pozostałe obiekty"), keys: ["Shift+H"] },
  { id: "unhide", label: t("Pokaż wszystkie obiekty"), keys: ["Alt+H"] },
  { id: "delete", label: t("Usuń obiekt / wymaż zaznaczony obszar oryginału"), keys: ["X", "Delete"] },
];
// Nawigacja jak w Twoim Blenderze: zoom do środka widoku, kółko nieodwrócone.
export const UI_DEFAULTS: Omit<UiSettings, "keymap"> = { zoomToMouse: false, invertWheel: false, lmbPan: true, editAfterDraw: true, palette: "owned" };
export const KEY_NAMES = { Comma: ",", Period: ".", NumpadDecimal: "Num .", NumpadAdd: "Num +", NumpadSubtract: "Num −",
  Delete: "Del", Escape: "Esc", Space: t("Spacja"), ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓" };
export const MOD_CODES = ["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight"];
// Zestawy skrótów: Blender = domyślne klawisze z ACTIONS; pozostałe nadpisują tylko to, co znają ich użytkownicy
// (narzędzia, zoom, zaznaczanie, duplikat). Reszta zostaje jak w Blenderze.
export const KEY_PRESETS: { id: string; name: string; keys: Record<string, string[]> }[] = [
  { id: "blender", name: "Blender", keys: {} },
  { id: "illustrator", name: "Illustrator / Photoshop", keys: {
    export_pes: ["Ctrl+E"], prefs: ["Ctrl+K"], fit: ["Ctrl+0"], zoom_in: ["Ctrl+Equal", "NumpadAdd"], zoom_out: ["Ctrl+Minus", "NumpadSubtract"],
    ratio1: ["Ctrl+1"], tool_cycle: [], tool_pick: ["V"], edit_mode: ["A"], tool_lasso: ["Q"], tool_wand: ["Y"], tool_pipette: ["I"],
    tool_running: ["Backslash"], tool_satin: ["B"], tool_rails: ["Shift+B"], tool_fill: ["M"], tool_pen: ["P"], tool_text: ["T"],
    toolbar: [], sidebar: ["Shift+Tab"], snap: ["Ctrl+Shift+Quote"], sel_all: ["Ctrl+A"], sel_invert: ["Ctrl+Shift+I"],
    grab: ["G"], rotate: ["R"], scale: ["S"], mirror: ["O"], apply_xf: [], clear_loc: [], clear_rot: [], clear_scale: [],
    pt_all: ["Ctrl+A"], pt_none: ["Ctrl+Shift+A"], handles: ["Shift+C"], extrude: [], pt_delete: ["Delete", "Backspace"], dissolve: [],
    cyclic: ["Ctrl+J"], duplicate: ["Ctrl+J"], hide: ["Ctrl+3"], hide_others: [], unhide: ["Ctrl+Alt+3"], delete: ["Delete", "Backspace"],
  } },
  { id: "inkscape", name: "Inkscape", keys: {
    export_pes: ["Ctrl+Shift+E"], prefs: ["Ctrl+Shift+P"], fit: ["5"], selected: ["3"], zoom_in: ["Equal", "NumpadAdd"], zoom_out: ["Minus", "NumpadSubtract"],
    ratio1: ["1"], ratio2: [], ratio4: [], ratio8: [], tool_cycle: [], tool_pick: ["S", "F1"], edit_mode: ["N", "F2"], tool_lasso: [], tool_wand: [],
    tool_pipette: ["D"], tool_running: ["P"], tool_satin: ["C"], tool_rails: [], tool_fill: ["R"], tool_pen: ["B"], tool_text: ["T"],
    toolbar: [], sidebar: ["F12"], snap: ["Shift+5"], sel_all: ["Ctrl+A"], sel_invert: ["Shift+1"],
    grab: ["G"], rotate: [], scale: [], mirror: ["H"], apply_xf: [], clear_loc: [], clear_rot: [], clear_scale: [],
    pt_all: ["Ctrl+A"], pt_none: [], handles: ["Shift+C"], extrude: [], pt_delete: ["Delete", "Backspace"], dissolve: ["Ctrl+Delete"],
    cyclic: [], subdivide: ["Insert"], reverse: ["Shift+R"], duplicate: ["Ctrl+D"], hide: [], hide_others: [], unhide: [], delete: ["Delete", "Backspace"],
  } },
];
export const presetKeymap = (id = "blender") => {
  const over = KEY_PRESETS.find((p) => p.id === id)?.keys ?? {};
  return Object.fromEntries(ACTIONS.map((a) => [a.id, [...(over[a.id] ?? a.keys)]]));
};
export const combo = (e) => MOD_CODES.includes(e.code) ? null
  : [e.ctrlKey && "Ctrl", e.shiftKey && "Shift", e.altKey && "Alt", e.code.replace(/^Key|^Digit/, "")].filter(Boolean).join("+");
export const pretty = (c) => c.split("+").map((p) => KEY_NAMES[p] ?? p.replace(/^Numpad(\d)$/, "Num $1")).join(" + ");
export const DEFAULT_PX_MM = 96 / 25.4;
export const CURRENCIES = [["EUR", "€"], ["USD", "$"], ["GBP", "£"], ["PLN", "zł"], ["CHF", "CHF"], ["CZK", "Kč"]];
export const DRAW = ["running", "satin", "rails", "fill", "pen"];
// Klawisz → akcja; osobno dla Edit Mode (ma pierwszeństwo) i reszty.
export const ACTION_CTX = Object.fromEntries(ACTIONS.map((a) => [a.id, a.ctx ?? "global"]));
