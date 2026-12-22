//! Kontrola wzoru przed szyciem: miejsca, które na maszynie wyjdą źle (jak „checks” w ZigZag).

use crate::design::{Design, Move};
use crate::objects::{Geom, Kind, Object};
use crate::regions::max_half_width;

/// Jedno ostrzeżenie: kod (tekst w interfejsie), obiekt (indeks) lub cały wzór, wartość (mm albo liczba).
#[derive(Clone, Debug, serde::Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub obj: Option<usize>,
    pub value: f32,
}

/// Satyna szersza niż to: długie nitki zaczepiają się i luzują.
pub const SATIN_MAX: f32 = 8.0;
/// Satyna węższa niż to (narysowana szerokość, w najszerszym miejscu): nitki się zbijają w sznurek i rwą —
/// lepszy ścieg prosty albo szersza kolumna.
pub const SATIN_MIN: f32 = 0.6;
/// Wypełnienie węższe niż to wychodzi poszarpane — lepsza satyna.
pub const FILL_MIN: f32 = 1.5;
/// Napis niższy niż to traci czytelność (wnętrza liter się zalewają).
pub const TEXT_MIN: f32 = 5.0;
/// Ściegi krótsze niż to (mm) rwą nić i robią supełki (igła prawie w tej samej dziurce).
/// Nawroty między rzędami wypełnienia (≈ odstęp rzędów, 0,4–0,5 mm) są normalne — próg jest poniżej.
pub const SHORT: f32 = 0.3;

