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
    load_from(data, None)
}

/// Jak `load`, z katalogiem pliku dla obrazów podanych ścieżką względną (`<image href="foto.jpg">`).
pub fn load_from(data: &[u8], dir: Option<&std::path::Path>) -> Result<usvg::Tree, String> {
    let mut opt = usvg::Options::default();
    opt.resources_dir = dir.map(|d| d.to_path_buf());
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

// ---- Import SVG jako edytowalne kształty (jak narysowane): grupy → warstwy, obrazy → obiekty-obrazy ----

/// Obraz osadzony w SVG: dane pliku, środek i szerokość w mm, obrót (°, przeciwnie do wskazówek zegara).
pub struct SvgImage {
    pub name: String,
    pub mime: &'static str,
    pub data: Vec<u8>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub aspect: f32,
    pub rot: f32,
}

/// Jedna warstwa z SVG (grupa najwyższego poziomu albo luźne elementy).
pub struct SvgLayer {
    pub name: String,
    pub objects: Vec<Object>,
    pub images: Vec<SvgImage>,
}

/// SVG → warstwy z kształtami wektorowymi (krzywe Béziera 1:1, edytowalne Tabem).
/// Rozmiar rzeczywisty (jednostki SVG, 96 dpi), zmniejszony do `fit` (mm), gdy się nie mieści; środek w (0, 0).
pub fn import(tree: &usvg::Tree, fit: [f32; 2], threads: &[Thread]) -> Vec<SvgLayer> {
    let (bx, by, bw, bh) = bbox(tree);
    let mm = 25.4 / 96.0;
    let scale = mm * (fit[0] / (bw * mm)).min(fit[1] / (bh * mm)).min(1.0);
    let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
    let to_mm = move |x: f32, y: f32| ((x - cx) * scale, (y - cy) * scale);
    // Pojedyncza grupa-opakowanie (np. transformacja viewBox) nie jest warstwą — schodzimy niżej.
    let mut root = tree.root();
    while let [usvg::Node::Group(g)] = root.children() {
        root = g;
    }
    let mut layers: Vec<SvgLayer> = Vec::new();
    let mut loose = SvgLayer { name: "SVG".into(), objects: vec![], images: vec![] };
    for node in root.children() {
        match node {
            usvg::Node::Group(g) => {
                let name = if g.id().is_empty() { format!("Group {}", layers.len() + 1) } else { g.id().to_string() };
                let mut l = SvgLayer { name, objects: vec![], images: vec![] };
                import_node(node, &to_mm, scale, threads, &mut l);
                if !l.objects.is_empty() || !l.images.is_empty() {
                    layers.push(l);
                }
            }
            _ => import_node(node, &to_mm, scale, threads, &mut loose),
        }
    }
    if !loose.objects.is_empty() || !loose.images.is_empty() {
        layers.insert(0, loose);
    }
    layers
}

fn import_node(node: &usvg::Node, to_mm: &dyn Fn(f32, f32) -> (f32, f32), scale: f32, threads: &[Thread], l: &mut SvgLayer) {
    match node {
        usvg::Node::Group(g) => g.children().iter().for_each(|n| import_node(n, to_mm, scale, threads, l)),
        usvg::Node::Text(t) => t.flattened().children().iter().for_each(|n| import_node(n, to_mm, scale, threads, l)),
        usvg::Node::Path(p) if p.is_visible() => import_path(p, to_mm, scale, threads, l),
        usvg::Node::Image(img) if img.is_visible() => {
            let (mime, data) = match img.kind() {
                usvg::ImageKind::PNG(d) => ("image/png", d),
                usvg::ImageKind::JPEG(d) => ("image/jpeg", d),
                usvg::ImageKind::GIF(d) => ("image/gif", d),
                usvg::ImageKind::WEBP(d) => ("image/webp", d),
                usvg::ImageKind::SVG(_) => return,
            };
            let (s, ts) = (img.size(), img.abs_transform());
            let at = |x: f32, y: f32| to_mm(ts.sx * x + ts.kx * y + ts.tx, ts.ky * x + ts.sy * y + ts.ty);
            let (o, a, b) = (at(0.0, 0.0), at(s.width(), 0.0), at(0.0, s.height()));
            let w = (a.0 - o.0).hypot(a.1 - o.1);
            let h = (b.0 - o.0).hypot(b.1 - o.1);
            if w < 0.1 || h < 0.1 {
                return;
            }
            let c = at(s.width() / 2.0, s.height() / 2.0);
            let n = l.images.len() + 1;
            l.images.push(SvgImage {
                name: if img.id().is_empty() { format!("Image {n}") } else { img.id().to_string() },
                mime,
                data: data.to_vec(),
                x: c.0,
                y: c.1,
                w,
                aspect: h / w,
                rot: -(a.1 - o.1).atan2(a.0 - o.0).to_degrees(),
            });
        }
        _ => {}
    }
}

/// Podścieżka jako punkty z uchwytami Béziera (względnymi, jak w `Vector`).
struct Sub {
    pts: Vec<[f32; 2]>,
    handles: Vec<[f32; 4]>,
    closed: bool,
}

impl Sub {
    fn rail(&self) -> crate::objects::Rail {
        crate::objects::Rail { pts: self.pts.clone(), handles: self.handles.clone(), types: types_of(&self.handles) }
    }
}

/// Typ uchwytu: zerowy = VECTOR (prosto), inny = FREE (jak w pliku).
fn types_of(h: &[[f32; 4]]) -> Vec<[u8; 2]> {
    let t = |x: f32, y: f32| if x.abs() + y.abs() < 1e-4 { 1 } else { 3 };
    h.iter().map(|h| [t(h[0], h[1]), t(h[2], h[3])]).collect()
}

fn subpaths(path: &usvg::tiny_skia_path::Path, ts: tiny_skia::Transform, to_mm: &dyn Fn(f32, f32) -> (f32, f32)) -> Vec<Sub> {
    let tf = |p: (f32, f32)| {
        let (x, y) = to_mm(ts.sx * p.0 + ts.kx * p.1 + ts.tx, ts.ky * p.0 + ts.sy * p.1 + ts.ty);
        [x, y]
    };
    let mut out: Vec<Sub> = Vec::new();
    let mut cur = Sub { pts: vec![], handles: vec![], closed: false };
    let mut last = (0.0f32, 0.0f32);
    let finish = |cur: &mut Sub, out: &mut Vec<Sub>, closed: bool| {
        let mut s = std::mem::replace(cur, Sub { pts: vec![], handles: vec![], closed: false });
        if closed && s.pts.len() > 1 {
            // Ostatni punkt = pierwszy: łączymy (uchwyt wejścia przechodzi na pierwszy punkt).
            let (a, b) = (s.pts[0], *s.pts.last().unwrap());
            if (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3 {
                s.handles[0][0] = s.handles.last().unwrap()[0];
                s.handles[0][1] = s.handles.last().unwrap()[1];
                s.pts.pop();
                s.handles.pop();
            }
        }
        s.closed = closed;
        if s.pts.len() >= 2 {
            out.push(s);
        }
    };
    // Krzywa sześcienna od `last` do p z punktami kontrolnymi c1, c2 (w jednostkach SVG).
    let cubic = |cur: &mut Sub, last: (f32, f32), c1: (f32, f32), c2: (f32, f32), p: (f32, f32)| {
        let (a, k1, k2, b) = (tf(last), tf(c1), tf(c2), tf(p));
        if let Some(h) = cur.handles.last_mut() {
            h[2] = k1[0] - a[0];
            h[3] = k1[1] - a[1];
        }
        cur.pts.push(b);
        cur.handles.push([k2[0] - b[0], k2[1] - b[1], 0.0, 0.0]);
    };
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                finish(&mut cur, &mut out, false);
                cur.pts.push(tf((p.x, p.y)));
                cur.handles.push([0.0; 4]);
                last = (p.x, p.y);
            }
            PathSegment::LineTo(p) => {
                cur.pts.push(tf((p.x, p.y)));
                cur.handles.push([0.0; 4]);
                last = (p.x, p.y);
            }
            PathSegment::QuadTo(c, p) => {
                let c1 = (last.0 + (c.x - last.0) * 2.0 / 3.0, last.1 + (c.y - last.1) * 2.0 / 3.0);
                let c2 = (p.x + (c.x - p.x) * 2.0 / 3.0, p.y + (c.y - p.y) * 2.0 / 3.0);
                cubic(&mut cur, last, c1, c2, (p.x, p.y));
                last = (p.x, p.y);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                cubic(&mut cur, last, (c1.x, c1.y), (c2.x, c2.y), (p.x, p.y));
                last = (p.x, p.y);
            }
            // tiny-skia po Z sam wstawia MoveTo przed kolejnym odcinkiem.
            PathSegment::Close => finish(&mut cur, &mut out, true),
        }
    }
    finish(&mut cur, &mut out, false);
    out
}

