//! Wypełnienie tatami maski rastrowej: równoległe rzędy pod kątem, przesunięte wkłucia,
//! łączenie rzędów wężykiem, obcięcia + ściegi ryglujące między odległymi fragmentami.

use std::sync::Arc;
use crate::design::{Move, Pt};

/// Podkład: Auto dobiera rodzaj do szerokości satyny; pozostałe poziomy wymuszają go
/// (satyna: Lekki = środkiem, Średni = krawędziami, Mocny = krawędzie + zygzak;
/// wypełnienie: Lekki = obrys, Średni = tatami, Mocny = obrys + tatami).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Underlay {
    #[default]
    Auto,
    None,
    Light,
    Medium,
    Heavy,
}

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

    /// Dylatacja o `mm` (kwadratowe okno); maska powiększona o margines, żeby nic nie ucięło.
    pub fn grown(&self, mm: f32) -> Mask {
        let r = (mm * self.ppm).round() as usize;
        if r == 0 {
            return self.clone();
        }
        let (w, h) = (self.w + 2 * r, self.h + 2 * r);
        let mut data = vec![false; w * h];
        for y in 0..self.h {
            for x in 0..self.w {
                data[(y + r) * w + x + r] = self.data[y * self.w + x];
            }
        }
        let pass = |src: &[bool], horizontal: bool| -> Vec<bool> {
            let mut out = vec![false; src.len()];
            for y in 0..h {
                for x in 0..w {
                    out[y * w + x] = (0..=2 * r).any(|k| {
                        let (sx, sy) = if horizontal { (x + k, y + r) } else { (x + r, y + k) };
                        sx >= r && sy >= r && sx - r < w && sy - r < h && src[(sy - r) * w + sx - r]
                    });
                }
            }
            out
        };
        let hp = pass(&data, true);
        Mask { w, h, ppm: self.ppm, ox: self.ox - r as f32 / self.ppm, oy: self.oy - r as f32 / self.ppm, data: pass(&hp, false) }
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

/// Faktura pełnego wypełnienia: gdzie wypadają wkłucia. Krycie bez zmian.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pattern {
    /// Rozsunięte co rząd — gładka powierzchnia.
    #[default]
    Plain,
    Brick,
    Zigzag,
    Wave,
    Diamond,
}

impl Pattern {
    /// Siatka wkłuć rzędu: okres i przesunięcia (jedno albo dwa) wzdłuż rzędu.
    fn grid(self, row: usize, v: f32, len: f32) -> (f32, Vec<f32>) {
        // Piła trójkątna 0..1..0 o okresie 2.
        let tri = |t: f32| 1.0 - (t.rem_euclid(2.0) - 1.0).abs();
        match self {
            Pattern::Plain => (len, vec![(row % STAGGERS) as f32 * len / STAGGERS as f32]),
            Pattern::Brick => (len, vec![(v / (len * 0.5)).floor().rem_euclid(2.0) * len * 0.5]),
            Pattern::Zigzag => (len, vec![tri(v / len) * len]),
            Pattern::Wave => (len, vec![(v / (len * 2.5) * std::f32::consts::TAU).sin() * len * 0.4]),
            Pattern::Diamond => {
                // Dwie przecinające się linie; przy przecięciu jedno wkłucie zamiast dwóch obok siebie.
                let p = len * 1.25;
                let t = tri(v / (p * 0.5)) * p * 0.5;
                if t < 0.5 {
                    (p, vec![0.0])
                } else if t > p * 0.5 - 0.5 {
                    (p, vec![p * 0.5])
                } else {
                    (p, vec![t, p - t])
                }
            }
        }
    }
}

/// Największe nachylenie wygiętych rzędów (tangens): mocniejsze za bardzo zagęszcza boki łuku.
const MAX_BEND: f32 = 0.7;
/// Najciaśniejszy łuk rzędu (mm) i ile ścieg może odejść od łuku (mm) — inaczej sąsiednie rzędy się rozchodzą.
const MIN_RADIUS: f32 = 4.5;
const MAX_SAG: f32 = 0.05;

/// Układ rzędów: u wzdłuż, v w poprzek; rzędy mogą być wygięte w łuk albo fale (v przesunięte o sinus).
#[derive(Clone, Copy)]
struct Frame {
    sin: f32,
    cos: f32,
    amp: f32,
    k: f32,
    u0: f32,
}

impl Frame {
    fn shift(&self, u: f32) -> f32 {
        self.amp * (self.k * (u - self.u0)).sin()
    }

    fn xy(&self, u: f32, v: f32) -> (f32, f32) {
        let v = v + self.shift(u);
        (u * self.cos - v * self.sin, u * self.sin + v * self.cos)
    }

    fn uv(&self, x: f32, y: f32) -> (f32, f32) {
        let u = x * self.cos + y * self.sin;
        (u, -x * self.sin + y * self.cos - self.shift(u))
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
    /// Cofnięcie brzegu, od którego zaczyna się szycie (kompensacja pchania), mm; pełne od PUSH_FULL mm wysokości.
    pub push_comp: f32,
    /// Odstęp rzędów na drugim końcu obszaru (gradient); 0 = jak `spacing`.
    pub spacing_end: f32,
    /// Losowe skracanie końców rzędów (postrzępiona krawędź), mm.
    pub ragged: f32,
    /// Losowość długości ściegu 0..1 (sierść).
    pub len_jitter: f32,
    pub pattern: Pattern,
    /// Wygięcie rzędów −1..1 (0 = proste) i liczba łuków na szerokość kształtu (0 = 1).
    pub bend: f32,
    pub waves: u8,
    /// Podkład: przejścia mogą iść gdziekolwiek wewnątrz kształtu (i tak zakryje je warstwa wierzchnia).
    pub hidden: bool,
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
pub(crate) const MAX_TRAVEL_STITCH: f32 = 3.0;
/// Koniec rzędu i początek następnego bliżej niż to (mm): jedno wspólne wkłucie zamiast mikrościegu wzdłuż brzegu.
/// Tak zawracają rzędy w plikach komercyjnych; ściegi < 0,5 mm rwą nić i dziurawią materiał.
const MIN_LINK: f32 = 0.6;
/// Co ile rzędów powtarza się układ wkłuć (przesunięcie o 1/4 ściegu — jak w Ink/Stitch i zmierzonych plikach Wilcom).
const STAGGERS: usize = 4;
/// Maks. przesunięcie końców między rzędami, żeby jeszcze łączyć je wężykiem.
const MAX_ROW_LINK: f32 = 3.0;
const MIN_RUN: f32 = 0.5;
const LOCK: f32 = 0.4;
/// Kolejne rzędy odpychają wyszyte wcześniej w stronę startu. Próbnik 22.12: 14 mm wypełnienia wyszło tam 0,9 mm za brzeg,
/// na końcu równo. Niższe kształty pchają mniej, więc cofnięcie rośnie z wysokością do tej wartości (mm).
const PUSH_FULL: f32 = 12.0;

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
    /// Obrys szytego właśnie obiektu (pierścienie, parzyste-nieparzyste): przejście w jego wnętrzu idzie ściegami
    /// zamiast obcięcia — zakryje je ten obiekt (albo leży na nim, jak przejścia w wypełnieniu).
    pub cover: Option<Arc<Vec<Vec<[f32; 2]>>>>,
    /// Przybliżony początek następnego elementu tą samą nicią (wybór szwu zamkniętej satyny).
    pub next: Option<(f32, f32)>,
    /// Mapa pokrycia wzoru i numer szytego obiektu: przejście pod obiektami szytymi później idzie ściegami.
    pub hidden: Option<(Arc<Cover>, i32)>,
    /// (indeks punktu, numer obiektu): gdzie w `pts` zaczyna się kolejny obiekt.
    pub marks: Vec<(usize, i32)>,
    /// Igła dopiero idzie do nowego obiektu: odsłonięta nić między kształtami to najwyżej MAX_BARE mm.
    pub fresh: bool,
    /// Otwarta linia szyta od drugiego końca (bliżej poprzedniego i następnego obiektu).
    pub flip: bool,
    /// Odstęp przejść satyny (mm) dla szytego obiektu; None = SATIN_SPACING.
    pub satin_spacing: Option<f32>,
    /// Po obcięciu: rygiel wejściowy wstawiany przy pierwszym ściegu, wzdłuż niego (pod nim).
    pub(crate) tie_in: bool,
}

/// Siatka pokrycia wzoru: w każdej komórce numer ostatniego (najwyższego) obiektu, który ją zakrywa (-1 = nic).
pub struct Cover {
    pub ox: f32,
    pub oy: f32,
    pub cell: f32,
    pub w: usize,
    pub h: usize,
    pub top: Vec<i32>,
    /// Jasność nici obiektów (0–255) — ciemne przejście prześwituje przez jaśniejszą nić.
    pub luma: Vec<f32>,
}

impl Cover {
    pub fn new(bbox: (f32, f32, f32, f32), cell: f32) -> Self {
        let w = ((bbox.2 - bbox.0) / cell).ceil().max(1.0) as usize + 1;
        let h = ((bbox.3 - bbox.1) / cell).ceil().max(1.0) as usize + 1;
        Cover { ox: bbox.0, oy: bbox.1, cell, w, h, top: vec![-1; w * h], luma: Vec::new() }
    }

