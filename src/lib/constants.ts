import { t } from "./i18n.ts";
import type { UiSettings } from "./types.ts";

export const HOOPS = [
  { name: "EF74 · 100 × 100 mm", w: 100, h: 100 },
  { name: "EF75 · 130 × 180 mm", w: 130, h: 180 },
  { name: "EF81 · 160 × 260 mm", w: 160, h: 260 },
];
// Materiał → parametry ściegów + flizelina (podpowiedź jak w Hatch „Auto Fabric”).
export const PRESETS = [
  { name: t("Koszulka (dzianina)"), spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3,
    stabilizer: t("Flizelina do wycinania (cutaway / no-show mesh), najlepiej termo. Nie używaj odrywanej — dzianina się rozciąga.") },
  { name: t("Bluza / polo"), spacing: 0.42, stitch_len: 3.5, pull_comp: 0.25,
    stabilizer: t("Flizelina do wycinania, średnia (ok. 75 g/m²). Na polar i grubą pętelkę dodaj na wierzch folię rozpuszczalną w wodzie.") },
  { name: t("Tkanina (płótno, jeans)"), spacing: 0.4, stitch_len: 4.0, pull_comp: 0.2,
    stabilizer: t("Flizelina odrywana (tearaway), średnia. Przy gęstym wzorze dwie warstwy.") },
  { name: t("Ręcznik (frotte)"), spacing: 0.4, stitch_len: 3.0, pull_comp: 0.4,
    stabilizer: t("Pod spód flizelina odrywana, na wierzch folia rozpuszczalna w wodzie — pętelki nie przebijają ściegu. Ustaw mocny podkład.") },
];
export const KIND_LABELS = {
  auto: t("Auto — satyna dla napisów i linii"),
  tatami: t("Tatami (pełne wypełnienie)"),
  contour: t("Konturowe (wzdłuż brzegu)"),
  gradient: t("Gradient (cieniowanie)"),
  fur: t("Sierść (postrzępione)"),
  cross: t("Kratka (lekkie tło)"),
  satin: t("Satyna"),
  running: t("Ścieg prosty"),
  stitches: t("Gotowe ściegi (z pliku maszyny)"),
  applique: t("Aplikacja (naszywany materiał)"),
};
export const CARD_MM = [85.6, 53.98];

// Akcje ze skrótami. Domyślne klawisze jak w Blenderze (edytor obrazów / Object Mode).
export const ACTIONS = [
  { id: "new", label: t("Nowy projekt (tylko rysowanie)"), keys: ["Ctrl+N"] },
  { id: "open", label: t("Otwórz plik"), keys: ["Ctrl+O"] },
  { id: "save", label: t("Zapisz projekt"), keys: ["Ctrl+S"] },
  { id: "save_as", label: t("Zapisz projekt jako…"), keys: ["Ctrl+Shift+S"] },
  { id: "export_pes", label: t("Eksport PES"), keys: ["F5"] },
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
export const combo = (e) => MOD_CODES.includes(e.code) ? null
  : [e.ctrlKey && "Ctrl", e.shiftKey && "Shift", e.altKey && "Alt", e.code.replace(/^Key|^Digit/, "")].filter(Boolean).join("+");
export const pretty = (c) => c.split("+").map((p) => KEY_NAMES[p] ?? p.replace(/^Numpad(\d)$/, "Num $1")).join(" + ");
export const DEFAULT_PX_MM = 96 / 25.4;
export const CURRENCIES = [["EUR", "€"], ["USD", "$"], ["GBP", "£"], ["PLN", "zł"], ["CHF", "CHF"], ["CZK", "Kč"]];
export const DRAW = ["running", "satin", "rails", "fill", "pen"];
// Klawisz → akcja; osobno dla Edit Mode (ma pierwszeństwo) i reszty.
export const ACTION_CTX = Object.fromEntries(ACTIONS.map((a) => [a.id, a.ctx ?? "global"]));
