//! Komendy Tauri wywoływane z interfejsu. Stan (źródło, obiekty, wzór) żyje w `Core`.

use stitch_engine::design::{Design, Move};
use stitch_engine::objects::{self, Geom, Kind, Object, Rail, TextSpec, Vector};
use stitch_engine::photo;
use stitch_engine::threads::{self, Thread};
use stitch_engine::select::{self, Mode};
use stitch_engine::project::{Layer, self, ObjData, Project};
use stitch_engine::{formats, render, vector};
use stitch_engine::project::Params;
use base64::Engine;
use image::{GrayImage, RgbaImage};
use resvg::usvg;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Górny limit pamięci historii cofania.
const UNDO_MAX_BYTES: usize = 512 << 20;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Kody posiadanych nici (z dowolnych katalogów). Pusto = cały aktywny katalog.
    pub owned: Vec<String>,
    /// Aktywny katalog nici (firma / seria): z niego dobierane kolory, gdy „Moje nici” są puste.
    pub catalog: String,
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
        Self { owned: vec![], catalog: threads::DEFAULT_CATALOG.into(), rate_per_1000: 2.0, base_price: 15.0, css_px_per_mm: None, undo_steps: 256, ui: serde_json::Value::Null }
    }
}

/// Własne palety nici użytkownika (.gpl) — obok ustawień, poza programem.
fn palettes_dir() -> PathBuf {
    config_path().with_file_name("palettes")
}

fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(base);
    let p = dir.join("nuitori").join("config.json");
    // Jednorazowe przeniesienie ustawień sprzed zmian nazwy.
    if !p.exists() {
        if let Some(old) = ["stitchforge", "haft"].iter().map(|d| dir.join(d).join("config.json")).find(|o| o.exists()) {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::copy(&old, &p);
        }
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
    /// Pusty projekt: obraz 1×1 przezroczysty.
    fn is_blank(&self) -> bool {
        self.img.dimensions() == (1, 1) && self.img.get_pixel(0, 0)[3] == 0
    }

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
    /// Trwa konwersja obrazu-podkładu: stany pośrednie nie trafiają do historii cofania.
    tracing: bool,
    /// Nici pliku maszyny przy zamianie wczytanych ściegów na kształty (konwersja używa tylko ich).
    trace_threads: Option<Vec<Thread>>,
    catalogs: Vec<threads::Catalog>,
    /// Nici wszystkich katalogów (wyszukiwanie po kodzie).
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
    /// Zmiany od ostatniego zapisu / otwarcia (ostrzeżenie przy zamykaniu).
    dirty: bool,
    /// Blokada kopii zapasowej tego uruchomienia i stan (czas, pozycja w historii), który już w niej jest.
    recovery_lock: Option<std::fs::File>,
    autosaved: Option<(Instant, usize)>,
    /// Skopiowane obiekty (Ctrl+C).
    clipboard: Vec<Object>,
    /// O ile przesunięte są obiekty Oryginału (środek obrazu w środku tamborka + przesunięcie obrazu).
    img_shift: (f32, f32),
    /// Obrazy-podkłady (nie szyte).
    refs: Vec<project::RefImage>,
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
    img_shift: (f32, f32),
    refs: Vec<project::RefImage>,
}

const PARAMS_STEP: &str = "Settings";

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
        let catalogs = threads::catalogs(Some(&palettes_dir()));
        AppState(Mutex::new(Core {
            tracing: false,
            trace_threads: None,
            all_threads: catalogs.iter().flat_map(|c| c.threads.iter().cloned()).collect(),
            catalogs,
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
            dirty: false,
            recovery_lock: None,
            autosaved: None,
            clipboard: vec![],
            img_shift: (0.0, 0.0),
            refs: Vec::new(),
        }))
    }
}

impl Core {
    fn usable_threads(&self) -> Vec<Thread> {
        let owned: Vec<Thread> =
            self.all_threads.iter().filter(|t| self.config.owned.contains(&t.code)).cloned().collect();
        if owned.is_empty() { self.catalog().threads.clone() } else { owned }
    }

    /// Aktywny katalog (nieznany — np. usunięty plik — to domyślny).
    fn catalog(&self) -> &threads::Catalog {
        self.catalogs.iter().find(|c| c.name == self.config.catalog).unwrap_or(&self.catalogs[0])
    }

    fn reload_catalogs(&mut self) {
        self.catalogs = threads::catalogs(Some(&palettes_dir()));
        self.all_threads = self.catalogs.iter().flat_map(|c| c.threads.iter().cloned()).collect();
    }

    fn thread(&self, code: &str) -> Option<Thread> {
        self.all_threads.iter().find(|t| t.code == code).cloned()
    }

    /// Zapisuje stan po zmianie jako krok cofania. Kolejne zmiany ustawień w krótkim odstępie
    /// (przeciąganie suwaka) scalają się w jeden krok.
    fn commit(&mut self, label: &'static str, p: &Params) {
        let Some(src) = &self.source else { return };
        if self.tracing {
            return;
        }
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
            img_shift: self.img_shift,
            refs: self.refs.clone(),
        };
        // Pierwszy krok po otwarciu to stan wyjściowy, nie zmiana.
        self.dirty |= !self.history.is_empty();
        self.history.truncate(self.hpos + 1);
        let merge = [PARAMS_STEP, "Object change", "Edit points", "Edit reference"].contains(&label)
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
    /// Brzeg obrazu w jednym kolorze — tło do usunięcia (interfejs włącza „Usuń tło”).
    #[serde(default)]
    bg_plain: bool,
    /// Pusty projekt (bez obrazu, tylko rysowanie).
    blank: bool,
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
    vector: Option<Vector>,
    thread: ThreadInfo,
    visible: bool,
    locked: bool,
    opacity: f32,
    kind: &'static str,
    kinds: Vec<&'static str>,
    angle: f32,
    width: Option<f32>,
    stitches: usize,
    bbox: [f32; 4],
    /// Napis czcionką haftu z kolorami (przełącznik „Kolory czcionki”).
    multicolor: bool,
    /// Ustawienia ściegu obiektu (nadpisania presetu).
    opts: objects::StitchOpts,
}

#[derive(Serialize)]
pub struct BlockInfo {
    rgb: [u8; 3],
    /// Ciągi ściegów: [x0, y0, x1, y1, ...] w mm.
    runs: Vec<Vec<f32>>,
    /// Obiekt każdego ciągu (-1 = nieznany, np. wczytany plik).
    objs: Vec<i32>,
}

#[derive(Serialize)]
pub struct Output {
    objects: Vec<ObjInfo>,
    layers: Vec<Layer>,
    blocks: Vec<BlockInfo>,
    threads: Vec<ThreadInfo>,
    flat: Vec<objects::FlatShape>,
    /// Proporcje motywu h/w (dla wysokości przy danej szerokości).
    aspect: f32,
    stitches: usize,
    trims: usize,
    colors: usize,
    width_mm: f32,
    height_mm: f32,
    /// Lewy górny róg haftu (mm).
    origin: (f32, f32),
    minutes: f32,
    /// Kontrola wzoru: miejsca, które wyjdą źle na maszynie.
    issues: Vec<stitch_engine::checks::Issue>,
    /// Obrazy-podkłady bez danych obrazu (te przez `ref_data`).
    refs: Vec<RefInfo>,
}

#[derive(Serialize)]
pub struct RefInfo {
    id: u32,
    name: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rot: f32,
    opacity: f32,
    visible: bool,
    locked: bool,
    layer: u32,
    top: bool,
}

#[derive(Deserialize, Default)]
pub struct ObjPatch {
    visible: Option<bool>,
    locked: Option<bool>,
    opacity: Option<f32>,
    thread_code: Option<String>,
    kind: Option<String>,
    angle: Option<f32>,
    width: Option<f32>,
    underlay: Option<stitch_engine::fill::Underlay>,
    /// ≤ 0 = wartość z presetu.
    start: Option<f32>,
    spacing: Option<f32>,
    satin_spacing: Option<f32>,
    /// < 0 = wartość z presetu.
    pull_comp: Option<f32>,
    /// Ścieg prosty: powtórzenia (1, 3, 5…).
    repeats: Option<u8>,
    /// Ścieg prosty: długość ściegu, ≤ 0 = domyślna.
    run_len: Option<f32>,
    /// Faktura, wygięcie rzędów (−100..100 %) i liczba łuków; motyw i jego wielkość (mm).
    pattern: Option<stitch_engine::fill::Pattern>,
    bend: Option<f32>,
    waves: Option<u8>,
    motif: Option<stitch_engine::motif::Motif>,
    motif_size: Option<f32>,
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
        // Podkład: cały obraz, bez przycinania tła.
        Some(s) if p.image_ref => s.work_img().height() as f32 / s.work_img().width().max(1) as f32,
        Some(s) => {
            let (x0, y0, x1, y1) = photo::foreground_bbox(s.work_img(), &p.photo());
            (y1 - y0).max(1) as f32 / (x1 - x0).max(1) as f32
        }
        None => 1.0,
    }
}

