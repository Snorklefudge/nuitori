//! Wzór haftu: bloki kolorów z ruchami igły. Jednostki: milimetry, oś Y w dół.

use crate::threads::Thread;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// Wkłucie igły.
    Stitch,
    /// Przesunięcie bez szycia (nić zostaje).
    Jump,
    /// Obcięcie nici, potem przesunięcie do punktu.
    TrimJump,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub kind: Move,
}

#[derive(Clone, Debug)]
pub struct ColorBlock {
    pub thread: Thread,
    pub points: Vec<Pt>,
}

#[derive(Clone, Debug, Default)]
pub struct Design {
    pub blocks: Vec<ColorBlock>,
    /// Dla każdego bloku: (indeks punktu, numer obiektu) — od którego punktu zaczyna się który obiekt (podgląd, krycie).
    pub marks: Vec<Vec<(usize, i32)>>,
}

pub struct Stats {
    pub stitches: usize,
    pub trims: usize,
    pub colors: usize,
    pub width_mm: f32,
    pub height_mm: f32,
    pub minutes: f32,
}

/// Maks. prędkość NV880E to 850 ściegów/min; realnie ~650 przy hafcie wypełnień.
const REAL_SPM: f32 = 650.0;
const MIN_PER_COLOR_CHANGE: f32 = 1.0;
const MIN_PER_TRIM: f32 = 0.1;

impl Design {
    pub fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut it = self.blocks.iter().flat_map(|b| b.points.iter());
        let first = it.next()?;
        let mut b = (first.x, first.y, first.x, first.y);
        for p in it {
            b.0 = b.0.min(p.x);
            b.1 = b.1.min(p.y);
            b.2 = b.2.max(p.x);
            b.3 = b.3.max(p.y);
        }
        Some(b)
    }

    /// Przesuwa wzór tak, by środek bounding boxa był w (0,0).
    pub fn center(&mut self) {
        if let Some((l, t, r, b)) = self.bounds() {
            let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
            for p in self.blocks.iter_mut().flat_map(|b| b.points.iter_mut()) {
                p.x -= cx;
                p.y -= cy;
            }
        }
    }

    /// Fastryga: prostokąt `margin` mm od wzoru z luźnych ściegów do 5 mm, szyty pierwszą nicią przed haftem.
    /// Bez ściegów zabezpieczających, żeby dało się go wypruć.
    pub fn basted(&self, margin: f32) -> Design {
        let mut d = self.clone();
        let Some((l, t, r, b)) = d.bounds().filter(|_| margin > 0.0) else { return d };
        let (l, t, r, b) = (l - margin, t - margin, r + margin, b + margin);
        let mut pts = vec![Pt { x: l, y: t, kind: Move::Jump }, Pt { x: l, y: t, kind: Move::Stitch }];
        for (x, y) in [(r, t), (r, b), (l, b), (l, t)] {
            let from = pts[pts.len() - 1];
            let n = ((x - from.x).hypot(y - from.y) / 5.0).ceil().max(1.0);
            pts.extend((1..=n as usize).map(|i| i as f32 / n).map(|k| Pt { x: from.x + (x - from.x) * k, y: from.y + (y - from.y) * k, kind: Move::Stitch }));
        }
        pts.push(pts[2]); // zakładka na jeden ścieg, żeby róg się nie rozszedł
        let Some(first) = d.blocks.iter_mut().find(|b| !b.points.is_empty()) else { return d };
        if first.points[0].kind == Move::Stitch {
            pts.push(first.points[0]);
        }
        let n = pts.len();
        first.points.splice(0..0, pts);
        // Obcięcie między fastrygą a haftem: ostatni dołożony skok albo pierwszy ruch wzoru.
        let cut = if first.points[n].kind == Move::Stitch { n - 1 } else { n };
        first.points[cut].kind = Move::TrimJump;
        d.marks.clear(); // numery punktów się przesunęły; kopia idzie tylko do pliku
        d
    }

    pub fn stats(&self) -> Stats {
        let stitches = self
            .blocks
            .iter()
            .flat_map(|b| &b.points)
            .filter(|p| p.kind == Move::Stitch)
            .count();
        let trims = self
            .blocks
            .iter()
            .flat_map(|b| &b.points)
            .filter(|p| p.kind == Move::TrimJump)
            .count();
        let colors = self.blocks.len();
        let (w, h) = self
            .bounds()
            .map(|(l, t, r, b)| (r - l, b - t))
            .unwrap_or((0.0, 0.0));
        let minutes = stitches as f32 / REAL_SPM
            + colors.saturating_sub(1) as f32 * MIN_PER_COLOR_CHANGE
            + trims as f32 * MIN_PER_TRIM;
        Stats { stitches, trims, colors, width_mm: w, height_mm: h, minutes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fastryga: 5 mm od wzoru, ściegi do 5 mm, potem obcięcie; ściegi wzoru bez zmian, także po zapisie do plików maszyn.
    #[test]
    fn basting_box() {
        let thread = crate::threads::polyneon()[0].clone();
        for start in [Move::Jump, Move::Stitch] {
            let pt = |x, y, kind| Pt { x, y, kind };
            let points = vec![pt(-10.0, -20.0, start), pt(-10.0, -20.0, Move::Stitch), pt(10.0, 20.0, Move::Stitch), pt(8.0, 20.0, Move::Stitch)];
            let d = Design { blocks: vec![ColorBlock { thread: thread.clone(), points: points.clone() }], marks: vec![] };
            let f = d.basted(5.0);
            assert_eq!(f.bounds(), Some((-15.0, -25.0, 15.0, 25.0)));
            assert_eq!((f.blocks.len(), f.stats().trims), (1, 1));
            let p = &f.blocks[0].points;
            let cut = p.iter().position(|q| q.kind == Move::TrimJump).unwrap();
            assert!(p[1..cut].windows(2).all(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y) <= 5.001));
            assert!(p[1..cut].iter().all(|q| q.kind == Move::Stitch && (q.x.abs() == 15.0 || q.y.abs() == 25.0)));
            assert_eq!(p[p.len() - 3..], points[1..]);
            assert_eq!((p[cut].x, p[cut].y), (-10.0, -20.0));
            for ext in ["pes", "dst", "jef", "exp"] {
                let back = crate::formats::read_machine(&crate::formats::write_machine(&f, ext, "T").unwrap(), ext).unwrap();
                let (l, t, r, b) = back.bounds().unwrap();
                assert!((r - l - 30.0).abs() < 0.25 && (b - t - 50.0).abs() < 0.25, "{ext}: {l} {t} {r} {b}");
            }
            assert_eq!(d.basted(0.0).blocks[0].points, points);
        }
    }
}
