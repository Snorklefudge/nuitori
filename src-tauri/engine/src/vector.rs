//! SVG → obiekty. Wypełnienia → obszary (maski), obrysy → linie (ścieg prosty / satyna).
//! Tekst jest zamieniany na krzywe przez usvg (czcionki systemowe). Zakryte części są wycinane.

use crate::fill::Mask;
use crate::objects::{nearest_thread, remove_hidden, Object};
use crate::threads::Thread;
use image::RgbaImage;
use resvg::{tiny_skia, usvg};
use usvg::tiny_skia_path::PathSegment;

const PPM: f32 = 10.0;
const CURVE_STEPS: usize = 16;
/// Zakładka pod obiektem leżącym wyżej, żeby nie było szpar.
const OVERLAP_MM: f32 = 0.4;

type Poly = Vec<(f32, f32)>;

pub fn load(data: &[u8]) -> Result<usvg::Tree, String> {
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    usvg::Tree::from_data(data, &opt).map_err(|e| e.to_string())
}

/// Prostokąt rysunku w jednostkach SVG: (x, y, w, h).
pub fn bbox(tree: &usvg::Tree) -> (f32, f32, f32, f32) {
    match tree.root().abs_bounding_box() {
        Some(b) => (b.x(), b.y(), b.width().max(1e-3), b.height().max(1e-3)),
        None => (0.0, 0.0, tree.size().width(), tree.size().height()),
    }
}

/// Render SVG do podglądu „Oryginał” (dłuższy bok = max_px).
pub fn render_preview(tree: &usvg::Tree, max_px: u32) -> RgbaImage {
    let (x, y, w, h) = bbox(tree);
    let s = max_px as f32 / w.max(h);
    let (pw, ph) = (((w * s) as u32).max(1), ((h * s) as u32).max(1));
    let mut pixmap = tiny_skia::Pixmap::new(pw, ph).unwrap();
    pixmap.fill(tiny_skia::Color::WHITE);
    let ts = tiny_skia::Transform::from_row(s, 0.0, 0.0, s, -x * s, -y * s);
    resvg::render(tree, ts, &mut pixmap.as_mut());
    let mut img = RgbaImage::from_raw(pw, ph, pixmap.take()).unwrap();
    img.pixels_mut().for_each(|p| p[3] = 255);
    img
}

pub fn segment(tree: &usvg::Tree, width_mm: f32, threads: &[Thread]) -> Vec<Object> {
    let (bx, by, bw, _) = bbox(tree);
    let scale = width_mm / bw;
    let mut out = Vec::new();
    let ctx = Ctx { to_mm: &|x, y| ((x - bx) * scale, (y - by) * scale), scale, threads };
    collect(tree.root(), &ctx, "", &mut out);
    remove_hidden(&mut out, OVERLAP_MM);
    out.retain(|o| o.bbox.2 > o.bbox.0);
    out
}

struct Ctx<'a> {
    to_mm: &'a dyn Fn(f32, f32) -> (f32, f32),
    scale: f32,
    threads: &'a [Thread],
}

fn collect(group: &usvg::Group, ctx: &Ctx, label: &str, out: &mut Vec<Object>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect(g, ctx, label, out),
            usvg::Node::Text(t) => collect(t.flattened(), ctx, "Text", out),
            usvg::Node::Path(path) if path.is_visible() => {
                let ts = path.abs_transform();
                let subpaths = flatten(path.data(), ts, ctx.to_mm);
                let n = out.len() + 1;
                if let Some(f) = path.fill() {
                    let t = ctx.threads[nearest_thread(paint_rgb(f.paint()), ctx.threads)].clone();
                    let polys: Vec<Poly> = subpaths.iter().map(|(p, _)| p.clone()).collect();
                    let name = if label.is_empty() { format!("Shape {n}") } else { format!("{label} {n}") };
                    if let Some(mask) = rasterize(&polys, f.rule() == usvg::FillRule::EvenOdd) {
                        out.extend(Object::region(name, t, 45.0, mask));
                    }
                }
                if let Some(s) = path.stroke() {
                    let t = ctx.threads[nearest_thread(paint_rgb(s.paint()), ctx.threads)].clone();
                    let width = s.width().get() * (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt() * ctx.scale;
                    for (mut pts, closed) in subpaths {
                        if closed {
                            pts.push(pts[0]);
                        }
                        out.extend(Object::line(format!("Line {}", out.len() + 1), t.clone(), pts, width));
                    }
                }
            }
            _ => {}
        }
    }
}