/// Klucz ustawień segmentacji — obiekty liczone są od nowa tylko, gdy się zmieni.
fn seg_key(src: &Source, p: &Params, sel_ver: u32) -> String {
    if p.image_ref {
        "ref".into()
    } else if src.svg.is_some() {
        format!("svg|{}", p.width_mm)
    } else {
        format!("{:?}|{}", p.photo(), sel_ver)
    }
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
            let threads = core.trace_threads.clone().unwrap_or_else(|| core.usable_threads());
            let mut fresh = match &src.svg {
                Some(tree) => vector::segment(tree, p.width_mm, &threads),
                _ if p.image_ref => vec![],
                None if src.is_blank() => vec![],
                None => photo::segment(src.work_img(), &p.photo(), &threads),
            };
            let (old, mut custom): (Vec<Object>, Vec<Object>) = std::mem::take(&mut core.objects).into_iter().partition(|o| o.layer == 0);
            objects::carry_edits(&mut fresh, &old);
            fresh.append(&mut custom);
            core.objects = fresh;
            core.seg_key = Some(key);
            core.img_shift = (0.0, 0.0); // świeże obiekty obrazu zaczynają się w (0, 0)
        }
        // Środek tamborka = (0, 0) świata; obraz ma w nim środek (+ przesunięcie). Narysowane obiekty stoją w miejscu.
        let h = p.width_mm * aspect(core, p);
        let want = (p.img_x - p.width_mm / 2.0, p.img_y - h / 2.0);
        let (dx, dy) = (want.0 - core.img_shift.0, want.1 - core.img_shift.1);
        if dx != 0.0 || dy != 0.0 {
            core.objects.iter_mut().filter(|o| o.layer == 0).for_each(|o| o.translate(dx, dy));
            core.img_shift = want;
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
        .enumerate()
        .map(|(bi, b)| {
            let marks = core.design.marks.get(bi).map(Vec::as_slice).unwrap_or(&[]);
            let (mut runs, mut objs): (Vec<Vec<f32>>, Vec<i32>) = (Vec::new(), Vec::new());
            let mut cur: Vec<f32> = Vec::new();
            let (mut obj, mut cur_obj, mut mi) = (-1, -1, 0);
            for (i, pt) in b.points.iter().enumerate() {
                let mut changed = false;
                while mi < marks.len() && marks[mi].0 <= i {
                    changed |= marks[mi].1 != obj;
                    obj = marks[mi].1;
                    mi += 1;
                }
                if pt.kind != Move::Stitch || (changed && cur.len() >= 4) {
                    // Skok / obcięcie kończy ciąg; nowy obiekt w środku ciągu też (koniec poprzedniego = początek nowego).
                    let tail = if pt.kind == Move::Stitch { cur[cur.len() - 2..].to_vec() } else { Vec::new() };
                    if cur.len() >= 4 {
                        runs.push(std::mem::replace(&mut cur, tail));
                        objs.push(cur_obj);
                    } else {
                        cur = tail;
                    }
                    cur_obj = obj;
                } else if cur.is_empty() {
                    cur_obj = obj;
                }
                cur.extend([(pt.x * 100.0).round() / 100.0, (pt.y * 100.0).round() / 100.0]); // 0,01 mm: krótszy JSON
            }
            if cur.len() >= 4 {
                runs.push(cur);
                objs.push(cur_obj);
            }
            BlockInfo { rgb: b.thread.rgb, runs, objs }
        })
        .collect();
    let flat = objects::flat_shapes(&core.objects);
    Output {
        objects: core
            .objects
            .iter()
            .map(|o| ObjInfo {
                name: o.name.clone(),
                layer: o.layer,
                vector: o.vector.clone(),
                thread: (&o.thread).into(),
                visible: o.visible,
                locked: o.locked,
                opacity: o.opacity,
                kind: o.kind.name(),
                kinds: o.kinds().iter().map(|k| k.name()).collect(),
                angle: o.angle,
                width: match o.geom {
                    Geom::Line { width, .. } => Some(width),
                    Geom::Region(_) | Geom::Stitches(_) => None,
                },
                stitches: o.stitches,
                multicolor: o.lettering() && o.vector.as_ref().and_then(|v| v.text.as_ref()).is_some_and(|t| stitch_engine::inkstitch::multicolor(&t.font)),
                bbox: [o.bbox.0, o.bbox.1, o.bbox.2, o.bbox.3],
                opts: o.opts,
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
        origin: core.design.bounds().map_or((0.0, 0.0), |b| (b.0, b.1)),
        minutes: s.minutes,
        issues: stitch_engine::checks::check(&core.objects, &core.design),
        refs: core.refs.iter().map(|r| RefInfo { id: r.id, name: r.name.clone(), x: r.x, y: r.y, w: r.w, h: r.w * r.aspect, rot: r.rot, opacity: r.opacity, visible: r.visible, locked: r.locked, layer: r.layer, top: r.top }).collect(),
    }
}

type Res<T> = Result<T, String>;

fn lock(state: &AppState) -> std::sync::MutexGuard<'_, Core> {
    state.0.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- komendy ----------

#[tauri::command]
/// `import`: obraz trafia do otwartego projektu jako nowy Oryginał (warstwy haftu zostają).
pub async fn open_file(state: tauri::State<'_, AppState>, path: Option<String>, import: Option<bool>, fit: Option<[f32; 2]>) -> Res<Option<SourceInfo>> {
    let path = match path {
        Some(p) => PathBuf::from(p),
        None => match rfd::FileDialog::new()
            .add_filter("Projekty, obrazy i SVG", &[project::EXT, "sfg", "haft", "png", "jpg", "jpeg", "bmp", "webp", "svg", "pes", "dst", "jef", "exp"])
            .pick_file()
        {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(project::EXT) || project::EXT_OLD.iter().any(|o| e.eq_ignore_ascii_case(o))) {
        return load_project(&mut lock(&state), path).map(Some);
    }
    if is_machine(&path) {
        // Plik maszyny otwierany = nowy pusty projekt z warstwą wczytanych ściegów.
        // Najpierw odczyt: uszkodzony plik nie może skasować otwartego projektu.
        let design = read_stitches(&path)?;
        let mut core = lock(&state);
        let info = blank_core(&mut core)?;
        core.layers.retain(|l| l.raster);
        add_stitch_layer(&mut core, &path, design);
        core.dirty = false;
        return Ok(Some(SourceInfo { name: file_name(&path), ..info }));
    }
    let is_svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        // SVG = nowy projekt z edytowalnymi kształtami (grupy → warstwy, obrazy → obiekty-obrazy).
        let mut core = lock(&state);
        let layers = read_svg(&core, &path, fit.unwrap_or([200.0, 200.0]))?;
        let info = blank_core(&mut core)?;
        core.layers.retain(|l| l.raster);
        add_svg_layers(&mut core, &path, layers);
        core.dirty = false;
        return Ok(Some(SourceInfo { name: file_name(&path), ..info }));
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let (img, svg) = decode_source(&bytes, is_svg)?;
    let info = SourceInfo { name: file_name(&path), is_svg, blank: false, image: preview_url(&img), bg_rgb: photo::guess_background(&img), bg_plain: photo::plain_background(&img, photo::guess_background(&img)), project: None };
    let mut core = lock(&state);
    let import = import.unwrap_or(false) && core.source.is_some();
    core.source = Some(Source { path, bytes, img, svg, sel: None, keep: None, masked: None });
    core.seg_key = None;
    core.design = Design::default();
    // Historia nie obejmuje obrazu — po zmianie obrazu cofanie zaczyna się od nowa.
    core.history.clear();
    core.hpos = 0;
    if import {
        core.objects.retain(|o| o.layer != 0);
        if let Some(l) = core.layers.iter_mut().find(|l| l.raster) {
            l.visible = true;
        } else {
            core.layers.insert(0, Layer::original());
        }
        core.dirty = true;
    } else {
        core.objects.clear();
        core.refs.clear();
        core.layers = vec![Layer::original()];
        core.project_path = None;
        core.dirty = false;
    }
    Ok(Some(info))
}

fn is_machine(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["pes", "dst", "jef", "exp"].contains(&e.to_ascii_lowercase().as_str()))
}

fn read_stitches(path: &std::path::Path) -> Res<Design> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    formats::read_machine(&bytes, path.extension().and_then(|e| e.to_str()).unwrap_or(""))
}

/// Nowa warstwa z plikiem maszyny: jeden obiekt „Ściegi” na blok koloru.
fn add_stitch_layer(core: &mut Core, path: &std::path::Path, design: Design) {
    let id = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
    core.layers.push(Layer { id, name: file_name(path), visible: true, raster: false, opacity: 1.0 });
    for (n, b) in design.blocks.into_iter().enumerate() {
        let name = format!("Color {} – {}", n + 1, b.thread.name);
        if let Some(mut o) = Object::stitches(name, b.thread, b.points) {
            o.layer = id;
            core.objects.push(o);
        }
    }
    core.dirty = true;
}

fn read_svg(core: &Core, path: &std::path::Path, fit: [f32; 2]) -> Res<Vec<vector::SvgLayer>> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let tree = vector::load_from(&bytes, path.parent())?;
    let layers = vector::import(&tree, fit, &core.usable_threads());
    if layers.is_empty() {
        return Err("SVG has no shapes or images".into());
    }
    Ok(layers)
}

/// Warstwy z SVG (kształty wektorowe i obrazy) dodane na wierzch projektu.
fn add_svg_layers(core: &mut Core, path: &std::path::Path, layers: Vec<vector::SvgLayer>) {
    let single = layers.len() == 1;
    for l in layers {
        let id = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let name = if single { file_name(path) } else { l.name };
        core.layers.push(Layer { id, name, visible: true, raster: false, opacity: 1.0 });
        for mut o in l.objects {
            o.layer = id;
            core.objects.push(o);
        }
        for im in l.images {
            let rid = core.refs.iter().map(|r| r.id).max().map_or(1, |m| m + 1);
            let data = format!("data:{};base64,{}", im.mime, base64::engine::general_purpose::STANDARD.encode(&im.data));
            core.refs.push(project::RefImage { id: rid, name: im.name, data: Arc::new(data), aspect: im.aspect, x: im.x, y: im.y, w: im.w, rot: im.rot, opacity: 1.0, visible: true, locked: false, layer: id, top: false });
        }
    }
    core.dirty = true;
}

/// SVG dodany do otwartego projektu: nowe warstwy z kształtami.
#[tauri::command]
pub async fn import_svg(state: tauri::State<'_, AppState>, params: Params, path: String, fit: [f32; 2]) -> Res<Output> {
    let mut core = lock(&state);
    let path = std::path::Path::new(&path);
    let layers = read_svg(&core, path, fit)?;
    add_svg_layers(&mut core, path, layers);
    let out = recompute(&mut core, &params);
    core.commit("Import SVG", &params);
    Ok(out)
}

/// Plik maszyny (PES, DST) dodany do otwartego projektu jako nowa warstwa.
#[tauri::command]
pub async fn import_stitches(state: tauri::State<'_, AppState>, params: Params, path: String) -> Res<Output> {
    let mut core = lock(&state);
    let path = std::path::Path::new(&path);
    let design = read_stitches(path)?;
    add_stitch_layer(&mut core, path, design);
    let out = recompute(&mut core, &params);
    core.commit("Import stitches", &params);
    Ok(out)
}

