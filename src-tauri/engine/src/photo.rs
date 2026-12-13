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
    /// Bez przycinania do motywu (konwersja obrazu-podkładu: wynik w miejscu obrazu).
    pub full_frame: bool,
}

pub fn segment(src: &RgbaImage, p: &PhotoParams, threads: &[Thread]) -> Vec<Object> {
    let (x0, y0, x1, y1) = foreground_bbox(src, p);
    let src = imageops::crop_imm(src, x0, y0, x1 - x0, y1 - y0).to_image();
    let w = ((p.width_mm * PPM).round() as u32).max(8);
    let h = ((w as f32 * src.height() as f32 / src.width() as f32).round() as u32).max(8);
    let img = imageops::resize(&src, w, h, imageops::FilterType::Triangle);
    let (w, h) = (w as usize, h as usize);
    // Wygładzenie z zachowaniem krawędzi: faktura (nitki, ziarno) znika, kontury zostają.
    let r = ((p.detail_mm * PPM / 2.0).round() as usize).clamp(2, 6);
    let mut smooth: Vec<[f32; 3]> = img.pixels().map(|px| to_lab([px[0], px[1], px[2]])).collect();
    for _ in 0..2 {
        smooth = bilateral(&smooth, w, h, r, 12.0);
    }

    // Tło: przezroczystość albo kolor bliski wybranemu, ale tylko połączony z brzegiem obrazu —
    // biały kot na białym tle zostaje (wnętrze konturu nie styka się z brzegiem).
    let bg_lab = to_lab(p.bg_rgb);
    let tol2 = p.bg_tol * p.bg_tol;
    let near: Vec<bool> = img.pixels().zip(&smooth).map(|(px, &lab)| p.remove_bg && px[3] >= 128 && dist2(lab, bg_lab) < tol2).collect();
    let mut bg = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
    while let Some(i) = stack.pop() {
        if bg[i] || !near[i] {
            continue;
        }
        bg[i] = true;
        let (x, y) = (i % w, i / w);
        if x > 0 { stack.push(i - 1) }
        if x + 1 < w { stack.push(i + 1) }
        if y > 0 { stack.push(i - w) }
        if y + 1 < h { stack.push(i + w) }
    }
    let labs: Vec<Option<[f32; 3]>> = img
        .pixels()
        .zip(&smooth)
        .zip(&bg)
        .map(|((px, &lab), &b)| (px[3] >= 128 && !b).then_some(lab))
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

    // Mały promień: cienkie kontury (≈ 0,7 mm) przeżywają; drobne plamy zbiera absorb_small_regions.
    let radius = ((p.detail_mm * PPM / 4.0).round() as usize).max(1);
    majority_filter(&mut labels, w, h, radius);
    majority_filter(&mut labels, w, h, radius);
    let min_area = ((p.detail_mm * PPM).powi(2)).round() as usize;
    // Węższe niż 0,5 mm nie da się wyszyć (satyna < 0,5 mm to ścieg prosty na krawędzi) — to zwykle rozmyty brzeg.
    absorb_small_regions(&mut labels, w, h, min_area.max(1), 0.5 * PPM);

    let masks: Vec<Mask> = (0..chosen.len())
        .map(|ci| {
            let mut mask = Mask::new(w, h, PPM);
            for (m, &l) in mask.data.iter_mut().zip(&labels) {
                *m = l as usize == ci;
            }
            mask
        })
        .collect();
    let order = sew_order(&masks);
    let masks = underlap(&masks, &order, UNDERLAP_MM);

    order
        .iter()
        .enumerate()
        .filter_map(|(n, &ci)| {
            let t = threads[chosen[ci]].clone();
            let mut o = Object::region(format!("Color {} – {}", n + 1, t.name), t, 45.0 + n as f32 * 45.0, masks[ci].clone())?;
            o.kind = crate::objects::Kind::Auto;
            Some(o)
        })
        .collect()
}

