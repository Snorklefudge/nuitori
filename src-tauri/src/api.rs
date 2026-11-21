//! Komendy Tauri wywoływane z interfejsu. Stan (źródło, obiekty, wzór) żyje w `Core`.

use crate::design::{Design, Move};
use crate::objects::{self, Geom, Kind, Object, StitchParams};
use crate::photo::{self, PhotoParams};
use crate::threads::{self, Thread};
use crate::{pes, render, vector};
use base64::Engine;
use image::RgbaImage;
use resvg::usvg;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

const FLAT_PPM: f32 = 5.0;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Kody Madeira posiadanych nici. Pusto = wszystkie.
    pub owned: Vec<String>,
    pub rate_per_1000: f32,
    pub base_price: f32,
    /// Piksele CSS na mm (z kalibracji ekranu).
    pub css_px_per_mm: Option<f32>,
}

impl Default for Config {
    fn default() -> Self {
        Self { owned: vec![], rate_per_1000: 2.0, base_price: 15.0, css_px_per_mm: None }
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("haft").join("config.json")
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
    img: RgbaImage,
    svg: Option<usvg::Tree>,
}

pub struct Core {
    all_threads: Vec<Thread>,
    config: Config,
    source: Option<Source>,
    objects: Vec<Object>,
    seg_key: Option<String>,
    design: Design,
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
            design: Design::default(),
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
}

// ---------- typy wymieniane z interfejsem ----------

#[derive(Deserialize, Clone, Debug, PartialEq)]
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
}

#[derive(Serialize)]
pub struct ObjInfo {
    name: String,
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

const KINDS: [(Kind, &str); 8] = [
    (Kind::Auto, "auto"),
    (Kind::Tatami, "tatami"),
    (Kind::Contour, "contour"),
    (Kind::Gradient, "gradient"),
    (Kind::Fur, "fur"),
    (Kind::Cross, "cross"),
    (Kind::Satin, "satin"),
    (Kind::Running, "running"),
];

fn kind_name(k: Kind) -> &'static str {
    KINDS.iter().find(|(x, _)| *x == k).map_or("tatami", |(_, n)| n)
}

fn kind_from(s: &str) -> Option<Kind> {
    KINDS.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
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
            let (x0, y0, x1, y1) = photo::foreground_bbox(&s.img, &p.photo());
            (y1 - y0).max(1) as f32 / (x1 - x0).max(1) as f32
        }
        None => 1.0,
    }
}

/// Przelicza ściegi (i obiekty, jeśli zmieniły się ustawienia segmentacji) i zwraca wszystko dla interfejsu.
fn recompute(core: &mut Core, p: &Params) -> Output {
    if let Some(src) = &core.source {
        let key = if src.svg.is_some() { format!("svg|{}", p.width_mm) } else { format!("{:?}", p.photo()) };
        if core.seg_key.as_deref() != Some(&key) {
            let threads = core.usable_threads();
            let mut fresh = match &src.svg {
                Some(tree) => vector::segment(tree, p.width_mm, &threads),
                None => photo::segment(&src.img, &p.photo(), &threads),
            };
            objects::carry_edits(&mut fresh, &core.objects);
            core.objects = fresh;
            core.seg_key = Some(key);
        }
    }
    core.design = objects::stitch(&mut core.objects, p.stitch());
    output(core, p)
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
                thread: (&o.thread).into(),
                visible: o.visible,
                kind: kind_name(o.kind),
                kinds: Kind::options(&o.geom).iter().map(|&k| kind_name(k)).collect(),
                angle: o.angle,
                width: match o.geom {
                    Geom::Line { width, .. } => Some(width),
                    Geom::Region(_) => None,
                },
                stitches: o.stitches,
                bbox: [o.bbox.0, o.bbox.1, o.bbox.2, o.bbox.3],
            })
            .collect(),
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
            .add_filter("Obrazy i SVG", &["png", "jpg", "jpeg", "bmp", "webp", "svg"])
            .pick_file()
        {
            Some(p) => p,
            None => return Ok(None),
        },
    };
    let is_svg = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    let (img, svg) = if is_svg {
        let tree = vector::load(&std::fs::read(&path).map_err(|e| e.to_string())?)?;
        (vector::render_preview(&tree, 1600), Some(tree))
    } else {
        (image::open(&path).map_err(|e| e.to_string())?.to_rgba8(), None)
    };
    let bg_rgb = photo::guess_background(&img);
    let preview = if img.width().max(img.height()) > 1600 {
        image::imageops::thumbnail(&img, img.width() * 1600 / img.width().max(img.height()), img.height() * 1600 / img.width().max(img.height()))
    } else {
        img.clone()
    };
    let info = SourceInfo {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        is_svg,
        image: png_url(&preview),
        bg_rgb,
    };
    let mut core = lock(&state);
    core.source = Some(Source { path, img, svg });
    core.objects.clear();
    core.seg_key = None;
    core.design = Design::default();
    Ok(Some(info))
}

/// Proporcje motywu h/w przy danych ustawieniach tła (do „Dopasuj do tamborka”).
#[tauri::command]
pub async fn get_aspect(state: tauri::State<'_, AppState>, params: Params) -> Res<f32> {
    Ok(aspect(&lock(&state), &params))
}

#[tauri::command]
pub async fn update(state: tauri::State<'_, AppState>, params: Params) -> Res<Output> {
    Ok(recompute(&mut lock(&state), &params))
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
    if let Some(k) = patch.kind.as_deref().and_then(kind_from) {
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
    Ok(recompute(&mut core, &params))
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
        -1 if index > 0 && index < n => core.objects.swap(index, index - 1),
        1 if index + 1 < n => core.objects.swap(index, index + 1),
        _ => {}
    }
    Ok(recompute(&mut core, &params))
}

/// Najwyższy widoczny obiekt pod punktem (mm).
#[tauri::command]
pub async fn pick(state: tauri::State<'_, AppState>, x: f32, y: f32) -> Res<Option<usize>> {
    Ok(lock(&state).objects.iter().rposition(|o| o.visible && o.hit(x, y)))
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
}

#[tauri::command]
pub async fn get_settings(state: tauri::State<'_, AppState>) -> Res<Settings> {
    let c = &lock(&state).config;
    Ok(Settings { rate_per_1000: c.rate_per_1000, base_price: c.base_price, css_px_per_mm: c.css_px_per_mm })
}

#[tauri::command]
pub async fn set_settings(state: tauri::State<'_, AppState>, settings: Settings) -> Res<()> {
    let mut core = lock(&state);
    core.config.rate_per_1000 = settings.rate_per_1000;
    core.config.base_price = settings.base_price;
    core.config.css_px_per_mm = settings.css_px_per_mm;
    core.config.save();
    Ok(())
}

fn stem(core: &Core) -> String {
    core.source
        .as_ref()
        .and_then(|s| s.path.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "haft".into())
}

fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(format!("{name}.{ext}")).save_file()
}

/// Zapis: kind = "pes" | "png" | "card". Zwraca ścieżkę albo None, gdy anulowano.
#[tauri::command]
pub async fn save(state: tauri::State<'_, AppState>, kind: String, fabric: [u8; 3]) -> Res<Option<String>> {
    let core = lock(&state);
    if core.design.blocks.is_empty() {
        return Err("Brak wzoru do zapisania".into());
    }
    let stem = stem(&core);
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
