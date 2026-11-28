//! Obiekty haftu: obszary (maski) i linie, każdy z własną nicią i typem ściegu.
//! Zdjęcie i SVG są najpierw zamieniane na obiekty, potem obiekty na ściegi.

use crate::design::{ColorBlock, Design};
use crate::fill::{running, satin, tatami, FillParams, Mask, PathBuilder};
use crate::regions::{components, contour, max_half_width, satin_region};
use crate::threads::{dist2, to_lab, Thread};
use image::{Rgba, RgbaImage};

#[derive(Clone)]
pub enum Geom {
    Region(Mask),
    Line { pts: Vec<(f32, f32)>, width: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Wąskie części satyną (po szkielecie), szerokie tatami.
    Auto,
    Tatami,
    /// Rzędy równoległe do brzegu.
    Contour,
    /// Tatami z gęstością malejącą w kierunku kąta.
    Gradient,
    /// Losowe długości i postrzępione krawędzie.
    Fur,
    /// Rzadka kratka (lekkie tło).
    Cross,
    Satin,
    Running,
}

const KIND_NAMES: [(Kind, &str); 8] = [
    (Kind::Auto, "auto"),
    (Kind::Tatami, "tatami"),
    (Kind::Contour, "contour"),
    (Kind::Gradient, "gradient"),
    (Kind::Fur, "fur"),
    (Kind::Cross, "cross"),
    (Kind::Satin, "satin"),
    (Kind::Running, "running"),
];

impl Kind {
    /// Nazwa używana w interfejsie i w pliku projektu.
    pub fn name(self) -> &'static str {
        KIND_NAMES.iter().find(|(k, _)| *k == self).map_or("tatami", |(_, n)| n)
    }

    pub fn from_name(s: &str) -> Option<Kind> {
        KIND_NAMES.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
    }

    /// Rodzaje ściegu dostępne dla danej geometrii.
    pub fn options(geom: &Geom) -> &'static [Kind] {
        match geom {
            Geom::Region(_) => &[Kind::Auto, Kind::Tatami, Kind::Contour, Kind::Gradient, Kind::Fur, Kind::Cross],
            Geom::Line { .. } => &[Kind::Running, Kind::Satin],
        }
    }
}

#[derive(Clone)]
pub struct Object {
    pub name: String,
    pub thread: Thread,
    pub visible: bool,
    pub kind: Kind,
    pub angle: f32,
    pub geom: Geom,
    /// (x0, y0, x1, y1) mm.
    pub bbox: (f32, f32, f32, f32),
    /// Liczba ściegów po ostatnim przeliczeniu.
    pub stitches: usize,
    /// Nić dobrana automatycznie przy tworzeniu (tożsamość obiektu przy ponownym przeliczeniu).
    pub auto_thread: Thread,
    /// Id warstwy (0 = Oryginał — obiekty tworzone automatycznie z obrazu).
    pub layer: u32,
    /// Warstwa ukryta (ustawiane przy przeliczeniu z listy warstw).
    pub layer_hidden: bool,
}

impl Object {
    /// Widoczny i na widocznej warstwie.
    pub fn shown(&self) -> bool {
        self.visible && !self.layer_hidden
    }

    pub fn region(name: String, thread: Thread, angle: f32, mask: Mask) -> Option<Self> {
        let bbox = mask_bbox(&mask)?;
        let auto_thread = thread.clone();
        Some(Self { name, thread, visible: true, kind: Kind::Auto, angle, geom: Geom::Region(mask), bbox, stitches: 0, auto_thread, layer: 0, layer_hidden: false })
    }

    pub fn line(name: String, thread: Thread, pts: Vec<(f32, f32)>, width: f32) -> Option<Self> {
        if pts.len() < 2 {
            return None;
        }
        let r = width / 2.0;
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &pts {
            b = (b.0.min(x - r), b.1.min(y - r), b.2.max(x + r), b.3.max(y + r));
        }
        let kind = if width < 1.2 { Kind::Running } else { Kind::Satin };
        let auto_thread = thread.clone();
        Some(Self { name, thread, visible: true, kind, angle: 0.0, geom: Geom::Line { pts, width }, bbox: b, stitches: 0, auto_thread, layer: 0, layer_hidden: false })
    }