fn load_project(core: &mut Core, path: PathBuf) -> Res<SourceInfo> {
    let raw = std::fs::read(&path).map_err(|e| e.to_string())?;
    let pr: Project = serde_json::from_slice(&raw).map_err(|e| format!("to nie jest poprawny plik projektu ({e})"))?;
    if pr.format != project::FORMAT && !project::FORMAT_OLD.contains(&pr.format.as_str()) {
        return Err("to nie jest plik projektu Nuitori".into());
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
        blank: src.is_blank(),
        image: if src.is_blank() { String::new() } else { preview_url(&src.edited()) },
        bg_rgb: pr.params.bg_rgb,
        bg_plain: false,
        project: Some(ProjectInfo { file: file_name(&path), params: pr.params.clone(), ui: pr.ui, overlay }),
    };
    // Obiekty z pliku są aktualne dla zapisanych ustawień — bez ponownej segmentacji.
    core.seg_key = Some(seg_key(&src, &pr.params, 0));
    core.sel_ver = 0;
    core.source = Some(src);
    core.objects = objects;
    core.layers = if pr.layers.iter().any(|l| l.raster) { pr.layers } else { vec![Layer::original()] };
    core.refs = pr.refs;
    core.design = Design::default();
    core.project_path = Some(path);
    core.history.clear();
    core.hpos = 0;
    core.dirty = false;
    // Obiekty z pliku stoją już tam, gdzie były zapisane (img_shift z pliku albo stary układ).
    let h = pr.params.width_mm * aspect(core, &pr.params);
    let shift = (pr.params.img_x - pr.params.width_mm / 2.0, pr.params.img_y - h / 2.0);
    if pr.version < 2 {
        // Wersja 1: wszystko w układzie obrazu (0..W) — przenosimy do układu tamborka.
        core.objects.iter_mut().for_each(|o| o.translate(shift.0 - pr.params.img_x, shift.1 - pr.params.img_y));
    }
    core.img_shift = shift;
    Ok(info)
}

/// Zapis projektu .nui. Bez `save_as` nadpisuje ostatnio użyty plik projektu.
/// Zwraca nazwę pliku albo None, gdy anulowano.
#[tauri::command]
pub async fn save_project(state: tauri::State<'_, AppState>, params: Params, ui: serde_json::Value, save_as: bool, path: Option<String>) -> Res<Option<String>> {
    let mut core = lock(&state);
    core.source.as_ref().ok_or("brak projektu do zapisania")?;
    // `path` podaje tylko automatyzacja (testy, przykładowe projekty); interfejs pyta oknem.
    let path = match path.map(PathBuf::from).or_else(|| core.project_path.clone().filter(|_| !save_as)) {
        Some(p) => p,
        None => match save_dialog(&stem(&core), project::EXT) {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    write_project(&core, params, ui, &path)?;
    let name = file_name(&path);
    core.project_path = Some(path);
    core.dirty = false;
    core.drop_recovery();
    Ok(Some(name))
}

fn write_project(core: &Core, params: Params, ui: serde_json::Value, path: &std::path::Path) -> Res<()> {
    let src = core.source.as_ref().ok_or("brak projektu do zapisania")?;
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
        refs: core.refs.clone(),
    };
    let json = serde_json::to_vec(&pr).map_err(|e| e.to_string())?;
    // Najpierw plik tymczasowy, potem podmiana — przerwany zapis nie niszczy poprzedniej wersji.
    let tmp = path.with_extension("nui.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

// ---------- autozapis ----------

/// Kopie niezapisanych projektów. Każde uruchomienie programu ma swój plik `<pid>.nui` i trzyma blokadę `<pid>.lock`:
/// plik, którego blokadę da się założyć, zostawił program zamknięty awaryjnie.
fn recovery_dir() -> PathBuf {
    config_path().with_file_name("recovery")
}

impl Core {
    fn recovery_file(&self) -> PathBuf {
        recovery_dir().join(format!("{}.{}", std::process::id(), project::EXT))
    }

    /// Projekt zapisany, zamknięty albo porzucony świadomie: kopia niepotrzebna.
    fn drop_recovery(&mut self) {
        if self.recovery_lock.take().is_some() {
            let _ = std::fs::remove_file(self.recovery_file());
            let _ = std::fs::remove_file(self.recovery_file().with_extension("lock"));
        }
        self.autosaved = None;
    }

    fn lock_recovery(&mut self) -> Res<()> {
        if self.recovery_lock.is_none() {
            std::fs::create_dir_all(recovery_dir()).map_err(|e| e.to_string())?;
            let f = std::fs::File::create(self.recovery_file().with_extension("lock")).map_err(|e| e.to_string())?;
            f.try_lock().map_err(|e| e.to_string())?;
            self.recovery_lock = Some(f);
        }
        Ok(())
    }
}

/// Kopia niezapisanego projektu, jeśli od ostatniej coś się zmieniło. true = zapisano.
#[tauri::command]
pub async fn autosave(state: tauri::State<'_, AppState>, params: Params, mut ui: serde_json::Value) -> Res<bool> {
    let mut core = lock(&state);
    let now = core.history.get(core.hpos).map(|h| (h.at, core.hpos));
    if !core.dirty || core.tracing || core.source.is_none() || now.is_none() || core.autosaved == now {
        return Ok(false);
    }
    core.lock_recovery()?;
    if let (Some(p), Some(o)) = (&core.project_path, ui.as_object_mut()) {
        o.insert("recoveredFrom".into(), p.to_string_lossy().into());
    }
    write_project(&core, params, ui, &core.recovery_file())?;
    core.autosaved = now;
    Ok(true)
}

#[derive(Serialize)]
pub struct Recovery {
    path: String,
    name: String,
    /// Ile minut temu powstała kopia.
    minutes: u64,
}

/// Kopie zostawione przez programy, które zamknęły się awaryjnie (najnowsza pierwsza).
#[tauri::command]
pub async fn recoveries() -> Vec<Recovery> {
    let Ok(dir) = std::fs::read_dir(recovery_dir()) else { return vec![] };
    let mut v: Vec<Recovery> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == project::EXT)).filter(|p| {
        // Brak pliku blokady też oznacza, że właściciela nie ma.
        std::fs::File::open(p.with_extension("lock")).map_or(true, |f| f.try_lock().is_ok())
    }).filter_map(|p| {
        let pr: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).ok()?).ok()?;
        let from = pr["ui"]["recoveredFrom"].as_str().map(|s| file_name(std::path::Path::new(s)));
        let minutes = std::fs::metadata(&p).ok()?.modified().ok()?.elapsed().map_or(0, |d| d.as_secs() / 60);
        Some(Recovery { name: from.unwrap_or_default(), minutes, path: p.to_string_lossy().into() })
    }).collect();
    v.sort_by_key(|r| r.minutes);
    v
}

/// Otwiera kopię jako niezapisany projekt (Ctrl+S zapisze do pierwotnego pliku) albo ją usuwa.
#[tauri::command]
pub async fn recover(state: tauri::State<'_, AppState>, path: String, open: bool) -> Res<Option<SourceInfo>> {
    let path = PathBuf::from(path);
    if path.parent() != Some(&recovery_dir()) {
        return Err("to nie jest kopia zapasowa programu".into());
    }
    let old_lock = path.with_extension("lock");
    let info = if open {
        let mut core = lock(&state);
        let mut info = load_project(&mut core, path.clone())?;
        let from = info.project.as_ref().and_then(|p| p.ui["recoveredFrom"].as_str()).map(PathBuf::from);
        if let Some(p) = &mut info.project {
            p.file = from.as_deref().map(file_name).unwrap_or_default();
        }
        core.project_path = from;
        core.dirty = true;
        // Kopia przechodzi na własność tego uruchomienia: kolejna awaria też jej nie zgubi.
        core.lock_recovery()?;
        std::fs::rename(&path, core.recovery_file()).map_err(|e| e.to_string())?;
        if old_lock == core.recovery_file().with_extension("lock") {
            return Ok(Some(info));
        }
        Some(info)
    } else {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        None
    };
    let _ = std::fs::remove_file(old_lock);
    Ok(info)
}

