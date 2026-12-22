//! Szablon 1:1 do położenia na materiale (PDF): wzór, krzyżyk w środku, ramka do wycięcia i kreska kontrolna 50 mm.
//! Środek krzyżyka = środek wzoru w pliku maszyny (eksport centruje tak samo).

use crate::design::{Design, Move};
use crate::objects::TextSpec;
use std::fmt::Write;

/// Punkty PDF na milimetr.
const PT: f32 = 72.0 / 25.4;
const A4: (f32, f32) = (210.0, 297.0);
/// Drukarki nie drukują przy samym brzegu.
const MARGIN: f32 = 8.0;
/// Pas na opis u góry i u dołu kartki.
const HEAD: f32 = 14.0;
const FOOT: f32 = 16.0;
/// Ramka do wycięcia: tyle mm dookoła wzoru, jeśli się mieści.
const FRAME: f32 = 10.0;
/// Zakładka sąsiednich kartek dużego wzoru.
const OVERLAP: f32 = 10.0;

/// Napisy na szablonie (w języku programu).
#[derive(Default, serde::Deserialize)]
pub struct Texts {
    /// Nad strzałką w górę.
    pub up: String,
    /// Przy kresce 50 mm.
    pub scale: String,
    /// Jak użyć (wiersze).
    pub steps: Vec<String>,
}

/// Napis wyśrodkowany w (x, y), wysokość czcionki `size` mm, jako wypełnione kontury (bez osadzania czcionki).
fn text(out: &mut String, s: &str, x: f32, y: f32, size: f32) {
    let spec = TextSpec { text: s.into(), font: "Arial, Helvetica, DejaVu Sans, sans-serif".into(), size, bold: false, italic: false, spacing: 0.0, angle: 0.0, mono: false };
    let Some(v) = crate::shapes::text_vector(&spec, x, y) else { return };
    for c in v.contours() {
        for (i, p) in c.iter().enumerate() {
            let _ = write!(out, "{:.3} {:.3} {} ", p.0, p.1, if i == 0 { "m" } else { "l" });
        }
        out.push_str("h\n");
    }
    out.push_str("f*\n");
}

