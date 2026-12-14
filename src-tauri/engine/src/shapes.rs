//! Gotowe kształty wektorowe: tekst (czcionki systemowe przez usvg) i wypalanie obiektów z obrazu
//! (obrys maski → edytowalna krzywa).

use crate::fill::Mask;
use crate::objects::{Geom, Object, Rail, TextSpec, Vector};
use resvg::usvg;
use std::sync::{Arc, OnceLock};
use usvg::tiny_skia_path::PathSegment;

const VECTOR: u8 = 1;
const ALIGNED: u8 = 2;
const FREE: u8 = 3;

/// Czcionki systemowe (ładowane raz).
fn fonts() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

/// Nazwy rodzin czcionek, posortowane.
pub fn font_families() -> Vec<String> {
    let mut v: Vec<String> = fonts().faces().filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup();
    v
}

/// Typy uchwytów z wartości: zerowy → wektor, współliniowe → wyrównane, inne → wolne.
fn handle_types(h: &[f32; 4]) -> [u8; 2] {
    let zi = h[0] == 0.0 && h[1] == 0.0;
    let zo = h[2] == 0.0 && h[3] == 0.0;
    let (li, lo) = (h[0].hypot(h[1]), h[2].hypot(h[3]));
    let aligned = !zi && !zo && ((h[0] * h[3] - h[1] * h[2]).abs() < 0.02 * li * lo) && (h[0] * h[2] + h[1] * h[3]) < 0.0;
    let t = |z: bool| if z { VECTOR } else if aligned { ALIGNED } else { FREE };
    [t(zi), t(zo)]
}

/// Ścieżka SVG → zamknięte kontury z uchwytami Béziera (w mm po przekształceniu `tf`).
fn path_contours(path: &usvg::tiny_skia_path::Path, tf: &dyn Fn(f32, f32) -> [f32; 2], lin: &dyn Fn(f32, f32) -> [f32; 2]) -> Vec<Rail> {
    let mut out = Vec::new();
    let mut cur = Rail { pts: vec![], handles: vec![], types: vec![] };
    let mut last = (0.0f32, 0.0f32);
    let close = |cur: &mut Rail, out: &mut Vec<Rail>| {
        let mut c = std::mem::replace(cur, Rail { pts: vec![], handles: vec![], types: vec![] });
        let n = c.pts.len();
        if n >= 2 {
            let (a, b) = (c.pts[0], c.pts[n - 1]);
            if (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3 {
                // Ostatni punkt = pierwszy: jego uchwyt wejściowy przechodzi na pierwszy.
                let hin = c.handles[n - 1];
                c.handles[0][0] = hin[0];
                c.handles[0][1] = hin[1];
                c.pts.pop();
                c.handles.pop();
            }
        }
        if c.pts.len() >= 3 {
            c.types = c.handles.iter().map(handle_types).collect();
            out.push(c);
        }
    };
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                close(&mut cur, &mut out);
                cur.pts.push(tf(p.x, p.y));
                cur.handles.push([0.0; 4]);
                last = (p.x, p.y);
            }
            PathSegment::LineTo(p) => {
                cur.pts.push(tf(p.x, p.y));
                cur.handles.push([0.0; 4]);
                last = (p.x, p.y);
            }
            PathSegment::QuadTo(c, p) => {
                let o = lin((c.x - last.0) * 2.0 / 3.0, (c.y - last.1) * 2.0 / 3.0);
                let i = lin((c.x - p.x) * 2.0 / 3.0, (c.y - p.y) * 2.0 / 3.0);
                if let Some(h) = cur.handles.last_mut() {
                    (h[2], h[3]) = (o[0], o[1]);
                }
                cur.pts.push(tf(p.x, p.y));
                cur.handles.push([i[0], i[1], 0.0, 0.0]);
                last = (p.x, p.y);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let o = lin(c1.x - last.0, c1.y - last.1);
                let i = lin(c2.x - p.x, c2.y - p.y);
                if let Some(h) = cur.handles.last_mut() {
                    (h[2], h[3]) = (o[0], o[1]);
                }
                cur.pts.push(tf(p.x, p.y));
                cur.handles.push([i[0], i[1], 0.0, 0.0]);
                last = (p.x, p.y);
            }
            PathSegment::Close => close(&mut cur, &mut out),
        }
    }
    close(&mut cur, &mut out);
    out
}