fn paint_rgb(paint: &usvg::Paint) -> [u8; 3] {
    let c = match paint {
        usvg::Paint::Color(c) => Some(*c),
        usvg::Paint::LinearGradient(g) => g.stops().first().map(|s| s.color()),
        usvg::Paint::RadialGradient(g) => g.stops().first().map(|s| s.color()),
        usvg::Paint::Pattern(_) => None,
    };
    c.map_or([128, 128, 128], |c| [c.red, c.green, c.blue])
}

/// Krzywe → łamane w mm. Zwraca (punkty, czy_zamknięta) dla każdej podścieżki.
pub(crate) fn flatten(path: &usvg::tiny_skia_path::Path, ts: tiny_skia::Transform, to_mm: &dyn Fn(f32, f32) -> (f32, f32)) -> Vec<(Poly, bool)> {
    let tf = |x: f32, y: f32| to_mm(ts.sx * x + ts.kx * y + ts.tx, ts.ky * x + ts.sy * y + ts.ty);
    let mut out: Vec<(Poly, bool)> = Vec::new();
    let mut cur: Poly = Vec::new();
    let mut last = (0.0f32, 0.0f32);
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                if cur.len() > 1 {
                    out.push((std::mem::take(&mut cur), false));
                }
                cur = vec![tf(p.x, p.y)];
                last = (p.x, p.y);
            }
            PathSegment::LineTo(p) => {
                cur.push(tf(p.x, p.y));
                last = (p.x, p.y);
            }
            PathSegment::QuadTo(c, p) => {
                for i in 1..=CURVE_STEPS {
                    let t = i as f32 / CURVE_STEPS as f32;
                    let u = 1.0 - t;
                    let (a, b, d) = (u * u, 2.0 * u * t, t * t);
                    cur.push(tf(a * last.0 + b * c.x + d * p.x, a * last.1 + b * c.y + d * p.y));
                }
                last = (p.x, p.y);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                for i in 1..=CURVE_STEPS {
                    let t = i as f32 / CURVE_STEPS as f32;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    cur.push(tf(a * last.0 + b * c1.x + c * c2.x + d * p.x, a * last.1 + b * c1.y + c * c2.y + d * p.y));
                }
                last = (p.x, p.y);
            }
            PathSegment::Close => {
                if cur.len() > 1 {
                    let first = cur[0];
                    out.push((std::mem::take(&mut cur), true));
                    cur = vec![first];
                }
            }
        }
    }
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// Wielokąty → maska (reguła nonzero albo evenodd), w obrębie ich prostokąta.
pub fn rasterize(polys: &[Poly], even_odd: bool) -> Option<Mask> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in polys.iter().flatten() {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (w, h) = (((x1 - x0) * PPM).ceil() as usize + 1, ((y1 - y0) * PPM).ceil() as usize + 1);
    let mut mask = Mask::new(w, h, PPM);
    (mask.ox, mask.oy) = (x0, y0);
    let mut xs: Vec<(f32, i32)> = Vec::new();
    for row in 0..h {
        let y = y0 + (row as f32 + 0.5) / PPM;
        xs.clear();
        for poly in polys {
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                if (a.1 <= y) != (b.1 <= y) {
                    let x = a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0);
                    xs.push((x, if b.1 > a.1 { 1 } else { -1 }));
                }
            }
        }
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        for k in 0..xs.len().saturating_sub(1) {
            wind += xs[k].1;
            let inside = if even_odd { k % 2 == 0 } else { wind != 0 };
            if inside {
                let c0 = ((xs[k].0 - x0) * PPM).round().max(0.0) as usize;
                let c1 = (((xs[k + 1].0 - x0) * PPM).round() as usize).min(w);
                for c in c0..c1 {
                    mask.data[row * w + c] = true;
                }
            }
        }
    }
    mask.any().then_some(mask)
}
