//! Realistyczny podgląd haftu: każdy ścieg jako gruba linia z jaśniejszym środkiem.

use crate::design::{Design, Move};
use image::{Rgba, RgbaImage};

const MARGIN_MM: f32 = 2.0;

/// `ppm` – pikseli na mm. Tło: kolor materiału albo przezroczyste.
/// Zwraca obraz i położenie jego lewego-górnego rogu w mm (układ wzoru).
pub fn render(d: &Design, fabric: Option<[u8; 3]>, ppm: f32) -> (RgbaImage, (f32, f32)) {
    let bg = fabric.map_or(Rgba([0, 0, 0, 0]), |f| Rgba([f[0], f[1], f[2], 255]));
    let Some((l, t, r, b)) = d.bounds() else {
        return (RgbaImage::from_pixel(1, 1, bg), (0.0, 0.0));
    };
    let (ox, oy) = (l - MARGIN_MM, t - MARGIN_MM);
    let w = ((r - ox + MARGIN_MM) * ppm) as u32;
    let h = ((b - oy + MARGIN_MM) * ppm) as u32;
    let mut img = RgbaImage::from_pixel(w.max(1), h.max(1), bg);
    let to_px = |x: f32, y: f32| ((x - ox) * ppm, (y - oy) * ppm);
    let thread_r = 0.2 * ppm; // nić ~0.4 mm
    for blk in &d.blocks {
        let c = blk.thread.rgb;
        let d = c.map(|v| (v as u16 * 7 / 10) as u8);
        let base = [d[0], d[1], d[2], 255];
        let light = [c[0].saturating_add(40), c[1].saturating_add(40), c[2].saturating_add(40), 255];
        let mut prev: Option<(f32, f32)> = None;
        for p in &blk.points {
            let cur = to_px(p.x, p.y);
            if p.kind == Move::Stitch {
                if let Some(a) = prev {
                    line(&mut img, a, cur, thread_r, base);
                    line(&mut img, a, cur, thread_r * 0.5, light);
                }
            }
            prev = Some(cur);
        }
    }
    (img, (ox, oy))
}

pub fn line(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), r: f32, c: [u8; 4]) {
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let n = (len / 0.7).ceil().max(1.0) as usize;
    let ri = r.ceil() as i32;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                if ((dx * dx + dy * dy) as f32) > r * r {
                    continue;
                }
                let (px, py) = (x as i32 + dx, y as i32 + dy);
                if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
                    img.put_pixel(px as u32, py as u32, Rgba(c));
                }
            }
        }
    }
}
