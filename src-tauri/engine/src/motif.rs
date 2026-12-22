//! Wzorki: lekkie wypełnienie z powtarzanego motywu, szyte ściegiem prostym jednym ciągiem.

use crate::fill::{edge_route, resample, running, Mask, PathBuilder};
use crate::regions::{distance, iso_lines};

/// Domyślna wielkość motywu (mm).
pub const MOTIF_SIZE: f32 = 6.0;
/// Motyw kończy się tyle mm od brzegu kształtu; tam biegnie cienki obrys, po którym idą przejścia.
const INSET: f32 = 0.6;
/// Najdłuższy ścieg (mm): na prostych i na łukach (krótki, żeby były gładkie).
const STITCH: f32 = 2.2;
const CURVE_STITCH: f32 = 1.1;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motif {
    /// Rybia łuska: półkola na przemian.
    #[default]
    Scales,
    Diamonds,
    Waves,
    Hearts,
    Stars,
}

impl Motif {
    /// Jeden motyw o wielkości `s`: łamana od (0, y) do (szerokość, y), odstęp rzędów, przesunięcie co drugiego rzędu (część szerokości).
    fn unit(self, s: f32) -> (Vec<(f32, f32)>, f32, f32) {
        use std::f32::consts::{PI, TAU};
        let curve = |n: usize, f: &dyn Fn(f32) -> (f32, f32)| -> Vec<(f32, f32)> { (0..=n).map(|i| f(i as f32 / n as f32)).collect() };
        // Wzór w osi y do góry; ekran i materiał mają y w dół.
        match self {
            Motif::Scales => (curve(24, &|t| (s / 2.0 * (1.0 - (PI * t).cos()), -s / 2.0 * (PI * t).sin())), s / 2.0, 0.5),
            Motif::Diamonds => (vec![(0.0, 0.0), (s / 2.0, -s * 0.6), (s, 0.0)], s * 0.6, 0.5),
            Motif::Waves => (curve(24, &|t| (s * 1.5 * t, -s * 0.18 * (TAU * t).sin())), s * 0.45, 0.0),
            Motif::Hearts => {
                let (w, k) = (s * 1.4, s / 29.0);
                let mut v = vec![(0.0, 0.0)];
                v.extend(curve(48, &|t| {
                    let a = PI + TAU * t;
                    let y = 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos() + 17.0;
                    (w / 2.0 + 16.0 * a.sin().powi(3) * k, -y * k)
                }));
                v.push((w, 0.0));
                (v, s * 1.2, 0.5)
            }
            Motif::Stars => {
                // Gwiazda jedną kreską: przez pięć wierzchołków; wejście lewym ramieniem, wyjście prawym.
                let w = s * 1.4;
                let tip = |deg: f32| (w / 2.0 + s / 2.0 * deg.to_radians().cos(), -s / 2.0 * (deg.to_radians().sin() - 18f32.to_radians().sin()));
                let mut v = vec![(0.0, 0.0)];
                v.extend([162.0, 18.0, 234.0, 90.0, 306.0, 162.0, 18.0].map(tip));
                v.push((w, 0.0));
                (v, s * 1.15, 0.5)
            }
        }
    }
}

/// Wkłucia na łamanej: w każdym narożniku i równo między nimi.
fn needle(line: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let dir = |a: (f32, f32), b: (f32, f32)| (b.1 - a.1).atan2(b.0 - a.0);
    let mut out = vec![line[0]];
    let mut from = 0;
    for i in 1..line.len() {
        let corner = i + 1 == line.len() || {
            let d = (dir(line[i], line[i + 1]) - dir(line[i - 1], line[i])).abs();
            d.min(std::f32::consts::TAU - d) > 0.6
        };
        if corner {
            let part = &line[from..=i];
            let len: f32 = part.windows(2).map(|w| gap(w[0], w[1])).sum();
            let step = if len > gap(part[0], line[i]) * 1.01 { CURVE_STITCH } else { STITCH };
            let n = (len / step).ceil().max(1.0);
            let mid = resample(part, len / n);
            out.extend(mid.iter().skip(1).take(n as usize - 1));
            out.push(line[i]);
            from = i;
        }
    }
    out
}

