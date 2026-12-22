//! Zapis DST (Tajima), EXP (Melco / Bernina) i JEF (Janome). Kodowanie wg pyembroidery (MIT).
//! Jednostki plików: 0,1 mm; oś Y w plikach w górę (stąd `-dy`).

use crate::design::{ColorBlock, Design, Move, Pt};
use crate::threads::{polyneon, Thread, PEC_PALETTE};
use crate::threads::nearest;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cmd {
    Stitch,
    Jump,
    Trim,
    Color,
}

/// Ruchy względne (0,1 mm) od środka wzoru; ściegi i skoki dłuższe niż `max` podzielone.
fn commands(design: &Design, max: i32) -> Vec<(i32, i32, Cmd)> {
    let mut d = design.clone();
    d.center();
    let u = |v: f32| (v * 10.0).round() as i32;
    let (mut cx, mut cy) = (0, 0);
    let mut out = Vec::new();
    for (bi, block) in d.blocks.iter().enumerate() {
        if bi > 0 {
            out.push((0, 0, Cmd::Color));
        }
        for p in &block.points {
            let (tx, ty) = (u(p.x), u(p.y));
            let cmd = match p.kind {
                Move::Stitch => Cmd::Stitch,
                Move::Jump => Cmd::Jump,
                Move::TrimJump => {
                    out.push((0, 0, Cmd::Trim));
                    Cmd::Jump
                }
            };
            let (dx, dy) = (tx - cx, ty - cy);
            let parts = ((dx.abs().max(dy.abs()) + max - 1) / max).max(1);
            let (mut px, mut py) = (0, 0);
            for i in 1..=parts {
                let (nx, ny) = (dx * i / parts, dy * i / parts);
                out.push((nx - px, ny - py, cmd));
                (px, py) = (nx, ny);
            }
            (cx, cy) = (tx, ty);
        }
    }
    out
}

/// Granice wzoru po wyśrodkowaniu (0,1 mm): (minx, miny, maxx, maxy).
fn bounds(design: &Design) -> (i32, i32, i32, i32) {
    let (l, t, r, b) = design.bounds().unwrap_or_default();
    let (hw, hh) = (((r - l) * 5.0).round() as i32, ((b - t) * 5.0).round() as i32);
    (-hw, -hh, hw, hh)
}

fn label(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(16).collect()
}

// ---- DST ----

/// Bity (bajt, numer) dla wag +81, -81, +27, -27, +9, -9, +3, -3, +1, -1.
const DST_X: [(usize, u8); 10] = [(2, 2), (2, 3), (1, 2), (1, 3), (0, 2), (0, 3), (1, 0), (1, 1), (0, 0), (0, 1)];
const DST_Y: [(usize, u8); 10] = [(2, 5), (2, 4), (1, 5), (1, 4), (0, 5), (0, 4), (1, 7), (1, 6), (0, 7), (0, 6)];

fn dst_record(x: i32, y: i32, cmd: Cmd) -> [u8; 3] {
    let mut b = [0u8; 3];
    match cmd {
        Cmd::Color => return [0, 0, 0xC3],
        Cmd::Jump => b[2] |= 0x80,
        Cmd::Stitch | Cmd::Trim => {}
    }
    b[2] |= 0x03;
    // Zrównoważony system trójkowy: każda waga +, - albo nic.
    for (mut v, bits) in [(x, DST_X), (-y, DST_Y)] {
        for (k, w) in [81, 27, 9, 3, 1].into_iter().enumerate() {
            let (plus, minus) = (bits[2 * k], bits[2 * k + 1]);
            if v > w / 2 {
                b[plus.0] |= 1 << plus.1;
                v -= w;
            } else if v < -(w / 2) {
                b[minus.0] |= 1 << minus.1;
                v += w;
            }
        }
        debug_assert_eq!(v, 0);
    }
    b
}