    /// Obszar `m` (zwężony o `inset` mm) zakryty przez obiekt `idx`.
    pub fn add_mask(&mut self, m: &Mask, inset: f32, idx: i32) {
        let m = m.eroded(inset);
        for cy in 0..self.h {
            for cx in 0..self.w {
                let (x, y) = (self.ox + (cx as f32 + 0.5) * self.cell, self.oy + (cy as f32 + 0.5) * self.cell);
                if m.get_mm(x, y) {
                    let t = &mut self.top[cy * self.w + cx];
                    *t = (*t).max(idx);
                }
            }
        }
    }

    /// Wnętrze pierścieni (pas satyny) co najmniej `inset` mm od brzegu, zakryte przez obiekt `idx`.
    pub fn add_rings(&mut self, rings: &[Vec<[f32; 2]>], inset: f32, idx: i32) {
        let b = rings.iter().flatten().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1])));
        let span = |lo: f32, hi: f32, o: f32, n: usize| (((lo - o) / self.cell).max(0.0) as usize)..(((hi - o) / self.cell + 1.0).max(0.0) as usize).min(n);
        for cy in span(b.1, b.3, self.oy, self.h) {
            let y = self.oy + (cy as f32 + 0.5) * self.cell;
            let rows = [y - inset, y, y + inset].map(|y| crossings(rings, y));
            for cx in span(b.0, b.2, self.ox, self.w) {
                let x = self.ox + (cx as f32 + 0.5) * self.cell;
                if rows.iter().all(|xs| xs.chunks_exact(2).any(|s| s[0] + inset <= x && x <= s[1] - inset)) {
                    let t = &mut self.top[cy * self.w + cx];
                    *t = (*t).max(idx);
                }
            }
        }
    }

    /// Najwyższy obiekt w punkcie (-1 = nic).
    fn top_at(&self, x: f32, y: f32) -> i32 {
        let (cx, cy) = (((x - self.ox) / self.cell).floor(), ((y - self.oy) / self.cell).floor());
        if cx >= 0.0 && cy >= 0.0 && (cx as usize) < self.w && (cy as usize) < self.h { self.top[cy as usize * self.w + cx as usize] } else { -1 }
    }

    /// Czy punkt leży pod obiektem szytym po `idx`.
    pub fn hidden_after(&self, x: f32, y: f32, idx: i32) -> bool {
        self.top_at(x, y) > idx
    }

    /// Czy nić obiektu `top` ukryje przejście nicią obiektu `idx` (nie jest dużo jaśniejsza).
    fn opaque(&self, top: i32, idx: i32) -> bool {
        let l = |i: i32| self.luma.get(i as usize).copied().unwrap_or(0.0);
        top > idx && l(top) <= l(idx) + 50.0
    }

    /// Odcisk pokrycia przez późniejsze obiekty w prostokącie (do klucza pamięci ściegów).
    pub fn signature(&self, b: (f32, f32, f32, f32), idx: i32) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hs = std::collections::hash_map::DefaultHasher::new();
        let c = |v: f32, o: f32, n: usize| (((v - o) / self.cell).floor().max(0.0) as usize).min(n - 1);
        let (x0, x1, y0, y1) = (c(b.0 - 10.0, self.ox, self.w), c(b.2 + 10.0, self.ox, self.w), c(b.1 - 10.0, self.oy, self.h), c(b.3 + 10.0, self.oy, self.h));
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let t = self.top[cy * self.w + cx];
                (t > idx, self.opaque(t, idx)).hash(&mut hs);
            }
        }
        hs.finish()
    }
}

/// Przecięcia pierścieni z poziomą linią `y`, rosnąco (kolejne pary = wnętrze, parzyste–nieparzyste).
pub(crate) fn crossings(rings: &[Vec<[f32; 2]>], y: f32) -> Vec<f32> {
    let mut xs: Vec<f32> = rings.iter().flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
        .filter(|(p, q)| (p[1] > y) != (q[1] > y))
        .map(|(p, q)| p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]))
        .collect();
    xs.sort_by(f32::total_cmp);
    xs
}

/// Najdłuższe przejście ściegami wewnątrz obrysu (mm).
const MAX_COVERED_TRAVEL: f32 = 30.0;

fn inside(rings: &[Vec<[f32; 2]>], x: f32, y: f32) -> bool {
    let mut odd = false;
    for r in rings {
        let n = r.len();
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                odd = !odd;
            }
        }
    }
    odd
}

impl PathBuilder {
    pub fn pos(&self) -> Option<(f32, f32)> {
        self.cur
    }

    /// Pozycja po wklejeniu gotowych ściegów (pamięć ściegów obiektu).
    pub fn set_pos(&mut self, p: Option<(f32, f32)>) {
        self.cur = p;
    }

    fn push(&mut self, x: f32, y: f32, kind: Move) {
        self.pts.push(Pt { x, y, kind });
        self.cur = Some((x, y));
    }

    pub fn stitch(&mut self, x: f32, y: f32) {
        // Ścieg w miejscu nic nie szyje, a po obcięciu zużywał rygiel wejściowy (wypełnienie zaczynało się bez zabezpieczenia nici).
        if self.cur.is_some_and(|c| dist(c, (x, y)) < 0.05) {
            return;
        }
        if std::mem::take(&mut self.tie_in) {
            // Rygiel wejściowy wzdłuż pierwszego ściegu — schowa się pod nim, nie wystaje poza kształt.
            if let Some((cx, cy)) = self.cur {
                self.knot((cx, cy), (x, y));
            }
        }
        self.push(x, y, Move::Stitch);
    }

    /// Przesuwa ostatnie wkłucie (wspólny zakręt dwóch rzędów).
    fn move_last(&mut self, p: (f32, f32)) {
        if let Some(l) = self.pts.last_mut() {
            (l.x, l.y) = p;
            self.cur = Some(p);
        }
    }

    /// Dwa krótkie ściegi tam i z powrotem od `at` w stronę `to` (do LOCK mm, nie dalej niż pół odcinka).
    fn knot(&mut self, at: (f32, f32), to: (f32, f32)) {
        let (dx, dy) = (to.0 - at.0, to.1 - at.1);
        let d = dx.hypot(dy);
        if d < 1e-3 {
            return;
        }
        let l = LOCK.min(d / 2.0) / d;
        let q = (at.0 + dx * l, at.1 + dy * l);
        for p in [q, at, q, at] {
            self.push(p.0, p.1, Move::Stitch);
        }
    }

