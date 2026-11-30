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
  spacing: number; stitch_len: number; pull_comp: number; underlay: boolean; img_x: number; img_y: number;
}

export interface Rail { pts: Pt[]; handles: Handles[]; types: HandleTypes[] }

export interface TextSpec { text: string; font: string; size: number; bold: boolean; italic: boolean; spacing: number; angle?: number; mono?: boolean }

export interface Vector extends Rail {
  widths: number[]; closed: boolean; smooth: boolean;
  rail: Rail | null; subs: Rail[]; text: TextSpec | null;
  /** Obrót (°, przeciwnie do wskazówek) i skala [x, y] obiektu — do panelu N; kształt już je zawiera. */
  rot?: number; scale?: [number, number] | null;
}

export interface Obj {
  name: string; layer: number; vector: Vector | null; thread: Thread; visible: boolean;
  kind: string; kinds: string[]; angle: number; width: number | null; stitches: number;
  bbox: [number, number, number, number]; multicolor?: boolean;
}

export interface Layer { id: number; name: string; visible: boolean; raster: boolean }

export interface Block { rgb: RGB; runs: number[][] }

export interface FlatShape { obj: number; rgb: RGB; rings: Pt[][]; nonzero: boolean }

export interface Output {
  objects: Obj[]; layers: Layer[]; blocks: Block[]; threads: Thread[]; flat: FlatShape[];
  aspect: number; stitches: number; trims: number; colors: number; width_mm: number; height_mm: number; minutes: number;
}

export interface ProjectInfo { file: string; params: Params; ui: ProjectUi | null; overlay: string | null }
export interface ProjectUi { hoopIdx?: number; preset?: number; fabric?: string; wandTol?: number }

export interface Source { name: string; is_svg: boolean; image: string; bg_rgb: RGB; blank: boolean; project: ProjectInfo | null }

export interface UiSettings {
  zoomToMouse: boolean; invertWheel: boolean; lmbPan: boolean; editAfterDraw: boolean;
  palette: "owned" | "all"; currency?: string; keymap: Record<string, string[]>; keymapVer?: number;
  launches?: number; supported?: boolean; // okno wsparcia
}

export interface Settings {
  rate_per_1000: number; base_price: number; css_px_per_mm: number | null; undo_steps: number; ui: UiSettings;
}

export interface AddResult { index: number | null; layer: number; output: Output }
export interface SelResult { overlay: string | null; output: Output }
export interface EditResult { image: string; overlay: string | null; output: Output }
export interface UndoResult { params: Params; overlay: string | null; image: string | null; output: Output; label: string }
export interface ThreadsInfo { all: Thread[]; owned: string[] }

/** Wpis menu kontekstowego; null = separator. */
export type MenuItem = { label: string; fn?: () => unknown; key?: string; hot?: string; dis?: boolean; sub?: (MenuItem | null)[] } | null;

export interface Hoop { name: string; w: number; h: number }
export interface ObjPatch { visible?: boolean; thread_code?: string; kind?: string; angle?: number; width?: number }
/** Obiekt w trybie edycji kształtu. */
export interface EditObj { index: number; vector: Vector }