/// Rysunek jednej kartki; `at` = gdzie na kartce wypada środek wzoru.
fn page(d: &Design, name: &str, texts: &Texts, size: (f32, f32), at: (f32, f32), num: Option<(usize, usize)>) -> String {
    let b = d.bounds().unwrap_or_default();
    let (w, h) = (b.2 - b.0, b.3 - b.1);
    let mid = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0);
    let mut s = format!("{PT:.5} 0 0 {:.5} 0 {:.3} cm 1 J 1 j\n", -PT, size.1 * PT);
    // Pole wzoru: reszta kartki jest na opis.
    let (x0, y0, x1, y1) = (MARGIN, HEAD, size.0 - MARGIN, size.1 - FOOT);
    let _ = writeln!(s, "q {x0} {y0} {:.2} {:.2} re W n", x1 - x0, y1 - y0);
    let _ = writeln!(s, "0.12 w");
    for blk in &d.blocks {
        // Jasne nici przyciemnione, żeby było je widać na papierze.
        let c = blk.thread.rgb.map(|v| f32::from(v) / 255.0);
        let k = (0.65 / (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]).max(0.01)).min(1.0);
        let _ = writeln!(s, "{:.2} {:.2} {:.2} RG", c[0] * k, c[1] * k, c[2] * k);
        for (i, p) in blk.points.iter().enumerate() {
            let op = if i == 0 || p.kind != Move::Stitch { "m" } else { "l" };
            let _ = writeln!(s, "{:.2} {:.2} {op}", p.x - mid.0 + at.0, p.y - mid.1 + at.1);
        }
        s.push_str("S\n");
    }
    // Ramka do wycięcia; linie krzyżyka dochodzą do niej, więc po wycięciu ich końce są na brzegu papieru.
    let (fw, fh) = (w / 2.0 + FRAME, h / 2.0 + FRAME);
    let (l, t, r, u) = (at.0 - fw, at.1 - fh, at.0 + fw, at.1 + fh);
    let (l, t, r, u) = if num.is_none() { (l.max(x0 + 0.2), t.max(y0 + 0.2), r.min(x1 - 0.2), u.min(y1 - 0.2)) } else { (l, t, r, u) };
    let _ = writeln!(s, "0 0 0 RG 0.3 w {l:.2} {t:.2} {:.2} {:.2} re S", r - l, u - t);
    let _ = writeln!(s, "0.25 w {l:.2} {:.2} m {r:.2} {:.2} l {:.2} {t:.2} m {:.2} {u:.2} l S", at.1, at.1, at.0, at.0);
    // Dziurka na pisak: biały środek z krzyżykiem.
    let k = 2.5 * 0.5523;
    let (cx, cy) = at;
    let _ = writeln!(
        s,
        "1 1 1 rg {:.2} {cy:.2} m {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c b",
        cx + 2.5, cx + 2.5, cy + k, cx + k, cy + 2.5, cy + 2.5, cx - k, cy + 2.5, cx - 2.5, cy + k, cx - 2.5, cx - 2.5, cy - k, cx - k, cy - 2.5, cy - 2.5, cx + k, cy - 2.5,
        cx + 2.5, cy - k, cx + 2.5
    );
    let _ = writeln!(s, "0.15 w {:.2} {cy:.2} m {:.2} {cy:.2} l {cx:.2} {:.2} m {cx:.2} {:.2} l S", cx - 2.5, cx + 2.5, cy - 2.5, cy + 2.5);
    // Strzałka: góra koszulki.
    let _ = writeln!(s, "0 0 0 rg {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l f", at.0, t + 1.0, at.0 - 2.2, t + 5.0, at.0 + 2.2, t + 5.0);
    text(&mut s, &texts.up, at.0 + 12.0, t + 3.6, 4.0);
    s.push_str("Q\n0 0 0 RG 0 0 0 rg\n");
    // Kreska kontrolna 50 mm i opis.
    let _ = writeln!(s, "0.3 w {x0} 9 m {} 9 l {x0} 7 m {x0} 11 l {} 7 m {} 11 l S", x0 + 50.0, x0 + 50.0, x0 + 50.0);
    let tail = num.map_or(String::new(), |(i, n)| format!("   {i}/{n}"));
    text(&mut s, &texts.scale, x0 + 50.0 + (x1 - x0 - 50.0) / 2.0, 9.0, 3.6);
    text(&mut s, &format!("{name}   {w:.0} × {h:.0} mm{tail}"), size.0 / 2.0, size.1 - FOOT + 2.2, 3.6);
    for (i, line) in texts.steps.iter().enumerate() {
        text(&mut s, line, size.0 / 2.0, size.1 - FOOT + 7.0 + i as f32 * 3.8, 3.0);
    }
    s
}

