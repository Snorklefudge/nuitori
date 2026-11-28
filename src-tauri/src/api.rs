//! Komendy Tauri wywoływane z interfejsu. Stan (źródło, obiekty, wzór) żyje w `Core`.

use crate::design::{Design, Move};
use crate::fill::Mask;
use crate::objects::{self, Geom, Kind, Object, StitchParams};
use crate::photo::{self, PhotoParams};
use crate::threads::{self, Thread};
use crate::select::{self, Mode};
use crate::project::{Layer, self, ObjData, Project};
use crate::{pes, render, vector};
use base64::Engine;
use image::{GrayImage, RgbaImage};
use resvg::usvg;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const FLAT_PPM: f32 = 5.0;
/// Górny limit pamięci historii cofania.
const UNDO_MAX_BYTES: usize = 512 << 20;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Kody Madeira posiadanych nici. Pusto = wszystkie.
    pub owned: Vec<String>,
    pub rate_per_1000: f32,
    pub base_price: f32,
    /// Piksele CSS na mm (z kalibracji ekranu).
    pub css_px_per_mm: Option<f32>,
    pub undo_steps: usize,
    /// Ustawienia interfejsu (skróty, nawigacja) — zapisywane tak, jak przyszły.
    pub ui: serde_json::Value,
}

impl Default for Config {
    fn default() -> Self {
        Self { owned: vec![], rate_per_1000: 2.0, base_price: 15.0, css_px_per_mm: None, undo_steps: 256, ui: serde_json::Value::Null }
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(base);
    let p = dir.join("stitchforge").join("config.json");
    // Jednorazowe przeniesienie ustawień sprzed zmiany nazwy.
    let old = dir.join("haft").join("config.json");
    if !p.exists() && old.exists() {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::copy(&old, &p);
    }
    p
}

impl Config {
    fn load() -> Self {
        std::fs::read_to_string(config_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn save(&self) {
        let path = config_path();
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(path, serde_json::to_string_pretty(self).unwrap());
    }
}

struct Source {
    path: PathBuf,
    /// Bajty pliku (osadzane w projekcie).
    bytes: Vec<u8>,
    img: RgbaImage,
    svg: Option<usvg::Tree>,
    /// Zaznaczenie (None = cały obraz) i obraz z alfą 0 poza nim.
    sel: Option<Arc<GrayImage>>,
    /// Edycja oryginału: maska pozostawionych pikseli (0 = wymazany, None = nic nie wymazano).
    keep: Option<Arc<GrayImage>>,
    /// Obraz po edycji i zaznaczeniu (None = oryginał bez zmian).
    masked: Option<Arc<RgbaImage>>,
}

fn clear_alpha(img: &mut RgbaImage, m: &GrayImage) {
    for (p, k) in img.pixels_mut().zip(m.pixels()) {
        if k[0] == 0 {
            p[3] = 0;
        }
    }
}

impl Source {
    fn work_img(&self) -> &RgbaImage {
        self.masked.as_deref().unwrap_or(&self.img)
    }

    /// Oryginał po edycji (bez zaznaczenia).
    fn edited(&self) -> std::borrow::Cow<'_, RgbaImage> {
        match &self.keep {
            Some(k) => {
                let mut img = self.img.clone();
                clear_alpha(&mut img, k);
                std::borrow::Cow::Owned(img)
            }
            None => std::borrow::Cow::Borrowed(&self.img),
        }
    }

    fn refresh(&mut self) {
        self.masked = match (&self.keep, &self.sel) {
            (None, None) => None,
            (k, s) => {
                let mut img = self.img.clone();
                for m in [k, s].into_iter().flatten() {
                    clear_alpha(&mut img, m);
                }
                Some(Arc::new(img))
            }
        };
    }
}

pub struct Core {
    all_threads: Vec<Thread>,
    config: Config,
    source: Option<Source>,
    objects: Vec<Object>,
    /// Warstwy w kolejności szycia (pierwsza szyta najpierw); obiekty są w tej samej kolejności.
    layers: Vec<Layer>,
    seg_key: Option<String>,
    sel_ver: u32,
    design: Design,
    /// Plik projektu, do którego zapisuje Ctrl+S.
    project_path: Option<PathBuf>,
    history: Vec<Snap>,
    /// Bieżąca pozycja w historii.
    hpos: usize,
}

/// Stan po jednej zmianie — krok cofania.
#[derive(Clone)]
struct Snap {
    label: &'static str,
    at: Instant,
    params: Params,
    objects: Vec<Object>,
    layers: Vec<Layer>,
    seg_key: Option<String>,
    sel: Option<Arc<GrayImage>>,
    keep: Option<Arc<GrayImage>>,
    masked: Option<Arc<RgbaImage>>,
    sel_ver: u32,
}

const PARAMS_STEP: &str = "Ustawienia";

fn same_arc<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Przybliżony rozmiar historii; wspólne (niezmienione) zaznaczenie liczone raz.
fn history_bytes(h: &[Snap]) -> usize {
    h.iter()
        .enumerate()
        .map(|(i, s)| {
            let masks: usize = s.objects.iter().map(|o| if let Geom::Region(m) = &o.geom { m.data.len() } else { 0 }).sum();
            let sel = if i > 0 && same_arc(&s.sel, &h[i - 1].sel) { 0 } else { s.sel.as_ref().map_or(0, |g| g.len() * 5) };
            let keep = if i > 0 && same_arc(&s.keep, &h[i - 1].keep) { 0 } else { s.keep.as_ref().map_or(0, |g| g.len() * 5) };
            masks + sel + keep
        })
        .sum()
}

pub struct AppState(pub Mutex<Core>);

impl AppState {
    pub fn new() -> Self {
        AppState(Mutex::new(Core {
            all_threads: threads::polyneon(),
            config: Config::load(),
            source: None,
            objects: vec![],
            seg_key: None,
            sel_ver: 0,
            layers: vec![Layer::original()],
            design: Design::default(),
            project_path: None,
            history: vec![],
            hpos: 0,
        }))
    }
}

impl Core {
    fn usable_threads(&self) -> Vec<Thread> {
        let owned: Vec<Thread> =
            self.all_threads.iter().filter(|t| self.config.owned.contains(&t.code)).cloned().collect();
        if owned.is_empty() { self.all_threads.clone() } else { owned }
    }

