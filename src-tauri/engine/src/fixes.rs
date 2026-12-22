//! „Popraw projekt”: automatyczne poprawki tego, co przy teście na maszynie (doom, 2026-12-15) trzeba było
//! poprawiać ręcznie — duplikaty, drobinki, kompensacja na cienkich satynach, stare nadpisania odstępu,
//! zakryte części wypełnień. Obiekty Oryginału (warstwa 0) są pomijane: i tak są przeliczane z obrazu.

use std::sync::OnceLock;

use crate::fill::Mask;
use crate::objects::{mask_bbox, stitch, Geom, Kind, Object, StitchParams};
use crate::regions::{components, paste};

/// Jedna proponowana zmiana: kod (tekst w interfejsie), obiekt (indeks), wartość (mm, mm² albo %).
#[derive(Clone, Debug, serde::Serialize)]
pub struct Fix {
    pub code: &'static str,
    pub obj: usize,
    pub value: f32,
}

/// Wypełnienie mniejsze niż to (mm²): rygle + obcięcie + puchate końcówki na kilku ściegach.
pub const TINY_AREA: f32 = 2.0;
/// Satyna węższa niż to (mm): kompensacja ściągania poszerza ją prawie dwa razy — lepiej bez.
pub const THIN_SATIN: f32 = 0.7;
/// Własny odstęp rzędów większy od odstępu materiału o więcej niż to (mm) — zwykle stara wartość (np. 0,4).
pub const SPACING_SLACK: f32 = 0.05;
/// Zakryte części węższe niż to (mm) zostają: cienki detal na wierzchu potrzebuje podkładu pod sobą.
pub const HIDDEN_MIN_W: f32 = 2.0;
/// Zakryta część wycinana, gdy to co najmniej tyle procent obiektu i co najmniej HIDDEN_MIN_AREA mm².
pub const HIDDEN_MIN_PCT: f32 = 10.0;
pub const HIDDEN_MIN_AREA: f32 = 4.0;

/// Kody w kolejności stosowania (najpierw usuwanie, potem zmiany pozostałych).
pub const CODES: [&str; 5] = ["duplicate", "tiny_fill", "hidden", "thin_satin_comp", "spacing_override"];

fn is_fill(k: Kind) -> bool {
    matches!(k, Kind::Auto | Kind::Tatami | Kind::Contour | Kind::Gradient | Kind::Fur)
}

/// Kształt, z którego da się wyciąć część: zwykła maska albo zamknięty kształt wektorowy
/// (po wycięciu obrysowany od nowa — punkty zmienią się, kształt zostaje edytowalny).
fn cuttable(o: &Object) -> bool {
    o.vector.as_ref().is_none_or(|v| v.closed && v.rail.is_none() && v.text.is_none())
}

fn editable(o: &Object) -> bool {
    o.layer != 0 && o.shown() && !o.locked && o.parts.is_empty()
}

pub fn area(m: &Mask) -> f32 {
    m.data.iter().filter(|&&b| b).count() as f32 / (m.ppm * m.ppm)
}

/// Wspólna powierzchnia dwóch masek (mm²), liczona po pikselach `a`.
fn overlap(a: &Mask, b: &Mask) -> f32 {
    let mut n = 0usize;
    for y in 0..a.h {
        for x in 0..a.w {
            if a.data[y * a.w + x] && b.get_mm(a.ox + (x as f32 + 0.5) / a.ppm, a.oy + (y as f32 + 0.5) / a.ppm) {
                n += 1;
            }
        }
    }
    n as f32 / (a.ppm * a.ppm)
}

fn bbox_near(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), d: f32) -> bool {
    (a.0 - b.0).abs() < d && (a.1 - b.1).abs() < d && (a.2 - b.2).abs() < d && (a.3 - b.3).abs() < d
}

fn bbox_touch(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 <= b.2 && b.0 <= a.2 && a.1 <= b.3 && b.1 <= a.3
}