/// Porzucone zmiany („Nie zapisuj”): bez pytania o odzyskanie przy następnym starcie.
#[tauri::command]
pub async fn discard_recovery(state: tauri::State<'_, AppState>) -> Res<()> {
    lock(&state).drop_recovery();
    Ok(())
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
    core.commit("Visibility", &params);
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
    core.dirty = true;
    core.objects = s.objects;
    core.layers = s.layers;
    core.seg_key = s.seg_key;
    core.sel_ver = s.sel_ver;
    core.img_shift = s.img_shift;
    core.refs = s.refs;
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
/// `more`: pozostałe zaznaczone obiekty — ta sama zmiana dla wszystkich (rodzaj ściegu tylko tam, gdzie jest dostępny).
pub async fn edit_object(state: tauri::State<'_, AppState>, params: Params, index: usize, patch: ObjPatch, more: Option<Vec<usize>>) -> Res<Output> {
    let mut core = lock(&state);
    let thread = patch.thread_code.as_deref().and_then(|c| core.thread(c));
    core.objects.get(index).ok_or("brak obiektu")?;
    for i in std::iter::once(index).chain(more.unwrap_or_default()) {
        if let Some(o) = core.objects.get_mut(i) {
            apply_patch(o, &patch, thread.clone());
        }
    }
    let out = recompute(&mut core, &params);
    core.commit("Object change", &params);
    Ok(out)
}

fn apply_patch(o: &mut Object, patch: &ObjPatch, thread: Option<Thread>) {
    if let Some(v) = patch.visible {
        o.visible = v;
    }
    if let Some(v) = patch.locked {
        o.locked = v;
    }
    if let Some(v) = patch.opacity {
        o.opacity = v.clamp(0.05, 1.0);
    }
    if let Some(t) = thread {
        o.thread = t;
        // Napis w kolorach czcionki: wybór jednej nici = szyj całość tą nicią.
        if o.lettering() && o.parts.iter().any(|q| q.thread != o.thread) {
            if let Some(spec) = o.vector.as_mut().and_then(|v| v.text.as_mut()) {
                spec.mono = true;
            }
        }
        if o.lettering() {
            o.rebuild();
        }
    }
    if let Some(k) = patch.kind.as_deref().and_then(Kind::from_name) {
        if o.kinds().contains(&k) {
            o.kind = k;
            // Ścieg prosty / wypełnienie → satyna: linia dostaje szerokość.
            if let Some(v) = o.vector.as_mut().filter(|v| k == Kind::Satin && v.rail.is_none() && v.widths.iter().all(|&w| w <= 0.0)) {
                v.widths = vec![3.0; v.pts.len()];
            }
            // Zamknięty kształt: wypełnienie ↔ szycie po ścieżce zmienia geometrię.
            if o.vector.is_some() {
                o.rebuild();
            }
        }
    }
    if let Some(a) = patch.angle {
        o.angle = a;
    }
    if let Some(u) = patch.underlay {
        o.opts.underlay = u;
    }
    // Początek zamkniętej satyny: ułamek 0–1, ujemny = automatycznie.
    if let Some(v) = patch.start.filter(|v| v.is_finite()) {
        o.opts.start = (v >= 0.0).then_some(v.min(1.0));
    }
    if let Some(v) = patch.spacing.filter(|v| v.is_finite()) {
        o.opts.spacing = (v > 0.0).then_some(v.clamp(0.12, 5.0));
    }
    if let Some(v) = patch.satin_spacing.filter(|v| v.is_finite()) {
        o.opts.satin_spacing = (v > 0.0).then_some(v.clamp(0.12, 1.0));
    }
    if let Some(v) = patch.pull_comp.filter(|v| v.is_finite()) {
        o.opts.pull_comp = (v >= 0.0).then_some(v.min(2.0));
    }
    if let Some(r) = patch.repeats {
        o.opts.repeats = (r > 1).then_some(r.min(9) | 1); // nieparzyste: kończy się na przodzie
    }
    if let Some(v) = patch.run_len.filter(|v| v.is_finite()) {
        o.opts.run_len = (v > 0.0).then_some(v.clamp(0.8, 6.0));
    }
    if let Some(v) = patch.pattern {
        o.opts.pattern = v;
    }
    if let Some(v) = patch.bend.filter(|v| v.is_finite()) {
        o.opts.bend = v.clamp(-100.0, 100.0);
    }
    if let Some(v) = patch.waves {
        o.opts.waves = v.clamp(1, 12);
    }
    if let Some(v) = patch.motif {
        o.opts.motif = v;
    }
    if let Some(v) = patch.motif_size.filter(|v| v.is_finite()) {
        o.opts.motif_size = (v > 0.0).then_some(v.clamp(3.0, 30.0));
    }
    if let Some(w) = patch.width {
        if let Some(v) = o.vector.as_mut().filter(|v| v.rail.is_none()) {
            // Skala całego profilu (też zamknięty kształt szyty satyną po ścieżce) — zwężenia zostają.
            let max = v.widths.iter().cloned().fold(0.0f32, f32::max);
            v.widths = if max > 0.0 && v.widths.len() == v.pts.len() { v.widths.iter().map(|x| x * w / max).collect() } else { vec![w; v.pts.len()] };
            o.rebuild();
        } else if let Geom::Line { width, .. } = &mut o.geom {
            *width = w;
        }
    }
}

/// Wczytane ściegi (PES/DST): obrót / skala / lustro macierzą 2×2 wokół środka obiektu.
#[tauri::command]
pub async fn transform_stitches(state: tauri::State<'_, AppState>, params: Params, index: usize, m: [f32; 4]) -> Res<Output> {
    let mut core = lock(&state);
    let det = m[0] * m[3] - m[1] * m[2];
    if !m.iter().all(|v| v.is_finite()) || !(0.05..=400.0).contains(&det.abs()) {
        return Err("invalid transform".into());
    }
    if !core.objects.get_mut(index).is_some_and(|o| o.linear_stitches(m)) {
        return Err("not an imported stitch object".into());
    }
    let out = recompute(&mut core, &params);
    core.commit("Transform stitches", &params);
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
    core.commit(if dir == 0 { "Delete object" } else { "Order" }, &params);
    Ok(out)
}

/// Warstwy. op: "add" (nowa warstwa haftu za `id`, zwraca ją jako ostatnio dodaną), "remove" (z obiektami; nie Oryginał),
/// "up" / "down" (kolejność szycia), "visible" (przełącza), "rename" (`name`), "opacity" (`value` 0..1),
/// "merge" (rozgrupuj: obiekty i obrazy przechodzą do sąsiedniej warstwy haftu niżej — szytej wcześniej — albo wyżej).
#[tauri::command]
pub async fn layer_op(state: tauri::State<'_, AppState>, params: Params, op: String, id: u32, name: Option<String>, value: Option<f32>) -> Res<Output> {
    let mut core = lock(&state);
    let i = core.layers.iter().position(|l| l.id == id);
    let label = match (op.as_str(), i) {
        ("add", _) => {
            let nid = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
            let at = i.map_or(core.layers.len(), |i| i + 1);
            core.layers.insert(at, Layer { id: nid, name: name.unwrap_or_else(|| format!("Layer {nid}")), visible: true, raster: false, opacity: 1.0 });
            "New layer"
        }
        ("remove", Some(i)) if !core.layers[i].raster => {
            let gone = core.layers.remove(i).id;
            core.refs.retain(|r| r.layer != gone);
            core.objects.retain(|o| o.layer != id);
            "Delete layer"
        }
        ("up", Some(i)) if i > 0 => {
            core.layers.swap(i, i - 1);
            "Layer order"
        }
        ("down", Some(i)) if i + 1 < core.layers.len() => {
            core.layers.swap(i, i + 1);
            "Layer order"
        }
        ("visible", Some(i)) => {
            core.layers[i].visible = !core.layers[i].visible;
            "Layer visibility"
        }
        ("rename", Some(i)) => {
            core.layers[i].name = name.filter(|n| !n.trim().is_empty()).ok_or("pusta nazwa")?;
            "Layer name"
        }
        ("opacity", Some(i)) => {
            core.layers[i].opacity = value.ok_or("brak wartości")?.clamp(0.05, 1.0);
            "Layer opacity"
        }
        ("merge", Some(i)) if !core.layers[i].raster => {
            let into = (0..i).rev().chain(i + 1..core.layers.len()).find(|&j| !core.layers[j].raster).ok_or("brak innej warstwy haftu")?;
            let into = core.layers[into].id;
            core.layers.remove(i);
            // Na wierzch docelowej: przeniesione na koniec listy, sortowanie warstw jest stabilne.
            let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut core.objects).into_iter().partition(|o| o.layer == id);
            rest.extend(moved.into_iter().map(|mut o| { o.layer = into; o }));
            core.objects = rest;
            core.refs.iter_mut().filter(|r| r.layer == id).for_each(|r| r.layer = into);
            "Ungroup"
        }
        _ => return Ok(recompute(&mut core, &params)),
    };
    let out = recompute(&mut core, &params);
    core.commit(label, &params);
    Ok(out)
}

/// Kolejność szycia z mniejszą liczbą zmian nici (w obrębie warstw, nachodzące obiekty bez zmian).
#[tauri::command]
pub async fn optimize_order(state: tauri::State<'_, AppState>, params: Params) -> Res<Output> {
    let mut core = lock(&state);
    order_by_layers(&mut core);
    let order = objects::color_order(&core.objects);
    let mut old: Vec<Option<Object>> = std::mem::take(&mut core.objects).into_iter().map(Some).collect();
    core.objects = order.into_iter().filter_map(|i| old[i].take()).collect();
    let out = recompute(&mut core, &params);
    core.commit("Color order", &params);
    Ok(out)
}

/// „Popraw projekt”: co da się poprawić automatycznie (nic nie zmienia).
#[tauri::command]
pub async fn fix_plan(state: tauri::State<'_, AppState>, params: Params) -> Res<Vec<stitch_engine::fixes::Fix>> {
    let core = lock(&state);
    Ok(stitch_engine::fixes::plan(&core.objects, params.stitch()))
}

/// „Popraw projekt”: stosuje poprawki o podanych kodach (jeden krok cofania).
#[tauri::command]
pub async fn fix_design(state: tauri::State<'_, AppState>, params: Params, codes: Vec<String>) -> Res<Output> {
    let mut core = lock(&state);
    let done = stitch_engine::fixes::apply(&mut core.objects, &codes, params.stitch());
    let out = recompute(&mut core, &params);
    if !done.is_empty() {
        core.commit("Fix design", &params);
    }
    Ok(out)
}

/// Przenosi obiekty na inną warstwę haftu (na jej wierzch, w dotychczasowej kolejności).
/// Obiekty Oryginału zostają — są przeliczane z obrazu.
#[tauri::command]
pub async fn set_layer(state: tauri::State<'_, AppState>, params: Params, indices: Vec<usize>, layer: u32) -> Res<Output> {
    let mut core = lock(&state);
    if !core.layers.iter().any(|l| l.id == layer && !l.raster) {
        return Err("nie ma takiej warstwy haftu".into());
    }
    let pick = |i: usize, o: &Object| indices.contains(&i) && o.layer != 0;
    let (mut rest, mut moved) = (vec![], vec![]);
    for (i, o) in std::mem::take(&mut core.objects).into_iter().enumerate() {
        if pick(i, &o) { moved.push(o) } else { rest.push(o) }
    }
    rest.extend(moved.into_iter().map(|mut o| { o.layer = layer; o }));
    core.objects = rest;
    let out = recompute(&mut core, &params);
    core.commit("Move to layer", &params);
    Ok(out)
}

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
    handles: Vec<[f32; 4]>,
    types: Vec<[u8; 2]>,
    rail: Option<Rail>,
    shape: Option<serde_json::Value>,
) -> Res<AddResult> {
    let mut core = lock(&state);
    let th = core.thread(&thread).or_else(|| core.usable_threads().into_iter().next()).ok_or("no thread")?;
    let layer = target_layer(&mut core, layer);
    let n = core.objects.iter().filter(|o| o.layer == layer).count() + 1;
    let np = pts.len();
    let (name, widths, closed) = match kind.as_str() {
        "running" => (format!("Running {n}"), vec![], false),
        "satin" => (format!("Satin {n}"), vec![width.max(0.3); np], false),
        "rails" if rail.as_ref().is_some_and(|r| r.pts.len() == np) => (format!("Rail satin {n}"), vec![], false),
        "fill" => (format!("Fill {n}"), vec![], true),
        _ => return Err(format!("unknown kind {kind}")),
    };
    let rail = if kind == "rails" { rail } else { None };
    let obj = Object::from_vector(name, th, Vector { pts, widths, closed, smooth: true, handles, types, rail, subs: vec![], text: None, shape, ..Default::default() });
    push_object(&mut core, &params, layer, obj.ok_or("too few points")?)
}