    fn thread(&self, code: &str) -> Option<Thread> {
        self.all_threads.iter().find(|t| t.code == code).cloned()
    }

    /// Zapisuje stan po zmianie jako krok cofania. Kolejne zmiany ustawień w krótkim odstępie
    /// (przeciąganie suwaka) scalają się w jeden krok.
    fn commit(&mut self, label: &'static str, p: &Params) {
        let Some(src) = &self.source else { return };
        if label == PARAMS_STEP && self.history.get(self.hpos).is_some_and(|t| t.params == *p) {
            return;
        }
        let snap = Snap {
            label,
            at: Instant::now(),
            params: p.clone(),
            objects: self.objects.clone(),
            layers: self.layers.clone(),
            seg_key: self.seg_key.clone(),
            sel: src.sel.clone(),
            keep: src.keep.clone(),
            masked: src.masked.clone(),
            sel_ver: self.sel_ver,
        };
        self.history.truncate(self.hpos + 1);
        let merge = [PARAMS_STEP, "Zmiana obiektu"].contains(&label)
            && self.history.len() > 1
            && self.history.last().is_some_and(|t| t.label == label && t.at.elapsed().as_millis() < 800);
        if merge {
            *self.history.last_mut().unwrap() = snap;
        } else {
            self.history.push(snap);
        }
        let max = self.config.undo_steps.max(1) + 1;
        while self.history.len() > max || (self.history.len() > 2 && history_bytes(&self.history) > UNDO_MAX_BYTES) {
            self.history.remove(0);
        }
        self.hpos = self.history.len() - 1;
    }
}

// ---------- typy wymieniane z interfejsem ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Params {
    pub width_mm: f32,
    pub colors: usize,
    pub remove_bg: bool,
    pub bg_rgb: [u8; 3],
    pub bg_tol: f32,
    pub detail_mm: f32,
    pub spacing: f32,
    pub stitch_len: f32,
    pub pull_comp: f32,
    pub underlay: bool,
}

impl Params {
    fn photo(&self) -> PhotoParams {
        PhotoParams {
            width_mm: self.width_mm,
            colors: self.colors,
            remove_bg: self.remove_bg,
            bg_rgb: self.bg_rgb,
            bg_tol: self.bg_tol,
            detail_mm: self.detail_mm,
        }
    }

    fn stitch(&self) -> StitchParams {
        StitchParams { spacing: self.spacing, stitch_len: self.stitch_len, pull_comp: self.pull_comp, underlay: self.underlay }
    }
}

#[derive(Serialize)]
pub struct ThreadInfo {
    code: String,
    name: String,
    rgb: [u8; 3],
}

impl From<&Thread> for ThreadInfo {
    fn from(t: &Thread) -> Self {
        Self { code: t.code.clone(), name: t.name.clone(), rgb: t.rgb }
    }
}

#[derive(Serialize)]
pub struct SourceInfo {
    name: String,
    is_svg: bool,
    /// Podgląd oryginału (data URL).
    image: String,
    bg_rgb: [u8; 3],
    /// Ustawiony, gdy otwarto plik projektu.
    project: Option<ProjectInfo>,
}

#[derive(Serialize)]
pub struct ProjectInfo {
    file: String,
    params: Params,
    ui: serde_json::Value,
    overlay: Option<String>,
}

#[derive(Serialize)]
pub struct ObjInfo {
    name: String,
    layer: u32,
    thread: ThreadInfo,
    visible: bool,
    kind: &'static str,
    kinds: Vec<&'static str>,
    angle: f32,
    width: Option<f32>,
    stitches: usize,
    bbox: [f32; 4],
}

#[derive(Serialize)]
pub struct BlockInfo {
    rgb: [u8; 3],
    /// Ciągi ściegów: [x0, y0, x1, y1, ...] w mm.
    runs: Vec<Vec<f32>>,
}

#[derive(Serialize)]
pub struct Output {
    objects: Vec<ObjInfo>,
    layers: Vec<Layer>,
    blocks: Vec<BlockInfo>,
    threads: Vec<ThreadInfo>,
    flat: Option<FlatImage>,
    /// Proporcje motywu h/w (dla wysokości przy danej szerokości).
    aspect: f32,
    stitches: usize,
    trims: usize,
    colors: usize,
    width_mm: f32,
    height_mm: f32,
    minutes: f32,
}

#[derive(Serialize)]
pub struct FlatImage {
    url: String,
    origin: [f32; 2],
    size_mm: [f32; 2],
}

#[derive(Deserialize, Default)]
pub struct ObjPatch {
    visible: Option<bool>,
    thread_code: Option<String>,
    kind: Option<String>,
    angle: Option<f32>,
    width: Option<f32>,
}

fn png_url(img: &RgbaImage) -> String {
    let mut buf = Vec::new();
    let enc = image::codecs::png::PngEncoder::new_with_quality(
        &mut buf,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Adaptive,
    );
    img.write_with_encoder(enc).expect("PNG");
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(buf))
}

