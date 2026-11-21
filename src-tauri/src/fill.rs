//! Wypełnienie tatami maski rastrowej: równoległe rzędy pod kątem, przesunięte wkłucia,
//! łączenie rzędów wężykiem, obcięcia + ściegi ryglujące między odległymi fragmentami.

use crate::design::{Move, Pt};

#[derive(Clone)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    /// Pikseli na milimetr.
    pub ppm: f32,
    /// Położenie lewego-górnego rogu maski we wzorze, mm.
    pub ox: f32,
    pub oy: f32,
    pub data: Vec<bool>,
}

impl Mask {
    pub fn new(w: usize, h: usize, ppm: f32) -> Self {
        Self { w, h, ppm, ox: 0.0, oy: 0.0, data: vec![false; w * h] }
    }

    pub fn get_mm(&self, x: f32, y: f32) -> bool {
        let (px, py) = ((x - self.ox) * self.ppm, (y - self.oy) * self.ppm);
        if px < 0.0 || py < 0.0 {
            return false;
        }
        let (px, py) = (px as usize, py as usize);
        px < self.w && py < self.h && self.data[py * self.w + px]
    }

    pub fn any(&self) -> bool {
        self.data.iter().any(|&b| b)
    }

    /// Erozja o `mm` (kwadratowe okno).
    pub fn eroded(&self, mm: f32) -> Mask {
        let r = (mm * self.ppm).round() as isize;
        if r <= 0 {
            return self.clone();
        }
        let pass = |src: &[bool], horizontal: bool| -> Vec<bool> {
            let mut out = vec![false; src.len()];
            for y in 0..self.h as isize {
                for x in 0..self.w as isize {
                    let ok = (-r..=r).all(|k| {
                        let (sx, sy) = if horizontal { (x + k, y) } else { (x, y + k) };
                        sx >= 0
                            && sy >= 0
                            && (sx as usize) < self.w
                            && (sy as usize) < self.h
                            && src[sy as usize * self.w + sx as usize]
                    });
                    out[y as usize * self.w + x as usize] = ok;
                }
            }
            out
        };
        let h = pass(&self.data, true);
        Mask { data: pass(&h, false), ..self.clone() }
    }
}

#[derive(Clone, Copy, Default)]
pub struct FillParams {
    pub angle_deg: f32,
    /// Odstęp rzędów (gęstość), mm.
    pub spacing: f32,
    /// Długość ściegu, mm.
    pub stitch_len: f32,
    /// Wydłużenie rzędów na końcach (kompensacja ściągania), mm.
    pub pull_comp: f32,
    /// Odstęp rzędów na drugim końcu obszaru (gradient); 0 = jak `spacing`.
    pub spacing_end: f32,
    /// Losowe skracanie końców rzędów (postrzępiona krawędź), mm.
    pub ragged: f32,
    /// Losowość długości ściegu 0..1 (sierść).
    pub len_jitter: f32,
}

/// Prosty deterministyczny generator liczb losowych (powtarzalny wynik).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E3779B97F4A7C15)
    }

    /// Liczba z [0, 1).
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Odległość, do której przechodzimy ściegiem zamiast obcinać nić.
const MAX_TRAVEL_STITCH: f32 = 2.5;
/// Maks. przesunięcie końców między rzędami, żeby jeszcze łączyć je wężykiem.
const MAX_ROW_LINK: f32 = 3.0;
const MIN_RUN: f32 = 0.5;
const LOCK: f32 = 0.4;

#[derive(Clone, Copy)]
struct Seg {
    a: f32,
    b: f32,
    used: bool,
}

/// Buduje ścieżkę ściegów; pamięta pozycję igły, wstawia obcięcia i rygle.
#[derive(Default)]
pub struct PathBuilder {
    pub pts: Vec<Pt>,
    cur: Option<(f32, f32)>,
}

impl PathBuilder {
    pub fn pos(&self) -> Option<(f32, f32)> {
        self.cur
    }

    fn push(&mut self, x: f32, y: f32, kind: Move) {
        self.pts.push(Pt { x, y, kind });
        self.cur = Some((x, y));
    }

    pub fn stitch(&mut self, x: f32, y: f32) {
        self.push(x, y, Move::Stitch);
    }

    fn lock(&mut self) {
        if let Some((x, y)) = self.cur {
            self.stitch(x + LOCK, y + LOCK);
            self.stitch(x, y);
            self.stitch(x + LOCK, y + LOCK);
            self.stitch(x, y);
        }
    }