/// Ten sam kształt, ściег i nić (np. kopia po Ctrl+D, której nikt nie przesunął).
fn same(a: &Object, b: &Object) -> bool {
    if a.thread != b.thread || a.kind != b.kind || !bbox_near(a.bbox, b.bbox, 0.3) {
        return false;
    }
    match (&a.geom, &b.geom) {
        (Geom::Region(ma), Geom::Region(mb)) => {
            let i = overlap(ma, mb);
            i >= 0.95 * (area(ma) + area(mb) - i)
        }
        (Geom::Line { pts: pa, width: wa }, Geom::Line { pts: pb, width: wb }) => {
            (wa - wb).abs() < 0.05 && pa.len() == pb.len() && pa.iter().zip(pb).all(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1) < 0.1)
        }
        (Geom::Stitches(sa), Geom::Stitches(sb)) => {
            sa.len() == sb.len() && sa.iter().zip(sb.iter()).all(|(p, q)| p.kind == q.kind && (p.x - q.x).hypot(p.y - q.y) < 0.05)
        }
        _ => false,
    }
}

/// Maska `m` bez części zakrytych przez obszary szyte później (szerszych niż HIDDEN_MIN_W),
/// bez drobinek < TINY_AREA. None = nic do wycięcia (albo za mało, żeby warto).
/// Zakładkę pod sąsiadem (UNDERLAP) dokłada potem samo szycie od nowego brzegu.
fn cut_hidden(m: &Mask, bbox: (f32, f32, f32, f32), later: &[&Object]) -> Option<Mask> {
    let covers: Vec<&Mask> = later.iter()
        .filter(|l| l.shown() && l.kind != Kind::Applique && bbox_touch(bbox, l.bbox))
        .filter_map(|l| match &l.geom { Geom::Region(lm) => Some(lm), _ => None })
        .collect();
    if covers.is_empty() {
        return None;
    }
    let mut cov = Mask { data: vec![false; m.w * m.h], ..m.clone() };
    for y in 0..m.h {
        for x in 0..m.w {
            let k = y * m.w + x;
            let (px, py) = (m.ox + (x as f32 + 0.5) / m.ppm, m.oy + (y as f32 + 0.5) / m.ppm);
            cov.data[k] = m.data[k] && covers.iter().any(|c| c.get_mm(px, py));
        }
    }
    if area(&cov) < HIDDEN_MIN_AREA {
        return None;
    }
    // Otwarcie: znikają zakryte paski węższe niż HIDDEN_MIN_W (pod cienkim detalem podkład zostaje).
    let open = cov.eroded(HIDDEN_MIN_W / 2.0).grown(HIDDEN_MIN_W / 2.0);
    let mut cut = m.clone();
    for y in 0..m.h {
        for x in 0..m.w {
            let k = y * m.w + x;
            if cut.data[k] && open.get_mm(m.ox + (x as f32 + 0.5) / m.ppm, m.oy + (y as f32 + 0.5) / m.ppm) && cov.data[k] {
                cut.data[k] = false;
            }
        }
    }
    let mut out = Mask { data: vec![false; m.w * m.h], ..m.clone() };
    for c in components(&cut).iter().filter(|c| area(c) >= TINY_AREA) {
        paste(&mut out, c);
    }
    let (before, after) = (area(m), area(&out));
    let removed = before - after;
    (removed >= HIDDEN_MIN_AREA && removed * 100.0 >= HIDDEN_MIN_PCT * before).then_some(out)
}

/// Obiekt z wyciętą maską `c` (kształt wektorowy obrysowany od nowa). None, gdy nie wyszło.
fn cut_object(o: &Object, c: Mask) -> Option<Object> {
    let mut n = o.clone();
    if n.vector.is_some() {
        n.vector = Some(crate::shapes::trace_mask(&c)?);
        return n.rebuild().then_some(n);
    }
    n.bbox = mask_bbox(&c)?;
    n.geom = Geom::Region(c);
    n.outline = OnceLock::new();
    n.stitch_cache = None;
    Some(n)
}

/// Wycięcie ma sens, gdy szyty sam obiekt ma wyraźnie mniej ściegów i nie więcej obcięć
/// (dziury dzielą rzędy tatami — przy wielu małych dziurach przejść i obcięć bywa więcej niż oszczędności).
fn worth_cutting(o: &Object, c: &Mask, sp: StitchParams) -> bool {
    let Some(n) = cut_object(o, c.clone()) else { return false };
    let mut before = [o.clone()];
    let mut after = [n];
    let (b, a) = (stitch(&mut before, sp).stats(), stitch(&mut after, sp).stats());
    a.stitches * 100 <= b.stitches * 95 && a.trims <= b.trims
}

