// Dane z backendu (Rust, src-tauri/src) — nazwy pól jak w strukturach serde.

export type RGB = [number, number, number];
export type Pt = [number, number];
/** Uchwyty punktu krzywej: [lewy dx, lewy dy, prawy dx, prawy dy] (względem punktu). */
export type Handles = [number, number, number, number];
/** Typ lewego i prawego uchwytu (C.AUTO / VECTOR / ALIGNED / FREE). */
export type HandleTypes = [number, number];

export interface Thread { code: string; name: string; rgb: RGB }

export interface Params {
  width_mm: number; colors: number; remove_bg: boolean; bg_rgb: RGB; bg_tol: number; detail_mm: number;
  spacing: number; stitch_len: number; pull_comp: number; push_comp: number; satin_spacing: number; underlay: boolean; underlay_level?: Underlay; img_x: number; img_y: number; image_ref: boolean; img_rot?: number; full_frame?: boolean;
}

export interface Rail { pts: Pt[]; handles: Handles[]; types: HandleTypes[] }

export interface TextSpec { text: string; font: string; size: number; bold: boolean; italic: boolean; spacing: number; angle?: number; mono?: boolean }

export interface Vector extends Rail {
  widths: number[]; closed: boolean; smooth: boolean;
  rail: Rail | null; subs: Rail[]; text: TextSpec | null;
  /** Obrót (°, przeciwnie do wskazówek) i skala [x, y] obiektu — do panelu N; kształt już je zawiera. */
  rot?: number; scale?: [number, number] | null;
  /** Bryła z parametrami (lib/shape.ts) — dopóki kształt do nich pasuje. */
  shape?: { kind: "polygon" | "star"; sides: number; points: number; inner: number } | null;
}

export interface Obj {
  name: string; layer: number; vector: Vector | null; thread: Thread; visible: boolean; locked?: boolean; opacity?: number;
  kind: string; kinds: string[]; angle: number; width: number | null; stitches: number;
  bbox: [number, number, number, number]; multicolor?: boolean;
  opts: StitchOpts;
}

export type Underlay = "auto" | "none" | "light" | "medium" | "heavy";
export interface StitchOpts { underlay: Underlay; spacing: number | null; satin_spacing: number | null; pull_comp: number | null; start?: number | null; repeats?: number | null; run_len?: number | null;
  pattern?: string; bend?: number; waves?: number; motif?: string; motif_size?: number | null }

export interface Layer { id: number; name: string; visible: boolean; raster: boolean; opacity?: number }

export interface Block { rgb: RGB; runs: number[][]; objs?: number[] }

export interface FlatShape { obj: number; rgb: RGB; rings: Pt[][]; nonzero: boolean }

/** Obraz-podkład (bez danych obrazu): środek, szerokość, wysokość (mm), obrót (° przeciwnie do wskazówek). */
export interface RefInfo { id: number; name: string; x: number; y: number; w: number; h: number; rot: number; opacity: number; visible: boolean; locked: boolean; layer: number; top: boolean }

export interface Output {
  objects: Obj[]; layers: Layer[]; blocks: Block[]; threads: Thread[]; flat: FlatShape[];
  aspect: number; stitches: number; trims: number; colors: number; width_mm: number; height_mm: number; origin: [number, number]; minutes: number;
  issues: Issue[]; refs: RefInfo[];
}

export interface ProjectInfo { file: string; params: Params; ui: ProjectUi | null; overlay: string | null }
export interface ProjectUi { hoopIdx?: number; preset?: number; fabric?: string; wandTol?: number; baste?: boolean; refOpacity?: number }

export interface Source { name: string; is_svg: boolean; image: string; bg_rgb: RGB; bg_plain?: boolean; blank: boolean; project: ProjectInfo | null }

export interface UiSettings {
  zoomToMouse: boolean; invertWheel: boolean; lmbPan: boolean; editAfterDraw: boolean; liveLight?: boolean;
  palette: "owned" | "all"; currency?: string; keymap: Record<string, string[]>; keymapVer?: number;
  advanced?: boolean; // rozwinięte „Zaawansowane” w panelach
  launches?: number; supported?: boolean; // okno wsparcia
  machine?: string; hoop?: number; setupDone?: boolean; keyPreset?: string; // kreator startowy: maszyna (format eksportu), domyślny tamborek
}

export interface Settings {
  rate_per_1000: number; base_price: number; css_px_per_mm: number | null; undo_steps: number; ui: UiSettings;
}

export interface AddResult { index: number | null; layer: number; output: Output }
export interface SelResult { overlay: string | null; output: Output }
export interface EditResult { image: string; overlay: string | null; output: Output }
export interface UndoResult { params: Params; overlay: string | null; image: string | null; output: Output; label: string }
export interface Catalog { name: string; threads: Thread[] }
export interface ThreadsInfo { catalogs: Catalog[]; catalog: string; owned: string[] }

/** Wpis menu kontekstowego; null = separator. */
export type MenuItem = { label: string; fn?: () => unknown; key?: string; hot?: string; dis?: boolean; sub?: (MenuItem | null)[] } | null;

export interface Hoop { name: string; w: number; h: number }
export interface ObjPatch { visible?: boolean; locked?: boolean; opacity?: number; thread_code?: string; kind?: string; angle?: number; width?: number;
  underlay?: Underlay; spacing?: number; satin_spacing?: number; pull_comp?: number; start?: number; repeats?: number; run_len?: number;
  pattern?: string; bend?: number; waves?: number; motif?: string; motif_size?: number }
/** Obiekt w trybie edycji kształtu. */
export interface EditObj { index: number; vector: Vector }

/** Kontrola wzoru: code → tekst w PropsPanel; obj = indeks obiektu (null = cały wzór); value w mm albo liczba. */
export type Issue = { code: "wide_satin" | "thin_satin" | "narrow_fill" | "small_text" | "short_stitches"; obj: number | null; value: number };
/** „Popraw projekt” (fixes.rs): proponowana zmiana obiektu `obj`; value: mm, mm² albo % (duplicate: indeks oryginału). */
export type Fix = { code: "duplicate" | "tiny_fill" | "hidden" | "thin_satin_comp" | "spacing_override"; obj: number; value: number };
