//! Zaznaczenie na oryginale (różdżka, lasso) jako maska 0/255 w pikselach źródła.
//! Brak zaznaczenia = cały obraz. Poza zaznaczeniem piksele dostają alfę 0, więc segmentacja traktuje je jak tło.

use crate::threads::{dist2, to_lab};
use image::{imageops, GrayImage, Luma, RgbaImage};

#[derive(Clone, Copy)]
pub enum Mode {
    Replace,
    Add,
    Sub,
}

/// Spójny obszar podobnego koloru od punktu (x, y); tolerancja jako odległość w Lab.
pub fn wand(img: &RgbaImage, x: u32, y: u32, tol: f32) -> GrayImage {
    let (w, h) = img.dimensions();
    let mut sel = GrayImage::new(w, h);
    let seed = *img.get_pixel(x, y);
    let seed_lab = to_lab([seed[0], seed[1], seed[2]]);
    let seed_clear = seed[3] < 128;
    let tol2 = tol * tol;
    let matches = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        if seed_clear { p[3] < 128 } else { p[3] >= 128 && dist2(to_lab([p[0], p[1], p[2]]), seed_lab) < tol2 }
    };
    let mut stack = vec![(x, y)];
    sel.put_pixel(x, y, Luma([255]));
    while let Some((x, y)) = stack.pop() {
        let nbrs = [
            (x > 0).then(|| (x - 1, y)),
            (x + 1 < w).then(|| (x + 1, y)),
            (y > 0).then(|| (x, y - 1)),
            (y + 1 < h).then(|| (x, y + 1)),
        ];
        for (nx, ny) in nbrs.into_iter().flatten() {
            if sel.get_pixel(nx, ny)[0] == 0 && matches(nx, ny) {
                sel.put_pixel(nx, ny, Luma([255]));
                stack.push((nx, ny));
            }
        }
    }
    sel
}

/// Wielokąt (punkty w pikselach), wypełnienie parzysto-nieparzyste liniami poziomymi.
pub fn lasso(w: u32, h: u32, pts: &[[f32; 2]]) -> GrayImage {
    let mut sel = GrayImage::new(w, h);
    let n = pts.len();
    let mut xs = Vec::new();
    for y in 0..h {
        let fy = y as f32 + 0.5;
        xs.clear();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            if (a[1] <= fy) != (b[1] <= fy) {
                xs.push(a[0] + (fy - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks_exact(2) {
            let x0 = (pair[0] - 0.5).ceil().clamp(0.0, w as f32) as u32;
            let x1 = (pair[1] - 0.5).floor().clamp(-1.0, w as f32 - 1.0);
            if x1 >= 0.0 {
                for x in x0..=x1 as u32 {
                    sel.put_pixel(x, y, Luma([255]));
                }
            }
        }
    }
    sel
}

pub fn combine(old: Option<&GrayImage>, new: GrayImage, mode: Mode) -> GrayImage {
    let mut base = match (mode, old) {
        (Mode::Replace, _) => return new,
        (_, Some(o)) => o.clone(),
        (Mode::Add, None) => GrayImage::new(new.width(), new.height()),
        (Mode::Sub, None) => GrayImage::from_pixel(new.width(), new.height(), Luma([255])),
    };
    for (b, n) in base.pixels_mut().zip(new.pixels()) {
        if n[0] > 0 {
            b[0] = if matches!(mode, Mode::Add) { 255 } else { 0 };
        }
    }
    base
}

/// Pociągnięcie pędzlem: koła o promieniu `r` (piksele) wzdłuż łamanej.
pub fn brush(w: u32, h: u32, pts: &[[f32; 2]], r: f32) -> GrayImage {
    let mut m = GrayImage::new(w, h);
    let mut dab = |cx: f32, cy: f32| {
        let (x0, x1) = ((cx - r).floor().max(0.0) as u32, ((cx + r).ceil().max(0.0) as u32).min(w));
        let (y0, y1) = ((cy - r).floor().max(0.0) as u32, ((cy + r).ceil().max(0.0) as u32).min(h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= r * r {
                    m.put_pixel(x, y, Luma([255]));
                }
            }
        }
    };
    let step = (r * 0.5).max(1.0);
    for (i, p) in pts.iter().enumerate() {
        let q = pts.get(i + 1).unwrap_or(p);
        let n = ((q[0] - p[0]).hypot(q[1] - p[1]) / step).ceil().max(1.0) as usize;
        for k in 0..n {
            let t = k as f32 / n as f32;
            dab(p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t);
        }
    }
    if let Some(p) = pts.last() {
        dab(p[0], p[1]);
    }
    m
}

/// Wszystkie piksele podobne do koloru (nie tylko spójne) — jak „Usuń tło” w segmentacji.
pub fn color_key(img: &RgbaImage, rgb: [u8; 3], tol: f32) -> GrayImage {
    let key = to_lab(rgb);
    let mut m = GrayImage::new(img.width(), img.height());
    for (o, p) in m.pixels_mut().zip(img.pixels()) {
        if dist2(to_lab([p[0], p[1], p[2]]), key) < tol * tol {
            o[0] = 255;
        }
    }
    m
}

pub fn invert(sel: &mut GrayImage) {
    sel.pixels_mut().for_each(|p| p[0] = 255 - p[0]);
}

/// Kopia obrazu z alfą 0 poza zaznaczeniem.
#[cfg(test)]
pub fn apply(img: &RgbaImage, sel: &GrayImage) -> RgbaImage {
    let mut out = img.clone();
    for (p, s) in out.pixels_mut().zip(sel.pixels()) {
        if s[0] == 0 {
            p[3] = 0;
        }
    }
    out
}

/// Nakładka do podglądu (najdłuższy bok ≤ max): przyciemnienie poza zaznaczeniem, pomarańczowa krawędź.
pub fn overlay(sel: &GrayImage, max: u32) -> RgbaImage {
    let (w, h) = sel.dimensions();
    let s = (max as f32 / w.max(h) as f32).min(1.0);
    let small = imageops::resize(sel, ((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1), imageops::FilterType::Triangle);
    let (w, h) = small.dimensions();
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && small.get_pixel(x as u32, y as u32)[0] >= 128;
    RgbaImage::from_fn(w, h, |x, y| {
        let (x, y) = (x as i64, y as i64);
        if !on(x, y) {
            image::Rgba([0, 0, 0, 150])
        } else if !(on(x - 1, y) && on(x + 1, y) && on(x, y - 1) && on(x, y + 1)) {
            image::Rgba([255, 160, 51, 255])
        } else {
            image::Rgba([0, 0, 0, 0])
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lasso_wand_combine() {
        let sq = lasso(10, 10, &[[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]]);
        assert_eq!(sq.pixels().filter(|p| p[0] > 0).count(), 36);
        // Biały obraz z czerwonym kwadratem 4×4: różdżka na tle łapie wszystko poza kwadratem.
        let img = RgbaImage::from_fn(10, 10, |x, y| {
            if (3..7).contains(&x) && (3..7).contains(&y) { image::Rgba([255, 0, 0, 255]) } else { image::Rgba([255; 4]) }
        });
        let bg = wand(&img, 0, 0, 10.0);
        assert_eq!(bg.pixels().filter(|p| p[0] > 0).count(), 84);
        let keep = combine(None, bg, Mode::Sub);
        assert_eq!(keep.pixels().filter(|p| p[0] > 0).count(), 16);
        assert_eq!(apply(&img, &keep).get_pixel(0, 0)[3], 0);
    }
}