/// Co da się poprawić (bez zmian w obiektach). `sp`: parametry ściegu z materiału.
pub fn plan(objects: &[Object], sp: StitchParams) -> Vec<Fix> {
    let (spacing, pull_comp) = (sp.spacing, sp.pull_comp);
    let mut out = Vec::new();
    // Najpierw to, co znika (duplikat: usuwany późniejszy; drobinki) — znikające nie zakrywają innych.
    let mut gone = vec![false; objects.len()];
    for (i, o) in objects.iter().enumerate().filter(|(_, o)| editable(o)) {
        if let Some(j) = (0..i).find(|&j| !gone[j] && objects[j].shown() && same(&objects[j], o)) {
            gone[i] = true;
            out.push(Fix { code: "duplicate", obj: i, value: j as f32 });
        } else if let (Geom::Region(m), true) = (&o.geom, is_fill(o.kind)) {
            let a = area(m);
            if a < TINY_AREA {
                gone[i] = true;
                out.push(Fix { code: "tiny_fill", obj: i, value: a });
            }
        }
    }
    for (i, o) in objects.iter().enumerate().filter(|&(i, o)| editable(o) && !gone[i]) {
        match (&o.geom, o.kind) {
            (Geom::Line { width, .. }, Kind::Satin) => {
                let w = o.vector.as_ref().and_then(|v| v.widths.iter().copied().reduce(f32::max)).unwrap_or(*width);
                let rail = o.vector.as_ref().is_some_and(|v| v.rail.is_some());
                if !rail && w > 0.0 && w < THIN_SATIN && o.opts.pull_comp.unwrap_or(pull_comp) > 0.0 {
                    out.push(Fix { code: "thin_satin_comp", obj: i, value: w });
                }
            }
            (Geom::Region(m), k) if is_fill(k) && cuttable(o) => {
                let later: Vec<&Object> = objects.iter().enumerate().skip(i + 1).filter(|&(j, _)| !gone[j]).map(|(_, l)| l).collect();
                if let Some(c) = cut_hidden(m, o.bbox, &later).filter(|c| worth_cutting(o, c, sp)) {
                    let a = area(m);
                    out.push(Fix { code: "hidden", obj: i, value: (a - area(&c)) * 100.0 / a });
                }
            }
            _ => {}
        }
        if let Some(s) = o.opts.spacing.filter(|&s| s > spacing + SPACING_SLACK) {
            out.push(Fix { code: "spacing_override", obj: i, value: s });
        }
    }
    out.sort_by_key(|f| (CODES.iter().position(|&c| c == f.code), f.obj));
    out
}