/// Dekoder rekordu DST jak w pyembroidery DstReader: (dx, dy) w 0,1 mm, oś Y w dół.
fn dst_decode(b: [u8; 3]) -> (i32, i32) {
    let (mut x, mut y) = (0, 0);
    for (k, w) in [81, 27, 9, 3, 1].into_iter().enumerate() {
        let on = |(byte, bit): (usize, u8)| (b[byte] >> bit) & 1 == 1;
        x += w * (on(DST_X[2 * k]) as i32 - on(DST_X[2 * k + 1]) as i32);
        y += w * (on(DST_Y[2 * k]) as i32 - on(DST_Y[2 * k + 1]) as i32);
    }
    (x, -y)
}

pub fn write_dst(design: &Design, name: &str) -> Vec<u8> {
    let cmds = commands(design, 121);
    let (minx, miny, maxx, maxy) = bounds(design);
    let colors = cmds.iter().filter(|c| c.2 == Cmd::Color).count();
    let (ax, ay) = cmds.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 - c.1));
    let sign = |v: i32| if v >= 0 { '+' } else { '-' };
    let mut out = format!(
        "LA:{:<16}\rST:{:>7}\rCO:{:>3}\r+X:{:>5}\r-X:{:>5}\r+Y:{:>5}\r-Y:{:>5}\rAX:{}{:>5}\rAY:{}{:>5}\rMX:+{:>5}\rMY:+{:>5}\rPD:{:>6}\r",
        // Obcięcie to w pliku trzy skoki (niżej).
        label(name), cmds.len() + 2 * cmds.iter().filter(|c| c.2 == Cmd::Trim).count(), colors, maxx.abs(), minx.abs(), maxy.abs(), miny.abs(),
        sign(ax), ax.abs(), sign(ay), ay.abs(), 0, 0, "******"
    )
    .into_bytes();
    out.push(0x1A);
    out.resize(512, 0x20);
    for (dx, dy, cmd) in cmds {
        if cmd == Cmd::Trim {
            // DST nie ma obcięcia: maszyny tną po 3 skokach w miejscu (+2, -4, +2).
            for d in [2, -4, 2] {
                out.extend_from_slice(&dst_record(d, d, Cmd::Jump));
            }
        } else {
            out.extend_from_slice(&dst_record(dx, dy, cmd));
        }
    }
    out.extend_from_slice(&[0, 0, 0xF3]);
    out
}

// ---- EXP ----

pub fn write_exp(design: &Design) -> Vec<u8> {
    let mut out = Vec::new();
    for (dx, dy, cmd) in commands(design, 127) {
        let (x, y) = (dx as i8 as u8, (-dy) as i8 as u8);
        match cmd {
            Cmd::Stitch => out.extend_from_slice(&[x, y]),
            Cmd::Jump => out.extend_from_slice(&[0x80, 0x04, x, y]),
            Cmd::Trim => out.extend_from_slice(&[0x80, 0x80, 0x07, 0x00]),
            Cmd::Color => out.extend_from_slice(&[0x80, 0x01, 0x00, 0x00]),
        }
    }
    out
}

// ---- JEF ----

/// Paleta nici Janome (indeksy 1..=78 w pliku JEF).
const JEF_PALETTE: [u32; 78] = [
    0x000000, 0xFFFFFF, 0xFFFF17, 0xFF6600, 0x2F5933, 0x237336, 0x65C2C8, 0xAB5A96, 0xF669A0,
    0xFF0000, 0xB1704E, 0x0B2F84, 0xE4C35D, 0x481A05, 0xAC9CC7, 0xFCF294, 0xF999B7, 0xFAB381,
    0xC9A480, 0x970533, 0xA0B8CC, 0x7FC21C, 0xE5E5E5, 0x889B9B, 0x98D6BD, 0xB2E1E3, 0x368BA0,
    0x4F83AB, 0x386A91, 0x071650, 0xF999A2, 0xF9676B, 0xE3311F, 0xE2A188, 0xB59474, 0xE4CF99,
    0xFFCB00, 0xE1ADD4, 0xC3007E, 0x80004B, 0x540571, 0xB10525, 0xCAE0C0, 0x899856, 0x5C941A,
    0x003114, 0x5DAE94, 0x4CBF8F, 0x007772, 0x595B61, 0xFFFFF2, 0xB15818, 0xCB8A07, 0x986C80,
    0x98692D, 0x4D3419, 0x4C330B, 0x33200A, 0x523A97, 0x0D217E, 0x1E77AC, 0xB2DD53, 0xF33689,
    0xDE649E, 0x984161, 0x4C5612, 0x4C881F, 0xE4DE79, 0xCB8A1A, 0xCBA21C, 0xFF9805, 0xFCB257,
    0xFFE505, 0xF0331F, 0x1A842D, 0x386CAE, 0xE3C4B4, 0xE3AC81
];