/// Warstwa haftu do rysowania: podana, a gdy to Oryginał (raster) — nowa.
fn target_layer(core: &mut Core, layer: u32) -> u32 {
    match core.layers.iter().find(|l| l.id == layer && !l.raster) {
        Some(l) => l.id,
        None => {
            let id = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
            core.layers.push(Layer { id, name: format!("Layer {id}"), visible: true, raster: false, opacity: 1.0 });
            id
        }
    }
}

fn push_object(core: &mut Core, params: &Params, layer: u32, mut obj: Object) -> Res<AddResult> {
    obj.layer = layer;
    core.objects.push(obj);
    let output = recompute(core, params);
    let index = core.objects.iter().rposition(|o| o.layer == layer);
    core.commit("New object", params);
    Ok(AddResult { index, layer, output })
}

/// Rodziny czcionek systemowych (narzędzie Tekst).
#[tauri::command]
pub async fn list_fonts() -> Vec<String> {
    // Najpierw czcionki haftu Ink/Stitch (gotowe satyny), potem systemowe.
    let ink = stitch_engine::inkstitch::list().into_iter().map(|(n, _)| format!("{}{n}", stitch_engine::inkstitch::PREFIX));
    ink.chain(stitch_engine::shapes::font_families()).collect()
}

/// Tekst jako obiekt (kontury liter z dziurami), środek w (x, y) mm.
#[tauri::command]
pub async fn add_text(state: tauri::State<'_, AppState>, params: Params, layer: u32, spec: TextSpec, x: f32, y: f32, thread: String) -> Res<AddResult> {
    if spec.font.starts_with(stitch_engine::inkstitch::PREFIX) {
        let mut core = lock(&state);
        let th = core.thread(&thread).or_else(|| core.usable_threads().into_iter().next()).ok_or("no thread")?;
        let layer = target_layer(&mut core, layer);
        let obj = Object::new_lettering(text_name(&spec), th, spec, x, y)?;
        return push_object(&mut core, &params, layer, obj);
    }
    let v = stitch_engine::shapes::text_vector(&spec, x, y).ok_or("no glyphs for this text / font")?;
    let mut core = lock(&state);
    let th = core.thread(&thread).or_else(|| core.usable_threads().into_iter().next()).ok_or("no thread")?;
    let layer = target_layer(&mut core, layer);
    let mut obj = Object::from_vector(text_name(&spec), th, v).ok_or("text too small")?;
    obj.angle = 45.0;
    push_object(&mut core, &params, layer, obj)
}

/// Tekst czcionką haftu Ink/Stitch: litery jako satyny / ściegi proste na nowej warstwie (warstwa = cały napis).
fn text_name(spec: &TextSpec) -> String {
    let label: String = spec.text.lines().next().unwrap_or("").chars().take(24).collect();
    format!("Text \"{label}\"")
}

/// Kąt w (-180, 180].
fn norm_deg(a: f32) -> f32 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 { a - 360.0 } else { a }
}

/// Nowa treść / czcionka obiektu tekstowego: kształt generowany od nowa w tym samym miejscu (środek).
#[tauri::command]
pub async fn set_text(state: tauri::State<'_, AppState>, params: Params, index: usize, spec: TextSpec) -> Res<Output> {
    let mut core = lock(&state);
    let o = core.objects.get_mut(index).ok_or("no object")?;
    let mut spec = spec;
    // Obrót i skala przechodzą na nowy kształt (też przy zmianie czcionki zwykła ↔ haftu).
    let (rot, scale) = match &o.vector {
        Some(v) if o.lettering() => (-v.text.as_ref().map_or(0.0, |t| t.angle), v.scale),
        Some(v) => (v.rot, v.scale),
        None => (0.0, None),
    };
    let (cx, cy) = o.vector.as_ref().and_then(stitch_engine::shapes::center).unwrap_or(((o.bbox.0 + o.bbox.2) / 2.0, (o.bbox.1 + o.bbox.3) / 2.0));
    let v = if spec.font.starts_with(stitch_engine::inkstitch::PREFIX) {
        let mut v = o.vector.clone().filter(|_| o.lettering()).unwrap_or_else(|| stitch_engine::objects::Vector {
            pts: vec![[cx, cy]; 4], widths: vec![], closed: true, smooth: false, handles: vec![[0.0; 4]; 4], types: vec![[1, 1]; 4], rail: None, subs: vec![], text: None, ..Default::default() });
        spec.angle = (-rot).rem_euclid(360.0);
        v.scale = scale;
        v.text = Some(spec.clone());
        v
    } else {
        let mut v = stitch_engine::shapes::text_vector(&spec, cx, cy).ok_or("no glyphs for this text / font")?;
        if let Some([sx, sy]) = scale {
            v.linear(cx, cy, [sx, 0.0, 0.0, sy]);
        }
        v.rotate(cx, cy, -rot);
        (v.rot, v.scale) = (norm_deg(rot), scale);
        v
    };
    let old = o.vector.replace(v);
    if !o.rebuild() {
        o.vector = old;
        o.rebuild();
        return Err("text too small".into());
    }
    o.name = text_name(&spec);
    let out = recompute(&mut core, &params);
    core.commit("Edit text", &params);
    Ok(out)
}

/// Czy są niezapisane zmiany.
#[tauri::command]
pub async fn is_dirty(state: tauri::State<'_, AppState>) -> Res<bool> {
    let core = lock(&state);
    Ok(core.dirty && core.source.is_some())
}

/// Ctrl+C: kopia obiektów (z obrazu — od razu wypalona do edytowalnego kształtu).
#[tauri::command]
pub async fn copy_objects(state: tauri::State<'_, AppState>, indices: Vec<usize>) -> Res<usize> {
    let mut core = lock(&state);
    let clip: Vec<Object> = indices
        .iter()
        .filter_map(|&i| core.objects.get(i))
        .filter_map(|o| if o.layer == 0 { stitch_engine::shapes::bake(o) } else { Some(o.clone()) })
        .collect();
    core.clipboard = clip;
    Ok(core.clipboard.len())
}

/// Ctrl+V: wklejenie na warstwę (raster → nowa warstwa haftu); środek kopii w (x, y) mm, gdy podany, inaczej +5 mm.
#[tauri::command]
pub async fn paste_objects(state: tauri::State<'_, AppState>, params: Params, layer: u32, at: Option<[f32; 2]>) -> Res<AddResult> {
    let mut core = lock(&state);
    if core.clipboard.is_empty() {
        return Err("clipboard is empty".into());
    }
    let layer = target_layer(&mut core, layer);
    let b = core.clipboard.iter().map(|o| o.bbox).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))).unwrap();
    let (dx, dy) = match at {
        Some([x, y]) => (x - (b.0 + b.2) / 2.0, y - (b.1 + b.3) / 2.0),
        None => (5.0, 5.0),
    };
    let mut clip = core.clipboard.clone();
    for o in &mut clip {
        o.translate(dx, dy);
        o.layer = layer;
        o.visible = true;
    }
    core.objects.extend(clip);
    let output = recompute(&mut core, &params);
    // Wklejone są na końcu swojej warstwy (kolejność warstw) — zaznaczamy ostatni.
    let index = core.objects.iter().rposition(|o| o.layer == layer);
    core.commit("Paste", &params);
    Ok(AddResult { index, layer, output })
}

/// Nowy, pusty projekt — bez obrazu, tylko rysowanie.
#[tauri::command]
pub async fn new_file(state: tauri::State<'_, AppState>) -> Res<SourceInfo> {
    blank_core(&mut lock(&state))
}

fn blank_core(core: &mut Core) -> Res<SourceInfo> {
    let img = RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 0]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    core.source = Some(Source { path: PathBuf::from("untitled.png"), bytes: buf.into_inner(), img, svg: None, sel: None, keep: None, masked: None });
    core.objects.clear();
    core.refs.clear();
    core.layers = vec![Layer::original(), Layer { id: 1, name: "Layer 1".into(), visible: true, raster: false, opacity: 1.0 }];
    core.seg_key = None;
    core.design = Design::default();
    core.project_path = None;
    core.history.clear();
    core.hpos = 0;
    core.dirty = false;
    Ok(SourceInfo { name: "untitled".into(), is_svg: false, blank: true, image: String::new(), bg_rgb: [255, 255, 255], bg_plain: false, project: None })
}

/// Wypala obiekty z obrazu do nowej warstwy haftu jako edytowalne kształty; warstwa Oryginał zostaje ukryta.
#[tauri::command]
pub async fn bake(state: tauri::State<'_, AppState>, params: Params) -> Res<AddResult> {
    let mut core = lock(&state);
    let baked: Vec<Object> = core.objects.iter().filter(|o| o.layer == 0 && o.shown()).flat_map(stitch_engine::shapes::bake_all).collect();
    if baked.is_empty() {
        return Err("nothing to bake — no visible objects from the image".into());
    }
    let id = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
    let at = core.layers.iter().position(|l| l.raster).map_or(0, |i| i + 1);
    core.layers.insert(at, Layer { id, name: "Baked".into(), visible: true, raster: false, opacity: 1.0 });
    for l in core.layers.iter_mut().filter(|l| l.raster) {
        l.visible = false;
    }
    for mut o in baked {
        o.layer = id;
        core.objects.push(o);
    }
    let output = recompute(&mut core, &params);
    let index = core.objects.iter().position(|o| o.layer == id);
    core.commit("Bake image", &params);
    Ok(AddResult { index, layer: id, output })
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
        c.name = format!("{} copy", c.name);
        core.objects.insert(index + 1, c);
        index + 1
    } else {
        index
    };
    core.objects[index].translate(dx, dy);
    let output = recompute(&mut core, &params);
    core.commit(if copy { "Duplicate" } else { "Move" }, &params);
    Ok(AddResult { index: Some(index), layer, output })
}

