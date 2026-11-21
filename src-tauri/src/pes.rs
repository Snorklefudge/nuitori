//! Zapis PES ("obcięty" PES v1 + blok PEC). Maszyny Brother czytają tylko blok PEC;
//! sekcja PES jest dla programów typu PE-Design. Format wg pyembroidery/libembroidery.

use crate::design::{Design, Move};
use crate::threads::nearest_pec;

const MAX_STITCH: i32 = 70; // 7 mm, dłuższe ściegi dzielimy
const ICON_W: usize = 48;
const ICON_H: usize = 38;
const ICON_STRIDE: usize = ICON_W / 8;

pub fn write_pes(design: &Design, name: &str) -> Vec<u8> {
    let mut d = design.clone();
    d.center();
    let mut out = Vec::new();
    out.extend_from_slice(b"#PES0001");
    out.extend_from_slice(&22u32.to_le_bytes()); // offset bloku PEC
    out.extend_from_slice(&[0u8; 10]); // nagłówek PES bez obiektów
    write_pec(&d, name, &mut out);
    out
}

fn write_pec(d: &Design, name: &str, out: &mut Vec<u8>) {
    let start = out.len();
    // Nagłówek PEC: etykieta, ikona, lista kolorów, dopełnienie do 0x200.
    let label: String = name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(8).collect();
    out.extend_from_slice(format!("LA:{label:<16}\r").as_bytes());
    out.extend_from_slice(&[0x20; 12]);
    out.extend_from_slice(&[0xFF, 0x00, ICON_STRIDE as u8, ICON_H as u8]);
    out.extend_from_slice(&[0x20; 12]);
    let colors: Vec<u8> = d.blocks.iter().map(|b| nearest_pec(b.thread.rgb)).collect();
    out.push(colors.len().saturating_sub(1) as u8);
    out.extend_from_slice(&colors);
    out.resize(start + 0x200, 0x20);

    // Blok ściegów.
    let (l, t, r, b) = d.bounds().unwrap_or((0.0, 0.0, 0.0, 0.0));
    let to_u = |v: f32| (v * 10.0).round() as i32;
    let block = out.len();
    out.extend_from_slice(&[0, 0, 0, 0, 0]); // 2 bajty zera + 24-bit długość (uzupełniana niżej)
    out.extend_from_slice(&[0x31, 0xFF, 0xF0]);
    for v in [to_u(r - l), to_u(b - t), 0x1E0, 0x1B0] {
        out.extend_from_slice(&(v as u16).to_le_bytes());
    }
    encode_stitches(d, out, to_u);
    let len = (out.len() - block) as u32;
    out[block + 2..block + 5].copy_from_slice(&len.to_le_bytes()[..3]);

    write_icons(d, (l, t, r, b), out);
}

fn encode_stitches(d: &Design, out: &mut Vec<u8>, to_u: impl Fn(f32) -> i32) {
    // Czytniki (Brother DDT, maszyna) zakładają start igły w lewym górnym rogu wzoru.
    let (l, t, _, _) = d.bounds().unwrap_or((0.0, 0.0, 0.0, 0.0));
    let (mut cx, mut cy) = (to_u(l), to_u(t));
    let mut color_flag = 2u8;
    let mut jumping = true;
    let mut first = true;
    for (bi, block) in d.blocks.iter().enumerate() {
        if bi > 0 {
            if jumping {
                encode_stitch(out, 0, 0);
                jumping = false;
            }
            out.extend_from_slice(&[0xFE, 0xB0, color_flag]);
            color_flag = 3 - color_flag;
        }
        for p in &block.points {
            let (tx, ty) = (to_u(p.x), to_u(p.y));
            let (dx, dy) = (tx - cx, ty - cy);
            if p.kind == Move::Stitch {
                // Po skoku ścieg w miejscu, jak w pyembroidery/Ink/Stitch.
                if jumping && dx != 0 && dy != 0 {
                    encode_stitch(out, 0, 0);
                }
                jumping = false;
                let parts = ((dx.abs().max(dy.abs()) + MAX_STITCH - 1) / MAX_STITCH).max(1);
                let (mut px, mut py) = (cx, cy);
                for i in 1..=parts {
                    let (nx, ny) = (cx + dx * i / parts, cy + dy * i / parts);
                    encode_stitch(out, nx - px, ny - py);
                    (px, py) = (nx, ny);
                }
            } else {
                jumping = true;
                // Pierwszy ruch to zwykły skok; kolejne z flagą obcięcia.
                // Długa forma ma 12 bitów (±204 mm) — dłuższe skoki dzielimy.
                let flag = if first || p.kind == Move::Jump { 0x10 } else { 0x20 };
                let parts = ((dx.abs().max(dy.abs()) + 1999) / 2000).max(1);
                let (mut px, mut py) = (cx, cy);
                for i in 1..=parts {
                    let (nx, ny) = (cx + dx * i / parts, cy + dy * i / parts);
                    encode_long(out, nx - px, ny - py, if i == 1 { flag } else { 0x10 });
                    (px, py) = (nx, ny);
                }
            }
            first = false;
            (cx, cy) = (tx, ty);
        }
    }
    out.push(0xFF);
}

fn encode_stitch(out: &mut Vec<u8>, dx: i32, dy: i32) {
    if (-63..63).contains(&dx) && (-63..63).contains(&dy) {
        out.push((dx & 0x7F) as u8);
        out.push((dy & 0x7F) as u8);
    } else {
        encode_long(out, dx, dy, 0);
    }
}

fn encode_long(out: &mut Vec<u8>, dx: i32, dy: i32, flag: u16) {
    for v in [dx, dy] {
        let w = 0x8000 | (flag << 8) | (v & 0x0FFF) as u16;
        out.extend_from_slice(&w.to_be_bytes());
    }
}

/// Ikony 48x38 (1 bit): całość + po jednej na kolor.
fn write_icons(d: &Design, (l, t, r, b): (f32, f32, f32, f32), out: &mut Vec<u8>) {
    let draw = |icon: &mut [u8], blocks: &mut dyn Iterator<Item = &crate::design::ColorBlock>| {
        let (w, h) = ((r - l).max(0.1), (b - t).max(0.1));
        let scale = ((ICON_W - 8) as f32 / w).min((ICON_H - 8) as f32 / h);
        for blk in blocks {
            for p in blk.points.iter().filter(|p| p.kind == Move::Stitch) {
                let x = 4 + ((p.x - l) * scale) as usize;
                let y = 4 + ((p.y - t) * scale) as usize;
                set_px(icon, x.min(ICON_W - 1), y.min(ICON_H - 1));
            }
        }
    };
    let mut all = blank_icon();
    draw(&mut all, &mut d.blocks.iter());
    out.extend_from_slice(&all);
    for blk in &d.blocks {
        let mut icon = blank_icon();
        draw(&mut icon, &mut std::iter::once(blk));
        out.extend_from_slice(&icon);
    }
}

fn blank_icon() -> Vec<u8> {
    let mut icon = vec![0u8; ICON_STRIDE * ICON_H];
    for x in 2..ICON_W - 2 {
        set_px(&mut icon, x, 1);
        set_px(&mut icon, x, ICON_H - 2);
    }
    for y in 2..ICON_H - 2 {
        set_px(&mut icon, 1, y);
        set_px(&mut icon, ICON_W - 2, y);
    }
    icon
}

fn set_px(icon: &mut [u8], x: usize, y: usize) {
    icon[y * ICON_STRIDE + x / 8] |= 1 << (x % 8);
}