fn jef_hoop(w: i32, h: i32) -> i32 {
    if w < 500 && h < 500 {
        1 // 50x50
    } else if w < 1260 && h < 1100 {
        3 // 126x110
    } else if w < 1400 && h < 2000 {
        2 // 140x200
    } else if w < 2000 && h < 2000 {
        4 // 200x200
    } else {
        0 // 110x110
    }
}

/// Bieżąca data jako RRRRMMDDGGMMSS (UTC), bez zależności od chrono.
fn date_string() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // „Civil from days” (H. Hinnant).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}{:02}{:02}{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}

/// Indeksy palety Janome (1..=78) dla bloków; dwa kolejne bloki nie dostają tego samego.
fn jef_colors(design: &Design) -> Vec<i32> {
    let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8];
    let mut out: Vec<i32> = Vec::new();
    for b in &design.blocks {
        let prev = out.last().copied();
        let idx: Vec<i32> = (1..=78).filter(|i| Some(*i) != prev).collect();
        let best = nearest(b.thread.rgb, idx.iter().map(|i| rgb(JEF_PALETTE[*i as usize - 1])));
        out.push(idx[best]);
    }
    if out.is_empty() {
        out.push(1);
    }
    out
}

pub fn write_jef(design: &Design) -> Vec<u8> {
    let cmds = commands(design, 127);
    let palette = jef_colors(design);
    let count = palette.len() as i32;
    let points: i32 = 1 + cmds
        .iter()
        .map(|c| match c.2 {
            Cmd::Stitch => 1,
            Cmd::Jump | Cmd::Color => 2,
            Cmd::Trim => 0,
        })
        .sum::<i32>();
    let (minx, miny, maxx, maxy) = bounds(design);
    let (w, h) = (maxx - minx, maxy - miny);
    let (hw, hh) = (w / 2, h / 2);

    let mut out = Vec::new();
    let mut header = vec![0x74 + count * 8, 0x14];
    let mut put = |v: i32| header.push(v);
    put(count);
    put(points);
    put(jef_hoop(w, h));
    for v in [hw, hh, hw, hh] {
        put(v);
    }
    // Odległości od krawędzi tamborków 110x110, 50x50, 140x200 i własnego.
    for (ex, ey) in [(550, 550), (250, 250), (700, 1000), (700, 1000)] {
        let (x, y) = (ex - hw, ey - hh);
        for v in if x.min(y) >= 0 { [x, y, x, y] } else { [-1; 4] } {
            put(v);
        }
    }
    for t in &palette {
        put(*t);
    }
    for _ in 0..count {
        put(0x0D);
    }
    // Nagłówek: offset, 0x14, data (14 znaków + 2 zera), potem reszta liczb.
    for (i, v) in header.iter().enumerate() {
        if i == 2 {
            out.extend_from_slice(date_string().as_bytes());
            out.extend_from_slice(&[0, 0]);
        }
        out.extend_from_slice(&v.to_le_bytes());
    }
    for (dx, dy, cmd) in cmds {
        let (x, y) = (dx as i8 as u8, (-dy) as i8 as u8);
        match cmd {
            Cmd::Stitch => out.extend_from_slice(&[x, y]),
            Cmd::Color => out.extend_from_slice(&[0x80, 0x01, x, y]),
            Cmd::Jump => out.extend_from_slice(&[0x80, 0x02, x, y]),
            Cmd::Trim => {} // jak pyembroidery domyślnie: Janome tnie po skoku, obcięć nie zapisujemy
        }
    }
    out.extend_from_slice(&[0x80, 0x10]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{ColorBlock, Pt};
    use crate::threads::polyneon;

    /// PES v6 z pyembroidery: trzy bloki, nici z nagłówka (powtórzona czerwień), nie z palety PEC.
    #[test]
    fn pes_v6_real_threads() {
        let d = read_pes(include_bytes!("../testdata/threads_v6.pes")).unwrap();
        let got: Vec<_> = d.blocks.iter().map(|b| (b.thread.rgb, b.thread.code.as_str(), b.thread.name.as_str())).collect();
        assert_eq!(got, vec![
            ([0xE0, 0x3A, 0x1E], "Brother 800", "Poppy Red"),
            ([0x1E, 0x6F, 0xE0], "Brother 405", "Royal Blue"),
            ([0xE0, 0x3A, 0x1E], "Brother 800", "Poppy Red"),
        ]);
    }

    #[test]
    fn pes_and_dst_read_back() {
        let d = sample();
        for (ext, bytes) in [("pes", crate::pes::write_pes(&d, "T")), ("dst", write_dst(&d, "T")), ("jef", write_jef(&d)), ("exp", write_exp(&d))] {
            let back = read_machine(&bytes, ext).unwrap();
            assert_eq!(back.blocks.len(), 2, "{ext}");
            let st = |d: &Design| d.blocks.iter().map(|b| b.points.iter().filter(|p| p.kind == Move::Stitch).count()).collect::<Vec<_>>();
            assert!(st(&back).iter().zip(st(&d)).all(|(a, b)| *a >= b), "{ext}: {:?} vs {:?}", st(&back), st(&d));
            let (l, t, r, b) = back.bounds().unwrap();
            assert!(((r - l) - 20.0).abs() < 0.3 && ((b - t) - 10.0).abs() < 0.3, "{ext}: {l} {t} {r} {b}");
        }
    }

    #[test]
    fn dst_record_roundtrip() {
        for x in -121..=121 {
            for y in [-121, -50, -1, 0, 1, 40, 121] {
                assert_eq!(dst_decode(dst_record(x, y, Cmd::Stitch)), (x, y), "{x},{y}");
            }
        }
    }

    fn sample() -> Design {
        let t = polyneon();
        let pts = |v: &[(f32, f32, Move)]| v.iter().map(|&(x, y, kind)| Pt { x, y, kind }).collect();
        Design {
            blocks: vec![
                ColorBlock { thread: t[0].clone(), points: pts(&[(0.0, 0.0, Move::Jump), (20.0, 0.0, Move::Stitch), (20.0, 10.0, Move::Stitch)]) },
                ColorBlock { thread: t[5].clone(), points: pts(&[(0.0, 10.0, Move::TrimJump), (0.0, 0.0, Move::Stitch)]) },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn moves_sum_to_end_point_and_stay_short() {
        let d = sample();
        for max in [121, 127] {
            let c = commands(&d, max);
            assert!(c.iter().all(|m| m.0.abs() <= max && m.1.abs() <= max));
            // Od środka (10, 5) do ostatniego punktu (0, 0): -100, -50 w 0,1 mm.
            assert_eq!(c.iter().fold((0, 0), |a, m| (a.0 + m.0, a.1 + m.1)), (-100, -50));
        }
    }

    #[test]
    fn files_have_expected_shape() {
        let d = sample();
        let dst = write_dst(&d, "test");
        assert_eq!(&dst[..3], b"LA:");
        assert_eq!((dst.len() - 512) % 3, 0);
        // ST w nagłówku = liczba rekordów w pliku (bez końcowego).
        let st: usize = std::str::from_utf8(&dst[23..30]).unwrap().trim().parse().unwrap();
        assert_eq!(st, (dst.len() - 512) / 3 - 1);
        assert_eq!(&dst[dst.len() - 3..], &[0, 0, 0xF3]);
        let jef = write_jef(&d);
        let off = i32::from_le_bytes(jef[..4].try_into().unwrap()) as usize;
        assert_eq!(off, 0x74 + 2 * 8);
        assert_eq!(&jef[jef.len() - 2..], &[0x80, 0x10]);
        assert_eq!(write_exp(&d).len() % 2, 0);
    }

    #[test]
    fn date_is_14_digits() {
        let d = date_string();
        assert_eq!(d.len(), 14);
        assert!(d.starts_with("20"));
    }
}

/// Formaty maszyn: (rozszerzenie, opis).
pub const MACHINE: [(&str, &str); 4] = [
    ("pes", "Brother / Baby Lock (PES)"),
    ("dst", "Tajima (DST)"),
    ("jef", "Janome (JEF)"),
    ("exp", "Melco / Bernina (EXP)"),
];

// ---- Odczyt ----

/// Składanie wzoru z ruchów względnych (0,1 mm): skoki w ciągu łączone w jeden, ≥ 3 skoki = obcięcie (konwencja DST).
struct Reader {
    d: Design,
    pos: (i32, i32),
    jumps: usize,
    colors: Vec<Thread>,
}

impl Reader {
    fn new(colors: Vec<Thread>) -> Self {
        Reader { d: Design::default(), pos: (0, 0), jumps: 0, colors }
    }
    fn block(&mut self) -> &mut ColorBlock {
        if self.d.blocks.is_empty() {
            self.color();
        }
        self.d.blocks.last_mut().unwrap()
    }
    fn color(&mut self) {
        let n = self.d.blocks.len();
        let thread = self.colors.get(n).cloned().unwrap_or_else(|| default_thread(n));
        self.d.blocks.push(ColorBlock { thread, points: Vec::new() });
    }
    fn jump(&mut self, dx: i32, dy: i32, trim: bool) {
        self.pos = (self.pos.0 + dx, self.pos.1 + dy);
        self.jumps += if trim { 3 } else { 1 };
    }
    fn stitch(&mut self, dx: i32, dy: i32) {
        self.pos = (self.pos.0 + dx, self.pos.1 + dy);
        let (x, y) = (self.pos.0 as f32 / 10.0, self.pos.1 as f32 / 10.0);
        let jumps = std::mem::take(&mut self.jumps);
        let b = self.block();
        if jumps > 0 || b.points.is_empty() {
            b.points.push(Pt { x, y, kind: if jumps >= 3 { Move::TrimJump } else { Move::Jump } });
        }
        b.points.push(Pt { x, y, kind: Move::Stitch });
    }
    fn finish(mut self) -> Result<Design, String> {
        self.d.blocks.retain(|b| b.points.iter().any(|p| p.kind == Move::Stitch));
        if self.d.blocks.is_empty() {
            return Err("no stitches in file".into());
        }
        self.d.center();
        Ok(self.d)
    }
}

/// Kolor bloku bez zapisanej nici (DST): kolejne kolory palety Brother, jako najbliższe nici Polyneon.
fn default_thread(n: usize) -> Thread {
    pec_thread(1 + (n * 7) % 64)
}

fn pec_thread(idx: usize) -> Thread {
    let rgb = PEC_PALETTE[idx.clamp(1, 64) - 1];
    let all = polyneon();
    all[nearest(rgb, all.iter().map(|t| t.rgb))].clone()
}

pub fn read_dst(data: &[u8]) -> Result<Design, String> {
    let body = data.get(512..).ok_or("DST file too short")?;
    let mut r = Reader::new(vec![]);
    for c in body.chunks_exact(3) {
        let b = [c[0], c[1], c[2]];
        if b[2] & 0xF3 == 0xF3 {
            break;
        }
        if b[2] & 0xC3 == 0xC3 {
            r.color();
            continue;
        }
        let (dx, dy) = dst_decode(b);
        if b[2] & 0x80 != 0 { r.jump(dx, dy, false) } else { r.stitch(dx, dy) }
    }
    r.finish()
}

/// Lista nici z nagłówka PES v5 / v6 (inne wersje: None → kolory z palety PEC).
fn pes_threads(data: &[u8]) -> Option<Vec<Thread>> {
    let v6 = match data.get(..8)? {
        b"#PES0060" => true,
        b"#PES0050" | b"#PES0055" | b"#PES0056" => false,
        _ => return None,
    };
    let mut i = 12 + 4;
    let u16le = |i: &mut usize| -> Option<usize> {
        let v = u16::from_le_bytes(data.get(*i..*i + 2)?.try_into().ok()?) as usize;
        *i += 2;
        Some(v)
    };
    let string = |i: &mut usize| -> Option<String> {
        let n = *data.get(*i)? as usize;
        let s = String::from_utf8_lossy(data.get(*i + 1..*i + 1 + n)?).trim().to_string();
        *i += 1 + n;
        Some(s)
    };
    for _ in 0..if v6 { 5 } else { 1 } {
        string(&mut i)?; // opis, kategoria, autor, słowa kluczowe, komentarz
    }
    i += if v6 { 36 } else { 24 };
    string(&mut i)?; // plik obrazu
    i += 24;
    // Wypełnienia programowalne, motywy, pióra: przy ich obecności dalszy układ jest inny — rezygnujemy.
    for _ in 0..3 {
        if u16le(&mut i)? != 0 {
            return None;
        }
    }
    let n = u16le(&mut i)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let code = string(&mut i)?;
        let rgb: [u8; 3] = data.get(i..i + 3)?.try_into().ok()?;
        i += 3 + 5;
        let name = string(&mut i)?;
        let brand = string(&mut i)?;
        string(&mut i)?; // tabela kolorów
        let name = if name.is_empty() { format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]) } else { name };
        out.push(Thread { rgb, code: if brand.is_empty() { code } else { format!("{brand} {code}").trim().to_string() }, name });
    }
    Some(out)
}

/// PES (dowolna wersja): czytany tylko blok PEC — kolory z palety Brother, ściegi.
pub fn read_pes(data: &[u8]) -> Result<Design, String> {
    if !data.starts_with(b"#PES") {
        return Err("not a PES file".into());
    }
    let pec = u32::from_le_bytes(data.get(8..12).ok_or("PES file too short")?.try_into().unwrap()) as usize;
    let cc = *data.get(pec + 48).ok_or("PES file too short")? as usize;
    let idx = data.get(pec + 49..pec + 50 + cc).ok_or("PES file too short")?;
    // PES v5 / v6 zapisują prawdziwe nici (kolor RGB, numer, nazwa); PEC ma tylko indeksy palety Brother.
    // Mniej nici niż zmian koloru = nici się powtarzają: ten sam indeks PEC → ta sama nić (jak w pyembroidery).
    let real = pes_threads(data).unwrap_or_default();
    let colors = if real.len() > idx.len() {
        real
    } else if !real.is_empty() {
        let mut seen: Vec<u8> = Vec::new();
        idx.iter().map(|&i| {
            let k = seen.iter().position(|&s| s == i).unwrap_or_else(|| { seen.push(i); seen.len() - 1 });
            real.get(k).cloned().unwrap_or_else(|| pec_thread(i as usize))
        }).collect()
    } else {
        idx.iter().map(|&i| pec_thread(i as usize)).collect()
    };
    let mut r = Reader::new(colors);
    let mut i = pec + 528;
    let byte = |i: usize| data.get(i).copied().ok_or("PES stitch data cut short");
    loop {
        let v1 = byte(i)?;
        if v1 == 0xFF {
            break;
        }
        let v2 = byte(i + 1)?;
        if v1 == 0xFE && v2 == 0xB0 {
            r.color();
            i += 3;
            continue;
        }
        // Wartość: 7 bitów ze znakiem albo (bit 0x80) 12 bitów ze znakiem + flagi 0x20 obcięcie / 0x10 skok.
        let mut flags = 0u8;
        let mut read = |i: &mut usize| -> Result<i32, String> {
            let v = byte(*i)?;
            if v & 0x80 != 0 {
                flags |= v & 0x30;
                let w = (((v as i32) << 8) | byte(*i + 1)? as i32) & 0x0FFF;
                *i += 2;
                Ok(if w > 0x7FF { w - 0x1000 } else { w })
            } else {
                *i += 1;
                Ok(if v > 0x3F { v as i32 - 0x80 } else { v as i32 })
            }
        };
        let dx = read(&mut i)?;
        let dy = read(&mut i)?;
        if flags != 0 { r.jump(dx, dy, flags & 0x20 != 0) } else { r.stitch(dx, dy) }
    }
    // Kolory po zmianach w bloku PEC (pierwszy blok tworzony przy pierwszym ściegu).
    r.finish()
}

/// Para bajtów ruchu EXP/JEF: x, y ze znakiem; y w pliku rośnie w górę.
fn xy(b: &[u8]) -> (i32, i32) {
    (b[0] as i8 as i32, -(b[1] as i8 as i32))
}

/// EXP (Melco / Bernina): same ruchy, bez kolorów — kolory jak w DST.
pub fn read_exp(data: &[u8]) -> Result<Design, String> {
    let mut r = Reader::new(vec![]);
    let mut i = 0;
    while let Some(b) = data.get(i..i + 2) {
        i += 2;
        if b[0] != 0x80 {
            let (dx, dy) = xy(b);
            r.stitch(dx, dy);
            continue;
        }
        let Some(m) = data.get(i..i + 2) else { break };
        i += 2;
        let (dx, dy) = xy(m);
        match b[1] {
            0x80 => r.jump(0, 0, true),
            0x02 => r.stitch(dx, dy),
            0x04 => r.jump(dx, dy, false),
            0x01 => {
                r.color();
                if (dx, dy) != (0, 0) {
                    r.jump(dx, dy, false);
                }
            }
            _ => {}
        }
    }
    r.finish()
}

/// JEF (Janome): kolory z palety Janome (indeksy 1..=78 w nagłówku), skok = obcięcie.
pub fn read_jef(data: &[u8]) -> Result<Design, String> {
    let int = |i: usize| -> Result<i32, String> {
        Ok(i32::from_le_bytes(data.get(i..i + 4).ok_or("JEF file too short")?.try_into().unwrap()))
    };
    let start = int(0)? as usize;
    let count = int(24)?.clamp(0, 256) as usize;
    let colors = (0..count)
        .map(|k| {
            let c = JEF_PALETTE[(int(0x74 + 4 * k)?.clamp(1, 78) - 1) as usize];
            let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
            let all = polyneon();
            Ok(all[nearest(rgb, all.iter().map(|t| t.rgb))].clone())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut r = Reader::new(colors);
    let mut i = start;
    while let Some(b) = data.get(i..i + 2) {
        i += 2;
        if b[0] != 0x80 {
            let (dx, dy) = xy(b);
            r.stitch(dx, dy);
            continue;
        }
        if b[1] == 0x10 {
            break;
        }
        let Some(m) = data.get(i..i + 2) else { break };
        i += 2;
        let (dx, dy) = xy(m);
        match b[1] {
            0x01 => {
                r.color();
                r.jump(dx, dy, false);
            }
            0x02 => r.jump(dx, dy, true),
            _ => {}
        }
    }
    r.finish()
}

/// Odczyt pliku maszyny wg rozszerzenia (pes, dst, jef, exp).
pub fn read_machine(data: &[u8], ext: &str) -> Result<Design, String> {
    match ext.to_ascii_lowercase().as_str() {
        "pes" => read_pes(data),
        "dst" => read_dst(data),
        "jef" => read_jef(data),
        "exp" => read_exp(data),
        e => Err(format!("cannot read .{e} files")),
    }
}

/// Plik maszyny wg rozszerzenia; None = nieznany format.
pub fn write_machine(design: &Design, ext: &str, name: &str) -> Option<Vec<u8>> {
    Some(match ext.to_ascii_lowercase().as_str() {
        "pes" => crate::pes::write_pes(design, name),
        "dst" => write_dst(design, name),
        "jef" => write_jef(design),
        "exp" => write_exp(design),
        _ => return None,
    })
}
