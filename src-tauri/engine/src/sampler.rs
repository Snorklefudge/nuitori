//! Próbnik testowy na koszulkę: jeden haft ~90 × 62 mm, który pokazuje na prawdziwym materiale
//! (1) jaki odstęp rzędów kryje bez „tektury”, (2) jaka kompensacja trafia w obrys szyty później,
//! (3) od jakiej szerokości satyna wygląda dobrze. Kolumny numerowane kreskami pod spodem (1–5 od lewej).

use crate::fill::Mask;
use crate::objects::{Kind, Object};
use crate::threads::Thread;

pub const SPACINGS: [f32; 5] = [0.18, 0.20, 0.22, 0.25, 0.30];
pub const PULL_COMPS: [f32; 5] = [0.0, 0.2, 0.35, 0.5, 0.7];
pub const SATIN_WIDTHS: [f32; 5] = [0.6, 1.0, 1.5, 2.5, 4.0];
/// Kolumny: lewy brzeg, szerokość kwadratu (mm).
const COL: f32 = 18.0;
const SQ: f32 = 14.0;

fn thread(rgb: [u8; 3], name: &str) -> Thread {
    Thread { rgb, name: name.into(), code: String::new() }
}

fn square(name: String, t: &Thread, x: f32, y: f32, angle: f32) -> Object {
    let ppm = 10.0;
    let n = (SQ * ppm) as usize;
    let mut m = Mask::new(n, n, ppm);
    m.data.iter_mut().for_each(|b| *b = true);
    (m.ox, m.oy) = (x, y);
    let mut o = Object::region(name, t.clone(), angle, m).unwrap();
    o.kind = Kind::Tatami;
    o.layer = 1;
    o
}

pub fn sampler() -> Vec<Object> {
    let green = thread([0, 150, 70], "Green");
    let white = thread([235, 235, 235], "White");
    let black = thread([20, 20, 20], "Black");
    let mut out = Vec::new();
    // Rząd 1: gęstość (rzędy pod 45°, kompensacja jak w presecie koszulki).
    for (i, &s) in SPACINGS.iter().enumerate() {
        let mut o = square(format!("Odstęp {s:.2}"), &green, i as f32 * COL, 0.0, 45.0);
        (o.opts.spacing, o.opts.pull_comp) = (Some(s), Some(0.35));
        out.push(o);
    }
    // Rząd 2: kompensacja (rzędy poziome: boki pokazują ściąganie, końce rzędów — wypychanie).
    let y2 = 20.0;
    for (i, &c) in PULL_COMPS.iter().enumerate() {
        let mut o = square(format!("Kompensacja {c:.2}"), &green, i as f32 * COL, y2, 0.0);
        (o.opts.spacing, o.opts.pull_comp) = (Some(0.20), Some(c));
        out.push(o);
    }
    // Rząd 3: satyny o rosnącej szerokości, 12 mm wysokości.
    let y3 = 40.0;
    for (i, &w) in SATIN_WIDTHS.iter().enumerate() {
        let x = i as f32 * COL + SQ / 2.0;
        let mut o = Object::line(format!("Satyna {w:.1}"), white.clone(), vec![(x, y3), (x, y3 + 12.0)], w).unwrap();
        o.kind = Kind::Satin;
        o.layer = 1;
        o.opts.pull_comp = Some(0.0);
        out.push(o);
    }
    // Czarne obrysy rzędu 2 (satyna 0,8 mm po brzegu kwadratu, jak kontury w doom) — szyte na końcu.
    for i in 0..PULL_COMPS.len() {
        let (x0, y0) = (i as f32 * COL, y2);
        let (x1, y1) = (x0 + SQ, y0 + SQ);
        let pts = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
        let mut o = Object::line(format!("Obrys {}", i + 1), black.clone(), pts, 0.8).unwrap();
        o.kind = Kind::Satin;
        o.layer = 1;
        o.opts.pull_comp = Some(0.0);
        out.push(o);
    }
    // Numery kolumn: 1–5 krótkich kresek ściegiem potrójnym pod rzędem satyn.
    let yn = 56.0;
    for i in 0..5 {
        for k in 0..=i {
            let x = i as f32 * COL + SQ / 2.0 - i as f32 * 0.75 + k as f32 * 1.5;
            let mut o = Object::line(format!("Nr {}", i + 1), black.clone(), vec![(x, yn), (x, yn + 3.0)], 0.4).unwrap();
            o.kind = Kind::Running;
            o.layer = 1;
            o.opts.repeats = Some(3);
            out.push(o);
        }
    }
    out
}

/// Mały próbnik kontrolny (ok. 43 × 15 mm, 2 kolory) na zwykłych ustawieniach materiału, do doszycia obok dużego:
/// kwadrat z rzędami poziomymi, kwadrat 45° (oba z obrysem 0,8 mm jak na wypełnieniu) i satyna 4 mm.
pub fn mini() -> Vec<Object> {
    let green = thread([0, 150, 70], "Green");
    let grey = thread([150, 150, 150], "Grey");
    let step = SQ + 5.0;
    let mut out: Vec<Object> = [0.0, 45.0].iter().enumerate()
        .map(|(i, &a)| square(format!("Kwadrat {a:.0}°"), &green, i as f32 * step, 0.0, a)).collect();
    for i in 0..2 {
        let (x0, x1) = (i as f32 * step, i as f32 * step + SQ);
        let mut o = Object::line(format!("Obrys {}", i + 1), grey.clone(), vec![(x0, 0.0), (x1, 0.0), (x1, SQ), (x0, SQ), (x0, 0.0)], 0.8).unwrap();
        (o.kind, o.layer) = (Kind::Satin, 1);
        // Obrys leży na krawędzi, więc „na wypełnieniu” nie wykryje się samo.
        o.opts.pull_comp = Some(0.35 * crate::objects::ON_FILL_COMP);
        out.push(o);
    }
    let x = 2.0 * step + 2.0;
    let mut o = Object::line("Satyna 4.0".into(), grey, vec![(x, 0.0), (x, SQ)], 4.0).unwrap();
    (o.kind, o.layer) = (Kind::Satin, 1);
    out.push(o);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::Move;
    use crate::fill::Underlay;

    /// Szew obrysu: start, podkład i koniec nie mogą zbić wkłuć w jednym punkcie (supeł pod spodem na próbniku z 22.12: 14–17).
    #[test]
    fn outlines_have_no_knot_at_the_seam() {
        let p = crate::objects::StitchParams { spacing: 0.2, stitch_len: 4.0, pull_comp: 0.35, push_comp: 0.0, satin_spacing: 0.2, underlay: Underlay::Auto };
        let d = crate::objects::stitch(&mut sampler(), p);
        let mut worst = Vec::new();
        for run in d.blocks[2].points.split(|p| p.kind != Move::Stitch).filter(|r| r.len() > 100) {
            let near = |a: &crate::design::Pt| run.iter().filter(|b| (a.x - b.x).hypot(a.y - b.y) <= 0.5).count();
            worst.push(run.iter().map(near).max().unwrap());
        }
        assert!(worst.len() == 5 && worst.iter().all(|&n| n <= 11), "wkłucia w promieniu 0,5 mm: {worst:?}");
    }
}