/// Stosuje poprawki o podanych kodach; zwraca, co zmieniono (indeksy sprzed usunięcia).
pub fn apply(objects: &mut Vec<Object>, codes: &[String], sp: StitchParams) -> Vec<Fix> {
    let want = |c: &str| codes.iter().any(|k| k == c);
    let fixes: Vec<Fix> = plan(objects, sp).into_iter().filter(|f| want(f.code)).collect();
    // Wycięcia liczone na oryginalnych maskach (przed innymi zmianami), potem wstawiane.
    let drop: Vec<usize> = fixes.iter().filter(|f| matches!(f.code, "duplicate" | "tiny_fill")).map(|f| f.obj).collect();
    let cuts: Vec<(usize, Object)> = fixes.iter().filter(|f| f.code == "hidden").filter_map(|f| {
        let o = &objects[f.obj];
        let Geom::Region(m) = &o.geom else { return None };
        let later: Vec<&Object> = objects.iter().enumerate().skip(f.obj + 1).filter(|(j, _)| !drop.contains(j)).map(|(_, l)| l).collect();
        cut_object(o, cut_hidden(m, o.bbox, &later)?).map(|n| (f.obj, n))
    }).collect();
    for (i, n) in cuts {
        objects[i] = n;
    }
    for f in &fixes {
        let o = &mut objects[f.obj];
        match f.code {
            "thin_satin_comp" => o.opts.pull_comp = Some(0.0),
            "spacing_override" => o.opts.spacing = None,
            _ => continue,
        }
        o.stitch_cache = None;
    }
    let mut k = 0;
    objects.retain(|_| {
        k += 1;
        !drop.contains(&(k - 1))
    });
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::polyneon;

    const SP: StitchParams = StitchParams { spacing: 0.25, stitch_len: 3.0, pull_comp: 0.0, push_comp: 0.0, satin_spacing: 0.2, underlay: crate::fill::Underlay::Auto };

    fn rect(x0: usize, y0: usize, x1: usize, y1: usize) -> Mask {
        let mut m = Mask::new(300, 300, 10.0);
        for y in y0..y1 {
            for x in x0..x1 {
                m.data[y * 300 + x] = true;
            }
        }
        m
    }

    fn fill(name: &str, t: usize, m: Mask) -> Object {
        let mut o = Object::region(name.into(), polyneon()[t].clone(), 45.0, m).unwrap();
        o.kind = Kind::Tatami;
        o.layer = 1;
        o
    }

    #[test]
    fn removes_duplicates_and_specks_and_cuts_hidden_background() {
        let bg = fill("bg", 0, rect(0, 0, 200, 200)); // 20 × 20 mm
        let top = fill("top", 1, rect(50, 50, 150, 150)); // 10 × 10 mm na środku
        let dup = fill("dup", 1, rect(50, 50, 150, 150));
        let speck = fill("speck", 2, rect(250, 250, 262, 262)); // 1,2 × 1,2 mm
        let mut objs = vec![bg, top, dup, speck];
        let codes: Vec<_> = plan(&objs, SP).into_iter().map(|f| (f.code, f.obj)).collect();
        assert_eq!(codes, [("duplicate", 2), ("tiny_fill", 3), ("hidden", 0)]);
        let all: Vec<String> = CODES.iter().map(|s| s.to_string()).collect();
        apply(&mut objs, &all, SP);
        assert_eq!(objs.len(), 2);
        let Geom::Region(m) = &objs[0].geom else { panic!() };
        // 400 − 100 mm² zakrytego środka.
        assert!((area(m) - 300.0).abs() < 1.0, "{}", area(m));
        assert!(plan(&objs, SP).is_empty());
    }

    #[test]
    fn keeps_background_under_thin_details() {
        let bg = fill("bg", 0, rect(0, 0, 200, 200));
        let stripe = fill("stripe", 1, rect(0, 95, 200, 105)); // pasek 1 mm
        assert!(plan(&[bg, stripe], SP).is_empty());
    }

    #[test]
    fn thin_satin_loses_comp_and_old_spacing_goes() {
        let mut s = Object::line("s".into(), polyneon()[0].clone(), vec![(0.0, 0.0), (20.0, 0.0)], 0.5).unwrap();
        s.kind = Kind::Satin;
        s.layer = 1;
        s.opts.spacing = Some(0.4);
        let mut objs = vec![s];
        let codes: Vec<_> = plan(&objs, StitchParams { pull_comp: 0.3, ..SP }).into_iter().map(|f| f.code).collect();
        assert_eq!(codes, ["thin_satin_comp", "spacing_override"]);
        apply(&mut objs, &["thin_satin_comp".into(), "spacing_override".into()], StitchParams { pull_comp: 0.3, ..SP });
        assert_eq!((objs[0].opts.pull_comp, objs[0].opts.spacing), (Some(0.0), None));
    }
}