fn aspect(core: &Core, p: &Params) -> f32 {
    match &core.source {
        Some(Source { svg: Some(tree), .. }) => {
            let (_, _, w, h) = vector::bbox(tree);
            h / w
        }
        Some(s) => {
            let (x0, y0, x1, y1) = photo::foreground_bbox(s.work_img(), &p.photo());
            (y1 - y0).max(1) as f32 / (x1 - x0).max(1) as f32
        }
        None => 1.0,
    }
}

/// Klucz ustawień segmentacji — obiekty liczone są od nowa tylko, gdy się zmieni.
fn seg_key(src: &Source, p: &Params, sel_ver: u32) -> String {
    if src.svg.is_some() { format!("svg|{}", p.width_mm) } else { format!("{:?}|{}", p.photo(), sel_ver) }
}

fn decode_source(bytes: &[u8], is_svg: bool) -> Res<(RgbaImage, Option<usvg::Tree>)> {
    Ok(if is_svg {
        let tree = vector::load(bytes)?;
        (vector::render_preview(&tree, 1600), Some(tree))
    } else {
        (image::load_from_memory(bytes).map_err(|e| e.to_string())?.to_rgba8(), None)
    })
}

fn preview_url(img: &RgbaImage) -> String {
    let m = img.width().max(img.height());
    if m > 1600 {
        png_url(&image::imageops::thumbnail(img, img.width() * 1600 / m, img.height() * 1600 / m))
    } else {
        png_url(img)
    }
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Przelicza ściegi (i obiekty, jeśli zmieniły się ustawienia segmentacji) i zwraca wszystko dla interfejsu.
fn recompute(core: &mut Core, p: &Params) -> Output {
    if let Some(src) = &core.source {
        let key = seg_key(src, p, core.sel_ver);
        if core.seg_key.as_deref() != Some(&key) {
            let threads = core.usable_threads();
            let mut fresh = match &src.svg {
                Some(tree) => vector::segment(tree, p.width_mm, &threads),
                None => photo::segment(src.work_img(), &p.photo(), &threads),
            };
            let (old, mut custom): (Vec<Object>, Vec<Object>) = std::mem::take(&mut core.objects).into_iter().partition(|o| o.layer == 0);
            objects::carry_edits(&mut fresh, &old);
            fresh.append(&mut custom);
            core.objects = fresh;
            core.seg_key = Some(key);
        }
    }
    order_by_layers(core);
    core.design = objects::stitch(&mut core.objects, p.stitch());
    output(core, p)
}

/// Obiekty w kolejności warstw (stabilnie) + ukrycie obiektów z ukrytych warstw.
fn order_by_layers(core: &mut Core) {
    let pos = |id: u32| core.layers.iter().position(|l| l.id == id).unwrap_or(0);
    let hidden: Vec<u32> = core.layers.iter().filter(|l| !l.visible).map(|l| l.id).collect();
    let mut objs = std::mem::take(&mut core.objects);
    objs.sort_by_key(|o| pos(o.layer));
    for o in &mut objs {
        o.layer_hidden = hidden.contains(&o.layer);
    }
    core.objects = objs;
}

fn output(core: &Core, p: &Params) -> Output {
    let s = core.design.stats();
    let blocks = core
        .design
        .blocks
        .iter()
        .map(|b| {
            let mut runs: Vec<Vec<f32>> = Vec::new();
            let mut cur: Vec<f32> = Vec::new();
            for pt in &b.points {
                if pt.kind != Move::Stitch && cur.len() >= 4 {
                    runs.push(std::mem::take(&mut cur));
                } else if pt.kind != Move::Stitch {
                    cur.clear();
                }
                cur.extend([pt.x, pt.y]);
            }
            if cur.len() >= 4 {
                runs.push(cur);
            }
            BlockInfo { rgb: b.thread.rgb, runs }
        })
        .collect();
    let flat = (!core.objects.is_empty()).then(|| {
        let (img, (ox, oy)) = objects::render_flat(&core.objects, FLAT_PPM);
        FlatImage {
            origin: [ox, oy],
            size_mm: [img.width() as f32 / FLAT_PPM, img.height() as f32 / FLAT_PPM],
            url: png_url(&img),
        }
    });
    Output {
        objects: core
            .objects
            .iter()
            .map(|o| ObjInfo {
                name: o.name.clone(),
                layer: o.layer,
                thread: (&o.thread).into(),
                visible: o.visible,
                kind: o.kind.name(),
                kinds: Kind::options(&o.geom).iter().map(|k| k.name()).collect(),
                angle: o.angle,
                width: match o.geom {
                    Geom::Line { width, .. } => Some(width),
                    Geom::Region(_) => None,
                },
                stitches: o.stitches,
                bbox: [o.bbox.0, o.bbox.1, o.bbox.2, o.bbox.3],
            })
            .collect(),
        layers: core.layers.clone(),
        blocks,
        threads: core.design.blocks.iter().map(|b| (&b.thread).into()).collect(),
        flat,
        aspect: aspect(core, p),
        stitches: s.stitches,
        trims: s.trims,
        colors: s.colors,
        width_mm: s.width_mm,
        height_mm: s.height_mm,
        minutes: s.minutes,
    }
}

type Res<T> = Result<T, String>;

fn lock(state: &AppState) -> std::sync::MutexGuard<'_, Core> {
    state.0.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- komendy ----------

#[tauri::command]
pub async fn open_file(state: tauri::State<'_, AppState>, path: Option<String>) -> Res<Option<SourceInfo>> {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => match rfd::FileDialog::new()
            .add_filter("Projekty, obrazy i SVG", &[project::EXT, "haft", "png", "jpg", "jpeg", "bmp", "webp", "svg"])
            .pick_file()
        {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(project::EXT) || e.eq_ignore_ascii_case("haft")) {
        return load_project(&mut lock(&state), path).map(Some);
    }
    let is_svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let (img, svg) = decode_source(&bytes, is_svg)?;
    let info = SourceInfo { name: file_name(&path), is_svg, image: preview_url(&img), bg_rgb: photo::guess_background(&img), project: None };
    let mut core = lock(&state);
    core.source = Some(Source { path, bytes, img, svg, sel: None, keep: None, masked: None });
    core.objects.clear();
    core.layers = vec![Layer::original()];
    core.seg_key = None;
    core.design = Design::default();
    core.project_path = None;
    core.history.clear();
    core.hpos = 0;
    Ok(Some(info))
}

fn load_project(core: &mut Core, path: PathBuf) -> Res<SourceInfo> {
    let raw = std::fs::read(&path).map_err(|e| e.to_string())?;
    let pr: Project = serde_json::from_slice(&raw).map_err(|e| format!("to nie jest poprawny plik projektu ({e})"))?;
    if pr.format != project::FORMAT && pr.format != project::FORMAT_OLD {
        return Err("to nie jest plik projektu Stitchforge".into());
    }
    if pr.version > project::VERSION {
        return Err("projekt zapisany w nowszej wersji programu".into());
    }
    let sd = pr.source.ok_or("projekty bez obrazu nie są jeszcze obsługiwane")?;
    let bytes = project::unb64(&sd.data)?;
    let (img, svg) = decode_source(&bytes, sd.svg)?;
    let sel = match &pr.selection {
        Some(s) => Some(project::gray_from_b64(s)?).filter(|g| g.dimensions() == img.dimensions()).map(Arc::new),
        None => None,
    };
    let mut objects = Vec::new();
    for o in pr.objects {
        objects.extend(o.into_object()?);
    }
    let keep = match &pr.keep {
        Some(s) => Some(project::gray_from_b64(s)?).filter(|g| g.dimensions() == img.dimensions()).map(Arc::new),
        None => None,
    };
    let overlay = sel.as_ref().map(|s| png_url(&select::overlay(s, 1600)));
    let mut src = Source { path: PathBuf::from(&sd.name), bytes, img, svg, sel, keep, masked: None };
    src.refresh();
    let info = SourceInfo {
        name: sd.name.clone(),
        is_svg: sd.svg,
        image: preview_url(&src.edited()),
        bg_rgb: pr.params.bg_rgb,
        project: Some(ProjectInfo { file: file_name(&path), params: pr.params.clone(), ui: pr.ui, overlay }),
    };
    // Obiekty z pliku są aktualne dla zapisanych ustawień — bez ponownej segmentacji.
    core.seg_key = Some(seg_key(&src, &pr.params, 0));
    core.sel_ver = 0;
    core.source = Some(src);
    core.objects = objects;
    core.layers = if pr.layers.iter().any(|l| l.raster) { pr.layers } else { vec![Layer::original()] };
    core.design = Design::default();
    core.project_path = Some(path);
    core.history.clear();
    core.hpos = 0;
    Ok(info)
}

/// Zapis projektu .sfg. Bez `save_as` nadpisuje ostatnio użyty plik projektu.
/// Zwraca nazwę pliku albo None, gdy anulowano.
#[tauri::command]
pub async fn save_project(state: tauri::State<'_, AppState>, params: Params, ui: serde_json::Value, save_as: bool) -> Res<Option<String>> {
    let mut core = lock(&state);
    let src = core.source.as_ref().ok_or("brak projektu do zapisania")?;
    let path = match (&core.project_path, save_as) {
        (Some(p), false) => p.clone(),
        _ => match save_dialog(&stem(&core), project::EXT) {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    let pr = Project {
        format: project::FORMAT.into(),
        version: project::VERSION,
        params,
        ui,
        source: Some(project::SourceData { name: file_name(&src.path), svg: src.svg.is_some(), data: project::b64(&src.bytes) }),
        selection: src.sel.as_deref().map(project::gray_to_b64),
        keep: src.keep.as_deref().map(project::gray_to_b64),
        objects: core.objects.iter().map(ObjData::from).collect(),
        layers: core.layers.clone(),
    };
    let json = serde_json::to_vec(&pr).map_err(|e| e.to_string())?;
    // Najpierw plik tymczasowy, potem podmiana — przerwany zapis nie niszczy poprzedniej wersji.
    let tmp = path.with_extension("sfg.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let name = file_name(&path);
    core.project_path = Some(path);
    Ok(Some(name))
}

/// Proporcje motywu h/w przy danych ustawieniach tła (do „Dopasuj do tamborka”).
#[tauri::command]
pub async fn get_aspect(state: tauri::State<'_, AppState>, params: Params) -> Res<f32> {
    Ok(aspect(&lock(&state), &params))
}

#[tauri::command]
pub async fn update(state: tauri::State<'_, AppState>, params: Params) -> Res<Output> {
    let mut core = lock(&state);
    let out = recompute(&mut core, &params);
    core.commit(PARAMS_STEP, &params);
    Ok(out)
}

/// Widoczność wszystkich obiektów naraz (ukryj zaznaczony / pozostałe / pokaż wszystkie).
#[tauri::command]
pub async fn set_visibility(state: tauri::State<'_, AppState>, params: Params, visible: Vec<bool>) -> Res<Output> {
    let mut core = lock(&state);
    for (o, v) in core.objects.iter_mut().zip(visible) {
        o.visible = v;
    }
    let out = recompute(&mut core, &params);
    core.commit("Widoczność", &params);
    Ok(out)
}

#[derive(Serialize)]
pub struct UndoResult {
    params: Params,
    overlay: Option<String>,
    /// Nowy podgląd oryginału, gdy krok zmienił jego edycję.
    image: Option<String>,
    output: Output,
    /// Nazwa cofniętego / ponowionego kroku.
    label: &'static str,
}

/// dir: -1 cofnij, +1 ponów. None, gdy nie ma dokąd.
#[tauri::command]
pub async fn undo(state: tauri::State<'_, AppState>, dir: i32) -> Res<Option<UndoResult>> {
    let mut core = lock(&state);
    let i = core.hpos as i64 + dir as i64;
    if core.source.is_none() || i < 0 || i >= core.history.len() as i64 {
        return Ok(None);
    }
    let i = i as usize;
    let label = core.history[if dir < 0 { core.hpos } else { i }].label;
    let s = core.history[i].clone();
    core.hpos = i;
    core.objects = s.objects;
    core.layers = s.layers;
    core.seg_key = s.seg_key;
    core.sel_ver = s.sel_ver;
    let src = core.source.as_mut().unwrap();
    let image_changed = !same_arc(&src.keep, &s.keep);
    src.sel = s.sel;
    src.keep = s.keep;
    src.masked = s.masked;
    let overlay = src.sel.as_ref().map(|g| png_url(&select::overlay(g, 1600)));
    let image = image_changed.then(|| preview_url(&src.edited()));
    let output = recompute(&mut core, &s.params);
    Ok(Some(UndoResult { params: s.params, overlay, image, output, label }))
}

#[tauri::command]
pub async fn edit_object(state: tauri::State<'_, AppState>, params: Params, index: usize, patch: ObjPatch) -> Res<Output> {
    let mut core = lock(&state);
    let thread = patch.thread_code.as_deref().and_then(|c| core.thread(c));
    let o = core.objects.get_mut(index).ok_or("brak obiektu")?;
    if let Some(v) = patch.visible {
        o.visible = v;
    }
    if let Some(t) = thread {
        o.thread = t;
    }
    if let Some(k) = patch.kind.as_deref().and_then(Kind::from_name) {
        if Kind::options(&o.geom).contains(&k) {
            o.kind = k;
        }
    }
    if let Some(a) = patch.angle {
        o.angle = a;
    }
    if let Some(w) = patch.width {
        if let Geom::Line { width, .. } = &mut o.geom {
            *width = w;
        }
    }
    let out = recompute(&mut core, &params);
    core.commit("Zmiana obiektu", &params);
    Ok(out)
}

/// dir: -1 wcześniej, +1 później, 0 usuń.
#[tauri::command]
pub async fn move_object(state: tauri::State<'_, AppState>, params: Params, index: usize, dir: i32) -> Res<Output> {
    let mut core = lock(&state);
    let n = core.objects.len();
    match dir {
        0 if index < n => {
            core.objects.remove(index);
        }
        // Przeniesienie o `dir` pozycji (±1 strzałkami, dowolnie przeciąganiem).
        _ if index < n => {
            // Tylko w obrębie warstwy obiektu.
            let l = core.objects[index].layer;
            let first = core.objects.iter().position(|o| o.layer == l).unwrap();
            let last = core.objects.iter().rposition(|o| o.layer == l).unwrap();
            let to = (index as i64 + dir as i64).clamp(first as i64, last as i64) as usize;
            let o = core.objects.remove(index);
            core.objects.insert(to, o);
        }
        _ => {}
    }
    let out = recompute(&mut core, &params);
    core.commit(if dir == 0 { "Usunięcie obiektu" } else { "Kolejność" }, &params);
    Ok(out)
}

/// Warstwy. op: "add" (nowa warstwa haftu za `id`, zwraca ją jako ostatnio dodaną), "remove" (z obiektami; nie Oryginał),
/// "up" / "down" (kolejność szycia), "visible" (przełącza), "rename" (`name`).
#[tauri::command]
pub async fn layer_op(state: tauri::State<'_, AppState>, params: Params, op: String, id: u32, name: Option<String>) -> Res<Output> {
    let mut core = lock(&state);
    let i = core.layers.iter().position(|l| l.id == id);
    let label = match (op.as_str(), i) {
        ("add", _) => {
            let nid = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
            let at = i.map_or(core.layers.len(), |i| i + 1);
            core.layers.insert(at, Layer { id: nid, name: name.unwrap_or_else(|| format!("Warstwa {nid}")), visible: true, raster: false });
            "Nowa warstwa"
        }
        ("remove", Some(i)) if !core.layers[i].raster => {
            core.layers.remove(i);
            core.objects.retain(|o| o.layer != id);
            "Usunięcie warstwy"
        }
        ("up", Some(i)) if i > 0 => {
            core.layers.swap(i, i - 1);
            "Kolejność warstw"
        }
        ("down", Some(i)) if i + 1 < core.layers.len() => {
            core.layers.swap(i, i + 1);
            "Kolejność warstw"
        }
        ("visible", Some(i)) => {
            core.layers[i].visible = !core.layers[i].visible;
            "Widoczność warstwy"
        }
        ("rename", Some(i)) => {
            core.layers[i].name = name.filter(|n| !n.trim().is_empty()).ok_or("pusta nazwa")?;
            "Nazwa warstwy"
        }
        _ => return Ok(recompute(&mut core, &params)),
    };
    let out = recompute(&mut core, &params);
    core.commit(label, &params);
    Ok(out)
}

/// Rozdzielczość maski obszarów rysowanych ręcznie (px na mm).
const DRAW_PPM: f32 = 10.0;

#[derive(Serialize)]
pub struct AddResult {
    /// Indeks nowego obiektu na liście.
    index: Option<usize>,
    /// Warstwa, do której trafił (nowa, gdy rysowano na Oryginale).
    layer: u32,
    output: Output,
}

/// Nowy obiekt narysowany ręcznie. kind: "running" | "satin" (łamana, `width` mm) | "fill" (wielokąt).
/// pts w mm. Na warstwie Oryginał nie rysujemy — wtedy powstaje nowa warstwa haftu.
#[tauri::command]
pub async fn add_object(
    state: tauri::State<'_, AppState>,
    params: Params,
    layer: u32,
    kind: String,
    pts: Vec<[f32; 2]>,
    width: f32,
    thread: String,
) -> Res<AddResult> {
    let mut core = lock(&state);
    let th = core.thread(&thread).or_else(|| core.usable_threads().into_iter().next()).ok_or("brak nici")?;
    let layer = match core.layers.iter().find(|l| l.id == layer && !l.raster) {
        Some(l) => l.id,
        None => {
            let id = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
            core.layers.push(Layer { id, name: format!("Warstwa {id}"), visible: true, raster: false });
            id
        }
    };
    let n = core.objects.iter().filter(|o| o.layer == layer).count() + 1;
    let line: Vec<(f32, f32)> = pts.iter().map(|p| (p[0], p[1])).collect();
    let obj = match kind.as_str() {
        "running" => Object::line(format!("Ścieg prosty {n}"), th, line, 0.4),
        "satin" => Object::line(format!("Satyna {n}"), th, line, width.max(1.2)),
        "fill" if pts.len() >= 3 => {
            let (x0, y0) = pts.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p[0]), a.1.min(p[1])));
            let (x1, y1) = pts.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p[0]), a.1.max(p[1])));
            let (w, h) = (((x1 - x0) * DRAW_PPM).ceil() as u32 + 2, ((y1 - y0) * DRAW_PPM).ceil() as u32 + 2);
            let px: Vec<[f32; 2]> = pts.iter().map(|p| [(p[0] - x0) * DRAW_PPM + 1.0, (p[1] - y0) * DRAW_PPM + 1.0]).collect();
            let g = select::lasso(w, h, &px);
            let mut m = Mask::new(w as usize, h as usize, DRAW_PPM);
            (m.ox, m.oy) = (x0 - 1.0 / DRAW_PPM, y0 - 1.0 / DRAW_PPM);
            for (d, p) in m.data.iter_mut().zip(g.pixels()) {
                *d = p[0] > 0;
            }
            Object::region(format!("Wypełnienie {n}"), th, 45.0, m).map(|mut o| {
                o.kind = Kind::Tatami;
                o
            })
        }
        _ => None,
    };
    let Some(mut obj) = obj else {
        return Err("za mało punktów".into());
    };
    obj.layer = layer;
    core.objects.push(obj);
    let output = recompute(&mut core, &params);
    let index = core.objects.iter().rposition(|o| o.layer == layer);
    core.commit("Nowy obiekt", &params);
    Ok(AddResult { index, layer, output })
}