/// PDF: jedna kartka A4 (pionowo albo poziomo), a dla większych wzorów kilka z zakładką do sklejenia.
pub fn pdf(d: &Design, name: &str, texts: &Texts) -> Vec<u8> {
    let b = d.bounds().unwrap_or_default();
    let (w, h) = (b.2 - b.0, b.3 - b.1);
    let area = |s: (f32, f32)| (s.0 - 2.0 * MARGIN, s.1 - HEAD - FOOT);
    let fits = |s: (f32, f32)| w <= area(s).0 && h <= area(s).1;
    let center = |s: (f32, f32)| (s.0 / 2.0, HEAD + area(s).1 / 2.0);
    let wide = (A4.1, A4.0);
    let size = if fits(wide) && !fits(A4) { wide } else { A4 };
    let pages: Vec<String> = if fits(size) {
        vec![page(d, name, texts, size, center(size), None)]
    } else {
        let (aw, ah) = area(size);
        let count = |len: f32, a: f32| (((len + 2.0 * FRAME - OVERLAP) / (a - OVERLAP)).ceil() as usize).max(1);
        let (nx, ny) = (count(w, aw), count(h, ah));
        (0..nx * ny).map(|i| {
            let shift = |k: usize, n: usize, a: f32| ((n as f32 - 1.0) / 2.0 - k as f32) * (a - OVERLAP);
            let c = center(size);
            page(d, name, texts, size, (c.0 + shift(i % nx, nx, aw), c.1 + shift(i / nx, ny, ah)), Some((i + 1, nx * ny)))
        }).collect()
    };

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut at = Vec::new();
    let mut obj = |out: &mut Vec<u8>, body: &str| {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", at.len()).bytes());
    };
    let kids: String = (0..pages.len()).map(|i| format!("{} 0 R ", 3 + 2 * i)).collect();
    obj(&mut out, "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None >> >>");
    obj(&mut out, &format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()));
    for (i, p) in pages.iter().enumerate() {
        obj(&mut out, &format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << >> /Contents {} 0 R >>", size.0 * PT, size.1 * PT, 4 + 2 * i));
        obj(&mut out, &format!("<< /Length {} >>\nstream\n{p}\nendstream", p.len() + 1));
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
    at.iter().for_each(|o| out.extend(format!("{o:010} 00000 n \n").bytes()));
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", at.len() + 1).bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{ColorBlock, Pt};

    fn square(w: f32, h: f32) -> Design {
        let p = |x: f32, y: f32, kind| Pt { x, y, kind };
        // Celowo nie w środku tamborka: szablon i tak ma krzyżyk w środku wzoru.
        let points = vec![p(5.0, 7.0, Move::TrimJump), p(5.0 + w, 7.0, Move::Stitch), p(5.0 + w, 7.0 + h, Move::Stitch), p(5.0, 7.0 + h, Move::Stitch)];
        Design { blocks: vec![ColorBlock { thread: crate::threads::polyneon()[0].clone(), points }], marks: vec![] }
    }

    fn texts() -> Texts {
        Texts { up: "GÓRA".into(), scale: "Drukuj w skali 100%: ta kreska ma mieć 50 mm".into(), steps: vec![
            "1. Wytnij po ramce i zrób dziurkę w kółku. 2. Przyłóż do materiału, zaznacz środek i oba końce pionowej kreski.".into(),
            "3. Na maszynie ustaw wskaźnik igły na środek, potem sprawdź kreskę. Jeśli schodzi z kreski, obróć wzór.".into(),
        ] }
    }

    #[test]
    fn page_count_orientation_and_offsets() {
        for (w, h, pages, media) in [(84.0, 198.0, 1, "595.276 841.890"), (260.0, 160.0, 1, "841.890 595.276"), (300.0, 200.0, 2, "595.276 841.890")] {
            let bytes = pdf(&square(w, h), "test", &texts());
            let s = String::from_utf8_lossy(&bytes);
            assert_eq!(s.matches("/Type /Page ").count(), pages, "{w}×{h}");
            assert!(s.contains(&format!("/MediaBox [0 0 {media}]")), "{w}×{h}");
            // Tabela xref wskazuje dokładnie na początki obiektów.
            let xref: usize = s.split("startxref\n").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
            let table = String::from_utf8_lossy(&bytes[xref..]).into_owned();
            for (i, l) in table.lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
                let o: usize = l[..10].parse().unwrap();
                assert!(bytes[o..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
            }
        }
    }

    /// Podgląd: `OUT=katalog cargo test --release template_files -- --ignored`.
    #[test]
    #[ignore]
    fn template_files() {
        let dir = std::env::var("OUT").unwrap();
        for (n, w, h) in [("a", 84.0, 198.0), ("b", 260.0, 160.0), ("c", 300.0, 200.0)] {
            std::fs::write(format!("{dir}/szablon-{n}.pdf"), pdf(&square(w, h), "test", &texts())).unwrap();
        }
        if let Ok(f) = std::env::var("PES") {
            let d = crate::formats::read_pes(&std::fs::read(f).unwrap()).unwrap();
            std::fs::write(format!("{dir}/szablon-pes.pdf"), pdf(&d, "Naruto Kunai LG", &texts())).unwrap();
        }
    }
}
