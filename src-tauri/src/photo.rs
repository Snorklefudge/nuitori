//! Zdjęcie → obiekty: przycięcie tła, skalowanie, redukcja do N nici (k-means w Lab),
//! czyszczenie drobnych plam. Każdy kolor to jeden obiekt-obszar.

use crate::fill::Mask;
use crate::objects::Object;
use crate::threads::{dist2, to_lab, Thread};
use image::{imageops, RgbaImage};

/// Rozdzielczość robocza masek.
pub const PPM: f32 = 5.0;
const BG: u8 = u8::MAX;

#[derive(Clone, Debug, PartialEq)]
pub struct PhotoParams {
    pub width_mm: f32,
    pub colors: usize,
    pub remove_bg: bool,
    pub bg_rgb: [u8; 3],
    /// Tolerancja tła (odległość w Lab).
    pub bg_tol: f32,
    /// Plamy mniejsze niż detail_mm × detail_mm są wchłaniane przez sąsiadów.
    pub detail_mm: f32,
}

pub fn segment(src: &RgbaImage, p: &PhotoParams, threads: &[Thread]) -> Vec<Object> {
    let (x0, y0, x1, y1) = foreground_bbox(src, p);
    let src = imageops::crop_imm(src, x0, y0, x1 - x0, y1 - y0).to_image();
    let w = ((p.width_mm * PPM).round() as u32).max(8);
    let h = ((w as f32 * src.height() as f32 / src.width() as f32).round() as u32).max(8);
    let img = imageops::resize(&src, w, h, imageops::FilterType::Triangle);
    let img = imageops::blur(&img, (p.detail_mm * PPM / 4.0).max(0.8));
    let (w, h) = (w as usize, h as usize);

    // Tło: przezroczystość albo kolor bliski wybranemu.
    let bg_lab = to_lab(p.bg_rgb);
    let tol2 = p.bg_tol * p.bg_tol;
    let labs: Vec<Option<[f32; 3]>> = img
        .pixels()
        .map(|px| {
            let lab = to_lab([px[0], px[1], px[2]]);
            let is_bg = px[3] < 128 || (p.remove_bg && dist2(lab, bg_lab) < tol2);
            (!is_bg).then_some(lab)
        })
        .collect();

    let centers = kmeans(&labs, p.colors.max(1));
    // Środki → najbliższe nici (bez duplikatów).
    let thread_labs: Vec<[f32; 3]> = threads.iter().map(|t| to_lab(t.rgb)).collect();
    let mut chosen: Vec<usize> = Vec::new();
    for c in &centers {
        let i = nearest_lab(*c, &thread_labs);
        if !chosen.contains(&i) {
            chosen.push(i);
        }
    }
    let chosen_labs: Vec<[f32; 3]> = chosen.iter().map(|&i| thread_labs[i]).collect();
    let mut labels: Vec<u8> = labs
        .iter()
        .map(|l| l.map_or(BG, |l| nearest_lab(l, &chosen_labs) as u8))
        .collect();

    let radius = ((p.detail_mm * PPM / 2.0).round() as usize).max(1);
    majority_filter(&mut labels, w, h, radius);
    majority_filter(&mut labels, w, h, radius);
    let min_area = ((p.detail_mm * PPM).powi(2)).round() as usize;
    absorb_small_regions(&mut labels, w, h, min_area.max(1));

    // Kolejność: największe powierzchnie najpierw, detale na wierzchu.
    let mut order: Vec<usize> = (0..chosen.len()).collect();
    let area = |i: usize| labels.iter().filter(|&&l| l as usize == i).count();
    order.sort_by_key(|&i| std::cmp::Reverse(area(i)));


    order
        .iter()
        .enumerate()
        .filter_map(|(n, &ci)| {
            let mut mask = Mask::new(w, h, PPM);
            for (m, &l) in mask.data.iter_mut().zip(&labels) {
                *m = l as usize == ci;
            }
            let t = threads[chosen[ci]].clone();
            let mut o = Object::region(format!("Kolor {} – {}", n + 1, t.name), t, 45.0 + n as f32 * 45.0, mask)?;
            o.kind = crate::objects::Kind::Tatami;
            Some(o)
        })
        .collect()
}

fn nearest_lab(c: [f32; 3], labs: &[[f32; 3]]) -> usize {
    (0..labs.len()).min_by(|&a, &b| dist2(c, labs[a]).total_cmp(&dist2(c, labs[b]))).unwrap_or(0)
}