/// Przesuwa obiekt warstwy haftu o (dx, dy) mm; `copy` = najpierw duplikat (zwraca jego indeks).
/// Obiekty Oryginału powstają z obrazu, więc ich nie przesuwamy.
#[tauri::command]
pub async fn transform_object(state: tauri::State<'_, AppState>, params: Params, index: usize, dx: f32, dy: f32, copy: bool) -> Res<AddResult> {
    let mut core = lock(&state);
    let o = core.objects.get(index).ok_or("brak obiektu")?;
    if o.layer == 0 {
        return Err("obiekty Oryginału tworzą się z obrazu — przesuwać można obiekty z warstw haftu".into());
    }
    let layer = o.layer;
    let index = if copy {
        let mut c = o.clone();
        c.name = format!("{} kopia", c.name);
        core.objects.insert(index + 1, c);
        index + 1
    } else {
        index
    };
    core.objects[index].translate(dx, dy);
    let output = recompute(&mut core, &params);
    core.commit(if copy { "Duplikat" } else { "Przesunięcie" }, &params);
    Ok(AddResult { index: Some(index), layer, output })
}

/// Najwyższy widoczny obiekt pod punktem (mm).
#[tauri::command]
pub async fn pick(state: tauri::State<'_, AppState>, x: f32, y: f32) -> Res<Option<usize>> {
    Ok(lock(&state).objects.iter().rposition(|o| o.shown() && o.hit(x, y)))
}