    /// Rygiel końcowy: wstecz wzdłuż ostatniego ściegu (po już wyszytym), nie w bok.
    fn lock(&mut self) {
        let Some(at) = self.cur else { return };
        let prev = self.pts.iter().rev().skip(1).take_while(|p| p.kind == Move::Stitch).map(|p| (p.x, p.y))
            .find(|p| (p.0 - at.0).hypot(p.1 - at.1) > 0.05);
        match prev {
            Some(p) => self.knot(at, p),
            None => self.tie_in = true,
        }
    }

    /// Przejście do punktu: krótko ściegiem, daleko z obcięciem i ryglami.
    /// Wejście do obiektu (pierwsze `go` po ustawieniu `cover`) może iść ściegami po jego jeszcze pustym wnętrzu.
    pub fn go(&mut self, x: f32, y: f32) {
        self.go_inner(x, y);
        self.cover = None;
    }

    fn go_inner(&mut self, x: f32, y: f32) {
        let fresh = std::mem::take(&mut self.fresh);
        let direct = if fresh { crate::route::MAX_BARE } else { MAX_TRAVEL_STITCH };
        match self.cur {
            Some((cx, cy)) if (x - cx).hypot(y - cy) <= direct => self.stitch(x, y),
            Some((cx, cy)) if !fresh && self.covered((cx, cy), (x, y)) => {
                for &(px, py) in &resample(&[(cx, cy), (x, y)], 2.0)[1..] {
                    self.stitch(px, py);
                }
            }
            Some(c) => match self.hidden_route(c, (x, y)) {
                Some(r) => {
                    for &(px, py) in &resample(&r, 2.0)[1..] {
                        self.stitch(px, py);
                    }
                    self.stitch(x, y);
                }
                None => {
                    self.lock();
                    self.push(x, y, Move::TrimJump);
                    self.tie_in = true;
                }
            },
            None => {
                self.push(x, y, Move::TrimJump);
                self.tie_in = true;
            }
        }
    }

    /// Droga a→b z omijaniem przeszkód: wnętrzem szytego obiektu albo pod późniejszymi.
    fn hidden_route(&self, a: (f32, f32), b: (f32, f32)) -> Option<Vec<(f32, f32)>> {
        if self.cover.is_none() && self.hidden.is_none() {
            return None;
        }
        let own = self.cover.as_ref().map(|r| crate::route::raster(r, a, b));
        crate::route::route(a, b, |x, y| match own.as_ref().map_or(0, |o| o(x, y)) {
            2 => 1.0,
            1 => 2.0,
            _ => if self.hidden.as_ref().is_some_and(|(c, i)| c.opaque(c.top_at(x, y), *i)) { 1.2 } else { 0.0 },
        })
    }

    /// Odcinek a→b wewnątrz `cover`; początek (do MAX_TRAVEL_STITCH, jak zwykłe przejście) i pół milimetra przy końcu mogą wystawać.
    fn covered(&self, a: (f32, f32), b: (f32, f32)) -> bool {
        let l = (b.0 - a.0).hypot(b.1 - a.1);
        if l > MAX_COVERED_TRAVEL || (self.cover.is_none() && self.hidden.is_none()) {
            return false;
        }
        // Punkt jest schowany, gdy leży w obrysie szytego obiektu albo pod obiektem szytym później.
        let hid = |x: f32, y: f32| {
            self.cover.as_ref().is_some_and(|r| inside(r, x, y)) || self.hidden.as_ref().is_some_and(|(c, i)| c.hidden_after(x, y, *i))
        };
        let n = (l / 0.3).ceil() as usize;
        let out = (0..=n).map(|i| i as f32 / n as f32).filter(|t| (1.0 - t) * l >= 0.5)
            .filter(|t| !hid(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)).last();
        out.map_or(true, |t| t * l <= MAX_TRAVEL_STITCH)
    }

    pub fn finish(&mut self) {
        self.tie_in = false;
        self.lock();
    }
}