/// O ile (mm) kolor szyty wcześniej wchodzi pod kolory szyte później — bez szpar na styku po ściągnięciu materiału.
const UNDERLAP_MM: f32 = 0.4;

/// Kolejność szycia: grube plamy najpierw, cienkie (kontury, linie) na wierzchu — jak przy ręcznej digitalizacji.
/// Miara grubości: średnia odległość od brzegu; przy podobnej — większa powierzchnia najpierw.
fn sew_order(masks: &[Mask]) -> Vec<usize> {
    let stats: Vec<(f32, usize)> = masks
        .iter()
        .map(|m| {
            let d = crate::regions::distance(m);
            let n = m.data.iter().filter(|&&b| b).count();
            (if n == 0 { 0.0 } else { d.iter().sum::<f32>() / n as f32 }, n)
        })
        .collect();
    let mut order: Vec<usize> = (0..masks.len()).filter(|&i| stats[i].1 > 0).collect();
    // Grubość zaokrąglona do 0,5 mm, żeby drobne różnice nie przestawiały dużych plam.
    order.sort_by(|&a, &b| {
        let q = |i: usize| (stats[i].0 * 2.0).round() as i32;
        q(b).cmp(&q(a)).then(stats[b].1.cmp(&stats[a].1))
    });
    order
}

/// Każda maska poszerzona o `mm` w głąb masek szytych po niej (te ją przykryją).
fn underlap(masks: &[Mask], order: &[usize], mm: f32) -> Vec<Mask> {
    let mut out = masks.to_vec();
    for (k, &ci) in order.iter().enumerate() {
        let later: Vec<usize> = order[k + 1..].to_vec();
        if later.is_empty() {
            continue;
        }
        let m = &masks[ci];
        let inv = Mask { data: m.data.iter().map(|b| !b).collect(), ..m.clone() };
        let d = crate::regions::distance(&inv);
        for i in 0..m.data.len() {
            if !m.data[i] && d[i] <= mm && later.iter().any(|&l| masks[l].data[i]) {
                out[ci].data[i] = true;
            }
        }
    }
    out
}

/// Filtr bilateralny w Lab: średnia sąsiadów ważona odległością i różnicą koloru (sigma_c, ΔE).
fn bilateral(src: &[[f32; 3]], w: usize, h: usize, r: usize, sigma_c: f32) -> Vec<[f32; 3]> {
    let ss = 2.0 * (r as f32 / 2.0).powi(2);
    let sc = 2.0 * sigma_c * sigma_c;
    let spatial: Vec<f32> = (0..=2 * r).flat_map(|dy| (0..=2 * r).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| (-(((dx as f32 - r as f32).powi(2) + (dy as f32 - r as f32).powi(2)) / ss)).exp())
        .collect();
    let k = 2 * r + 1;
    (0..w * h).map(|i| {
        let (x, y, c) = (i % w, i / w, src[i]);
        let (mut acc, mut wsum) = ([0.0f32; 3], 0.0f32);
        for yy in y.saturating_sub(r)..(y + r + 1).min(h) {
            for xx in x.saturating_sub(r)..(x + r + 1).min(w) {
                let q = src[yy * w + xx];
                let wt = spatial[(yy + r - y) * k + (xx + r - x)] * (-dist2(c, q) / sc).exp();
                for j in 0..3 {
                    acc[j] += q[j] * wt;
                }
                wsum += wt;
            }
        }
        [acc[0] / wsum, acc[1] / wsum, acc[2] / wsum]
    }).collect()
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
/// Plamy mniejsze niż `min_area` pikseli albo węższe niż `min_w` pikseli (np. rozmyty brzeg konturu, który
/// dostał własny kolor) są wchłaniane przez sąsiada o najdłuższej wspólnej granicy.
fn absorb_small_regions(labels: &mut [u8], w: usize, h: usize, min_area: usize, min_w: f32) {
    let thick = label_depth(labels, w, h);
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
        let width = 2.0 * region.iter().map(|&i| thick[i]).fold(0.0, f32::max);
        if region.len() < min_area || width < min_w {
            if let Some((nl, _)) = border.iter().enumerate().filter(|(_, c)| **c > 0).max_by_key(|(_, c)| **c) {
                for &i in &region {
                    labels[i] = nl as u8;
                }
            }
        }
    }
}