/// Kolor oryginału w punkcie (ułamki szerokości/wysokości).
#[tauri::command]
pub async fn sample_color(state: tauri::State<'_, AppState>, fx: f32, fy: f32) -> Res<[u8; 3]> {
    let core = lock(&state);
    let img = &core.source.as_ref().ok_or("brak obrazu")?.img;
    let x = ((fx.clamp(0.0, 0.999)) * img.width() as f32) as u32;
    let y = ((fy.clamp(0.0, 0.999)) * img.height() as f32) as u32;
    let p = img.get_pixel(x, y);
    Ok([p[0], p[1], p[2]])
}

/// Zaznaczenie na oryginale. op: "wand" (pts = [[fx, fy]], tol) | "lasso" (pts w ułamkach obrazu) | "invert" | "clear".
/// mode: "replace" | "add" | "sub". Zwraca nakładkę do podglądu (None = nic nie zaznaczono) i przeliczony wzór.
#[derive(Serialize)]
pub struct SelResult {
    overlay: Option<String>,
    output: Output,
}

#[tauri::command]
pub async fn select(
    state: tauri::State<'_, AppState>,
    params: Params,
    op: String,
    pts: Vec<[f32; 2]>,
    tol: f32,
    mode: String,
) -> Res<SelResult> {
    let mut core = lock(&state);
    let src = core.source.as_mut().filter(|s| s.svg.is_none()).ok_or("brak zdjęcia")?;
    let (w, h) = src.img.dimensions();
    let px = |p: [f32; 2]| [p[0].clamp(0.0, 1.0) * w as f32, p[1].clamp(0.0, 1.0) * h as f32];
    let mode = match mode.as_str() {
        "add" => Mode::Add,
        "sub" => Mode::Sub,
        _ => Mode::Replace,
    };
    let fresh = match op.as_str() {
        "wand" => {
            let [x, y] = px(*pts.first().ok_or("brak punktu")?);
            Some(select::wand(&src.img, (x as u32).min(w - 1), (y as u32).min(h - 1), tol))
        }
        "lasso" if pts.len() >= 3 => Some(select::lasso(w, h, &pts.iter().map(|&p| px(p)).collect::<Vec<_>>())),
        _ => None,
    };
    match (op.as_str(), fresh) {
        (_, Some(f)) => src.sel = Some(Arc::new(select::combine(src.sel.as_deref(), f, mode))),
        ("invert", _) => {
            let mut sel = src.sel.as_deref().cloned().unwrap_or_else(|| GrayImage::from_pixel(w, h, image::Luma([255])));
            select::invert(&mut sel);
            src.sel = Some(Arc::new(sel));
        }
        ("clear", _) => src.sel = None,
        _ => {}
    }
    src.refresh();
    let overlay = src.sel.as_ref().map(|s| png_url(&select::overlay(s, 1600)));
    core.sel_ver += 1;
    let output = recompute(&mut core, &params);
    core.commit("Zaznaczenie", &params);
    Ok(SelResult { overlay, output })
}