pub fn tatami(mask: &Mask, mut p: FillParams, path: &mut PathBuilder) {
    let (sin, cos) = p.angle_deg.to_radians().sin_cos();
    let (x0, y0) = (mask.ox, mask.oy);
    let (x1, y1) = (x0 + mask.w as f32 / mask.ppm, y0 + mask.h as f32 / mask.ppm);
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    let uv: Vec<(f32, f32)> =
        corners.iter().map(|&(x, y)| (x * cos + y * sin, -x * sin + y * cos)).collect();
    let umin = uv.iter().map(|c| c.0).fold(f32::MAX, f32::min);
    let umax = uv.iter().map(|c| c.0).fold(f32::MIN, f32::max);
    // Punkty kształtu; z nich rozpiętość wzdłuż rzędów (łuk ma objąć cały kształt).
    let filled = || (0..mask.w * mask.h).filter(|&i| mask.data[i])
        .map(|i| (x0 + ((i % mask.w) as f32 + 0.5) / mask.ppm, y0 + ((i / mask.w) as f32 + 0.5) / mask.ppm));
    let mut frame = Frame { sin, cos, amp: 0.0, k: 0.0, u0: 0.0 };
    if p.bend != 0.0 {
        let (a, b) = filled().map(|(x, y)| frame.uv(x, y).0).fold((f32::MAX, f32::MIN), |r, u| (r.0.min(u), r.1.max(u)));
        let k = std::f32::consts::PI * p.waves.max(1) as f32 / (b - a).max(1.0);
        // Dużo fal na małym kształcie: płytsze, żeby promień nie spadł poniżej MIN_RADIUS.
        let slope = (MAX_BEND * p.bend.clamp(-1.0, 1.0)).clamp(-1.0 / (MIN_RADIUS * k), 1.0 / (MIN_RADIUS * k));
        frame = Frame { amp: slope / k, k, u0: a, ..frame };
        p.stitch_len = p.stitch_len.min((8.0 * MAX_SAG / (slope.abs() * k)).sqrt());
    }
    // Pochylone odcinki łuku są gęstsze niż szczyt: szczyt odrobinę rzadszy, boki odrobinę gęstsze.
    let spacing = p.spacing * (1.0 + (frame.amp * frame.k).powi(2)).powf(0.125);
    let to_xy = |u: f32, v: f32| frame.xy(u, v);
    let vmin = uv.iter().map(|c| c.1).fold(f32::MAX, f32::min) - frame.amp.abs();
    let vmax = uv.iter().map(|c| c.1).fold(f32::MIN, f32::max) + frame.amp.abs();
    let step = 0.5 / mask.ppm;
    let mut rng = Rng::new((mask.w * 31 + mask.h) as u64 ^ p.angle_deg.to_bits() as u64);

    // Zakres v samego kształtu (dla gradientu gęstości).
    let (mut smin, mut smax) = (f32::MAX, f32::MIN);
    for (x, y) in filled() {
        let v = frame.uv(x, y).1;
        (smin, smax) = (smin.min(v), smax.max(v));
    }
    let spacing_end = if p.spacing_end > 0.0 { p.spacing_end } else { spacing };
    let spacing_at = |v: f32| {
        let t = if smax > smin { ((v - smin) / (smax - smin)).clamp(0.0, 1.0) } else { 0.0 };
        spacing + (spacing_end - spacing) * t
    };

    // 1. Odcinki wewnątrz maski w każdym rzędzie.
    let mut rows: Vec<(f32, Vec<Seg>)> = Vec::new();
    let mut v = vmin.max(smin - spacing) + spacing / 2.0;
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

    // Kompensacja pchania: rząd bez części, za którą (przeciwnie do kierunku szycia `up`) zaraz kończy się kształt. None = cały odpada.
    let push_clip = |v: f32, seg: Seg, up: bool| -> Option<Seg> {
        if p.push_comp <= 0.0 {
            return Some(seg);
        }
        let dv = if up { -1.0 } else { 1.0 };
        let edge = |u: f32| {
            let inside = |d: f32| {
                let (x, y) = to_xy(u, v + dv * d);
                mask.get_mm(x, y)
            };
            if inside(-p.push_comp) {
                return false;
            }
            let mut ahead = 0.0;
            while ahead < PUSH_FULL && inside(ahead + 0.5) {
                ahead += 0.5;
            }
            !inside(-p.push_comp * ahead / PUSH_FULL)
        };
        let (mut a, mut b) = (seg.a + p.pull_comp, seg.b - p.pull_comp);
        while a <= b && edge(a) {
            a += step;
        }
        while b >= a && edge(b) {
            b -= step;
        }
        let out = Seg { a: a - p.pull_comp, b: b + p.pull_comp, used: true };
        (a <= b && out.b - out.a >= MIN_RUN).then_some(out)
    };

    // 2. Łączenie w bloki wężykiem.
    let mut rings: Option<Vec<Vec<(f32, f32)>>> = None; // brzeg (liczony dopiero, gdy potrzebny)
    let mut depth: Option<Vec<f32>> = None; // odległość od brzegu
    let end_xy = |rows: &[(f32, Vec<Seg>)], r: usize, s: usize, at_b: bool| {
        let seg = rows[r].1[s];
        to_xy(if at_b { seg.b } else { seg.a }, rows[r].0)
    };
    loop {
        // Następny blok: najbliższy koniec nieużytego odcinka, do którego da się dojść po niewyszytym (bez obcięcia);
        // gdy takiego nie ma w pobliżu — po prostu najbliższy.
        let here = path.pos();
        let h = here.unwrap_or((0.0, 0.0));
        let mut cands: Vec<(usize, usize, bool, f32)> = Vec::new();
        // Blok zaczyna się na skrajnym rzędzie swojego fragmentu: start ze środka szyje kształt na dwa razy (połowa, powrót, druga połowa).
        let overlaps = |nr: usize, seg: &Seg| rows.get(nr).is_some_and(|row| row.1.iter().any(|n| !n.used && n.a < seg.a.max(seg.b) && n.b > seg.a.min(seg.b)));
        let any_edge = rows.iter().enumerate().any(|(r, row)| row.1.iter().any(|g| !g.used && !(overlaps(r.wrapping_sub(1), g) && overlaps(r + 1, g))));
        for (r, (_, segs)) in rows.iter().enumerate() {
            for (s, seg) in segs.iter().enumerate() {
                if seg.used || (any_edge && overlaps(r.wrapping_sub(1), seg) && overlaps(r + 1, seg)) {
                    continue;
                }
                for at_b in [false, true] {
                    let (x, y) = end_xy(&rows, r, s, at_b);
                    cands.push((r, s, at_b, (x - h.0).hypot(y - h.1)));
                }
            }
        }
        cands.sort_by(|a, b| a.3.total_cmp(&b.3));
        let reachable = |c: &(usize, usize, bool, f32)| {
            let t = end_xy(&rows, c.0, c.1, c.2);
            c.3 <= MAX_TRAVEL_STITCH || here.is_some_and(|h| unsewn_path(&rows, frame, h, t) || (p.hidden && in_mask(mask, h, t)))
        };
        let best = cands.iter().take(40).take_while(|c| c.3 <= MAX_COVERED_TRAVEL).find(|c| reachable(c)).or(cands.first()).copied();
        let Some((mut r, mut s, mut from_b, _)) = best else { break };
        // Kierunek wężyka: w stronę nieużytych sąsiadów, trzymany do końca bloku.
        let mut dir_up = rows.get(r.wrapping_sub(1)).is_some_and(|row| {
            let g = rows[r].1[s];
            row.1.iter().any(|n| !n.used && n.a < g.a.max(g.b) && n.b > g.a.min(g.b))
        });
        // Rzędy odcięte kompensacją pchania: blok zaczyna się od pierwszego, który zostaje.
        let mut clipped = push_clip(rows[r].0, rows[r].1[s], dir_up);
        while clipped.is_none() {
            let g = rows[r].1[s];
            rows[r].1[s].used = true;
            let nr = if dir_up { r.wrapping_sub(1) } else { r + 1 };
            let Some(i) = rows.get(nr).and_then(|row| row.1.iter().position(|n| !n.used && n.a < g.b && n.b > g.a)) else { break };
            (r, s) = (nr, i);
            clipped = push_clip(rows[r].0, rows[r].1[s], dir_up);
        }
        let Some(first) = clipped else { continue };
        let (x, y) = to_xy(if from_b { first.b } else { first.a }, rows[r].0);
        // Przejście po rzędach jeszcze niewyszytych (zakryją je) — zamiast obcięcia.
        match path.pos() {
            Some(here) if unsewn_path(&rows, frame, here, (x, y)) || (p.hidden && in_mask(mask, here, (x, y))) => {
                for &(px, py) in &resample(&[here, (x, y)], 2.0)[1..] {
                    path.stitch(px, py);
                }
            }
            // Wzdłuż brzegu, wewnątrz kształtu (jak „underpath” w Ink/Stitch): ta sama nić tuż przy krawędzi
            // prawie nie widać, a obcięcie z ryglami widać zawsze.
            Some(here) if (x - here.0).hypot(y - here.1) > MAX_TRAVEL_STITCH => {
                let depth = depth.get_or_insert_with(|| crate::regions::distance(mask));
                // Najlepiej dookoła przeszkód po niewyszytych rzędach, potem przy brzegu, na gotowych rzędach tylko kawałek.
                let hidden = crate::route::route(here, (x, y), |x, y| {
                    if !mask.get_mm(x, y) {
                        return 0.0;
                    }
                    let d = depth[((y - mask.oy) * mask.ppm) as usize * mask.w + ((x - mask.ox) * mask.ppm) as usize];
                    match p.hidden || unsewn_pt(&rows, frame, (x, y)) {
                        // Tuż przy brzegu nić mogłaby wyjrzeć (tam sięga też cofnięcie startu).
                        _ if d < p.push_comp.max(0.4) => 2.5,
                        true => 1.0,
                        false if d <= 0.9 => 2.0,
                        false => crate::route::VISIBLE,
                    }
                });
                match hidden.or_else(|| edge_route(rings.get_or_insert_with(|| crate::regions::iso_lines(mask, depth, 0.5)), here, (x, y))) {
                    Some(route) => {
                        for &(px, py) in &resample(&route, 2.0)[1..] {
                            path.stitch(px, py);
                        }
                    }
                    None => path.go(x, y),
                }
            }
            _ => path.go(x, y),
        }
        let mut turning = false;
        loop {
            rows[r].1[s].used = true;
            let Some(seg) = push_clip(rows[r].0, rows[r].1[s], dir_up) else { break };
            let (a, b) = if from_b { (seg.b, seg.a) } else { (seg.a, seg.b) };
            let start = to_xy(a, rows[r].0);
            // Zakręt wężyka: poprzedni rząd i ten dzielą jedno wkłucie — to, które sięga dalej na zewnątrz.
            let shared = turning && path.pos().is_some_and(|q| dist(q, start) < MIN_LINK);
            if shared {
                let end = path.pos().unwrap();
                let (ue, dir) = (frame.uv(end.0, end.1).0, if b > a { 1.0 } else { -1.0 });
                if (ue - a) * dir > 0.0 {
                    path.move_last(start);
                }
            } else {
                path.stitch(start.0, start.1);
            }
            run_row(path, &to_xy, rows[r].0, a, b, r, &p, &mut rng);
            turning = true;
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
                .filter(|c| c.3 <= MAX_ROW_LINK)
                .min_by(|x, y| ((x.0 < r) != dir_up).cmp(&((y.0 < r) != dir_up)).then(x.3.total_cmp(&y.3)));
            match cand {
                Some((nr, i, nb, _)) => {
                    dir_up = nr < r;
                    r = nr;
                    s = i;
                    from_b = nb;
                }
                _ => break,
            }
        }
    }
}