    /// Przejście do punktu: krótko ściegiem, daleko z obcięciem i ryglami.
    pub fn go(&mut self, x: f32, y: f32) {
        match self.cur {
            Some((cx, cy)) if (x - cx).hypot(y - cy) <= MAX_TRAVEL_STITCH => self.stitch(x, y),
            Some(_) => {
                self.lock();
                self.push(x, y, Move::TrimJump);
                self.lock();
            }
            None => {
                self.push(x, y, Move::TrimJump);
                self.lock();
            }
        }
    }

    pub fn finish(&mut self) {
        self.lock();
    }
}

pub fn tatami(mask: &Mask, p: FillParams, path: &mut PathBuilder) {
    let (sin, cos) = p.angle_deg.to_radians().sin_cos();
    // Układ obrócony: u wzdłuż rzędu, v w poprzek.
    let to_xy = |u: f32, v: f32| (u * cos - v * sin, u * sin + v * cos);
    let (x0, y0) = (mask.ox, mask.oy);
    let (x1, y1) = (x0 + mask.w as f32 / mask.ppm, y0 + mask.h as f32 / mask.ppm);
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    let uv: Vec<(f32, f32)> =
        corners.iter().map(|&(x, y)| (x * cos + y * sin, -x * sin + y * cos)).collect();
    let umin = uv.iter().map(|c| c.0).fold(f32::MAX, f32::min);
    let umax = uv.iter().map(|c| c.0).fold(f32::MIN, f32::max);
    let vmin = uv.iter().map(|c| c.1).fold(f32::MAX, f32::min);
    let vmax = uv.iter().map(|c| c.1).fold(f32::MIN, f32::max);
    let step = 0.5 / mask.ppm;
    let mut rng = Rng::new((mask.w * 31 + mask.h) as u64 ^ p.angle_deg.to_bits() as u64);

    // Zakres v samego kształtu (dla gradientu gęstości).
    let (mut smin, mut smax) = (f32::MAX, f32::MIN);
    for y in 0..mask.h {
        for x in 0..mask.w {
            if mask.data[y * mask.w + x] {
                let (px, py) = (x0 + (x as f32 + 0.5) / mask.ppm, y0 + (y as f32 + 0.5) / mask.ppm);
                let v = -px * sin + py * cos;
                (smin, smax) = (smin.min(v), smax.max(v));
            }
        }
    }
    let spacing_end = if p.spacing_end > 0.0 { p.spacing_end } else { p.spacing };
    let spacing_at = |v: f32| {
        let t = if smax > smin { ((v - smin) / (smax - smin)).clamp(0.0, 1.0) } else { 0.0 };
        p.spacing + (spacing_end - p.spacing) * t
    };

    // 1. Odcinki wewnątrz maski w każdym rzędzie.
    let mut rows: Vec<(f32, Vec<Seg>)> = Vec::new();
    let mut v = vmin.max(smin - p.spacing) + p.spacing / 2.0;
    while v < vmax {
        let mut segs = Vec::new();
        let mut start: Option<f32> = None;
        let mut u = umin;
        while u <= umax + step {
            let (x, y) = to_xy(u, v);
            let inside = u <= umax && mask.get_mm(x, y);
            match (inside, start) {
                (true, None) => start = Some(u),
                (false, Some(s)) => {
                    let (a, b) = (s - p.pull_comp + rng.next() * p.ragged, u - step + p.pull_comp - rng.next() * p.ragged);
                    if b - a >= MIN_RUN {
                        segs.push(Seg { a, b, used: false });
                    }
                    start = None;
                }
                _ => {}
            }
            u += step;
        }
        rows.push((v, segs));
        v += spacing_at(v);
    }

    // 2. Łączenie w bloki wężykiem.
    let end_xy = |rows: &[(f32, Vec<Seg>)], r: usize, s: usize, at_b: bool| {
        let seg = rows[r].1[s];
        to_xy(if at_b { seg.b } else { seg.a }, rows[r].0)
    };
    loop {
        // Najbliższy nieużyty odcinek (koniec bliższy igle).
        let here = path.pos().unwrap_or((0.0, 0.0));
        let mut best: Option<(usize, usize, bool, f32)> = None;
        for (r, (_, segs)) in rows.iter().enumerate() {
            for (s, seg) in segs.iter().enumerate() {
                if seg.used {
                    continue;
                }
                for at_b in [false, true] {
                    let (x, y) = end_xy(&rows, r, s, at_b);
                    let d = (x - here.0).hypot(y - here.1);
                    if best.is_none_or(|b| d < b.3) {
                        best = Some((r, s, at_b, d));
                    }
                }
            }
        }
        let Some((mut r, mut s, mut from_b, _)) = best else { break };
        let (x, y) = end_xy(&rows, r, s, from_b);
        path.go(x, y);
        loop {
            rows[r].1[s].used = true;
            let seg = rows[r].1[s];
            let (a, b) = if from_b { (seg.b, seg.a) } else { (seg.a, seg.b) };
            run_row(path, &to_xy, rows[r].0, a, b, r, p.stitch_len, p.len_jitter, &mut rng);
            // Sąsiedni rząd (wyżej lub niżej): nieużyty odcinek nakładający się, najbliższy końcówce.
            let (lo, hi) = (seg.a.min(seg.b), seg.a.max(seg.b));
            let cand = [r.wrapping_sub(1), r + 1]
                .into_iter()
                .filter_map(|nr| rows.get(nr).map(|row| (nr, &row.1)))
                .flat_map(|(nr, next)| {
                    next.iter().enumerate().filter(|(_, n)| !n.used && n.a < hi && n.b > lo).map(move |(i, n)| {
                        let (da, db) = ((n.a - b).abs(), (n.b - b).abs());
                        if da <= db { (nr, i, false, da) } else { (nr, i, true, db) }
                    })
                })
                .min_by(|x, y| x.3.total_cmp(&y.3));
            match cand {
                Some((nr, i, nb, d)) if d <= MAX_ROW_LINK => {
                    r = nr;
                    s = i;
                    from_b = nb;
                }
                _ => break,
            }
        }
    }
}