#[cfg(test)]
mod grown_probe {
    /// Dylatacja nie może przesuwać maski (dawniej o promień w prawo i w dół: zakładka 0,8 mm z jednej strony, 0 z drugiej).
    #[test]
    fn grown_is_centered() {
        let mut m = crate::fill::Mask::new(20, 20, 10.0);
        m.data[10 * 20 + 10] = true; // piksel 1,0–1,1 mm
        let g = m.grown(0.2);
        let on: Vec<(f32, f32)> = (0..g.h).flat_map(|y| (0..g.w).map(move |x| (x, y))).filter(|&(x, y)| g.data[y * g.w + x])
            .map(|(x, y)| (g.ox + (x as f32 + 0.5) / g.ppm, g.oy + (y as f32 + 0.5) / g.ppm)).collect();
        let (minx, maxx) = on.iter().fold((9.0f32, 0.0f32), |a, p| (a.0.min(p.0), a.1.max(p.0)));
        let (miny, maxy) = on.iter().fold((9.0f32, 0.0f32), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let r = |v: f32| (v * 100.0).round() as i32;
        assert_eq!((on.len(), r(minx), r(maxx), r(miny), r(maxy)), (25, 85, 125, 85, 125));
    }
}

/// Prawdziwy projekt: `NUI=ścieżka.nui cargo test --release real_project -- --ignored --nocapture`.
/// `OUT=plik.pes` zapisuje wynik, `SP=0.2,4,0.35,0.6` podmienia odstęp, ścieg, kompensację i (opcjonalnie) cofnięcie startu.
#[cfg(test)]
mod real {
    #[test]
    #[ignore]
    fn real_project() {
        let path = std::env::var("NUI").expect("NUI");
        let p: crate::project::Project = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut objs: Vec<_> = p.objects.into_iter().filter_map(|o| o.into_object().unwrap()).collect();
        let mut sp = p.params.stitch();
        if let Ok(v) = std::env::var("SP") {
            let v: Vec<f32> = v.split(',').map(|x| x.parse().unwrap()).collect();
            (sp.spacing, sp.stitch_len, sp.pull_comp, sp.push_comp) = (v[0], v[1], v[2], v.get(3).copied().unwrap_or(0.0));
        }
        let t0 = std::time::Instant::now();
        let plan = super::plan(&objs, sp);
        eprintln!("plan {:?} ({} obiektów)", t0.elapsed(), objs.len());
        for f in &plan {
            eprintln!("  {} {} {:.2}", f.code, objs[f.obj].name, f.value);
        }
        let design = crate::objects::stitch(&mut objs, sp);
        if let Ok(out) = std::env::var("OUT") {
            std::fs::write(out, crate::pes::write_pes(&design, "TEST")).unwrap();
        }
        let before = design.stats();
        let all: Vec<String> = super::CODES.iter().map(|s| s.to_string()).collect();
        super::apply(&mut objs, &all, sp);
        let after = crate::objects::stitch(&mut objs, sp).stats();
        eprintln!("ściegi {} → {}, obcięcia {} → {}, kolory {} → {}", before.stitches, after.stitches, before.trims, after.trims, before.colors, after.colors);
    }
}

/// Gęstość pliku maszyny: `FILES="a.pes;b.dst" cargo test --release density_probe -- --ignored --nocapture`.
/// Średni odstęp ≈ pokryta powierzchnia / długość nici (wypełnienie co s mm ma 1/s mm nici na mm²).
#[cfg(test)]
mod density_probe {
    #[test]
    #[ignore]
    fn density_probe() {
        for f in std::env::var("FILES").unwrap().split(';') {
            let ext = f.rsplit('.').next().unwrap().to_lowercase();
            let d = crate::formats::read_machine(&std::fs::read(f).unwrap(), &ext).unwrap();
            let cell = 0.5f32;
            let mut cov = std::collections::HashSet::new();
            let (mut len, mut n) = (0f32, 0usize);
            for b in &d.blocks {
                for w in b.points.windows(2) {
                    if w[1].kind != crate::design::Move::Stitch || w[0].kind != crate::design::Move::Stitch { continue; }
                    n += 1;
                    let l = (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
                    if l > 12.0 { continue; }
                    len += l;
                    let k = (l / 0.1).ceil().max(1.0) as usize;
                    for i in 0..=k {
                        let t = i as f32 / k as f32;
                        let (x, y) = (w[0].x + t * (w[1].x - w[0].x), w[0].y + t * (w[1].y - w[0].y));
                        cov.insert(((x / cell).floor() as i32, (y / cell).floor() as i32));
                    }
                }
            }
            let area = cov.len() as f32 * cell * cell;
            let mut h = [0usize; 6];
            for b in &d.blocks {
                for w in b.points.windows(2).filter(|w| w[0].kind == crate::design::Move::Stitch && w[1].kind == crate::design::Move::Stitch) {
                    let l = (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
                    h[[0.5, 1.0, 1.5, 2.5, 3.5, f32::MAX].iter().position(|&e| l < e).unwrap()] += 1;
                }
            }
            let mut long = std::collections::BTreeMap::new();
            for b in &d.blocks {
                for w in b.points.windows(2).filter(|w| w[0].kind == crate::design::Move::Stitch && w[1].kind == crate::design::Move::Stitch) {
                    let l = (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
                    if l >= 2.5 && l < 9.0 { *long.entry((l * 2.0) as i32).or_insert(0usize) += 1; }
                }
            }
            eprintln!("  długie (co 0,5 mm): {:?}", long.iter().map(|(k, v)| (*k as f32 / 2.0, *v)).collect::<Vec<_>>());
            eprintln!("  <0,5 {} | 0,5–1 {} | 1–1,5 {} | 1,5–2,5 {} | 2,5–3,5 {} | >3,5 {}", h[0], h[1], h[2], h[3], h[4], h[5]);
            let s = d.stats();
            eprintln!("{}: {:.0}×{:.0} mm, ściegi {}, pokryte {:.0} mm², {:.1} ściegu/mm², średni odstęp ≈ {:.2} mm, śr. ścieg {:.2} mm",
                f.rsplit(['/', '\\']).next().unwrap(), s.width_mm, s.height_mm, n, area, n as f32 / area, area / len, len / n as f32);
        }
    }
}

/// Skąd biorą się obcięcia: `FILES="a.nui;b.nui" cargo test --release trim_probe -- --ignored --nocapture`.
#[cfg(test)]
mod trim_probe {
    use crate::design::Move;
    #[test]
    #[ignore]
    fn trim_probe() {
        for f in std::env::var("FILES").unwrap().split(';') {
            let p: crate::project::Project = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            let mut objs: Vec<_> = p.objects.into_iter().filter_map(|o| o.into_object().unwrap()).collect();
            for (i, name) in ["jak w pliku", "Mniej zmian nici"].into_iter().enumerate() {
            if i == 1 {
                let order = crate::objects::color_order(&objs);
                let mut old: Vec<_> = objs.into_iter().map(Some).collect();
                objs = order.into_iter().map(|k| old[k].take().unwrap()).collect();
            }
            let t0 = std::time::Instant::now();
            let d = crate::objects::stitch(&mut objs, p.params.stitch());
            if let Ok(dir) = std::env::var("OUTDIR") {
                let stem = std::path::Path::new(f).file_stem().unwrap().to_string_lossy();
                std::fs::write(format!("{dir}/{stem}-{i}.pes"), crate::pes::write_pes(&d, "TEST")).unwrap();
            }
            eprintln!("{name}, {:?}", t0.elapsed());
            let mut kinds = std::collections::BTreeMap::<String, (usize, Vec<f32>)>::new();
            for (b, marks) in d.blocks.iter().zip(&d.marks) {
                for i in 1..b.points.len() {
                    if b.points[i].kind != Move::TrimJump {
                        continue;
                    }
                    let at = |i: usize| marks.iter().rev().find(|m| m.0 <= i).map_or(0, |m| m.1.max(0) as usize);
                    // Rygiel przed obcięciem leży już za znacznikiem nowego obiektu.
                    let (o0, o1) = (at(i.saturating_sub(9)), at(i));
                    let (q0, q1) = (b.points[i - 1], b.points[i]);
                    let k = |o: usize| format!("{:?}{}", objs[o].kind, if objs[o].parts.is_empty() { "" } else { "(napis)" });
                    let key = if o0 == o1 { format!("w środku {}", k(o0)) } else { format!("{} -> {}", k(o0), k(o1)) };
                    let e = kinds.entry(key).or_default();
                    e.0 += 1;
                    e.1.push((q1.x - q0.x).hypot(q1.y - q0.y));
                }
            }
            let s = d.stats();
            eprintln!("{f}: obiekty {} ściegi {} obcięcia {} bloki {}", objs.len(), s.stitches, s.trims, d.blocks.len());
            let mut v: Vec<_> = kinds.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
            for (k, (n, mut l)) in v {
                l.sort_by(f32::total_cmp);
                eprintln!("  {n:4}  {k}  odległość mediana {:.1} mm, do 10 mm: {}", l[l.len() / 2], l.iter().filter(|&&x| x <= 10.0).count());
            }
            }
        }
    }
}