fn collect(group: &usvg::Group, out: &mut Vec<Rail>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect(g, out),
            usvg::Node::Text(t) => collect(t.flattened(), out),
            usvg::Node::Path(p) => {
                let ts = p.abs_transform();
                let tf = |x: f32, y: f32| [ts.sx * x + ts.kx * y + ts.tx, ts.ky * x + ts.sy * y + ts.ty];
                let lin = |x: f32, y: f32| [ts.sx * x + ts.kx * y, ts.ky * x + ts.sy * y];
                out.extend(path_contours(p.data(), &tf, &lin));
            }
            _ => {}
        }
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Tekst jako kształt (wszystkie litery jednym obiektem: kontury + dziury), środek w (cx, cy) mm.
/// `size` = wysokość czcionki w mm; wiele linii przez `\n`.
pub fn text_vector(spec: &TextSpec, cx: f32, cy: f32) -> Option<Vector> {
    let TextSpec { text, font: family, bold, italic, spacing, .. } = spec;
    let size = spec.size.max(1.0);
    let lines: Vec<&str> = text.lines().collect();
    let spans: String = lines
        .iter()
        .enumerate()
        .map(|(i, l)| format!(r#"<tspan x="0" dy="{}">{}</tspan>"#, if i == 0 { 0.0 } else { size * 1.2 }, xml_escape(l)))
        .collect();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1000"><text font-family="{}" font-size="{size}" font-weight="{}" font-style="{}" letter-spacing="{spacing}" text-anchor="middle" xml:space="preserve">{spans}</text></svg>"#,
        xml_escape(family),
        if *bold { "bold" } else { "normal" },
        if *italic { "italic" } else { "normal" },
    );
    let opt = usvg::Options { fontdb: fonts(), ..Default::default() };
    let tree = usvg::Tree::from_str(&svg, &opt).ok()?;
    let mut cs = Vec::new();
    collect(tree.root(), &mut cs);
    let mut v = from_contours(cs, cx, cy)?;
    v.text = Some(spec.clone());
    Some(v)
}

/// Środek ramki wszystkich punktów kształtu (mm).
pub fn center(v: &Vector) -> Option<(f32, f32)> {
    let pts = v.pts.iter().chain(v.subs.iter().flat_map(|s| &s.pts)).chain(v.rail.iter().flat_map(|r| &r.pts));
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    (x0 <= x1).then(|| ((x0 + x1) / 2.0, (y0 + y1) / 2.0))
}

/// Kontury → jeden zamknięty kształt (pierwszy główny, reszta `subs`), przesunięty środkiem do (cx, cy).
fn from_contours(mut cs: Vec<Rail>, cx: f32, cy: f32) -> Option<Vector> {
    if cs.is_empty() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in cs.iter().flat_map(|c| &c.pts) {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    let (dx, dy) = (cx - (x0 + x1) / 2.0, cy - (y0 + y1) / 2.0);
    for p in cs.iter_mut().flat_map(|c| c.pts.iter_mut()) {
        *p = [p[0] + dx, p[1] + dy];
    }
    let main = cs.remove(0);
    Some(Vector { pts: main.pts, widths: vec![], closed: true, smooth: true, handles: main.handles, types: main.types, rail: None, subs: cs, text: None, ..Default::default() })
}

// ---------------- wypalanie obrazu ----------------

/// Uproszczenie łamanej (Douglas–Peucker), tolerancja w mm.
fn simplify(pts: &[(f32, f32)], tol: f32) -> Vec<(f32, f32)> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (p, q) = (pts[a], pts[b]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = dx.hypot(dy).max(1e-6);
        let (mut best, mut bd) = (0, 0.0);
        for i in a + 1..b {
            let d = ((pts[i].0 - p.0) * dy - (pts[i].1 - p.1) * dx).abs() / l;
            if d > bd {
                (best, bd) = (i, d);
            }
        }
        if bd > tol {
            keep[best] = true;
            stack.push((a, best));
            stack.push((best, b));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// Zamknięta łamana → kontur: narożniki (zakręt > 50°) ostre, reszta gładka (uchwyty automatyczne, rozwiązane).
fn smooth_contour(p: &[(f32, f32)], closed: bool) -> Rail {
    let n = p.len();
    let mut r = Rail { pts: p.iter().map(|q| [q.0, q.1]).collect(), handles: vec![[0.0; 4]; n], types: vec![[VECTOR, VECTOR]; n] };
    for i in 0..n {
        if !closed && (i == 0 || i == n - 1) {
            continue;
        }
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
        let cos = (u.0 * v.0 + u.1 * v.1) / (u.0.hypot(u.1) * v.0.hypot(v.1)).max(1e-6);
        if cos > 0.64 {
            // Uchwyt nie dłuższy niż 1/3 krótszego sąsiedniego odcinka — inaczej przy narożniku
            // rozbitym na krótkie kroki krzywa robi pętlę.
            let t = ((c.0 - a.0) / 6.0, (c.1 - a.1) / 6.0);
            let k = (u.0.hypot(u.1).min(v.0.hypot(v.1)) / 3.0 / t.0.hypot(t.1).max(1e-6)).min(1.0);
            let t = (t.0 * k, t.1 * k);
            r.handles[i] = [-t.0, -t.1, t.0, t.1];
            r.types[i] = [0, 0];
        }
    }
    r
}

fn signed_area(p: &[(f32, f32)]) -> f32 {
    (0..p.len()).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        a.0 * b.1 - b.0 * a.1
    }).sum::<f32>() / 2.0
}

/// Obrys maski jako kształt (największy kontur główny, reszta — dziury i kawałki).
pub fn trace_mask(m: &Mask) -> Option<Vector> {
    let field: Vec<f32> = m.data.iter().map(|&b| if b { 1.0 } else { 0.0 }).collect();
    let mut loops: Vec<Vec<(f32, f32)>> = crate::regions::iso_lines(m, &field, 0.5)
        .into_iter()
        .map(|mut l| {
            // Pętla kończy się tam, gdzie zaczęła — bez zdublowanego punktu.
            while l.len() > 2 && (l[0].0 - l[l.len() - 1].0).hypot(l[0].1 - l[l.len() - 1].1) < 0.3 {
                l.pop();
            }
            simplify(&l, 0.12)
        })
        .filter(|l| l.len() >= 3 && signed_area(l).abs() > 0.3)
        .collect();
    loops.sort_by(|a, b| signed_area(b).abs().total_cmp(&signed_area(a).abs()));
    let cs: Vec<Rail> = loops.iter().map(|l| smooth_contour(l, true)).collect();
    let main = cs.first()?.clone();
    Some(Vector { pts: main.pts, widths: vec![], closed: true, smooth: true, handles: main.handles, types: main.types, rail: None, subs: cs[1..].to_vec(), text: None, ..Default::default() })
}

/// Obiekt z obrazu → obiekty edytowalne. Region w trybie Auto dzieli się jak przy szyciu: wąskie, wydłużone
/// paski (obrysy, linie) stają się zwykłymi satynami (oś + szerokość), reszta zostaje kształtem.
pub fn bake_all(o: &Object) -> Vec<Object> {
    use crate::objects::{elongated, Kind, AUTO_SATIN_MAX_W};
    use crate::regions::{components, max_half_width, paste, satin_columns, split_thick};
    let Geom::Region(m) = &o.geom else { return bake(o).into_iter().collect() };
    if o.kind != Kind::Auto {
        return bake(o).into_iter().collect();
    }
    let mut rest = Mask::new(m.w, m.h, m.ppm);
    (rest.ox, rest.oy) = (m.ox, m.oy);
    let mut strips = Vec::new();
    for comp in components(m) {
        if elongated(&comp) {
            strips.push(comp);
            continue;
        }
        let (fill, thin) = split_thick(&comp, AUTO_SATIN_MAX_W);
        paste(&mut rest, &fill);
        for t in components(&thin) {
            if elongated(&t) && max_half_width(&t) * 2.0 >= 0.8 {
                strips.push(t)
            } else {
                paste(&mut rest, &t)
            }
        }
    }
    let mut out = Vec::new();
    if rest.data.iter().any(|&b| b) {
        let mut r = o.clone();
        r.geom = Geom::Region(rest);
        out.extend(bake(&r));
    }
    for col in strips.iter().flat_map(|m| join_columns(satin_columns(m))) {
        let n = col.len();
        // Paski węższe niż ~0,45 mm to szczeliny między kolorami, nie linie rysunku. Wyżej nie: podgląd na żywo
        // szyje takie paski, a Zastosuj gubiło cienkie obrysy i czubki płomieni (np. z wczytanych ściegów).
        if n < 2 || col.iter().map(|c| c.2 * 2.0).sum::<f32>() / (n as f32) < 0.45 {
            continue;
        }
        let closed = n > 10 && (col[0].0 - col[n - 1].0).hypot(col[0].1 - col[n - 1].1) < 1.5;
        let line: Vec<(f32, f32)> = col[..n - closed as usize].iter().map(|p| (p.0, p.1)).collect();
        let s = simplify(&line, 0.15);
        if s.len() < 2 {
            continue;
        }
        let r = smooth_contour(&s, closed);
        // Szerokość w punkcie = 2 × odległość od brzegu najbliższego punktu osi.
        let near = |q: [f32; 2]| col.iter().map(|c| ((c.0 - q[0]).hypot(c.1 - q[1]), c.2)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        let widths = r.pts.iter().map(|&q| (near(q) * 2.0).max(0.6)).collect();
        let v = Vector { widths, pts: r.pts, closed, smooth: true, handles: r.handles, types: r.types, rail: None, subs: vec![], text: None, ..Default::default() };
        if let Some(mut n) = Object::from_vector(o.name.clone(), o.thread.clone(), v) {
            n.kind = Kind::Satin;
            out.push(n);
        }
    }
    out
}

/// Skleja kolumny szkieletu, które na rozwidleniu przechodzą jedna w drugą prawie na wprost
/// (obrys przecięty odchodzącą kreską) — mniej osobnych satyn, mniej wejść i zakończeń nici.
fn join_columns(mut cols: Vec<Vec<(f32, f32, f32)>>) -> Vec<Vec<(f32, f32, f32)>> {
    const NEAR: f32 = 2.5;
    const MIN_COS: f32 = 0.75;
    // Kierunek wyjścia z końca kolumny (od wnętrza ku końcowi), z kilku punktów — szkielet jest schodkowy.
    let dir = |c: &[(f32, f32, f32)], at_end: bool| {
        let k = c.len().min(6) - 1;
        let (a, b) = if at_end { (c[c.len() - 1 - k], c[c.len() - 1]) } else { (c[k], c[0]) };
        let l = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
        ((b.0 - a.0) / l, (b.1 - a.1) / l)
    };
    loop {
        let mut best: Option<(f32, usize, bool, usize, bool)> = None;
        for i in 0..cols.len() {
            for j in i + 1..cols.len() {
                if cols[i].len() < 3 || cols[j].len() < 3 {
                    continue;
                }
                for ei in [false, true] {
                    for ej in [false, true] {
                        let (p, q) = (if ei { cols[i][cols[i].len() - 1] } else { cols[i][0] }, if ej { cols[j][cols[j].len() - 1] } else { cols[j][0] });
                        let d = (p.0 - q.0).hypot(p.1 - q.1);
                        let (u, v) = (dir(&cols[i], ei), dir(&cols[j], ej));
                        let cos = -(u.0 * v.0 + u.1 * v.1); // końce naprzeciw siebie
                        if d <= NEAR && cos >= MIN_COS && best.map_or(true, |b| cos > b.0) {
                            best = Some((cos, i, ei, j, ej));
                        }
                    }
                }
            }
        }
        let Some((_, i, ei, j, ej)) = best else { break };
        let mut b = cols.swap_remove(j);
        let mut a = std::mem::take(&mut cols[i]);
        if !ei {
            a.reverse();
        }
        if ej {
            b.reverse();
        }
        // Końce wydłużone na zakładkę w rozwidleniu odpadają — kolumna idzie przez węzeł ciągiem.
        a.pop();
        b.remove(0);
        a.extend(b);
        cols[i] = a;
    }
    cols
}

/// Obiekt z obrazu → kopia edytowalna jak narysowana (ten sam ścieg, nić, kąt).
pub fn bake(o: &Object) -> Option<Object> {
    let v = match &o.geom {
        Geom::Region(m) => trace_mask(m)?,
        Geom::Stitches(_) => return None,
        Geom::Line { pts, width } => {
            let s = simplify(pts, 0.1);
            let r = smooth_contour(&s, false);
            let satin = o.kind == crate::objects::Kind::Satin;
            Vector { widths: if satin { vec![*width; r.pts.len()] } else { vec![] }, pts: r.pts, closed: false, smooth: true, handles: r.handles, types: r.types, rail: None, subs: vec![], text: None, ..Default::default() }
        }
    };
    let mut n = Object::from_vector(o.name.clone(), o.thread.clone(), v)?;
    n.angle = o.angle;
    if n.kinds().contains(&o.kind) {
        n.kind = o.kind;
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_has_contours_with_holes() {
        let spec = TextSpec { text: "O".into(), font: "Arial".into(), size: 20.0, bold: false, italic: false, spacing: 0.0, angle: 0.0, mono: false };
        let v = text_vector(&spec, 50.0, 50.0).expect("tekst");
        assert!(!v.subs.is_empty(), "O ma dziurę");
        assert!(v.pts.iter().all(|p| (p[0] - 50.0).abs() < 15.0 && (p[1] - 50.0).abs() < 15.0));
    }

    #[test]
    fn traced_ring_keeps_hole() {
        let mut m = Mask::new(100, 100, 10.0);
        for y in 0..100 {
            for x in 0..100 {
                let d = ((x as f32 - 50.0).powi(2) + (y as f32 - 50.0).powi(2)).sqrt();
                m.data[y * 100 + x] = d < 40.0 && d > 20.0;
            }
        }
        let v = trace_mask(&m).expect("obrys");
        assert_eq!(v.subs.len(), 1);
        assert!(v.pts.len() < 80, "uproszczony: {}", v.pts.len());
    }
}

#[cfg(test)]
mod bake_tests {
    #[test]
    fn baked_photo_objects_roundtrip() {
        use image::{Rgba, RgbaImage};
        let mut img = RgbaImage::from_pixel(200, 120, Rgba([255, 255, 255, 255]));
        for y in 20..100 {
            for x in 20..180 {
                let c = if (x / 40) % 2 == 0 { [200, 30, 30, 255] } else { [30, 30, 200, 255] };
                if ((x as i32 - 100).pow(2) + (y as i32 - 60).pow(2)) > 200 {
                    img.put_pixel(x, y, Rgba(c));
                }
            }
        }
        let p = crate::photo::PhotoParams { width_mm: 80.0, colors: 3, remove_bg: true, bg_rgb: [255, 255, 255], bg_tol: 12.0, detail_mm: 1.0, full_frame: false };
        let objs = crate::photo::segment(&img, &p, &crate::threads::polyneon());
        assert!(!objs.is_empty());
        for o in &objs {
            let b = super::bake(o).expect("bake");
            let v = b.vector.clone().unwrap();
            let json = serde_json::to_string(&v).unwrap();
            std::fs::write(std::env::temp_dir().join("baked.json"), &json).unwrap();
            let v2: crate::objects::Vector = serde_json::from_str(&json).expect("json roundtrip");
            let mut b2 = b.clone();
            b2.vector = Some(v2);
            assert!(b2.rebuild(), "rebuild");
            eprintln!("{} pts {} subs {} kind {:?}", o.name, v.pts.len(), v.subs.len(), b.kind);
        }
    }
}

#[cfg(test)]
mod bake_all_tests {
    #[test]
    fn thin_ring_becomes_one_closed_satin() {
        use crate::fill::Mask;
        use crate::objects::{Geom, Kind};
        // Pierścień 3 mm szerokości, średnica ok. 40 mm (obrys z konwersji zdjęcia).
        let mut m = Mask::new(500, 500, 10.0);
        for y in 0..500 {
            for x in 0..500 {
                let r = ((x as f32 - 250.0).hypot(y as f32 - 250.0)) / 10.0;
                m.data[y * 500 + x] = (18.5..21.5).contains(&r);
            }
        }
        let mut o = crate::objects::Object::region("ring".into(), crate::threads::polyneon()[0].clone(), 45.0, m).unwrap();
        o.kind = Kind::Auto;
        let out = super::bake_all(&o);
        assert_eq!(out.len(), 1, "{:?}", out.iter().map(|o| o.kind).collect::<Vec<_>>());
        let v = out[0].vector.as_ref().unwrap();
        assert_eq!(out[0].kind, Kind::Satin);
        assert!(v.closed && v.rail.is_none() && !matches!(out[0].geom, Geom::Region(_)));
        let w = v.widths.iter().sum::<f32>() / v.widths.len() as f32;
        assert!((2.5..3.5).contains(&w), "width {w}");
    }
}