fn gap(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Wypełnia kształt motywem `size` mm pod kątem `angle`; dookoła cienki obrys.
pub fn motif_fill(mask: &Mask, motif: Motif, size: f32, angle: f32, path: &mut PathBuilder) {
    let (sin, cos) = angle.to_radians().sin_cos();
    let depth = distance(mask);
    let inside = |(x, y): (f32, f32)| {
        let (px, py) = ((x - mask.ox) * mask.ppm, (y - mask.oy) * mask.ppm);
        px >= 0.0 && py >= 0.0 && (px as usize) < mask.w && (py as usize) < mask.h && depth[py as usize * mask.w + px as usize] >= INSET
    };
    // Zakres kształtu w układzie rzędów (u wzdłuż, v w poprzek).
    let (w, h) = (mask.w as f32 / mask.ppm, mask.h as f32 / mask.ppm);
    let uv = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| ((x + mask.ox) * cos + (y + mask.oy) * sin, -(x + mask.ox) * sin + (y + mask.oy) * cos));
    let range = |f: fn(&(f32, f32)) -> f32| uv.iter().map(f).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
    let ((u0, u1), (v0, v1)) = (range(|p| p.0), range(|p| p.1));

    let (unit, pitch, shift) = motif.unit(size);
    let width = unit.last().unwrap().0;
    let figure = matches!(motif, Motif::Hearts | Motif::Stars);
    let mut runs: Vec<Vec<(f32, f32)>> = Vec::new();
    // Środek wzoru w środku kształtu.
    let tall = unit.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let (uc, vc) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0 - (tall.0 + tall.1) / 2.0);
    let n = ((v1 - v0) / 2.0 / pitch).ceil() as i32 + 1;
    let m = ((u1 - u0) / 2.0 / width).ceil() as i32 + 1;
    for r in -n..=n {
        let off = if r.rem_euclid(2) == 1 { shift * width } else { 0.0 };
        let mut line: Vec<(f32, f32)> = Vec::new();
        let mut whole = 0;
        for k in -m..=m {
            let at = |p: &(f32, f32)| {
                let (u, v) = (uc + (k as f32 - 0.5) * width + off + p.0, vc + r as f32 * pitch + p.1);
                (u * cos - v * sin, u * sin + v * cos)
            };
            // Serca i gwiazdy tylko w całości; w miejscu uciętej zostaje sama linia.
            if figure && !unit[1..unit.len() - 1].iter().all(|p| inside(at(p))) {
                line.extend([unit[0], unit[unit.len() - 1]].iter().map(at));
            } else {
                whole += 1;
                line.extend(unit.iter().skip(usize::from(k > -m)).map(at));
            }
        }
        if whole == 0 {
            continue;
        }
        // Przycięcie do kształtu co 0,2 mm (narożniki motywu zostają).
        let mut run: Vec<(f32, f32)> = Vec::new();
        let mut cut = |run: &mut Vec<(f32, f32)>| {
            let done = std::mem::take(run);
            if done.windows(2).map(|w| gap(w[0], w[1])).sum::<f32>() >= 1.5 {
                runs.push(done);
            }
        };
        for s in line.windows(2) {
            let steps = (gap(s[0], s[1]) / 0.2).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                let p = (s[0].0 + (s[1].0 - s[0].0) * t, s[0].1 + (s[1].1 - s[0].1) * t);
                if !inside(p) {
                    cut(&mut run)
                } else if run.last().map_or(true, |&q| gap(p, q) > 0.01) {
                    run.push(p)
                }
            }
        }
        cut(&mut run);
    }

    // Obrys i brzegi dziur. Przejście między nimi byłoby widać, więc `go` (schowa pod późniejszym obiektem albo obetnie).
    let rings = iso_lines(mask, &depth, INSET);
    for ring in rings.iter().filter(|r| r.len() > 8) {
        let mut l = ring.clone();
        if gap(l[0], l[l.len() - 1]) < 0.1 {
            l.pop();
            let here = path.pos().unwrap_or(l[0]);
            let k = (0..l.len()).min_by(|&a, &b| gap(l[a], here).total_cmp(&gap(l[b], here))).unwrap();
            l.rotate_left(k);
            l.push(l[0]);
        }
        running(&l, 2.0, path);
    }
    while !runs.is_empty() {
        let here = path.pos().unwrap_or(runs[0][0]);
        let (i, rev, _) = runs.iter().enumerate()
            .flat_map(|(i, r)| [(i, false, gap(here, r[0])), (i, true, gap(here, *r.last().unwrap()))])
            .min_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let mut run = runs.swap_remove(i);
        if rev {
            run.reverse();
        }
        // Do następnego kawałka po obrysie.
        if gap(here, run[0]) > 1.0 {
            if let Some(way) = edge_route(&rings, here, run[0]) {
                for &(x, y) in &resample(&way, STITCH)[1..] {
                    path.stitch(x, y);
                }
            }
        }
        path.go(run[0].0, run[0].1);
        for &(x, y) in &needle(&run)[1..] {
            path.stitch(x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::Move;

    #[test]
    fn repeated_points_do_not_hang() {
        assert!(needle(&[(0.0, 0.0), (0.0, 0.0), (3.0, 0.0), (3.0, 0.0)]).len() < 10);
    }

    /// Lekkiego wypełnienia nic nie zakryje: żaden ścieg nie może iść przez środek poza motywem — ani przez dziurę.
    #[test]
    fn holes_are_not_crossed() {
        let mut m = Mask::new(300, 300, 10.0);
        for y in 0..300 {
            for x in 0..300 {
                m.data[y * 300 + x] = (x as f32 - 150.0).hypot(y as f32 - 150.0) > 50.0;
            }
        }
        for motif in [Motif::Scales, Motif::Hearts] {
            let mut path = PathBuilder::default();
            motif_fill(&m, motif, MOTIF_SIZE, 0.0, &mut path);
            for w in path.pts.windows(2).filter(|w| w[1].kind == Move::Stitch) {
                let (x, y) = ((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0);
                assert!((x - 15.0).hypot(y - 15.0) > 5.0, "{motif:?}: przez dziurę {x} {y}");
            }
        }
    }

    #[test]
    fn motifs_stay_inside_and_need_no_trims() {
        let mut m = Mask::new(400, 300, 10.0);
        for y in 0..300 {
            for x in 0..400 {
                let (dx, dy) = ((x as f32 - 200.0) / 195.0, (y as f32 - 150.0) / 145.0);
                m.data[y * 400 + x] = dx * dx + dy * dy <= 1.0;
            }
        }
        for motif in [Motif::Scales, Motif::Diamonds, Motif::Waves, Motif::Hearts, Motif::Stars] {
            for angle in [0.0, 30.0] {
                let mut path = PathBuilder::default();
                motif_fill(&m, motif, MOTIF_SIZE, angle, &mut path);
                let trims = path.pts.iter().skip(1).filter(|p| p.kind == Move::TrimJump).count();
                assert!(trims <= 1, "{motif:?} {angle}: obcięcia {trims}");
                assert!(path.pts.len() > 200, "{motif:?}: {} ściegów", path.pts.len());
                for w in path.pts.windows(2) {
                    assert!(m.get_mm(w[1].x, w[1].y), "{motif:?}: wkłucie poza kształtem {} {}", w[1].x, w[1].y);
                    assert!(gap((w[0].x, w[0].y), (w[1].x, w[1].y)) <= 3.05 || w[1].kind == Move::TrimJump, "{motif:?}: za długi ścieg");
                }
            }
        }
    }
}