/// Nowy kształt wektorowy obiektu (edycja punktów, szerokości, wygładzenia).
#[tauri::command]
pub async fn set_vector(state: tauri::State<'_, AppState>, params: Params, index: usize, vector: Vector, angle: Option<f32>) -> Res<Output> {
    let mut core = lock(&state);
    let o = core.objects.get_mut(index).ok_or("brak obiektu")?;
    if o.vector.is_none() {
        return Err("ten obiekt nie ma kształtu wektorowego".into());
    }
    let mut vector = vector;
    let text = o.vector.as_ref().and_then(|v| v.text.clone());
    if vector.text.is_none() {
        vector.text = text.clone();
    }
    // Napis czcionką haftu: skalowanie ramki = skala obiektu (w osiach napisu), obrót = kąt napisu.
    if o.lettering() {
        let old_scale = o.vector.as_ref().and_then(|v| v.scale).unwrap_or([1.0, 1.0]);
        let old_angle = text.as_ref().map_or(0.0, |t| t.angle);
        if let (Some((w0, h0, a0)), Some((w1, h1, a1))) = (o.vector.as_ref().and_then(objects::frame_metrics), objects::frame_metrics(&vector)) {
            let k = |n: f32, d: f32| if d > 0.01 && n > 0.01 { n / d } else { 1.0 };
            let r4 = |x: f32| (x * 10_000.0).round() / 10_000.0;
            let s = [r4(old_scale[0] * k(w1, w0)), r4(old_scale[1] * k(h1, h0))];
            vector.scale = Some(s).filter(|s| (s[0] - 1.0).abs() > 1e-4 || (s[1] - 1.0).abs() > 1e-4);
            if let Some(spec) = vector.text.as_mut() {
                // Kąt zapisany w obiekcie, nie z interfejsu: pole wysyła tę samą zmianę kilka razy (przeciąganie, zatwierdzenie) ze starym kątem.
                spec.angle = (old_angle + a1 - a0).rem_euclid(360.0);
            }
        }
    }
    // Kąt wypełnienia obraca się / odbija razem z kształtem (liczy interfejs).
    let old_angle = o.angle;
    if let Some(a) = angle.filter(|a| a.is_finite()) {
        o.angle = a.rem_euclid(180.0);
    }
    let old = o.vector.replace(vector);
    if !o.rebuild() {
        o.angle = old_angle;
        o.vector = old;
        o.rebuild();
        return Err("za mało punktów".into());
    }
    let out = recompute(&mut core, &params);
    core.commit("Edit points", &params);
    Ok(out)
}

/// Operacja logiczna na kształtach (liczy interfejs): obiekt `index` dostaje wynik, `remove` (drugi obiekt) znika. Jeden krok cofania.
#[derive(Serialize)]
pub struct BoolOut {
    index: usize,
    output: Output,
}
#[tauri::command]
pub async fn boolean_apply(state: tauri::State<'_, AppState>, params: Params, index: usize, vector: Vector, remove: Vec<usize>) -> Res<BoolOut> {
    let mut core = lock(&state);
    let o = core.objects.get_mut(index).ok_or("brak obiektu")?;
    if o.vector.is_none() {
        return Err("ten obiekt nie ma kształtu wektorowego".into());
    }
    let old = o.vector.replace(vector);
    if !o.rebuild() {
        o.vector = old;
        o.rebuild();
        return Err("wynik jest pusty".into());
    }
    let mut index = index;
    let mut remove = remove;
    remove.sort_unstable();
    remove.dedup();
    let (keep, n) = (index, core.objects.len());
    remove.retain(|&r| r != keep && r < n);
    for &r in remove.iter().rev() {
        core.objects.remove(r);
        if r < index {
            index -= 1;
        }
    }
    let output = recompute(&mut core, &params);
    core.commit("Boolean", &params);
    Ok(BoolOut { index, output })
}

/// Przekształcenie kilku obiektów naraz (G / R / S zaznaczenia) — jeden krok cofania.
/// vectors: nowe kształty wektorowe (liczy interfejs) z kątem wypełnienia; moves: reszta obiektów —
/// przekształcenie liniowe ściegów wokół ich środka (m) i przesunięcie środka (d).
#[derive(Deserialize)]
pub struct VecItem {
    index: usize,
    vector: Vector,
    angle: Option<f32>,
}
#[derive(Deserialize)]
pub struct MoveItem {
    index: usize,
    m: [f32; 4],
    d: [f32; 2],
}
#[tauri::command]
pub async fn group_apply(state: tauri::State<'_, AppState>, params: Params, vectors: Vec<VecItem>, moves: Vec<MoveItem>, refs: Vec<RefPatch>) -> Res<Output> {
    let mut core = lock(&state);
    patch_refs(&mut core, refs);
    for it in vectors {
        let Some(o) = core.objects.get_mut(it.index).filter(|o| o.vector.is_some() && o.layer != 0) else { continue };
        let old = (o.vector.replace(it.vector), o.angle);
        if let Some(a) = it.angle.filter(|a| a.is_finite()) {
            o.angle = a.rem_euclid(180.0);
        }
        if !o.rebuild() {
            (o.vector, o.angle) = old;
            o.rebuild();
        }
    }
    for it in moves {
        let Some(o) = core.objects.get_mut(it.index).filter(|o| o.layer != 0) else { continue };
        let identity = it.m == [1.0, 0.0, 0.0, 1.0];
        if !identity {
            o.linear_stitches(it.m);
        }
        o.translate(it.d[0], it.d[1]);
    }
    let out = recompute(&mut core, &params);
    core.commit("Transform", &params);
    Ok(out)
}

/// Zmiana podkładu (pola opcjonalne).
#[derive(Deserialize, Default)]
pub struct RefPatch {
    id: u32,
    x: Option<f32>,
    y: Option<f32>,
    w: Option<f32>,
    rot: Option<f32>,
    opacity: Option<f32>,
    visible: Option<bool>,
    locked: Option<bool>,
    name: Option<String>,
    layer: Option<u32>,
    top: Option<bool>,
}

fn patch_refs(core: &mut Core, patches: Vec<RefPatch>) {
    for p in patches {
        let Some(r) = core.refs.iter_mut().find(|r| r.id == p.id) else { continue };
        if let Some(v) = p.x { r.x = v; }
        if let Some(v) = p.y { r.y = v; }
        if let Some(v) = p.w { r.w = v.max(1.0); }
        if let Some(v) = p.rot { r.rot = v; }
        if let Some(v) = p.opacity { r.opacity = v.clamp(0.05, 1.0); }
        if let Some(v) = p.visible { r.visible = v; }
        if let Some(v) = p.locked { r.locked = v; }
        if let Some(v) = p.name { r.name = v; }
        if let Some(v) = p.layer { r.layer = v; }
        if let Some(v) = p.top { r.top = v; }
    }
}

fn mime_of(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("svg") => "image/svg+xml",
        _ => "image/png",
    }
}

/// Nowy obraz-podkład: z pliku (okno wyboru, gdy brak ścieżki) albo z oryginału projektu (`from_source`:
/// projekt staje się pusty — obraz przestaje być źródłem haftu). Ląduje w środku tamborka, w szerokości `w` mm.
#[tauri::command]
pub async fn add_ref(state: tauri::State<'_, AppState>, params: Params, path: Option<String>, from_source: bool, fit: [f32; 2], layer: Option<u32>) -> Res<Output> {
    let (name, bytes, mime) = if from_source {
        let core = lock(&state);
        let src = core.source.as_ref().ok_or("brak obrazu")?;
        if src.svg.is_some() {
            (file_name(&src.path), png_bytes(&src.img)?, "image/png")
        } else {
            (file_name(&src.path), src.bytes.clone(), mime_of(&src.path))
        }
    } else {
        let path = match path {
            Some(p) => PathBuf::from(p),
            None => match rfd::FileDialog::new().add_filter("Obrazy", &["png", "jpg", "jpeg", "bmp", "webp"]).pick_file() {
                Some(p) => p,
                None => return Err("cancelled".into()),
            },
        };
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        (file_name(&path), bytes, mime_of(&path))
    };
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let aspect = img.height() as f32 / img.width().max(1) as f32;
    let mut core = lock(&state);
    if from_source {
        // Obraz przestaje być źródłem haftu: obiekty z obrazu znikają, narysowane warstwy zostają.
        let refs = std::mem::take(&mut core.refs);
        let objects: Vec<Object> = std::mem::take(&mut core.objects).into_iter().filter(|o| o.layer != 0).collect();
        let layers: Vec<Layer> = core.layers.iter().filter(|l| !l.raster).cloned().collect();
        let path = core.project_path.clone();
        blank_core(&mut core)?;
        if !layers.is_empty() {
            core.layers = std::iter::once(Layer::original()).chain(layers).collect();
        }
        (core.objects, core.refs, core.project_path) = (objects, refs, path);
    }
    let w = fit[0].min(fit[1] / aspect.max(0.01)).max(5.0);
    let id = core.refs.iter().map(|r| r.id).max().map_or(1, |m| m + 1);
    let first = core.layers.iter().find(|l| !l.raster).map_or(1, |l| l.id);
    let layer = layer.filter(|&l| core.layers.iter().any(|q| q.id == l && !q.raster)).unwrap_or(first);
    let data = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes));
    core.refs.push(project::RefImage { id, name, data: Arc::new(data), aspect, x: 0.0, y: 0.0, w, rot: 0.0, opacity: 1.0, visible: true, locked: false, layer, top: false });
    let out = recompute(&mut core, &params);
    core.commit("Add reference", &params);
    Ok(out)
}

fn png_bytes(img: &RgbaImage) -> Res<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}

fn blank_source() -> Res<Source> {
    let img = RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 0]));
    Ok(Source { path: PathBuf::from("untitled.png"), bytes: png_bytes(&img)?, img, svg: None, sel: None, keep: None, masked: None })
}

/// Konwersja obrazu-podkładu na haft (jak Image Trace): obraz staje się na chwilę źródłem,
/// wynik widać na żywo w ukrytej warstwie śledzenia; `end_trace` zamienia go na obiekty albo porzuca.
#[tauri::command]
pub async fn trace_ref(state: tauri::State<'_, AppState>, id: u32) -> Res<SourceInfo> {
    let mut core = lock(&state);
    let r = core.refs.iter().find(|r| r.id == id).ok_or("no reference")?.clone();
    let b64 = r.data.split_once(',').map(|x| x.1).ok_or("bad image data")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let (img, svg) = decode_source(&bytes, false)?;
    let info = SourceInfo { name: r.name.clone(), is_svg: false, blank: false, image: preview_url(&img), bg_rgb: photo::guess_background(&img), bg_plain: photo::plain_background(&img, photo::guess_background(&img)), project: None };
    core.source = Some(Source { path: PathBuf::from(&r.name), bytes, img, svg, sel: None, keep: None, masked: None });
    core.seg_key = None;
    core.tracing = true;
    core.objects.retain(|o| o.layer != 0);
    match core.layers.iter_mut().find(|l| l.raster) {
        Some(l) => l.visible = true,
        None => core.layers.insert(0, Layer::original()),
    }
    Ok(info)
}