/// K-means w Lab na próbce pikseli; start k-means++ z deterministycznym LCG.
fn kmeans(labs: &[Option<[f32; 3]>], k: usize) -> Vec<[f32; 3]> {
    let all: Vec<[f32; 3]> = labs.iter().flatten().copied().collect();
    if all.is_empty() {
        return vec![];
    }
    let stride = (all.len() / 30_000).max(1);
    let pts: Vec<[f32; 3]> = all.iter().step_by(stride).copied().collect();
    let mut seed = 0x2545F4914F6CDD1Du64;
    let mut rnd = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f32 / (1u64 << 31) as f32
    };
    let mut centers = vec![pts[(rnd() * pts.len() as f32) as usize % pts.len()]];
    while centers.len() < k {
        let d: Vec<f32> = pts.iter().map(|p| centers.iter().map(|c| dist2(*p, *c)).fold(f32::MAX, f32::min)).collect();
        let total: f32 = d.iter().sum();
        if total <= 0.0 {
            break;
        }
        let mut t = rnd() * total;
        let i = d.iter().position(|&x| { t -= x; t <= 0.0 }).unwrap_or(pts.len() - 1);
        centers.push(pts[i]);
    }
    for _ in 0..20 {
        let mut sums = vec![[0f32; 4]; centers.len()];
        for p in &pts {
            let i = nearest_lab(*p, &centers);
            for j in 0..3 {
                sums[i][j] += p[j];
            }
            sums[i][3] += 1.0;
        }
        for (c, s) in centers.iter_mut().zip(&sums) {
            if s[3] > 0.0 {
                *c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
            }
        }
    }
    centers
}

/// Spójne obszary mniejsze niż `min_area` przejmują najczęstszą etykietę sąsiadów.
fn absorb_small_regions(labels: &mut [u8], w: usize, h: usize, min_area: usize) {
    let mut seen = vec![false; labels.len()];
    let mut stack = Vec::new();
    let mut region = Vec::new();
    for start in 0..labels.len() {
        if seen[start] {
            continue;
        }
        let l = labels[start];
        region.clear();
        let mut border = [0usize; 256];
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            region.push(i);
            let (x, y) = (i % w, i / w);
            let nbrs = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            for j in nbrs.into_iter().flatten() {
                if labels[j] == l {
                    if !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                } else {
                    border[labels[j] as usize] += 1;
                }
            }
        }
        if region.len() < min_area {
            if let Some((nl, _)) = border.iter().enumerate().filter(|(_, c)| **c > 0).max_by_key(|(_, c)| **c) {
                for &i in &region {
                    labels[i] = nl as u8;
                }
            }
        }
    }
}

/// Wygładzenie: każdy piksel przyjmuje najczęstszą etykietę z okna (2r+1)². Usuwa paski węższe niż ~r.
fn majority_filter(labels: &mut Vec<u8>, w: usize, h: usize, r: usize) {
    let src = labels.clone();
    let mut counts = [0u32; 256];
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(r), (y + r).min(h - 1));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r).min(w - 1));
            let mut best = (src[y * w + x], 0u32);
            for yy in y0..=y1 {
                for &l in &src[yy * w + x0..=yy * w + x1] {
                    counts[l as usize] += 1;
                    if counts[l as usize] > best.1 {
                        best = (l, counts[l as usize]);
                    }
                }
            }
            labels[y * w + x] = best.0;
            for yy in y0..=y1 {
                for &l in &src[yy * w + x0..=yy * w + x1] {
                    counts[l as usize] = 0;
                }
            }
        }
    }
}

/// Prostokąt motywu (bez tła) w pikselach oryginału: (x0, y0, x1, y1).
pub fn foreground_bbox(src: &RgbaImage, p: &PhotoParams) -> (u32, u32, u32, u32) {
    let scale = (src.width().max(src.height()) as f32 / 400.0).max(1.0);
    let (tw, th) = ((src.width() as f32 / scale) as u32, (src.height() as f32 / scale) as u32);
    let thumb = imageops::thumbnail(src, tw.max(1), th.max(1));
    let bg_lab = to_lab(p.bg_rgb);
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, px) in thumb.enumerate_pixels() {
        let is_bg = px[3] < 128 || (p.remove_bg && dist2(to_lab([px[0], px[1], px[2]]), bg_lab) < p.bg_tol * p.bg_tol);
        if !is_bg {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
    }
    if x0 > x1 {
        return (0, 0, src.width(), src.height());
    }
    let s = |v: u32, max: u32| ((v as f32 * scale) as u32).min(max);
    (s(x0, src.width()), s(y0, src.height()), s(x1 + 1, src.width()), s(y1 + 1, src.height()))
}

/// Najczęstszy kolor z rogów obrazu — domyślny kolor tła.
pub fn guess_background(img: &RgbaImage) -> [u8; 3] {
    let (w, h) = (img.width() - 1, img.height() - 1);
    let corners = [(0, 0), (w, 0), (0, h), (w, h)].map(|(x, y)| {
        let p = img.get_pixel(x, y);
        [p[0], p[1], p[2]]
    });
    let i = (0..4)
        .max_by_key(|&i| corners.iter().filter(|c| dist2(to_lab(**c), to_lab(corners[i])) < 100.0).count())
        .unwrap();
    corners[i]
}