/// Jeden rząd od `a` (igła już tam stoi) do `b`; wkłucia na siatce przesuniętej co rząd o 1/STAGGERS długości (wzór tatami).
fn run_row(
    path: &mut PathBuilder,
    to_xy: &impl Fn(f32, f32) -> (f32, f32),
    v: f32,
    a: f32,
    b: f32,
    row: usize,
    p: &FillParams,
    rng: &mut Rng,
) {
    let (len, jitter) = (p.stitch_len, p.len_jitter);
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
    let (period, phases) = p.pattern.grid(row, v, len);
    let margin = len * 0.3;
    // Punkty siatki k*period + phase między a i b.
    let (lo, hi) = (a.min(b), a.max(b));
    let mut us: Vec<f32> = phases.iter().flat_map(|&phase| {
        (((lo - phase) / period).floor() as i32..=((hi - phase) / period).ceil() as i32).map(move |k| k as f32 * period + phase)
    }).filter(|u| u - lo >= margin && hi - u >= margin).collect();
    us.sort_by(|x, y| (x * dir).total_cmp(&(y * dir)));
    for u in us {
        let (x, y) = to_xy(u, v);
        path.stitch(x, y);
    }
    let (x, y) = to_xy(b, v);
    path.stitch(x, y);
}

/// Punkty łamanej co `step` mm (po długości).
pub fn resample(poly: &[(f32, f32)], step: f32) -> Vec<(f32, f32)> {
    let step = step.max(0.05); // krok 0 = pętla bez końca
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

/// Odcinek a→b (do MAX_COVERED_TRAVEL) w całości wewnątrz maski.
pub(crate) fn in_mask(mask: &Mask, a: (f32, f32), b: (f32, f32)) -> bool {
    let l = (b.0 - a.0).hypot(b.1 - a.1);
    let n = (l / 0.3).ceil().max(1.0) as usize;
    l <= MAX_COVERED_TRAVEL && (0..=n).map(|i| i as f32 / n as f32).filter(|t| t * l >= 0.6 && (1.0 - t) * l >= 0.6).all(|t| mask.get_mm(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
}

/// Punkt na niewyszytym jeszcze rzędzie (przykryje go).
fn unsewn_pt(rows: &[(f32, Vec<Seg>)], frame: Frame, (x, y): (f32, f32)) -> bool {
    let (u, v) = frame.uv(x, y);
    let i = rows.partition_point(|r| r.0 < v);
    [i.wrapping_sub(1), i].into_iter().filter_map(|j| rows.get(j)).filter(|r| (r.0 - v).abs() < 0.8)
        .any(|r| r.1.iter().any(|sg| !sg.used && sg.a.min(sg.b) <= u && u <= sg.a.max(sg.b)))
}

/// Droga z `a` do `b` po brzegu kształtu (pierścień, na którym oba punkty leżą najbliżej, krótszą stroną).
pub(crate) fn edge_route(rings: &[Vec<(f32, f32)>], a: (f32, f32), b: (f32, f32)) -> Option<Vec<(f32, f32)>> {
    const NEAR: f32 = 1.5;
    const MAX_LEN: f32 = 80.0;
    let nearest = |r: &[(f32, f32)], p: (f32, f32)| {
        r.iter().enumerate().map(|(i, q)| (i, (q.0 - p.0).hypot(q.1 - p.1))).min_by(|x, y| x.1.total_cmp(&y.1))
    };
    let mut best: Option<(f32, Vec<(f32, f32)>)> = None;
    for r in rings.iter().filter(|r| r.len() >= 3) {
        let (Some((ia, da)), Some((ib, db))) = (nearest(r, a), nearest(r, b)) else { continue };
        if da > NEAR || db > NEAR {
            continue;
        }
        let closed = { let (f, l) = (r[0], r[r.len() - 1]); (f.0 - l.0).hypot(f.1 - l.1) < 1.0 };
        let n = r.len();
        let walk = |fwd: bool| -> Vec<(f32, f32)> {
            let mut v = vec![a];
            let mut i = ia;
            loop {
                v.push(r[i]);
                if i == ib {
                    break;
                }
                i = if fwd { (i + 1) % n } else { (i + n - 1) % n };
            }
            v.push(b);
            v
        };
        let len = |v: &[(f32, f32)]| v.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f32>();
        let opts: Vec<Vec<(f32, f32)>> = if closed { vec![walk(true), walk(false)] } else { vec![walk(ia <= ib)] };
        for o in opts {
            let l = len(&o);
            if l <= MAX_LEN && best.as_ref().map_or(true, |b| l < b.0) {
                best = Some((l, o));
            }
        }
    }
    best.map(|b| b.1)
}

/// Odcinek a→b (do MAX_COVERED_TRAVEL) leży na rzędach tatami, które jeszcze będą wyszyte (pół milimetra przy końcach może wystawać).
fn unsewn_path(rows: &[(f32, Vec<Seg>)], frame: Frame, a: (f32, f32), b: (f32, f32)) -> bool {
    let l = (b.0 - a.0).hypot(b.1 - a.1);
    if l > MAX_COVERED_TRAVEL || rows.is_empty() {
        return false;
    }
    let n = (l / 0.3).ceil().max(1.0) as usize;
    (0..=n).map(|i| i as f32 / n as f32).filter(|t| t * l >= 0.6 && (1.0 - t) * l >= 0.6).all(|t| {
        unsewn_pt(rows, frame, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
    })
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

/// Ścieg prosty z powtórzeniami: każdy ścieg szyty tam i z powrotem (`reps` = 3: potrójny „bean”, 5: pięciokrotny).
/// Grubsza linia niż pojedynczy ścieg — na detale za wąskie na satynę.
pub fn running_rep(line: &[(f32, f32)], len: f32, reps: u8, path: &mut PathBuilder) {
    if line.len() < 2 {
        return;
    }
    let pts = resample(line, len);
    path.go(pts[0].0, pts[0].1);
    for w in pts.windows(2) {
        path.stitch(w[1].0, w[1].1);
        for _ in 0..reps.max(1).saturating_sub(1) / 2 {
            path.stitch(w[0].0, w[0].1);
            path.stitch(w[1].0, w[1].1);
        }
    }
}

/// Odstęp przejść satyny (mm, między kolejnymi przejściami w poprzek kolumny) — 0,4 mm szczyt–szczyt, jak domyślnie w Ink/Stitch.
pub const SATIN_SPACING: f32 = 0.2;
/// Skrócenie otwartych końców satyny (mm) — kompensacja pchania (push comp).
const PUSH_COMP: f32 = 0.2;
/// Ściegi satyny dłuższe niż to (mm) są dzielone na kilka — szeroka satyna nie wisi luźno.
const SATIN_MAX_STITCH: f32 = 7.0;
/// Gęsto (wewnętrzna strona łuku, zbieg szyn): co drugi ścieg skrócony, gdy nakłucia po tej stronie są bliżej niż to (mm;
/// przy gęstszej satynie ¾ jej zwykłego odstępu nakłuć).
const SHORT_DIST: f32 = 0.3;
const SHORT_INSET: f32 = 0.25;
/// Zamknięta satyna po obcięciu: podkład wchodzi tyle mm przed szwem, w którym zaczyna się i kończy krycie.
const SEAM_LEAD: f32 = 3.0;

/// Satyna wzdłuż łamanej o stałej szerokości.
pub fn satin(line: &[(f32, f32)], width: f32, pull_comp: f32, underlay: Underlay, path: &mut PathBuilder) {
    satin_var(line, &vec![width; line.len()], pull_comp, underlay, None, path);
}

/// Punkt w ułamku długości łamanej.
fn point_at(poly: &[(f32, f32)], cum: &[f32], frac: f32) -> (f32, f32) {
    let s = frac.clamp(0.0, 1.0) * cum.last().copied().unwrap_or(0.0);
    let i = cum.partition_point(|&c| c <= s).clamp(1, poly.len() - 1);
    let t = ((s - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-6)).clamp(0.0, 1.0);
    (poly[i - 1].0 + (poly[i].0 - poly[i - 1].0) * t, poly[i - 1].1 + (poly[i].1 - poly[i - 1].1) * t)
}

fn cumlen(poly: &[(f32, f32)]) -> Vec<f32> {
    let mut cum = vec![0.0f32];
    for w in poly.windows(2) {
        cum.push(cum.last().unwrap() + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
    }
    cum
}

type Pair = ((f32, f32), (f32, f32));

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn lerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Punkt przejścia a→b odsunięty od `a` o `d` mm (najwyżej o `max_frac` długości przejścia).
fn inset(a: (f32, f32), b: (f32, f32), d: f32, max_frac: f32) -> (f32, f32) {
    let l = dist(a, b);
    lerp(a, b, if l > 1e-6 { d.min(l * max_frac) / l } else { 0.0 })
}

/// Satyna między dwiema szynami. `a[i]` i `b[i]` to odpowiadające sobie odcinki szyn (między punktami
/// o tym samym numerze — działają jak szczeble i sterują kątem ściegu).
pub fn satin_rails(a: &[Vec<(f32, f32)>], b: &[Vec<(f32, f32)>], pull_comp: f32, underlay: Underlay, path: &mut PathBuilder) {
    let mut pairs: Vec<Pair> = Vec::new();
    for (sa, sb) in a.iter().zip(b) {
        if sa.len() < 2 || sb.len() < 2 {
            continue;
        }
        let (ca, cb) = (cumlen(sa), cumlen(sb));
        // gęsto (co ~0,1 mm na dłuższej szynie) — właściwe przejścia wybiera satin_pairs
        let n = ((ca.last().unwrap().max(*cb.last().unwrap()) / 0.1).ceil() as usize).max(1);
        let skip = usize::from(!pairs.is_empty()); // punkt łączenia odcinków tylko raz
        for k in skip..=n {
            let f = k as f32 / n as f32;
            pairs.push((point_at(sa, &ca, f), point_at(sb, &cb, f)));
        }
    }
    // Zamknięta kolumna (pierścień): szew tam, gdzie najkrócej od poprzedniego elementu do następnego —
    // pętla kończy się w punkcie startu, więc stały szew z czcionki wymuszał długie przeskoki.
    if pairs.len() > 3 && dist(pairs[0].0, pairs[pairs.len() - 1].0) < 0.05 && dist(pairs[0].1, pairs[pairs.len() - 1].1) < 0.05 {
        // odległość do bliższej krawędzi — wnętrze kolumny przejście i tak zakryje
        let near = |e: (f32, f32), (a, b): Pair| dist(e, a).min(dist(e, b));
        let cost = |&p: &Pair| path.pos().map_or(0.0, |e| near(e, p)) + path.next.map_or(0.0, |e| near(e, p));
        pairs.pop();
        let k = (0..pairs.len()).min_by(|&i, &j| cost(&pairs[i]).total_cmp(&cost(&pairs[j]))).unwrap();
        pairs.rotate_left(k);
        pairs.push(pairs[0]);
    }
    satin_pairs(&pairs, pull_comp, underlay, path);
}

/// Satyna o szerokości zmiennej wzdłuż linii (`widths` w punktach `line`, mm) — zwężenia, łezki.
/// Zamknięta linia (pierwszy = ostatni punkt) to pętla: kierunki liczone w kółko (bez dziury w narożniku startu),
/// szew w `start` (ułamek długości) albo automatycznie — blisko poprzedniego / następnego elementu, z dala od narożników.
pub fn satin_var(line: &[(f32, f32)], widths: &[f32], pull_comp: f32, underlay: Underlay, start: Option<f32>, path: &mut PathBuilder) {
    if line.len() < 2 || widths.len() != line.len() {
        return;
    }
    let cum = cumlen(line);
    let total = *cum.last().unwrap();
    let width_at = |s: f32| {
        let i = cum.partition_point(|&c| c <= s).clamp(1, cum.len() - 1);
        let t = ((s - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        widths[i - 1] + (widths[i] - widths[i - 1]) * t
    };
    let mut c = resample(line, 0.1);
    let closed = c.len() > 8 && dist(c[0], c[c.len() - 1]) < 0.05;
    if closed {
        c.pop();
    }
    let n = c.len();
    let cc = cumlen(&c);
    let at = |i: usize, d: isize| if closed { c[(i as isize + d).rem_euclid(n as isize) as usize] } else { c[(i as isize + d).clamp(0, n as isize - 1) as usize] };
    let mut pairs: Vec<Pair> = (0..n)
        .map(|i| {
            let (p, q) = (at(i, -1), at(i, 1));
            let l = dist(p, q).max(1e-6);
            let (nx, ny) = (-(q.1 - p.1) / l, (q.0 - p.0) / l);
            let hw = (width_at(cc[i] / cc[n - 1].max(1e-6) * total) / 2.0).max(0.05);
            ((c[i].0 + nx * hw, c[i].1 + ny * hw), (c[i].0 - nx * hw, c[i].1 - ny * hw))
        })
        .collect();
    if closed {
        let k = match start {
            Some(f) => cc.partition_point(|&s| s < f.rem_euclid(1.0) * total).min(n - 1),
            None => {
                // Koszt: droga od poprzedniego i do następnego elementu + kara za narożnik (szew w rogu go nie domyka).
                let near = |e: (f32, f32), (a, b): Pair| dist(e, a).min(dist(e, b));
                let corner = |i: usize| {
                    let (a, b, q) = (at(i, -15), c[i], at(i, 15));
                    let (u, v) = ((b.0 - a.0, b.1 - a.1), (q.0 - b.0, q.1 - b.1));
                    let l = (u.0.hypot(u.1) * v.0.hypot(v.1)).max(1e-6);
                    1.0 - (u.0 * v.0 + u.1 * v.1) / l
                };
                let cost = |i: usize| {
                    path.pos().map_or(0.0, |e| near(e, pairs[i])) + path.next.map_or(0.0, |e| near(e, pairs[i])) + 20.0 * corner(i)
                };
                (0..n).min_by(|&i, &j| cost(i).total_cmp(&cost(j))).unwrap()
            }
        };
        pairs.rotate_left(k);
        pairs.push(pairs[0]);
    } else if cc[n - 1] > 4.0 * PUSH_COMP {
        // Kompensacja pchania: materiał wypycha otwarte końce kolumny na zewnątrz — skracamy ją na obu końcach.
        let end = cc[n - 1] - PUSH_COMP;
        pairs = pairs.into_iter().zip(&cc).filter(|&(_, &s)| s >= PUSH_COMP && s <= end).map(|(p, _)| p).collect();
    }
    satin_pairs(&pairs, pull_comp, underlay, path);
}

/// Wspólna satyna z gęstych par punktów szyn (a, b) wzdłuż kolumny:
/// przejścia co `path.satin_spacing` na dłuższej szynie, podkład zależny od szerokości, zygzak z kompensacją ściągania,
/// skracanie co drugiego ściegu w gęstych miejscach i dzielenie zbyt długich ściegów.
fn satin_pairs(dense: &[Pair], pull_comp: f32, underlay: Underlay, path: &mut PathBuilder) {
    if dense.len() < 2 {
        return;
    }
    let gap = path.satin_spacing.unwrap_or(SATIN_SPACING).clamp(0.1, 1.0);
    // Przejścia: co `gap` „postępu” = max(przesunięcie na a, przesunięcie na b).
    let mut rungs: Vec<Pair> = vec![dense[0]];
    let mut acc = 0.0f32;
    for w in dense.windows(2) {
        let adv = dist(w[0].0, w[1].0).max(dist(w[0].1, w[1].1));
        let mut d = gap - acc;
        while d <= adv && adv > 0.0 {
            let t = d / adv;
            rungs.push((lerp(w[0].0, w[1].0, t), lerp(w[0].1, w[1].1, t)));
            d += gap;
        }
        acc = adv - (d - gap);
    }
    let last = *dense.last().unwrap();
    if acc > gap * 0.3 || rungs.len() < 2 {
        rungs.push(last);
    } else {
        *rungs.last_mut().unwrap() = last;
    }

    // Podkład zależny od szerokości kolumny (mediana długości przejść).
    let mut lens: Vec<f32> = rungs.iter().map(|&(a, b)| dist(a, b)).collect();
    lens.sort_by(f32::total_cmp);
    let width = lens[lens.len() / 2];
    // Każdy podkład wraca na początek kolumny, a ściegi kryjące idą do przodu i kończą się na jej końcu
    // (jak w Ink/Stitch — czcionki łączą kolejny element właśnie tam).
    let mid: Vec<(f32, f32)> = rungs.iter().map(|&(a, b)| lerp(a, b, 0.5)).collect();
    let entered = underlay != Underlay::None;
    // Auto: rodzaj zależny od szerokości (jak w Ink/Stitch).
    let level = match underlay {
        Underlay::Auto if width > 4.5 => Underlay::Heavy,
        Underlay::Auto if width > 2.0 => Underlay::Medium,
        Underlay::Auto => Underlay::Light,
        // za wąsko na krawędzie — środkiem
        Underlay::Medium | Underlay::Heavy if width <= 1.2 => Underlay::Light,
        u => u,
    };
    // Obrys (pętla) po obcięciu: rygiel startu, zawrócenie podkładu i rygiel końca wypadały w jednym punkcie — supeł
    // pod spodem (próbnik 22.12: 17 wkłuć w promieniu 0,5 mm). Podkład zaczyna się wcześniej, środkowy idzie raz w koło.
    let (n, lead) = (rungs.len() - 1, (SEAM_LEAD / gap).round() as usize);
    let seam = n > 4 * lead && dist(rungs[0].0, rungs[n].0) < 0.05 && dist(rungs[0].1, rungs[n].1) < 0.05
        && path.pos().map_or(true, |p| dist(p, mid[0]) > MAX_TRAVEL_STITCH);
    let lead_in = |v: &[(f32, f32)]| if seam { [&v[n - lead..n], v].concat() } else { v.to_vec() };
    if matches!(level, Underlay::Medium | Underlay::Heavy) {
        // krawędzie: tam wzdłuż jednej, z powrotem wzdłuż drugiej (kotwiczą brzegi)
        let ea: Vec<(f32, f32)> = rungs.iter().map(|&(a, b)| inset(a, b, 0.4, 0.25)).collect();
        let eb: Vec<(f32, f32)> = rungs.iter().rev().map(|&(a, b)| inset(b, a, 0.4, 0.25)).collect();
        running(&lead_in(&ea), 2.0, path);
        stitch_line(&eb, 2.0, path);
        if level == Underlay::Heavy {
            // zygzak podkładu tam i z powrotem (krzyżujące się warstwy)
            stitch_line(&zigzag_underlay(&rungs, gap, 0.6, 2.0, 0), 3.0, path);
            let back: Vec<Pair> = rungs.iter().rev().copied().collect();
            stitch_line(&zigzag_underlay(&back, gap, 0.6, 2.0, 1), 3.0, path);
        }
    } else if level == Underlay::Light {
        // środkiem tam i z powrotem (pętla sama wraca na początek)
        running(&lead_in(&mid), 2.5, path);
        if !seam {
            stitch_line(&mid.iter().rev().copied().collect::<Vec<_>>(), 2.5, path);
        }
    }
    let order = rungs;

    // Ściegi kryjące: zygzak b→a, a→b, … z kompensacją ściągania na obu końcach.
    let mut last_full: [Option<(f32, f32)>; 2] = [None, None];
    let mut prev_short = [false, false];
    let short_dist = SHORT_DIST.min(gap * 1.5);
    for (k, &(a, b)) in order.iter().enumerate() {
        let (from, to) = if k % 2 == 0 { (b, a) } else { (a, b) };
        let l = dist(from, to);
        let u = if l > 1e-6 { ((to.0 - from.0) / l, (to.1 - from.1) / l) } else { (0.0, 0.0) };
        let mut p = (to.0 + u.0 * pull_comp, to.1 + u.1 * pull_comp);
        let s = k % 2;
        // Gęsto po tej stronie (wnętrze łuku, zbieg szyn): co drugie nakłucie cofnięte w głąb kolumny.
        if !prev_short[s] && last_full[s].is_some_and(|q| dist(q, p) < short_dist) {
            p = lerp(p, from, SHORT_INSET);
            prev_short[s] = true;
        } else {
            last_full[s] = Some(p);
            prev_short[s] = false;
        }
        if k == 0 {
            // pierwszy ścieg zaczyna się po przeciwnej stronie; po podkładzie dojście krótkimi ściegami
            let q = (from.0 - u.0 * pull_comp, from.1 - u.1 * pull_comp);
            if entered { stitch_line(&[q], 2.0, path) } else { path.go(q.0, q.1) }
        }
        let start = path.pos().unwrap_or(from);
        let len = dist(start, p);
        if len > SATIN_MAX_STITCH {
            // Dzielenie: punkty podziału przesuwane co przejście — bez widocznej linii wzdłuż kolumny.
            let n = (len * 1.25 / SATIN_MAX_STITCH).ceil() as usize; // z zapasem na przesunięcie ±¼ odcinka
            let shift = ((k as f32 * 0.618_034).fract() - 0.5) * 0.5 / n as f32;
            for j in 1..n {
                let q = lerp(start, p, (j as f32 / n as f32 + shift).clamp(0.05, 0.95));
                path.stitch(q.0, q.1);
            }
        }
        path.stitch(p.0, p.1);
    }
}

/// Ścieg prosty po łamanej od miejsca, w którym jest igła (dojście też ściegami, bez obcinania).
fn stitch_line(line: &[(f32, f32)], len: f32, path: &mut PathBuilder) {
    let pos = match (path.pos(), line.first()) {
        (Some(p), _) => p,
        (None, Some(&(x, y))) => {
            path.go(x, y); // pierwszy obiekt: wejście z ryglem
            (x, y)
        }
        _ => return,
    };
    let mut l = vec![pos];
    l.extend_from_slice(line);
    for &(x, y) in &resample(&l, len)[1..] {
        path.stitch(x, y);
    }
}

/// Zygzak podkładu wewnątrz kolumny (odsunięty od brzegów o `ins`), szczyty co ~`step` mm wzdłuż.
fn zigzag_underlay(rungs: &[Pair], gap: f32, ins: f32, step: f32, phase: usize) -> Vec<(f32, f32)> {
    let every = ((step / 2.0 / gap).round() as usize).max(1);
    let mut out: Vec<(f32, f32)> = rungs
        .iter()
        .step_by(every)
        .enumerate()
        .map(|(i, &(a, b))| if (i + phase) % 2 == 0 { inset(a, b, ins, 0.3) } else { inset(b, a, ins, 0.3) })
        .collect();
    if let Some(&(a, b)) = rungs.last() {
        out.push(lerp(a, b, 0.5));
    }
    out
}

#[cfg(test)]
mod satin_tests {
    use super::*;

    fn stitches(f: impl FnOnce(&mut PathBuilder)) -> Vec<(f32, f32)> {
        let mut p = PathBuilder::default();
        f(&mut p);
        p.pts.iter().map(|q| (q.x, q.y)).collect()
    }

    #[test]
    fn satin_spacing_sets_the_density() {
        let run = |gap| stitches(|p| {
            p.satin_spacing = gap;
            satin(&[(0.0, 0.0), (20.0, 0.0)], 3.0, 0.0, Underlay::None, p)
        });
        let (std, dense, open) = (run(None), run(Some(0.13)), run(Some(0.3)));
        let near = |n: usize, want: f32| (n as f32 / want - 1.0).abs() < 0.08;
        assert!(near(std.len(), 98.0) && near(dense.len(), 151.0) && near(open.len(), 66.0), "{} {} {}", std.len(), dense.len(), open.len());
        // Prosta kolumna: żaden ścieg nie jest skracany, także gęstej.
        let short: Vec<_> = dense.iter().enumerate().filter(|(_, p)| p.1.abs() < 1.4).collect();
        assert!(short.iter().all(|(i, _)| *i < 6 || *i + 3 > dense.len()), "skrócone ściegi w prostej satynie ({}): {short:?}", dense.len());
    }

    #[test]
    fn tatami_entered_mid_shape_is_sewn_in_one_pass() {
        // 20 × 10 mm, rzędy poziome, igła stoi przy środku lewego boku.
        let mut m = Mask::new(200, 100, 10.0);
        m.data.fill(true);
        let pts = stitches(|p| {
            p.stitch(0.0, 5.0);
            tatami(&m, FillParams { angle_deg: 0.0, spacing: 0.5, stitch_len: 3.0, ..Default::default() }, p);
        });
        // Kolejne rzędy (y) muszą iść w jedną stronę, bez powrotu na środek.
        let mut ys: Vec<f32> = Vec::new();
        for &(_, y) in &pts[1..] {
            if ys.last().is_none_or(|&l| (l - y).abs() > 0.2) {
                ys.push(y);
            }
        }
        // Od pierwszego skrajnego rzędu dalej tylko sąsiednie rzędy (bez skoku z powrotem na środek).
        let edge = ys.iter().position(|&y| y < 0.5 || y > 9.5).expect("brak skrajnego rzędu");
        assert!(ys[edge..].windows(2).all(|w| (w[1] - w[0]).abs() < 0.6), "wężyk wraca na środek: {ys:?}");
    }

    /// Wypełnienie po obcięciu zaczyna się ryglem (nić się nie wypruje) i nie ma ściegów w miejscu.
    #[test]
    fn fill_after_trim_is_locked_and_has_no_zero_stitches() {
        let mut m = Mask::new(100, 100, 10.0);
        m.data.fill(true);
        let mut p = PathBuilder::default();
        tatami(&m, FillParams { angle_deg: 0.0, spacing: 0.4, stitch_len: 4.0, ..Default::default() }, &mut p);
        let q: Vec<(f32, f32)> = p.pts.iter().map(|q| (q.x, q.y)).collect();
        assert!(q.windows(2).all(|w| dist(w[0], w[1]) > 0.05), "ścieg w miejscu");
        assert!(q[1..5].iter().all(|&x| dist(x, q[0]) <= LOCK + 0.01), "brak rygla na początku: {:?}", &q[..6]);
    }

    /// Odstęp rzędów = między sąsiednimi rzędami; zakręty bez mikrościegów; pełny zasięg aż do brzegów.
    #[test]
    fn tatami_rows_turn_on_one_shared_penetration() {
        let mut m = Mask::new(200, 100, 10.0);
        m.data.fill(true);
        for angle in [0.0, 30.0, 45.0] {
            let pts = stitches(|p| {
                p.go(0.0, 0.0);
                tatami(&m, FillParams { angle_deg: angle, spacing: 0.2, stitch_len: 4.0, ..Default::default() }, p);
            });
            let l: Vec<f32> = pts.windows(2).map(|w| dist(w[0], w[1])).collect();
            let short = l.iter().filter(|&&d| d < 0.5).count();
            assert!(short * 50 < l.len(), "{angle}°: {short} z {} ściegów < 0,5 mm", l.len());
            assert!(l.iter().all(|&d| d < 5.5), "{angle}°: za długi ścieg");
            // 200 mm² / 0,2 mm = 1000 mm nici.
            let total: f32 = l.iter().sum();
            assert!((950.0..1080.0).contains(&total), "{angle}°: {total} mm nici");
            let (x1, y1) = pts.iter().fold((0.0f32, 0.0f32), |a, q| (a.0.max(q.0), a.1.max(q.1)));
            assert!(x1 > 19.7 && y1 > 9.7, "{angle}°: nie sięga brzegu ({x1}, {y1})");
        }
    }

    #[test]
    fn underlay_levels_add_stitches() {
        let n = |u| stitches(|p| satin(&[(0.0, 0.0), (30.0, 0.0)], 5.0, 0.0, u, p)).len();
        let (none, light, medium, heavy) = (n(Underlay::None), n(Underlay::Light), n(Underlay::Medium), n(Underlay::Heavy));
        assert!(none < light && light <= medium && medium < heavy, "{none} {light} {medium} {heavy}");
        assert_eq!(n(Underlay::Auto), heavy, "5 mm satyny: Auto = krawędzie + zygzak");
    }

    #[test]
    fn wide_satin_keeps_width_and_splits_long_stitches() {
        let s = stitches(|p| satin(&[(0.0, 0.0), (30.0, 0.0)], 12.0, 0.0, Underlay::Auto, p));
        let (y0, y1) = s.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.1), a.1.max(q.1)));
        assert!((y1 - y0 - 12.0).abs() < 0.2, "szerokość {}", y1 - y0);
        let longest = s.windows(2).map(|w| dist(w[0], w[1])).fold(0.0, f32::max);
        assert!(longest <= SATIN_MAX_STITCH + 0.01, "najdłuższy ścieg {longest}");
    }

    #[test]
    fn push_comp_pulls_in_only_the_starting_edge() {
        // Kwadrat 14 mm, rzędy poziome: brzeg startu cofnięty o 0,6 mm, koniec i boki bez zmian.
        let mut m = Mask::new(140, 140, 10.0);
        m.data.iter_mut().for_each(|b| *b = true);
        let range = |from: f32, push: f32| {
            let s = stitches(|p| {
                p.go(7.0, from);
                tatami(&m, FillParams { spacing: 0.2, stitch_len: 4.0, push_comp: push, ..Default::default() }, p);
            });
            let s = &s[s.iter().position(|q| (q.0 - 7.0).abs() > 0.5).unwrap()..];
            let f = |g: fn(&(f32, f32)) -> f32| s.iter().map(g).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
            (f(|q| q.1), f(|q| q.0))
        };
        for from in [0.0, 14.0] {
            let ((y0, y1), x) = range(from, 0.0);
            let ((p0, p1), px) = range(from, 0.6);
            let (start, end) = if from == 0.0 { (p0 - y0, y1 - p1) } else { (y1 - p1, p0 - y0) };
            assert!((0.4..=0.8).contains(&start), "start {from}: cofnięcie {start}");
            assert!(end.abs() < 0.05, "start {from}: koniec przesunięty o {end}");
            assert!((x.0 - px.0).abs() < 0.05 && (x.1 - px.1).abs() < 0.05, "boki {x:?} {px:?}");
        }
    }

    #[test]
    fn satin_density_is_two_passes_per_04mm() {
        // 20 mm × 3 mm, bez podkładu: ~100 przejść (co 0,2 mm)
        let s = stitches(|p| satin(&[(0.0, 0.0), (20.0, 0.0)], 3.0, 0.0, Underlay::None, p));
        let passes = s.windows(2).filter(|w| (w[1].1 - w[0].1).abs() > 2.5).count();
        assert!((95..=105).contains(&passes), "przejść {passes}");
    }

    #[test]
    fn tight_arc_gets_short_stitches_on_inner_side() {
        let arc = |r: f32| (0..=40).map(|i| { let t = i as f32 / 40.0 * 3.0; (r * t.cos(), r * t.sin()) }).collect::<Vec<_>>();
        let s = stitches(|p| satin_rails(&[arc(1.0)], &[arc(5.0)], 0.0, Underlay::None, p));
        // nakłucia wewnątrz (r < 2) — część skrócona: leżą dalej od środka niż 1 mm
        let inner: Vec<f32> = s.iter().map(|q| q.0.hypot(q.1)).filter(|&r| r < 2.5).collect();
        assert!(inner.iter().any(|&r| r > 1.5), "brak skróconych ściegów");
        assert!(inner.iter().any(|&r| r < 1.05), "brak pełnych ściegów");
    }
}