#[derive(Serialize)]
pub struct EditResult {
    /// Podgląd oryginału po edycji.
    image: String,
    overlay: Option<String>,
    output: Output,
}

/// Edycja oryginału (wymazywanie pikseli). op:
/// "erase_sel" / "restore_sel" — zaznaczony obszar (potem zaznaczenie znika),
/// "erase_color" — wszystkie piksele w kolorze tła z `params` (bg_rgb, bg_tol),
/// "brush" — pędzel: pts (ułamki obrazu), radius (ułamek szerokości), mode "erase" | "restore",
/// "reset" — przywraca cały oryginał.
#[tauri::command]
pub async fn edit_image(
    state: tauri::State<'_, AppState>,
    params: Params,
    op: String,
    pts: Vec<[f32; 2]>,
    radius: f32,
    mode: String,
) -> Res<EditResult> {
    let mut core = lock(&state);
    let src = core.source.as_mut().filter(|s| s.svg.is_none()).ok_or("brak zdjęcia")?;
    let (w, h) = src.img.dimensions();
    let (region, restore) = match op.as_str() {
        "erase_sel" | "restore_sel" => (Some(src.sel.take().ok_or("najpierw zaznacz obszar")?.as_ref().clone()), op == "restore_sel"),
        "erase_color" => (Some(select::color_key(&src.img, params.bg_rgb, params.bg_tol)), false),
        "brush" => {
            let px: Vec<[f32; 2]> = pts.iter().map(|p| [p[0] * w as f32, p[1] * h as f32]).collect();
            (Some(select::brush(w, h, &px, (radius * w as f32).max(0.5))), mode == "restore")
        }
        "reset" => {
            src.keep = None;
            (None, false)
        }
        _ => return Err(format!("nieznana operacja {op}")),
    };
    if let Some(r) = region {
        src.keep = match (&src.keep, restore) {
            (None, true) => None,
            (k, _) => Some(Arc::new(select::combine(k.as_deref(), r, if restore { Mode::Add } else { Mode::Sub }))),
        };
        // Nic nie wymazane → bez maski.
        if src.keep.as_ref().is_some_and(|k| k.pixels().all(|p| p[0] == 255)) {
            src.keep = None;
        }
    }
    src.refresh();
    let image = preview_url(&src.edited());
    let overlay = src.sel.as_ref().map(|s| png_url(&select::overlay(s, 1600)));
    core.sel_ver += 1;
    let output = recompute(&mut core, &params);
    core.commit("Edycja obrazu", &params);
    Ok(EditResult { image, overlay, output })
}