/// Wczytane ściegi → edytowalne kształty, krok 1: obraz płaskich kolorów (w kolejności szycia) jako podkład
/// w tym samym miejscu, ściegi ukryte. Krok 2 to zwykła konwersja obrazu (trace_ref) z Zastosuj / Anuluj.
#[tauri::command]
pub async fn stitches_to_ref(state: tauri::State<'_, AppState>, params: Params, idx: Vec<usize>) -> Res<(Output, u32)> {
    let mut core = lock(&state);
    let objs: Vec<usize> = idx.into_iter().filter(|&i| core.objects.get(i).is_some_and(|o| matches!(o.geom, Geom::Stitches(_)))).collect();
    if objs.is_empty() {
        return Err("select imported stitches first".into());
    }
    let mut sorted = objs.clone();
    sorted.sort_unstable();
    let runs: Vec<([u8; 3], Vec<Vec<(f32, f32)>>)> = sorted.iter().map(|&i| (core.objects[i].thread.rgb, core.objects[i].stitch_runs())).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in runs.iter().flat_map(|r| r.1.iter().flatten()) {
        (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1));
    }
    if x0 > x1 {
        return Err("no stitches".into());
    }
    (x0, y0, x1, y1) = (x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0);
    // 10 px na mm (do 4000 px), nić 0,5 mm; bez wygładzania — czyste kolory nici dla konwersji.
    let k = 10f32.min(4000.0 / (x1 - x0).max(y1 - y0));
    let (w, h) = (((x1 - x0) * k).ceil() as u32, ((y1 - y0) * k).ceil() as u32);
    // Tło: kolor najdalszy od wszystkich nici (konwersja usuwa je jak tło zdjęcia, biała nić zostaje).
    let dist = |a: [u8; 3], b: [u8; 3]| (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2)).sum::<i32>();
    let bg = [[255, 0, 255], [0, 255, 0], [0, 255, 255], [255, 255, 0], [0, 0, 255], [255, 255, 255], [0, 0, 0]]
        .into_iter()
        .max_by_key(|&c| runs.iter().map(|r| dist(c, r.0)).min().unwrap_or(i32::MAX))
        .unwrap();
    let mut img = RgbaImage::from_pixel(w, h, image::Rgba([bg[0], bg[1], bg[2], 0]));
    let r = 0.25 * k;
    for (rgb, rs) in &runs {
        let px = image::Rgba([rgb[0], rgb[1], rgb[2], 255]);
        for run in rs {
            for s in run.windows(2) {
                let (ax, ay, bx, by) = ((s[0].0 - x0) * k, (s[0].1 - y0) * k, (s[1].0 - x0) * k, (s[1].1 - y0) * k);
                let (dx, dy) = (bx - ax, by - ay);
                let l2 = (dx * dx + dy * dy).max(1e-6);
                let (lx, ly) = (((ax.min(bx) - r).floor().max(0.0)) as u32, ((ay.min(by) - r).floor().max(0.0)) as u32);
                let (hx, hy) = (((ax.max(bx) + r).ceil() as u32).min(w - 1), ((ay.max(by) + r).ceil() as u32).min(h - 1));
                for y in ly..=hy {
                    for x in lx..=hx {
                        let (qx, qy) = (x as f32 + 0.5, y as f32 + 0.5);
                        let t = (((qx - ax) * dx + (qy - ay) * dy) / l2).clamp(0.0, 1.0);
                        let (ex, ey) = (qx - ax - t * dx, qy - ay - t * dy);
                        if ex * ex + ey * ey <= r * r {
                            img.put_pixel(x, y, px);
                        }
                    }
                }
            }
        }
    }
    let bytes = png_bytes(&img)?;
    if let Ok(p) = std::env::var("NUI_DUMP_S2R") {
        let _ = std::fs::write(p, &bytes);
    }
    let id = core.refs.iter().map(|r| r.id).max().map_or(1, |m| m + 1);
    let layer = core.objects[sorted[0]].layer;
    let name = format!("{}.png", core.layers.iter().find(|l| l.id == layer).map_or("Stitches".into(), |l| l.name.clone()));
    let data = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes));
    core.refs.push(project::RefImage {
        id, name, data: Arc::new(data), aspect: h as f32 / w as f32, x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0, w: w as f32 / k,
        rot: 0.0, opacity: 1.0, visible: true, locked: false, layer, top: false,
    });
    let mut threads: Vec<Thread> = Vec::new();
    for &i in &sorted {
        core.objects[i].visible = false;
        let t = core.objects[i].thread.clone();
        if !threads.iter().any(|q| q.rgb == t.rgb) {
            threads.push(t);
        }
    }
    core.trace_threads = Some(threads);
    let out = recompute(&mut core, &params);
    core.commit("Stitches to shapes", &params);
    Ok((out, id))
}