fn import_path(path: &usvg::Path, to_mm: &dyn Fn(f32, f32) -> (f32, f32), scale: f32, threads: &[Thread], l: &mut SvgLayer) {
    use crate::objects::{Kind, Vector};
    let ts = path.abs_transform();
    let subs = subpaths(path.data(), ts, to_mm);
    if subs.is_empty() {
        return;
    }
    let base = if path.id().is_empty() { None } else { Some(path.id().to_string()) };
    if let Some(f) = path.fill() {
        let t = threads[nearest_thread(paint_rgb(f.paint()), threads)].clone();
        // Największa podścieżka = kontur główny, pozostałe = dziury / kolejne kawałki (parzyste-nieparzyste).
        let area = |s: &Sub| {
            let n = s.pts.len();
            (0..n).map(|i| s.pts[i][0] * s.pts[(i + 1) % n][1] - s.pts[(i + 1) % n][0] * s.pts[i][1]).sum::<f32>().abs()
        };
        let main = (0..subs.len()).max_by(|&a, &b| area(&subs[a]).total_cmp(&area(&subs[b]))).unwrap();
        let m = &subs[main];
        let v = Vector {
            pts: m.pts.clone(),
            closed: true,
            smooth: false,
            handles: m.handles.clone(),
            types: types_of(&m.handles),
            subs: subs.iter().enumerate().filter(|&(i, s)| i != main && s.pts.len() >= 3).map(|(_, s)| s.rail()).collect(),
            ..Default::default()
        };
        let name = base.clone().unwrap_or_else(|| format!("Fill {}", l.objects.len() + 1));
        l.objects.extend(Object::from_vector(name, t, v));
    }
    if let Some(s) = path.stroke() {
        let t = threads[nearest_thread(paint_rgb(s.paint()), threads)].clone();
        let width = s.width().get() * (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt() * scale;
        for sub in subs {
            let satin = width >= 1.2;
            let n = sub.pts.len();
            let v = Vector {
                pts: sub.pts,
                widths: if satin { vec![width.min(8.0); n] } else { vec![] },
                closed: sub.closed,
                smooth: false,
                types: types_of(&sub.handles),
                handles: sub.handles,
                ..Default::default()
            };
            let name = base.clone().unwrap_or_else(|| format!("Line {}", l.objects.len() + 1));
            if let Some(mut o) = Object::from_vector(name, t.clone(), v) {
                // Zamknięty obrys bez szerokości: ścieg prosty po ścieżce, nie wypełnienie.
                if o.kind == Kind::Tatami {
                    o.kind = Kind::Running;
                    o.rebuild();
                }
                l.objects.push(o);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::Kind;
    use crate::threads::polyneon;

    /// Grupy → warstwy, ścieżki → kształty z krzywymi, obrys → ścieg prosty / satyna, <image> → obraz.
    #[test]
    fn svg_import_layers_shapes_images() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 50">
            <rect x="0" y="0" width="100" height="50" fill="none" stroke="#000" stroke-width="0.2"/>
            <g id="petals"><circle cx="25" cy="25" r="10" fill="#d22"/>
              <path d="M40 10 h20 v20 h-20 z M45 15 v10 h10 v-10 z" fill="#2a2"/></g>
            <g id="art"><image x="70" y="10" width="20" height="10" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAADUlEQVR4nGP4zwAE/wEHAAH/4iOeWQAAAABJRU5ErkJggg=="/>
              <path d="M70 40 C 75 30, 85 30, 90 40" fill="none" stroke="#00f" stroke-width="3"/></g>
        </svg>"##;
        let tree = load(svg.as_bytes()).unwrap();
        let ls = import(&tree, [200.0, 200.0], &polyneon());
        let names: Vec<_> = ls.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["SVG", "petals", "art"]);
        // Ramka: zamknięty cienki obrys = ścieg prosty po ścieżce, w mm 1:1 (100 × 50 mm, środek w 0,0).
        let frame = &ls[0].objects[0];
        assert_eq!(frame.kind, Kind::Running);
        assert!((frame.bbox.2 - frame.bbox.0 - 100.0).abs() < 1.0, "{:?}", frame.bbox);
        // Koło: krzywe Béziera zachowane (niezerowe uchwyty), kwadrat z dziurą = 1 dodatkowy kontur.
        let circle = ls[1].objects[0].vector.as_ref().unwrap();
        assert!(circle.closed && circle.handles.iter().any(|h| h[2].abs() > 0.1));
        assert_eq!(ls[1].objects[1].vector.as_ref().unwrap().subs.len(), 1);
        // Gruby obrys = satyna; obraz 20 × 10 mm ze środkiem w (30, -10).
        assert_eq!(ls[2].objects[0].kind, Kind::Satin);
        let im = &ls[2].images[0];
        assert!((im.w - 20.0).abs() < 0.1 && (im.aspect - 0.5).abs() < 0.01 && (im.x - 30.0).abs() < 0.1 && (im.y + 10.0).abs() < 0.1, "{} {} {} {}", im.w, im.aspect, im.x, im.y);
    }
}