#[derive(Serialize)]
pub struct ThreadsInfo {
    all: Vec<ThreadInfo>,
    owned: Vec<String>,
}

#[tauri::command]
pub async fn get_threads(state: tauri::State<'_, AppState>) -> Res<ThreadsInfo> {
    let core = lock(&state);
    Ok(ThreadsInfo { all: core.all_threads.iter().map(Into::into).collect(), owned: core.config.owned.clone() })
}

#[tauri::command]
pub async fn set_owned(state: tauri::State<'_, AppState>, codes: Vec<String>) -> Res<()> {
    let mut core = lock(&state);
    core.config.owned = codes;
    core.config.save();
    core.seg_key = None; // inna paleta → obiekty od nowa
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct Settings {
    rate_per_1000: f32,
    base_price: f32,
    css_px_per_mm: Option<f32>,
    undo_steps: usize,
    ui: serde_json::Value,
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, AppState>) -> Res<Settings> {
    let c = &lock(&state).config;
    Ok(Settings {
        rate_per_1000: c.rate_per_1000,
        base_price: c.base_price,
        css_px_per_mm: c.css_px_per_mm,
        undo_steps: c.undo_steps,
        ui: c.ui.clone(),
    })
}

#[tauri::command]
pub async fn set_settings(state: tauri::State<'_, AppState>, settings: Settings) -> Res<()> {
    let mut core = lock(&state);
    core.config.rate_per_1000 = settings.rate_per_1000;
    core.config.base_price = settings.base_price;
    core.config.css_px_per_mm = settings.css_px_per_mm;
    core.config.undo_steps = settings.undo_steps.clamp(1, 1000);
    core.config.ui = settings.ui;
    core.config.save();
    Ok(())
}

fn stem(core: &Core) -> String {
    core.source
        .as_ref()
        .and_then(|s| s.path.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "projekt".into())
}

fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{name}.{ext}")).save_file()
}