/// Odległość (px) każdego piksela od granicy z inną etykietą, liczona tylko w obrębie tej samej etykiety.
fn label_depth(labels: &[u8], w: usize, h: usize) -> Vec<f32> {
    let big = f32::MAX / 4.0;
    let same = |i: usize, j: usize| labels[i] == labels[j];
    let mut d: Vec<f32> = (0..labels.len()).map(|i| {
        let (x, y) = (i % w, i / w);
        let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h || !same(i, i - 1) || !same(i, i + 1) || !same(i, i - w) || !same(i, i + w);
        if edge { 0.5 } else { big }
    }).collect();
    let s2 = std::f32::consts::SQRT_2;
    for pass in 0..2 {
        let idxs: Box<dyn Iterator<Item = usize>> = if pass == 0 { Box::new(0..labels.len()) } else { Box::new((0..labels.len()).rev()) };
        for i in idxs {
            let (x, y) = (i % w, i / w);
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                continue;
            }
            let nb: [(usize, f32); 4] = if pass == 0 { [(i - 1, 1.0), (i - w, 1.0), (i - w - 1, s2), (i - w + 1, s2)] } else { [(i + 1, 1.0), (i + w, 1.0), (i + w + 1, s2), (i + w - 1, s2)] };
            for (j, c) in nb {
                if same(i, j) && d[j] + c < d[i] {
                    d[i] = d[j] + c;
                }
            }
        }
    }
    d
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
    if p.full_frame {
        return (0, 0, src.width(), src.height());
    }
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
/// Jednolite tło: ≥ 90 % pikseli brzegu obrazu w kolorze `bg` (albo przezroczystych) — wtedy usuwanie tła
/// włącza się samo (grafika na białym tle nie dostaje wielkiego wypełnienia tła).
pub fn plain_background(img: &RgbaImage, bg: [u8; 3]) -> bool {
    let (w, h) = (img.width(), img.height());
    if w < 2 || h < 2 {
        return false;
    }
    let lab = to_lab(bg);
    let edge = (0..w).step_by(3).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).step_by(3).flat_map(|y| [(0, y), (w - 1, y)]));
    let (mut n, mut same, mut clear) = (0usize, 0usize, 0usize);
    for (x, y) in edge {
        let p = img.get_pixel(x, y);
        n += 1;
        if p[3] < 128 {
            clear += 1;
        } else if dist2(to_lab([p[0], p[1], p[2]]), lab) < 100.0 {
            same += 1;
        }
    }
    // Przezroczysty brzeg: tło i tak jest pomijane, a usuwanie po kolorze wycięłoby np. białą sierść.
    clear * 2 < n && (same + clear) * 10 >= n * 9
}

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

#[cfg(test)]
mod tests {
    #[test]
    fn white_inside_outline_is_kept_but_white_background_removed() {
        use image::{Rgba, RgbaImage};
        // Biały kwadrat w czarnej ramce na białym tle.
        let mut img = RgbaImage::from_pixel(200, 200, Rgba([255, 255, 255, 255]));
        for y in 40..160 {
            for x in 40..160 {
                if !(55..145).contains(&x) || !(55..145).contains(&y) {
                    img.put_pixel(x, y, Rgba([20, 20, 20, 255]));
                }
            }
        }
        let p = super::PhotoParams { width_mm: 60.0, colors: 2, remove_bg: true, bg_rgb: [255, 255, 255], bg_tol: 12.0, detail_mm: 1.0, full_frame: false };
        let objs = super::segment(&img, &p, &crate::threads::polyneon());
        let white = objs.iter().filter(|o| o.thread.rgb.iter().all(|&c| c > 200)).count();
        assert_eq!(objs.len(), 2, "ramka + białe wnętrze");
        assert_eq!(white, 1);
    }
}