pub fn check(objects: &[Object], design: &Design) -> Vec<Issue> {
    let mut out = Vec::new();
    for (i, o) in objects.iter().enumerate().filter(|(_, o)| o.shown()) {
        let text = o.vector.as_ref().is_some_and(|v| v.text.is_some());
        if text {
            let h = o.bbox.3 - o.bbox.1;
            if h < TEXT_MIN {
                out.push(Issue { code: "small_text", obj: Some(i), value: h });
            }
            continue;
        }
        match (&o.geom, o.kind) {
            (Geom::Line { width, .. }, Kind::Satin) => {
                // Szerokości punktów (krzywe) albo stała szerokość; szyny (bez szerokości) pomijamy.
                let w = o.vector.as_ref().and_then(|v| v.widths.iter().copied().reduce(f32::max)).unwrap_or(*width);
                if w > SATIN_MAX {
                    out.push(Issue { code: "wide_satin", obj: Some(i), value: w });
                } else if w > 0.0 && w < SATIN_MIN && !o.vector.as_ref().is_some_and(|v| v.rail.is_some()) {
                    out.push(Issue { code: "thin_satin", obj: Some(i), value: w });
                }
            }
            (Geom::Region(m), Kind::Tatami | Kind::Contour | Kind::Gradient | Kind::Fur) => {
                let w = max_half_width(m) * 2.0;
                if w < FILL_MIN {
                    out.push(Issue { code: "narrow_fill", obj: Some(i), value: w });
                }
            }
            _ => {}
        }
    }
    // Krótkie ściegi na obiekt (znaczniki bloków mówią, od którego punktu szyje który obiekt):
    // problem, gdy to ≥ 10 % ściegów obiektu, a nie pojedyncze wkłucia na zakrętach.
    let mut short = vec![(0usize, 0usize); objects.len()];
    for (b, marks) in design.blocks.iter().zip(&design.marks) {
        let mut m = 0;
        for (k, w) in b.points.windows(2).enumerate() {
            while m + 1 < marks.len() && marks[m + 1].0 <= k + 1 {
                m += 1;
            }
            let Some(&(_, o)) = marks.get(m).filter(|(s, o)| *s <= k + 1 && *o >= 0) else { continue };
            if w[1].kind == Move::Stitch && w[0].kind == Move::Stitch {
                let c = &mut short[o as usize];
                c.1 += 1;
                if (w[1].x - w[0].x).hypot(w[1].y - w[0].y) < SHORT {
                    c.0 += 1;
                }
            }
        }
    }
    for (i, &(n, all)) in short.iter().enumerate() {
        if n >= 5 && n * 10 >= all {
            out.push(Issue { code: "short_stitches", obj: Some(i), value: n as f32 * 100.0 / all as f32 });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::threads::polyneon;

    #[test]
    fn flags_wide_satin_and_narrow_fill() {
        let t = polyneon()[0].clone();
        let mut sat = Object::line("s".into(), t.clone(), vec![(0.0, 0.0), (30.0, 0.0)], 10.0).unwrap();
        sat.kind = Kind::Satin;
        let mut m = crate::fill::Mask::new(100, 100, 10.0);
        for y in 40..50 {
            for x in 0..100 {
                m.data[y * 100 + x] = true; // pasek 1 mm × 10 mm
            }
        }
        let mut thin = Object::line("t".into(), t.clone(), vec![(0.0, 5.0), (30.0, 5.0)], 0.4).unwrap();
        thin.kind = Kind::Satin;
        let mut fill = Object::region("f".into(), t, 45.0, m).unwrap();
        fill.kind = Kind::Tatami;
        let codes: Vec<_> = check(&[sat, thin, fill], &Design::default()).into_iter().map(|i| i.code).collect();
        assert_eq!(codes, ["wide_satin", "thin_satin", "narrow_fill"]);
    }
}

#[cfg(test)]
mod stitch_xf_tests {
    use crate::design::{Move, Pt};
    use crate::objects::Object;

    #[test]
    fn rotating_imported_stitches_swaps_size() {
        let pts = vec![Pt { x: 0.0, y: 0.0, kind: Move::Stitch }, Pt { x: 20.0, y: 5.0, kind: Move::Stitch }];
        let mut o = Object::stitches("s".into(), crate::threads::polyneon()[0].clone(), pts).unwrap();
        assert!(o.linear_stitches([0.0, -1.0, 1.0, 0.0]));
        let b = o.bbox;
        assert!(((b.2 - b.0) - 5.0).abs() < 1e-4 && ((b.3 - b.1) - 20.0).abs() < 1e-4, "{b:?}");
        assert_eq!(((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0), (10.0, 2.5)); // środek bez zmian
    }
}

#[cfg(test)]
mod applique_tests {
    use crate::objects::{stitch, Kind, Object};

    #[test]
    fn applique_sews_three_stops_in_one_thread() {
        let t = crate::threads::polyneon()[3].clone();
        let mut m = crate::fill::Mask::new(200, 200, 10.0);
        for y in 50..150 {
            for x in 50..150 {
                m.data[y * 200 + x] = true; // kwadrat 10 × 10 mm
            }
        }
        let mut o = Object::region("a".into(), t.clone(), 45.0, m).unwrap();
        o.kind = Kind::Applique;
        let p = crate::objects::StitchParams { spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, push_comp: 0.0, satin_spacing: 0.2, underlay: crate::fill::Underlay::Auto };
        let mut objs = [o];
        let d = stitch(&mut objs, p);
        assert_eq!(d.blocks.len(), 3);
        assert!(d.blocks.iter().all(|b| b.thread == t));
        // Satyna (ostatni blok) ma dużo więcej wkłuć niż linie proste.
        assert!(d.blocks[2].points.len() > 3 * d.blocks[0].points.len());
        // Ostatnie zakończenie (ściegi wiążące przy końcu wzoru) nie należy do obiektu.
        let total = d.blocks.iter().flat_map(|b| &b.points).filter(|p| p.kind == crate::design::Move::Stitch).count();
        assert!(total - objs[0].stitches <= 8, "{total} vs {}", objs[0].stitches);
    }
}

#[cfg(test)]
mod satin_ring_tests {
    use crate::fill::{Mask, PathBuilder, Underlay};

    /// Pierścień ~1,6 mm × obwód ~85 mm: satyna po szkielecie szyta raz (dawniej ślady dublowały się kilkadziesiąt razy).
    #[test]
    fn ring_satin_is_sewn_once() {
        let (n, ppm) = (150usize, 5.0f32);
        let mut m = Mask::new(n, n, ppm);
        let c = n as f32 / 2.0;
        for y in 0..n {
            for x in 0..n {
                let r = ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt() / ppm;
                m.data[y * n + x] = (13.0..14.6).contains(&r);
            }
        }
        let mut path = PathBuilder::default();
        crate::regions::satin_region(&m, 0.2, Underlay::Light, &mut path);
        let st = path.pts.iter().filter(|p| p.kind == crate::design::Move::Stitch).count();
        assert!((300..1500).contains(&st), "{st}");
    }
}
