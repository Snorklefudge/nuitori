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

#[derive(Clone, Copy, Debug)]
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