/// Jeden rząd od `a` do `b`; wkłucia na siatce przesuniętej co rząd o 1/3 długości (wzór tatami).
fn run_row(
    path: &mut PathBuilder,
    to_xy: &impl Fn(f32, f32) -> (f32, f32),
    v: f32,
    a: f32,
    b: f32,
    row: usize,
    len: f32,
    jitter: f32,
    rng: &mut Rng,
) {
    let (x, y) = to_xy(a, v);
    path.stitch(x, y);
    let dir = if b > a { 1.0 } else { -1.0 };
    if jitter > 0.0 {
        // Losowe długości: nieregularna faktura (sierść).
        let mut u = a + dir * len * rng.next();
        while (b - u) * dir > len * 0.3 {
            let (x, y) = to_xy(u, v);
            path.stitch(x, y);
            u += dir * len * (1.0 - jitter / 2.0 + rng.next() * jitter);
        }
        let (x, y) = to_xy(b, v);
        path.stitch(x, y);
        return;
    }
    let phase = (row % 3) as f32 * len / 3.0;
    let margin = len * 0.3;
    // Kolejne punkty siatki k*len + phase między a i b.
    let mut k = ((a - phase) / len).floor() as i32;
    loop {
        let u = k as f32 * len + phase;
        k += dir as i32;
        if (u - a) * dir < margin {
            continue;
        }
        if (b - u) * dir < margin {
            break;
        }
        let (x, y) = to_xy(u, v);
        path.stitch(x, y);
    }
    let (x, y) = to_xy(b, v);
    path.stitch(x, y);
}

/// Punkty łamanej co `step` mm (po długości).
pub fn resample(poly: &[(f32, f32)], step: f32) -> Vec<(f32, f32)> {
    let mut out = vec![poly[0]];
    let mut carry = 0.0;
    for w in poly.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        let mut d = step - carry;
        while d <= len {
            let t = d / len;
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            d += step;
        }
        carry = len - (d - step);
    }
    let last = *poly.last().unwrap();
    if out.last().is_some_and(|p| (p.0 - last.0).hypot(p.1 - last.1) > step * 0.3) {
        out.push(last);
    }
    out
}

/// Ścieg prosty wzdłuż łamanej.
pub fn running(line: &[(f32, f32)], len: f32, path: &mut PathBuilder) {
    if line.len() < 2 {
        return;
    }
    let pts = resample(line, len);
    path.go(pts[0].0, pts[0].1);
    for &(x, y) in &pts[1..] {
        path.stitch(x, y);
    }
}

pub const SATIN_MAX_W: f32 = 8.0;
const SATIN_SPACING: f32 = 0.4;

/// Satyna wzdłuż łamanej: podkład środkiem do przodu, potem zygzak z powrotem.
pub fn satin(line: &[(f32, f32)], width: f32, pull_comp: f32, path: &mut PathBuilder) {
    if line.len() < 2 {
        return;
    }
    let half = (width.min(SATIN_MAX_W) / 2.0 + pull_comp).max(0.3);
    running(line, 2.5, path);
    let pts: Vec<(f32, f32)> = resample(line, SATIN_SPACING).into_iter().rev().collect();
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(1e-6);
        let (nx, ny) = (-dy / len, dx / len);
        let side = if i % 2 == 0 { half } else { -half };
        path.stitch(pts[i].0 + nx * side, pts[i].1 + ny * side);
    }
}