/// Zapis: kind = "pes" | "png" | "card" | "cutout" (oryginał po edycji, PNG z przezroczystością). Zwraca ścieżkę albo None, gdy anulowano.
#[tauri::command]
pub async fn save(state: tauri::State<'_, AppState>, kind: String, fabric: [u8; 3]) -> Res<Option<String>> {
    let core = lock(&state);
    let stem = stem(&core);
    if kind == "cutout" {
        let src = core.source.as_ref().filter(|s| s.svg.is_none()).ok_or("brak zdjęcia")?;
        let Some(path) = save_dialog(&format!("{stem}_bez_tla"), "png") else { return Ok(None) };
        src.edited().save(&path).map_err(|e| e.to_string())?;
        return Ok(Some(path.display().to_string()));
    }
    if core.design.blocks.is_empty() {
        return Err("Brak wzoru do zapisania".into());
    }
    let (name, ext) = match kind.as_str() {
        "pes" => (stem.clone(), "pes"),
        "png" => (format!("{stem}_podglad"), "png"),
        _ => (format!("{stem}_karta"), "txt"),
    };
    let Some(path) = save_dialog(&name, ext) else { return Ok(None) };
    match kind.as_str() {
        "pes" => std::fs::write(&path, pes::write_pes(&core.design, &stem)).map_err(|e| e.to_string())?,
        "png" => render::render(&core.design, Some(fabric), 12.0).0.save(&path).map_err(|e| e.to_string())?,
        _ => {
            let s = core.design.stats();
            let price = core.config.base_price + s.stitches as f32 / 1000.0 * core.config.rate_per_1000;
            let mut txt = format!(
                "Karta haftu: {stem}\nRozmiar: {:.0} × {:.0} mm\nŚciegi: {}\nKolory: {}\nObcięcia nici: {}\nCzas haftu: ~{:.0} min\nCena: {:.2} zł\n\nKolejność nici (Madeira Polyneon):\n",
                s.width_mm, s.height_mm, s.stitches, s.colors, s.trims, s.minutes, price
            );
            for (i, b) in core.design.blocks.iter().enumerate() {
                txt += &format!("{}. {} {}\n", i + 1, b.thread.code, b.thread.name);
            }
            std::fs::write(&path, txt).map_err(|e| e.to_string())?;
        }
    }
    Ok(Some(path.display().to_string()))
}

/// Plik podany przy uruchomieniu (np. „Otwórz za pomocą”).
#[tauri::command]
pub fn startup_file() -> Option<String> {
    std::env::args().nth(1).filter(|a| !a.starts_with("--"))
}