    /// Przesunięcie o (dx, dy) mm.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        match &mut self.geom {
            Geom::Region(m) => {
                m.ox += dx;
                m.oy += dy;
            }
            Geom::Line { pts, .. } => pts.iter_mut().for_each(|p| *p = (p.0 + dx, p.1 + dy)),
        }
        let b = &mut self.bbox;
        *b = (b.0 + dx, b.1 + dy, b.2 + dx, b.3 + dy);
    }

    /// Czy punkt (mm) trafia w obiekt.
    pub fn hit(&self, x: f32, y: f32) -> bool {
        match &self.geom {
            Geom::Region(m) => m.get_mm(x, y),
            Geom::Line { pts, width } => pts.windows(2).any(|w| seg_dist(w[0], w[1], (x, y)) < width / 2.0 + 0.8),
        }
    }
}

fn seg_dist(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1)
}

fn mask_bbox(m: &Mask) -> Option<(f32, f32, f32, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..m.h {
        for x in 0..m.w {
            if m.data[y * m.w + x] {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x0 <= x1).then(|| {
        let s = 1.0 / m.ppm;
        (m.ox + x0 as f32 * s, m.oy + y0 as f32 * s, m.ox + (x1 + 1) as f32 * s, m.oy + (y1 + 1) as f32 * s)
    })
}

/// Globalne parametry ściegów (preset materiału).
#[derive(Clone, Copy)]
pub struct StitchParams {
    pub spacing: f32,
    pub stitch_len: f32,
    pub pull_comp: f32,
    pub underlay: bool,
}

/// Obiekty → ściegi. Kolejne obiekty tej samej nici trafiają do jednego bloku koloru.
pub fn stitch(objects: &mut [Object], p: StitchParams) -> Design {
    let mut design = Design::default();
    let mut path = PathBuilder::default();
    let mut current: Option<Thread> = None;
    for obj in objects.iter_mut() {
        obj.stitches = 0;
        if !obj.shown() {
            continue;
        }
        if current.as_ref() != Some(&obj.thread) {
            flush(&mut design, &mut path, current.take());
            current = Some(obj.thread.clone());
        }
        let before = path.pts.len();
        match (&obj.geom, obj.kind) {
            (Geom::Region(mask), kind) => region(mask, kind, obj.angle, p, &mut path),
            (Geom::Line { pts, width }, Kind::Satin) => satin(pts, *width, p.pull_comp, &mut path),
            (Geom::Line { pts, .. }, _) => running(pts, 2.5, &mut path),
        }
        obj.stitches = path.pts[before..].iter().filter(|p| p.kind == crate::design::Move::Stitch).count();
    }
    flush(&mut design, &mut path, current);
    design
}

/// Satyna dla kształtów węższych niż to (mm).
const AUTO_SATIN_MAX_W: f32 = 7.0;

fn region(mask: &Mask, kind: Kind, angle: f32, p: StitchParams, path: &mut PathBuilder) {
    let base = FillParams { angle_deg: angle, spacing: p.spacing, stitch_len: p.stitch_len, pull_comp: p.pull_comp, ..Default::default() };
    let underlay = |m: &Mask, path: &mut PathBuilder| {
        if p.underlay {
            let up = FillParams { angle_deg: angle + 90.0, spacing: 2.0, stitch_len: 3.0, ..Default::default() };
            tatami(&m.eroded(0.5), up, path);
        }
    };
    match kind {
        Kind::Auto => {
            for comp in components(mask) {
                // Satyna tylko dla wąskich i wydłużonych kształtów (litery, linie), nie dla plam.
                let w = max_half_width(&comp) * 2.0;
                let area = comp.data.iter().filter(|&&b| b).count() as f32 / (comp.ppm * comp.ppm);
                if w <= AUTO_SATIN_MAX_W && area >= 3.0 * w * w {
                    satin_region(&comp, p.pull_comp, path);
                } else {
                    underlay(&comp, path);
                    tatami(&comp, base, path);
                }
            }
        }
        Kind::Contour => {
            underlay(mask, path);
            contour(mask, p.spacing, p.stitch_len, path);
        }
        Kind::Gradient => tatami(mask, FillParams { spacing_end: p.spacing * 4.0, ..base }, path),
        Kind::Fur => tatami(
            mask,
            FillParams { spacing: p.spacing * 1.15, stitch_len: p.stitch_len * 1.3, ragged: 1.2, len_jitter: 0.8, ..base },
            path,
        ),
        Kind::Cross => {
            for a in [angle, angle + 90.0] {
                tatami(mask, FillParams { angle_deg: a, spacing: 2.0, stitch_len: 3.0, ..base }, path);
            }
        }
        _ => {
            underlay(mask, path);
            tatami(mask, base, path);
        }
    }
}

fn flush(design: &mut Design, path: &mut PathBuilder, thread: Option<Thread>) {
    if let (Some(thread), false) = (thread, path.pts.is_empty()) {
        path.finish();
        design.blocks.push(ColorBlock { thread, points: std::mem::take(&mut path.pts) });
    }
    *path = PathBuilder::default();
}

/// Wycina z obszarów części zakryte przez obszary leżące wyżej, zostawiając `overlap` mm zakładki.
pub fn remove_hidden(objects: &mut [Object], overlap: f32) {
    let covers: Vec<Option<Mask>> = objects
        .iter()
        .map(|o| match &o.geom {
            Geom::Region(m) => Some(m.eroded(overlap)),
            _ => None,
        })
        .collect();
    for i in 0..objects.len() {
        let Geom::Region(m) = &mut objects[i].geom else { continue };
        let bi = objects[i].bbox;
        let mut changed = false;
        for (j, cover) in covers.iter().enumerate().skip(i + 1) {
            let (Some(c), Some(bj)) = (cover, Some(objects[j].bbox)) else { continue };
            if bj.0 > bi.2 || bj.2 < bi.0 || bj.1 > bi.3 || bj.3 < bi.1 {
                continue;
            }
            for y in 0..m.h {
                for x in 0..m.w {
                    let k = y * m.w + x;
                    if m.data[k] && c.get_mm(m.ox + (x as f32 + 0.5) / m.ppm, m.oy + (y as f32 + 0.5) / m.ppm) {
                        m.data[k] = false;
                        changed = true;
                    }
                }
            }
        }
        if changed {
            if let Some(b) = mask_bbox(m) {
                objects[i].bbox = b;
            }
        }
    }
}

/// Granice wszystkich widocznych obiektów.
pub fn bounds(objects: &[Object]) -> Option<(f32, f32, f32, f32)> {
    objects.iter().filter(|o| o.shown()).map(|o| o.bbox).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

/// Płaski podgląd kolorów obiektów (widok „Kolory”). Zwraca obraz i jego lewy-górny róg w mm.
pub fn render_flat(objects: &[Object], ppm: f32) -> (RgbaImage, (f32, f32)) {
    let Some((l, t, r, b)) = bounds(objects) else { return (RgbaImage::new(1, 1), (0.0, 0.0)) };
    let (w, h) = (((r - l) * ppm).ceil() as u32 + 1, ((b - t) * ppm).ceil() as u32 + 1);
    let mut img = RgbaImage::new(w, h);
    for o in objects.iter().filter(|o| o.shown()) {
        let c = o.thread.rgb;
        let px = Rgba([c[0], c[1], c[2], 255]);
        match &o.geom {
            Geom::Region(m) => {
                for y in 0..h {
                    for x in 0..w {
                        if m.get_mm(l + (x as f32 + 0.5) / ppm, t + (y as f32 + 0.5) / ppm) {
                            img.put_pixel(x, y, px);
                        }
                    }
                }
            }
            Geom::Line { pts, width } => {
                let r = (width / 2.0).max(0.2) * ppm;
                for wnd in pts.windows(2) {
                    let a = ((wnd[0].0 - l) * ppm, (wnd[0].1 - t) * ppm);
                    let b = ((wnd[1].0 - l) * ppm, (wnd[1].1 - t) * ppm);
                    crate::render::line(&mut img, a, b, r, px.0);
                }
            }
        }
    }
    (img, (l, t))
}

/// Indeks najbliższej nici (Lab).
pub fn nearest_thread(rgb: [u8; 3], threads: &[Thread]) -> usize {
    let lab = to_lab(rgb);
    (0..threads.len()).min_by(|&a, &b| dist2(lab, to_lab(threads[a].rgb)).total_cmp(&dist2(lab, to_lab(threads[b].rgb)))).unwrap_or(0)
}

/// Po ponownej segmentacji przenosi ręczne zmiany na obiekty o tym samym pierwotnym kolorze
/// (k-ty obiekt danego koloru ↔ k-ty obiekt tego koloru), a nie po pozycji na liście —
/// kolejność obszarów zmienia się razem z rozmiarem.
pub fn carry_edits(new: &mut [Object], old: &[Object]) {
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for n in new.iter_mut() {
        let code = &n.auto_thread.code;
        let k = seen.entry(code.clone()).or_default();
        let Some(o) = old.iter().filter(|o| &o.auto_thread.code == code).nth(*k) else { continue };
        *k += 1;
        // Nić tylko jeśli była zmieniona ręcznie.
        if o.thread != o.auto_thread {
            n.thread = o.thread.clone();
        }
        n.visible = o.visible;
        n.angle = o.angle;
        if Kind::options(&n.geom).contains(&o.kind) {
            n.kind = o.kind;
        }
    }
}