/// Kształty odtworzone z wczytanych ściegów: kąt wypełnienia = przeważający kierunek oryginalnych ściegów
/// tej samej nici wewnątrz kształtu (średnia osiowa ważona długością; ściegi < 1 mm pomijane).
fn stitch_angles(baked: &mut [Object], all: &[Object]) {
    let segs: Vec<([u8; 3], f32, f32, f32, f32)> = all
        .iter()
        .filter(|o| !o.visible && matches!(o.geom, Geom::Stitches(_)))
        .flat_map(|o| {
            let rgb = o.thread.rgb;
            o.stitch_runs().into_iter().flat_map(move |r| {
                r.windows(2)
                    .filter_map(|w| {
                        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                        let l = dx.hypot(dy);
                        let a = 2.0 * dy.atan2(dx);
                        (l >= 1.0).then(|| (rgb, (w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0, l * a.cos(), l * a.sin()))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for o in baked.iter_mut().filter(|o| matches!(o.geom, Geom::Region(_)) && o.kind != Kind::Satin) {
        let b = o.bbox;
        let (mut c, mut s, mut n) = (0f32, 0f32, 0f32);
        for &(rgb, x, y, sc, ss) in &segs {
            if rgb == o.thread.rgb && x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3 && o.hit(x, y) {
                (c, s, n) = (c + sc, s + ss, n + sc.hypot(ss));
            }
        }
        // Wyraźny kierunek (nie satyna w różne strony ani mieszanina).
        if n > 0.0 && c.hypot(s) > 0.5 * n {
            o.angle = (0.5 * s.atan2(c).to_degrees()).rem_euclid(180.0);
        }
    }
}

/// Koniec śledzenia: `apply` = wynik do nowej warstwy haftu (obraz-podkład zostaje ukryty), inaczej porzucony.
#[tauri::command]
pub async fn end_trace(state: tauri::State<'_, AppState>, params: Params, id: u32, apply: bool) -> Res<AddResult> {
    let mut core = lock(&state);
    core.tracing = false;
    let from_stitches = core.trace_threads.take().is_some();
    let (mut index, mut layer) = (None, 0);
    if apply {
        let baked: Vec<Object> = core.objects.iter().filter(|o| o.layer == 0 && o.shown()).flat_map(stitch_engine::shapes::bake_all).collect();
        if baked.is_empty() {
            return Err("nothing to convert — no visible objects from the image".into());
        }
        let mut baked = baked;
        if from_stitches {
            stitch_angles(&mut baked, &core.objects);
        }
        layer = core.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let name = core.refs.iter().find(|r| r.id == id).map_or("Image".into(), |r| r.name.rsplit_once('.').map_or(r.name.clone(), |(s, _)| s.to_string()));
        core.layers.push(Layer { id: layer, name, visible: true, raster: false, opacity: 1.0 });
        for mut o in baked {
            o.layer = layer;
            core.objects.push(o);
        }
        if let Some(r) = core.refs.iter_mut().find(|r| r.id == id) {
            r.visible = false;
        }
    }
    core.objects.retain(|o| o.layer != 0);
    core.source = Some(blank_source()?);
    core.seg_key = None;
    let output = recompute(&mut core, &params);
    index = index.or(core.objects.iter().position(|o| o.layer == layer && apply));
    if apply {
        core.commit("Convert image", &params);
    }
    Ok(AddResult { index, layer, output })
}

/// Obraz podkładu (data URL) — pobierany raz, osobno od wyniku.
#[tauri::command]
pub async fn ref_data(state: tauri::State<'_, AppState>, id: u32) -> Res<String> {
    lock(&state).refs.iter().find(|r| r.id == id).map(|r| r.data.to_string()).ok_or_else(|| "no reference".into())
}

/// Zmiana podkładów (położenie, krycie, blokada…) albo `remove` — jeden krok cofania.
#[tauri::command]
pub async fn set_refs(state: tauri::State<'_, AppState>, params: Params, patches: Vec<RefPatch>, remove: Vec<u32>) -> Res<Output> {
    let mut core = lock(&state);
    patch_refs(&mut core, patches);
    core.refs.retain(|r| !remove.contains(&r.id));
    let out = recompute(&mut core, &params);
    core.commit(if remove.is_empty() { "Edit reference" } else { "Delete reference" }, &params);
    Ok(out)
}

/// Najwyższy widoczny obiekt pod punktem (mm).
#[tauri::command]
pub async fn pick(state: tauri::State<'_, AppState>, x: f32, y: f32) -> Res<Option<usize>> {
    Ok(lock(&state).objects.iter().rposition(|o| o.shown() && !o.locked && o.hit(x, y)))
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
    core.commit("Selection", &params);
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
    core.commit("Edit image", &params);
    Ok(EditResult { image, overlay, output })
}

#[derive(Serialize)]
pub struct CatalogInfo {
    name: String,
    threads: Vec<ThreadInfo>,
}

#[derive(Serialize)]
pub struct ThreadsInfo {
    catalogs: Vec<CatalogInfo>,
    /// Aktywny katalog.
    catalog: String,
    owned: Vec<String>,
}

fn threads_info(core: &Core) -> ThreadsInfo {
    ThreadsInfo {
        catalogs: core.catalogs.iter().map(|c| CatalogInfo { name: c.name.clone(), threads: c.threads.iter().map(Into::into).collect() }).collect(),
        catalog: core.catalog().name.clone(),
        owned: core.config.owned.clone(),
    }
}

#[tauri::command]
pub async fn get_threads(state: tauri::State<'_, AppState>) -> Res<ThreadsInfo> {
    Ok(threads_info(&lock(&state)))
}

#[tauri::command]
pub async fn set_catalog(state: tauri::State<'_, AppState>, name: String) -> Res<()> {
    let mut core = lock(&state);
    core.config.catalog = name;
    core.config.save();
    core.seg_key = None; // inna paleta → obiekty od nowa
    Ok(())
}

/// Dodaje własną paletę (.gpl, np. z Ink/Stitch) do folderu palet użytkownika; None = anulowane.
#[tauri::command]
pub async fn import_palette(state: tauri::State<'_, AppState>) -> Res<Option<ThreadsInfo>> {
    let Some(src) = rfd::FileDialog::new().add_filter("GIMP Palette", &["gpl"]).pick_file() else { return Ok(None) };
    let text = std::fs::read_to_string(&src).map_err(|e| e.to_string())?;
    let c = threads::catalog_from_gpl(&text, &src.file_stem().unwrap_or_default().to_string_lossy());
    if c.threads.is_empty() {
        return Err("w pliku nie ma kolorów nici (format: R G B Nazwa Numer)".into());
    }
    let dir = palettes_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::copy(&src, dir.join(src.file_name().unwrap())).map_err(|e| e.to_string())?;
    let mut core = lock(&state);
    core.reload_catalogs();
    core.config.catalog = c.name;
    core.config.save();
    core.seg_key = None;
    Ok(Some(threads_info(&core)))
}

/// Otwiera folder własnych palet w eksploratorze plików.
#[tauri::command]
pub async fn open_palettes_dir() -> Res<()> {
    let dir = palettes_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let cmd = std::process::Command::new("explorer").arg(&dir).spawn();
    #[cfg(target_os = "macos")]
    let cmd = std::process::Command::new("open").arg(&dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = std::process::Command::new("xdg-open").arg(&dir).spawn();
    cmd.map(|_| ()).map_err(|e| e.to_string())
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

/// Proponowana nazwa pliku: jak zapisany projekt, inaczej jak wczytany obraz.
fn stem(core: &Core) -> String {
    core.project_path
        .as_deref()
        .or(core.source.as_ref().map(|s| s.path.as_path()))
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "projekt".into())
}

fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{name}.{ext}")).save_file()
}

/// Zapis: kind = "pes" | "machine" (PES/DST/JEF/EXP do wyboru w oknie) | "png" | "card" | "cutout" (oryginał po edycji, PNG z przezroczystością). Zwraca ścieżkę albo None, gdy anulowano.
#[tauri::command]
/// `price`: cena sformatowana w interfejsie (waluta z ustawień) — do karty haftu.
/// `baste`: odstęp fastrygi od wzoru w mm (0 = bez).
/// `texts`: napisy szablonu 1:1 w języku programu. `image`: PNG (base64) narysowany przez widok realistyczny.
pub async fn save(state: tauri::State<'_, AppState>, kind: String, fabric: [u8; 3], price: Option<String>, texts: Option<stitch_engine::template::Texts>, image: Option<String>, path: Option<String>, baste: Option<f32>) -> Res<Option<String>> {
    let core = lock(&state);
    let stem = stem(&core);
    // Fastryga tylko w plikach dla maszyny; obrazek, karta i szablon pokazują sam haft.
    let sewn = core.design.basted(baste.unwrap_or(0.0));
    if kind == "cutout" {
        let src = core.source.as_ref().filter(|s| s.svg.is_none()).ok_or("brak zdjęcia")?;
        let Some(path) = save_dialog(&format!("{stem}_bez_tla"), "png") else { return Ok(None) };
        src.edited().save(&path).map_err(|e| e.to_string())?;
        return Ok(Some(path.display().to_string()));
    }
    if core.design.blocks.is_empty() {
        return Err("No design to save".into());
    }
    if kind == "machine" {
        let mut dlg = rfd::FileDialog::new().set_file_name(format!("{stem}.pes"));
        for (ext, label) in formats::MACHINE {
            dlg = dlg.add_filter(label, &[ext]);
        }
        let Some(path) = dlg.save_file() else { return Ok(None) };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let data = formats::write_machine(&sewn, ext, &stem).ok_or("wybierz format PES, DST, JEF albo EXP")?;
        std::fs::write(&path, data).map_err(|e| e.to_string())?;
        return Ok(Some(path.display().to_string()));
    }
    // Format wybranej maszyny (ustawienia / kreator): od razu właściwe rozszerzenie.
    if matches!(kind.as_str(), "dst" | "jef" | "exp") {
        let Some(path) = save_dialog(&stem, &kind) else { return Ok(None) };
        let data = formats::write_machine(&sewn, &kind, &stem).ok_or("nieznany format")?;
        std::fs::write(&path, data).map_err(|e| e.to_string())?;
        return Ok(Some(path.display().to_string()));
    }
    // Stały folder zamiast okna zapisu: program Brothera pokazuje zawartość wybranego folderu, więc wybiera się go raz.
    if kind == "wifi" {
        let test = path.is_some();
        let dir = path.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Documents").join("Nuitori"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join(format!("{stem}.pes"));
        std::fs::write(&file, stitch_engine::pes::write_pes(&sewn, &stem)).map_err(|e| e.to_string())?;
        if !test {
            open_transfer()?;
        }
        return Ok(Some(file.display().to_string()));
    }
    let (name, ext) = match kind.as_str() {
        "pes" => (stem.clone(), "pes"),
        "png" => (format!("{stem}_podglad"), "png"),
        "png_clear" => (format!("{stem}_bez_tla"), "png"),
        "template" => (format!("{stem}_szablon"), "pdf"),
        _ => (format!("{stem}_karta"), "txt"),
    };
    // `path` podają tylko testy; interfejs pyta oknem.
    let Some(path) = path.map(PathBuf::from).or_else(|| save_dialog(&name, ext)) else { return Ok(None) };
    match kind.as_str() {
        "pes" => std::fs::write(&path, stitch_engine::pes::write_pes(&sewn, &stem)).map_err(|e| e.to_string())?,
        "template" => std::fs::write(&path, stitch_engine::template::pdf(&core.design, &stem, &texts.unwrap_or_default())).map_err(|e| e.to_string())?,
        "png" | "png_clear" => match image {
            Some(b) => std::fs::write(&path, project::unb64(&b)?).map_err(|e| e.to_string())?,
            None => render::render(&core.design, (kind == "png").then_some(fabric), 12.0).0.save(&path).map_err(|e| e.to_string())?,
        },
        _ => {
            let s = core.design.stats();
            let price = price.unwrap_or_else(|| format!("{:.2}", core.config.base_price + s.stitches as f32 / 1000.0 * core.config.rate_per_1000));
            let mut txt = format!(
                "Embroidery card: {stem}\nSize: {:.0} x {:.0} mm\nStitches: {}\nColors: {}\nTrims: {}\nSewing time: ~{:.0} min\nPrice: {price}\n\nThread order:\n",
                s.width_mm, s.height_mm, s.stitches, s.colors, s.trims, s.minutes
            );
            for (i, b) in core.design.blocks.iter().enumerate() {
                txt += &format!("{}. {} {}\n", i + 1, b.thread.code, b.thread.name);
            }
            std::fs::write(&path, txt).map_err(|e| e.to_string())?;
        }
    }
    Ok(Some(path.display().to_string()))
}

/// Brother Design Database Transfer (wysyłanie do maszyny po Wi-Fi), jeśli jest zainstalowany.
fn transfer_exe() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|v| std::env::var(v).ok())
        .map(|d| PathBuf::from(d).join("Brother").join("Design Database Transfer").join("EmbDBT.exe")).find(|p| p.exists())
}

/// Uruchamia program Brothera, chyba że już działa.
fn open_transfer() -> Res<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let list = std::process::Command::new("tasklist").args(["/FI", "IMAGENAME eq EmbDBT.exe", "/NH"]).creation_flags(NO_WINDOW).output();
        if list.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("EmbDBT")) {
            return Ok(());
        }
    }
    let exe = transfer_exe().ok_or("Design Database Transfer is not installed")?;
    std::process::Command::new(&exe).current_dir(exe.parent().unwrap()).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn can_send() -> bool {
    transfer_exe().is_some()
}

/// Plik podany przy uruchomieniu (np. „Otwórz za pomocą”).
#[tauri::command]
pub fn startup_file() -> Option<String> {
    std::env::args().nth(1).filter(|a| !a.starts_with("--"))
}

/// Otwiera stronę w przeglądarce. Tylko stałe adresy (bez dowolnych URL z interfejsu);
/// „feedback”: nowe zgłoszenie na GitHubie z wypełnionym tytułem i treścią (`title`, `body`).
#[tauri::command]
pub async fn open_link(which: String, title: Option<String>, body: Option<String>) -> Res<()> {
    let enc = |s: &str| s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect::<String>();
    let feedback;
    let url = match which.as_str() {
        "sponsors" => "https://ko-fi.com/snorklefudge",
        "form" => "https://tally.so/r/Ger70e",
        "repo" => "https://github.com/Snorklefudge/nuitori",
        "issues" => "https://github.com/Snorklefudge/nuitori/issues",
        "feedback" => {
            feedback = format!("https://github.com/Snorklefudge/nuitori/issues/new?title={}&body={}",
                enc(title.as_deref().unwrap_or("")), enc(body.as_deref().unwrap_or("")));
            &feedback
        }
        "inkstitch" => "https://inkstitch.org/docs/install/",
        _ => return Err("nieznany link".into()),
    };
    #[cfg(windows)]
    let cmd = std::process::Command::new("explorer").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let cmd = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = std::process::Command::new("xdg-open").arg(url).spawn();
    cmd.map(|_| ()).map_err(|e| e.to_string())
}
