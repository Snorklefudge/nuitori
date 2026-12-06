//! Obiekty haftu: obszary (maski) i linie, każdy z własną nicią i typem ściegu.
//! Zdjęcie i SVG są najpierw zamieniane na obiekty, potem obiekty na ściegi.

use crate::design::{ColorBlock, Design};
use crate::fill::{running, satin, satin_rails, satin_var, tatami, FillParams, Mask, PathBuilder};
use crate::regions::{components, contour, max_half_width, satin_region};
use crate::threads::{dist2, to_lab, Thread};

use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

/// Rozdzielczość maski obszarów z wektorów (px na mm).
const VECTOR_PPM: f32 = 10.0;
/// Odcinków krzywej na każdy odcinek między punktami kontrolnymi.
const SMOOTH_SUB: usize = 10;

/// Kształt wektorowy obiektu rysowanego ręcznie — źródło geometrii, edytowalne punkt po punkcie (jak krzywa w Blenderze).
/// Otwarty = linia (ścieg prosty / satyna po osi; `widths` = szerokość satyny w każdym punkcie, mm),
/// zamknięty = obszar (wypełnienie). `rail` = druga szyna: satyna między szynami (`pts` to pierwsza szyna).
/// `handles` = uchwyty Béziera [we_dx, we_dy, wy_dx, wy_dy] względem punktu — zawsze już rozwiązane według
/// `types` (interfejs liczy uchwyty automatyczne / wektorowe). `types` = typ uchwytu [we, wy]:
/// 0 automatyczny, 1 wektor (prosto do sąsiada), 2 wyrównany, 3 wolny — trzymany dla edytora.
/// Starsze pliki: brak uchwytów + `smooth` = automatyczne, brak uchwytów bez `smooth` = łamana.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vector {
    pub pts: Vec<[f32; 2]>,
    #[serde(default)]
    pub widths: Vec<f32>,
    pub closed: bool,
    #[serde(default)]
    pub smooth: bool,
    #[serde(default)]
    pub handles: Vec<[f32; 4]>,
    #[serde(default)]
    pub types: Vec<[u8; 2]>,
    #[serde(default)]
    pub rail: Option<Rail>,
    /// Dodatkowe zamknięte kontury obszaru (dziury, kolejne kawałki — litery, wypalony raster); wypełnienie parzyste-nieparzyste.
    #[serde(default)]
    pub subs: Vec<Rail>,
    /// Obiekt tekstowy: parametry, z których kształt da się wygenerować na nowo (zmiana treści / czcionki).
    #[serde(default)]
    pub text: Option<TextSpec>,
    /// Obrót obiektu w stopniach (przeciwnie do wskazówek zegara, jak R w Blenderze) — do panelu N; kształt jest już obrócony.
    #[serde(default)]
    pub rot: f32,
    /// Skala obiektu [x, y] w jego własnych osiach (przed obrotem); None = 1 × 1. Tylko do panelu N, jak `rot`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<[f32; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextSpec {
    pub text: String,
    pub font: String,
    /// Wysokość czcionki, mm.
    pub size: f32,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    /// Dodatkowy odstęp między literami, mm.
    #[serde(default)]
    pub spacing: f32,
    /// Obrót napisu czcionką haftu, stopnie (zgodnie z ruchem wskazówek, oś Y w dół).
    #[serde(default)]
    pub angle: f32,
    /// Czcionka haftu wielokolorowa szyta jedną nicią obiektu (zamiast kolorów z czcionki).
    #[serde(default)]
    pub mono: bool,
}

/// Druga szyna satyny (otwarta, tyle samo punktów co pierwsza — punkty o tym samym numerze tworzą szczebel).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rail {
    pub pts: Vec<[f32; 2]>,
    #[serde(default)]
    pub handles: Vec<[f32; 4]>,
    #[serde(default)]
    pub types: Vec<[u8; 2]>,
}

/// Uchwyt automatyczny punktu `i`: styczna (następny − poprzedni) / 6, symetrycznie.
fn auto_handle(pts: &[[f32; 2]], closed: bool, i: usize) -> [f32; 4] {
    let n = pts.len();
    let (a, b) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
    let (tx, ty) = ((pts[b][0] - pts[a][0]) / 6.0, (pts[b][1] - pts[a][1]) / 6.0);
    [-tx, -ty, tx, ty]
}

/// Odcinki krzywej (każdy jako gęsta łamana z oboma końcami).
fn sections(pts: &[[f32; 2]], handles: &[[f32; 4]], closed: bool, smooth: bool) -> Vec<Vec<(f32, f32)>> {
    let n = pts.len();
    if n < 2 {
        return vec![];
    }
    let h: Vec<[f32; 4]> = if handles.len() == n {
        handles.to_vec()
    } else if smooth {
        (0..n).map(|i| auto_handle(pts, closed, i)).collect()
    } else {
        vec![[0.0; 4]; n]
    };
    let segs = if closed { n } else { n - 1 };
    (0..segs)
        .map(|i| {
            let j = (i + 1) % n;
            let (p, q) = (pts[i], pts[j]);
            let b1 = [p[0] + h[i][2], p[1] + h[i][3]];
            let b2 = [q[0] + h[j][0], q[1] + h[j][1]];
            let straight = h[i][2] == 0.0 && h[i][3] == 0.0 && h[j][0] == 0.0 && h[j][1] == 0.0;
            let sub = if straight { 1 } else { SMOOTH_SUB };
            (0..=sub)
                .map(|k| {
                    let t = k as f32 / sub as f32;
                    let u = 1.0 - t;
                    let c = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                    (c(p[0], b1[0], b2[0], q[0]), c(p[1], b1[1], b2[1], q[1]))
                })
                .collect()
        })
        .collect()
}

/// Wielokąt → maska obszaru (VECTOR_PPM) i ramka.
fn polygon_mask(pts: &[(f32, f32)]) -> Option<(Mask, (f32, f32, f32, f32))> {
    if pts.len() < 3 {
        return None;
    }
    let (x0, y0) = pts.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let (x1, y1) = pts.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    let (w, h) = (((x1 - x0) * VECTOR_PPM).ceil() as u32 + 2, ((y1 - y0) * VECTOR_PPM).ceil() as u32 + 2);
    let px: Vec<[f32; 2]> = pts.iter().map(|p| [(p.0 - x0) * VECTOR_PPM + 1.0, (p.1 - y0) * VECTOR_PPM + 1.0]).collect();
    let g = crate::select::lasso(w, h, &px);
    let mut m = Mask::new(w as usize, h as usize, VECTOR_PPM);
    (m.ox, m.oy) = (x0 - 1.0 / VECTOR_PPM, y0 - 1.0 / VECTOR_PPM);
    for (d, p) in m.data.iter_mut().zip(g.pixels()) {
        *d = p[0] > 0;
    }
    let b = mask_bbox(&m)?;
    Some((m, b))
}

impl Vector {
    /// Odcinki pierwszej krzywej (osi albo pierwszej szyny).
    pub fn sections(&self) -> Vec<Vec<(f32, f32)>> {
        sections(&self.pts, &self.handles, self.closed, self.smooth)
    }

    /// Odcinki drugiej szyny.
    pub fn rail_sections(&self) -> Vec<Vec<(f32, f32)>> {
        self.rail.as_ref().map_or(vec![], |r| sections(&r.pts, &r.handles, false, self.smooth))
    }

    /// Wszystkie zamknięte kontury obszaru jako łamane (główny + dodatkowe).
    pub fn contours(&self) -> Vec<Vec<(f32, f32)>> {
        let mut out = vec![self.dense().0];
        out.extend(self.subs.iter().map(|r| sections(&r.pts, &r.handles, true, self.smooth).iter().flat_map(|s| s[..s.len() - 1].iter().copied()).collect()));
        out.retain(|c: &Vec<(f32, f32)>| c.len() >= 3);
        out
    }

    /// Przesunięcie wszystkich krzywych.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        let mv = |pts: &mut Vec<[f32; 2]>| pts.iter_mut().for_each(|p| *p = [p[0] + dx, p[1] + dy]);
        mv(&mut self.pts);
        if let Some(r) = &mut self.rail {
            mv(&mut r.pts);
        }
        self.subs.iter_mut().for_each(|r| mv(&mut r.pts));
    }

    /// Obrót wszystkich krzywych (punkty i uchwyty) wokół (cx, cy) o `deg` stopni (zgodnie ze wskazówkami, oś Y w dół).
    pub fn rotate(&mut self, cx: f32, cy: f32, deg: f32) {
        let (s, c) = deg.to_radians().sin_cos();
        self.linear(cx, cy, [c, -s, s, c]);
    }

    /// Przekształcenie liniowe wokół (cx, cy): x' = m0·x + m1·y, y' = m2·x + m3·y (punkty i uchwyty).
    pub fn linear(&mut self, cx: f32, cy: f32, m: [f32; 4]) {
        let l = |x: f32, y: f32| [m[0] * x + m[1] * y, m[2] * x + m[3] * y];
        let rp = |p: &mut [f32; 2]| {
            let q = l(p[0] - cx, p[1] - cy);
            *p = [cx + q[0], cy + q[1]];
        };
        let rh = |h: &mut [f32; 4]| {
            let (a, b) = (l(h[0], h[1]), l(h[2], h[3]));
            *h = [a[0], a[1], b[0], b[1]];
        };
        self.pts.iter_mut().for_each(rp);
        self.handles.iter_mut().for_each(rh);
        for r in self.rail.iter_mut().chain(self.subs.iter_mut()) {
            r.pts.iter_mut().for_each(rp);
            r.handles.iter_mut().for_each(rh);
        }
    }

    /// Gęsta łamana do szycia i szerokości w jej punktach (interpolowane wzdłuż każdego odcinka).
    pub fn dense(&self) -> (Vec<(f32, f32)>, Vec<f32>) {
        let n = self.pts.len();
        let w: Vec<f32> = if self.widths.len() == n { self.widths.clone() } else { vec![0.0; n] };
        let secs = self.sections();
        if secs.is_empty() {
            return (self.pts.iter().map(|p| (p[0], p[1])).collect(), w);
        }
        let (mut out, mut ow) = (Vec::new(), Vec::new());
        for (i, sec) in secs.iter().enumerate() {
            let j = (i + 1) % n;
            let m = sec.len() - 1;
            for (k, &p) in sec.iter().enumerate().take(m) {
                out.push(p);
                ow.push(w[i] + (w[j] - w[i]) * k as f32 / m as f32);
            }
        }
        if !self.closed {
            out.push(*secs.last().unwrap().last().unwrap());
            ow.push(w[n - 1]);
        }
        (out, ow)
    }
}

#[derive(Clone)]
pub enum Geom {
    Region(Mask),
    Line { pts: Vec<(f32, f32)>, width: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Wąskie części satyną (po szkielecie), szerokie tatami.
    Auto,
    Tatami,
    /// Rzędy równoległe do brzegu.
    Contour,
    /// Tatami z gęstością malejącą w kierunku kąta.
    Gradient,
    /// Losowe długości i postrzępione krawędzie.
    Fur,
    /// Rzadka kratka (lekkie tło).
    Cross,
    Satin,
    Running,
}

const KIND_NAMES: [(Kind, &str); 8] = [
    (Kind::Auto, "auto"),
    (Kind::Tatami, "tatami"),
    (Kind::Contour, "contour"),
    (Kind::Gradient, "gradient"),
    (Kind::Fur, "fur"),
    (Kind::Cross, "cross"),
    (Kind::Satin, "satin"),
    (Kind::Running, "running"),
];

impl Kind {
    /// Nazwa używana w interfejsie i w pliku projektu.
    pub fn name(self) -> &'static str {
        KIND_NAMES.iter().find(|(k, _)| *k == self).map_or("tatami", |(_, n)| n)
    }

    pub fn from_name(s: &str) -> Option<Kind> {
        KIND_NAMES.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
    }

    /// Rodzaje ściegu dostępne dla danej geometrii.
    pub fn options(geom: &Geom) -> &'static [Kind] {
        match geom {
            Geom::Region(_) => &[Kind::Auto, Kind::Tatami, Kind::Contour, Kind::Gradient, Kind::Fur, Kind::Cross],
            Geom::Line { .. } => &[Kind::Running, Kind::Satin],
        }
    }
}

#[derive(Clone)]
pub struct Object {
    pub name: String,
    pub thread: Thread,
    pub visible: bool,
    pub kind: Kind,
    pub angle: f32,
    pub geom: Geom,
    /// (x0, y0, x1, y1) mm.
    pub bbox: (f32, f32, f32, f32),
    /// Liczba ściegów po ostatnim przeliczeniu.
    pub stitches: usize,
    /// Nić dobrana automatycznie przy tworzeniu (tożsamość obiektu przy ponownym przeliczeniu).
    pub auto_thread: Thread,
    /// Id warstwy (0 = Oryginał — obiekty tworzone automatycznie z obrazu).
    pub layer: u32,
    /// Warstwa ukryta (ustawiane przy przeliczeniu z listy warstw).
    pub layer_hidden: bool,
    /// Kształt wektorowy (obiekty rysowane ręcznie); geometria jest z niego budowana.
    pub vector: Option<Vector>,
    /// Napis czcionką haftu (Ink/Stitch): gotowe satyny liter, generowane z `vector.text` przy każdym `rebuild`.
    /// `vector.pts` to wtedy tylko ramka napisu (położenie); ściegi szyją części.
    pub parts: Vec<Object>,
    /// Obrys do widoku „Kolory” (liczony raz; kasowany przy zmianie geometrii).
    pub outline: OnceLock<Arc<Vec<Vec<[f32; 2]>>>>,
    /// Ściegi z ostatniego przeliczenia i warunki, w jakich powstały (pozycja wejścia, rodzaj, kąt, parametry).
    /// Przy niezmienionych warunkach są wklejane bez liczenia — edycja jednego obiektu nie przelicza całego wzoru.
    pub stitch_cache: Option<Arc<(StitchKey, Vec<crate::design::Pt>)>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StitchKey {
    entry: Option<(u32, u32)>,
    kind: Kind,
    angle: u32,
    width: u32,
    params: [u32; 3],
    underlay: bool,
    next: Option<(u32, u32)>,
}

impl Object {
    /// Przybliżony punkt, w którym zaczyna się szycie (początek linii / kolumny satyny); dla obszarów nieznany.
    fn start_hint(&self) -> Option<(f32, f32)> {
        if let Some(p) = self.parts.first() {
            return p.start_hint();
        }
        match (&self.vector, &self.geom) {
            (Some(v), _) if v.rail.is_some() => {
                let (a, b) = (v.pts.first()?, v.rail.as_ref()?.pts.first()?);
                Some(((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0))
            }
            (_, Geom::Line { pts, .. }) => pts.first().copied(),
            _ => None,
        }
    }

    /// Obrys obiektu w mm (kontury obszaru albo pas linii).
    pub fn outline(&self) -> Arc<Vec<Vec<[f32; 2]>>> {
        self.outline
            .get_or_init(|| {
                let ring = |c: &[(f32, f32)]| c.iter().map(|p| [p.0, p.1]).collect::<Vec<_>>();
                let rings: Vec<Vec<[f32; 2]>> = match (&self.geom, &self.vector) {
                    (Geom::Line { .. }, _) => match self.line_profile() {
                        Some((pts, ws)) if pts.len() >= 2 => {
                            let ws: Vec<f32> = if self.kind == Kind::Satin { ws } else { vec![0.4; pts.len()] };
                            vec![stroke_ring(&pts, &ws)]
                        }
                        _ => vec![],
                    },
                    (Geom::Region(_), Some(v)) if v.rail.is_some() => {
                        let a: Vec<(f32, f32)> = v.sections().concat();
                        let b: Vec<(f32, f32)> = v.rail_sections().concat();
                        vec![ring(&a.into_iter().chain(b.into_iter().rev()).collect::<Vec<_>>())]
                    }
                    (Geom::Region(_), Some(v)) if v.closed && v.text.as_ref().map_or(true, |t| !t.font.starts_with(crate::inkstitch::PREFIX)) => {
                        v.contours().iter().map(|c| ring(c)).collect()
                    }
                    (Geom::Region(m), _) => crate::shapes::trace_mask(m).map(|v| v.contours().iter().map(|c| ring(c)).collect()).unwrap_or_default(),
                };
                // 0,01 mm i uproszczenie (0,02 mm) wystarczą do podglądu, a JSON wysyłany po każdej zmianie jest dużo krótszy.
                let r2 = |v: f32| (v * 100.0).round() / 100.0;
                Arc::new(rings.into_iter().map(|c| simplify(&c, 0.02).into_iter().map(|p| [r2(p[0]), r2(p[1])]).collect()).collect())
            })
            .clone()
    }

    /// Napis czcionką haftu (zawsze edytowalny: treść / czcionka / wysokość generują litery na nowo).
    pub fn lettering(&self) -> bool {
        self.vector.as_ref().and_then(|v| v.text.as_ref()).is_some_and(|t| t.font.starts_with(crate::inkstitch::PREFIX))
    }

    /// Nowy napis czcionką haftu, środek w (cx, cy) mm.
    pub fn new_lettering(name: String, thread: Thread, spec: TextSpec, cx: f32, cy: f32) -> Result<Self, String> {
        let mut o = Self::line(name, thread, vec![(0.0, 0.0), (1.0, 0.0)], 0.4).unwrap();
        o.kind = Kind::Satin;
        o.vector = Some(lettering_frame(spec, cx, cy, 1.0, 1.0));
        o.rebuild_lettering()?;
        Ok(o)
    }

    /// Litery od nowa w środku ramki; ramka dopasowana do napisu.
    fn rebuild_lettering(&mut self) -> Result<(), String> {
        let v = self.vector.as_ref().unwrap();
        let spec = v.text.clone().unwrap();
        let (cx, cy) = crate::shapes::center(v).unwrap_or((0.0, 0.0));
        let mut parts = crate::inkstitch::text_objects(&spec.font, &spec.text, spec.size, spec.spacing, cx, cy, &self.thread, spec.mono)?;
        // Kolory czcionki: nić obiektu (lista, kolor w Outlinerze) = najczęstsza nić części.
        if parts.iter().any(|p| p.thread != self.thread) {
            let mut best: Option<(&Thread, usize)> = None;
            for p in &parts {
                let n = parts.iter().filter(|q| q.thread == p.thread).count();
                if best.is_none_or(|b| n > b.1) {
                    best = Some((&p.thread, n));
                }
            }
            self.thread = best.unwrap().0.clone();
        }
        let b = parts.iter().map(|p| p.bbox).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))).ok_or("no glyphs for this text / font")?;
        // Środek obrysu dokładnie w (cx, cy) — każde przebudowanie (tekst, kolory, wysokość) zostawia napis w miejscu.
        let (dx, dy) = (cx - (b.0 + b.2) / 2.0, cy - (b.1 + b.3) / 2.0);
        parts.iter_mut().for_each(|p| p.translate(dx, dy));
        // Skala obiektu (jak w Blenderze: osobno od wysokości liter), potem obrót napisu.
        let [sx, sy] = v.scale.unwrap_or([1.0, 1.0]);
        let (w, h, mx, my) = ((b.2 - b.0) * sx.abs(), (b.3 - b.1) * sy.abs(), cx, cy);
        if spec.angle != 0.0 || sx != 1.0 || sy != 1.0 {
            let (sn, cs) = spec.angle.to_radians().sin_cos();
            let m = [cs * sx, -sn * sy, sn * sx, cs * sy]; // R · S
            let wk = (sx * sy).abs().sqrt(); // szerokość satyny z jednej linii
            for p in &mut parts {
                if let Some(pv) = &mut p.vector {
                    pv.linear(mx, my, m);
                    pv.widths.iter_mut().for_each(|w| *w *= wk);
                }
                p.rebuild();
            }
        }
        let scale = v.scale;
        let mut frame = lettering_frame(spec, mx, my, w, h);
        frame.scale = scale;
        let corners: Vec<(f32, f32)> = frame.pts.iter().map(|p| (p[0], p[1])).collect();
        self.vector = Some(frame);
        let (m, bb) = polygon_mask(&corners).ok_or("text too small")?;
        self.geom = Geom::Region(m);
        self.bbox = bb;
        self.kind = Kind::Satin;
        self.parts = parts;
        Ok(())
    }
    /// Widoczny i na widocznej warstwie.
    pub fn shown(&self) -> bool {
        self.visible && !self.layer_hidden
    }

    pub fn region(name: String, thread: Thread, angle: f32, mask: Mask) -> Option<Self> {
        let bbox = mask_bbox(&mask)?;
        let auto_thread = thread.clone();
        Some(Self { name, thread, visible: true, kind: Kind::Auto, angle, geom: Geom::Region(mask), bbox, stitches: 0, auto_thread, layer: 0, layer_hidden: false, vector: None, parts: Vec::new(), outline: OnceLock::new(), stitch_cache: None })
    }

    pub fn line(name: String, thread: Thread, pts: Vec<(f32, f32)>, width: f32) -> Option<Self> {
        if pts.len() < 2 {
            return None;
        }
        let r = width / 2.0;
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &pts {
            b = (b.0.min(x - r), b.1.min(y - r), b.2.max(x + r), b.3.max(y + r));
        }
        let kind = if width < 1.2 { Kind::Running } else { Kind::Satin };
        let auto_thread = thread.clone();
        Some(Self { name, thread, visible: true, kind, angle: 0.0, geom: Geom::Line { pts, width }, bbox: b, stitches: 0, auto_thread, layer: 0, layer_hidden: false, vector: None, parts: Vec::new(), outline: OnceLock::new(), stitch_cache: None })
    }

    /// Obiekt z kształtu wektorowego. Rodzaj ściegu: zamknięty → tatami, linia z szerokością → satyna.
    pub fn from_vector(name: String, thread: Thread, v: Vector) -> Option<Self> {
        let mut o = Self::line(name, thread, vec![(0.0, 0.0), (1.0, 0.0)], 0.4)?;
        o.kind = if v.rail.is_some() || v.widths.iter().any(|&w| w > 0.0) {
            Kind::Satin
        } else if v.closed {
            Kind::Tatami
        } else {
            Kind::Running
        };
        o.angle = 45.0;
        o.vector = Some(v);
        o.rebuild().then_some(o)
    }

    /// Rodzaje ściegu dostępne dla obiektu (satyna szynowa ma też wypełnienia obszaru).
    pub fn kinds(&self) -> &'static [Kind] {
        if self.lettering() {
            &[Kind::Satin]
        } else if self.vector.as_ref().is_some_and(|v| v.rail.is_some()) {
            &[Kind::Satin, Kind::Tatami, Kind::Contour, Kind::Gradient, Kind::Fur, Kind::Cross]
        } else {
            Kind::options(&self.geom)
        }
    }

    /// Geometria i ramka z kształtu wektorowego. false = kształt za mały / pusty.
    pub fn rebuild(&mut self) -> bool {
        self.outline = OnceLock::new();
        self.stitch_cache = None;
        let Some(v) = &self.vector else { return true };
        if self.lettering() {
            return self.rebuild_lettering().is_ok();
        }
        self.parts.clear();
        if v.rail.is_some() || v.closed {
            // Obszar: zamknięty kształt albo obrys między szynami (szyna A tam, szyna B z powrotem).
            let mb = if let Some(r) = &v.rail {
                if r.pts.len() != v.pts.len() {
                    return false;
                }
                let a: Vec<(f32, f32)> = v.sections().concat();
                let b: Vec<(f32, f32)> = v.rail_sections().concat();
                polygon_mask(&a.into_iter().chain(b.into_iter().rev()).collect::<Vec<_>>())
            } else if v.subs.is_empty() {
                polygon_mask(&v.dense().0)
            } else {
                crate::vector::rasterize(&v.contours(), true).and_then(|m| Some((mask_bbox(&m)?, m))).map(|(b, m)| (m, b))
            };
            let Some((m, b)) = mb else { return false };
            self.geom = Geom::Region(m);
            self.bbox = b;
            if !self.kinds().contains(&self.kind) {
                self.kind = if self.vector.as_ref().unwrap().rail.is_some() { Kind::Satin } else { Kind::Tatami };
            }
        } else {
            let (pts, widths) = v.dense();
            if pts.len() < 2 {
                return false;
            }
            let width = widths.iter().cloned().fold(0.4f32, f32::max);
            let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for (&(x, y), &w) in pts.iter().zip(&widths) {
                let r = w.max(0.4) / 2.0;
                b = (b.0.min(x - r), b.1.min(y - r), b.2.max(x + r), b.3.max(y + r));
            }
            self.geom = Geom::Line { pts, width };
            self.bbox = b;
            if !self.kinds().contains(&self.kind) {
                self.kind = Kind::Running;
            }
        }
        true
    }

    /// Linia z szerokością w każdym punkcie (satyna) — z wektora albo stała.
    fn line_profile(&self) -> Option<(Vec<(f32, f32)>, Vec<f32>)> {
        match (&self.vector, &self.geom) {
            (Some(v), _) if !v.closed => Some(v.dense()),
            (_, Geom::Line { pts, width }) => Some((pts.clone(), vec![*width; pts.len()])),
            _ => None,
        }
    }

    /// Przesunięcie o (dx, dy) mm.
    pub fn translate(&mut self, dx: f32, dy: f32) {
        if let Some(v) = &mut self.vector {
            v.translate(dx, dy);
        }
        self.parts.iter_mut().for_each(|p| p.translate(dx, dy));
        self.stitch_cache = None;
        if let Some(r) = self.outline.get() {
            let moved: Vec<Vec<[f32; 2]>> = r.iter().map(|c| c.iter().map(|p| [p[0] + dx, p[1] + dy]).collect()).collect();
            self.outline = OnceLock::from(Arc::new(moved));
        }
        match &mut self.geom {
            Geom::Region(m) => {
                m.ox += dx;
                m.oy += dy;
            }
            Geom::Line { pts, .. } => pts.iter_mut().for_each(|p| *p = (p.0 + dx, p.1 + dy)),
        }
        let b = &mut self.bbox;
        *b = (b.0 + dx, b.1 + dy, b.2 + dx, b.3 + dy);
    }

    /// Czy punkt (mm) trafia w obiekt.
    pub fn hit(&self, x: f32, y: f32) -> bool {
        // Napis: klik między kreskami liter też go trafia (jak w edytorach grafiki).
        if self.vector.as_ref().is_some_and(|v| v.text.is_some()) {
            let b = self.bbox;
            return x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3;
        }
        match &self.geom {
            Geom::Region(m) => m.get_mm(x, y),
            Geom::Line { pts, width } => pts.windows(2).any(|w| seg_dist(w[0], w[1], (x, y)) < width / 2.0 + 0.8),
        }
    }
}

fn seg_dist(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1)
}

fn mask_bbox(m: &Mask) -> Option<(f32, f32, f32, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..m.h {
        for x in 0..m.w {
            if m.data[y * m.w + x] {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x0 <= x1).then(|| {
        let s = 1.0 / m.ppm;
        (m.ox + x0 as f32 * s, m.oy + y0 as f32 * s, m.ox + (x1 + 1) as f32 * s, m.oy + (y1 + 1) as f32 * s)
    })
}

/// Globalne parametry ściegów (preset materiału).
#[derive(Clone, Copy)]
pub struct StitchParams {
    pub spacing: f32,
    pub stitch_len: f32,
    pub pull_comp: f32,
    pub underlay: bool,
}

/// Obiekty → ściegi. Kolejne obiekty tej samej nici trafiają do jednego bloku koloru.
pub fn stitch(objects: &mut [Object], p: StitchParams) -> Design {
    let mut design = Design::default();
    let mut path = PathBuilder::default();
    let mut current: Option<Thread> = None;
    // Początki kolejnych elementów (części napisów osobno) — każdy element zna, dokąd idzie dalej.
    let hints: Vec<Option<(f32, f32)>> = objects.iter().filter(|o| o.shown())
        .flat_map(|o| if o.parts.is_empty() { vec![o.start_hint()] } else { o.parts.iter().map(Object::start_hint).collect() })
        .collect();
    let mut unit = 0;
    let mut next = || { unit += 1; hints.get(unit).copied().flatten() };
    for obj in objects.iter_mut() {
        obj.stitches = 0;
        if !obj.shown() {
            continue;
        }
        // Obiekt złożony (napis czcionką haftu): każda część osobno — własna nić i własna pamięć ściegów.
        let n = if obj.parts.is_empty() {
            let th = obj.thread.clone();
            path.next = next();
            stitch_unit(obj, &th, p, &mut path, &mut design, &mut current)
        } else {
            obj.parts.iter_mut().map(|part| {
                let th = part.thread.clone();
                path.next = next();
                stitch_unit(part, &th, p, &mut path, &mut design, &mut current)
            }).sum()
        };
        obj.stitches = n;
    }
    flush(&mut design, &mut path, current);
    design
}

/// Jeden obiekt (albo część napisu) nicią `thread`; zwraca liczbę ściegów.
fn stitch_unit(obj: &mut Object, thread: &Thread, p: StitchParams, path: &mut PathBuilder, design: &mut Design, current: &mut Option<Thread>) -> usize {
    if current.as_ref() != Some(thread) {
        flush(design, path, current.take());
        *current = Some(thread.clone());
    }
    let before = path.pts.len();
    let key = StitchKey {
        entry: path.pos().map(|(x, y)| (x.to_bits(), y.to_bits())),
        kind: obj.kind,
        angle: obj.angle.to_bits(),
        width: match obj.geom { Geom::Line { width, .. } => width.to_bits(), _ => 0 },
        params: [p.spacing.to_bits(), p.stitch_len.to_bits(), p.pull_comp.to_bits()],
        underlay: p.underlay,
        next: path.next.map(|(x, y)| (x.to_bits(), y.to_bits())),
    };
    match &obj.stitch_cache {
        Some(c) if c.0 == key => {
            path.pts.extend_from_slice(&c.1);
            path.set_pos(c.1.last().map(|q| (q.x, q.y)).or(path.pos()));
        }
        _ => {
            stitch_covered(obj, p, path);
            obj.stitch_cache = Some(Arc::new((key, path.pts[before..].to_vec())));
        }
    }
    path.pts[before..].iter().filter(|p| p.kind == crate::design::Move::Stitch).count()
}

/// Jak stitch_one; przejścia wewnątrz obrysu obiektu (który je zakryje) idą ściegami zamiast obcięcia.
fn stitch_covered(obj: &Object, p: StitchParams, path: &mut PathBuilder) {
    let fills = !matches!(obj.kind, Kind::Running | Kind::Cross) && (obj.kind == Kind::Satin || matches!(obj.geom, Geom::Region(_)));
    path.cover = fills.then(|| obj.outline());
    stitch_one(obj, p, path);
    path.cover = None;
}

fn stitch_one(obj: &Object, p: StitchParams, path: &mut PathBuilder) {
    if let Some(v) = obj.vector.as_ref().filter(|v| v.rail.is_some() && obj.kind == Kind::Satin) {
        return satin_rails(&v.sections(), &v.rail_sections(), p.pull_comp, p.underlay, path);
    }
    match (&obj.geom, obj.kind) {
        (Geom::Region(mask), kind) => region(mask, kind, obj.angle, p, path),
        (Geom::Line { pts, width }, Kind::Satin) => match obj.line_profile() {
            Some((lp, w)) if obj.vector.is_some() => satin_var(&lp, &w, p.pull_comp, p.underlay, path),
            _ => satin(pts, *width, p.pull_comp, p.underlay, path),
        },
        (Geom::Line { pts, .. }, _) => running(pts, 2.5, path),
    }
}

/// Ramka napisu (zamknięty prostokąt w×h wokół środka) z parametrami tekstu.
/// Ramka obrócona o `spec.angle`; punkty: lewy-górny, prawy-górny, prawy-dolny, lewy-dolny (przed obrotem).
fn lettering_frame(spec: TextSpec, cx: f32, cy: f32, w: f32, h: f32) -> Vector {
    let (x0, y0, x1, y1) = (cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
    let angle = spec.angle;
    let mut v = Vector { pts: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], widths: vec![], closed: true, smooth: false, handles: vec![[0.0; 4]; 4],
        types: vec![[1, 1]; 4], rail: None, subs: vec![], text: Some(spec), ..Default::default() };
    v.rotate(cx, cy, angle);
    v
}

/// Ramka napisu → (szerokość, wysokość, kąt w stopniach).
pub fn frame_metrics(v: &Vector) -> Option<(f32, f32, f32)> {
    let [p0, p1, _, p3] = v.pts.get(..4)?.try_into().ok()?;
    let (w, h) = ((p1[0] - p0[0]).hypot(p1[1] - p0[1]), (p3[0] - p0[0]).hypot(p3[1] - p0[1]));
    Some((w, h, (p1[1] - p0[1]).atan2(p1[0] - p0[0]).to_degrees()))
}

/// Satyna dla kształtów węższych niż to (mm).
const AUTO_SATIN_MAX_W: f32 = 7.0;

fn region(mask: &Mask, kind: Kind, angle: f32, p: StitchParams, path: &mut PathBuilder) {
    let base = FillParams { angle_deg: angle, spacing: p.spacing, stitch_len: p.stitch_len, pull_comp: p.pull_comp, ..Default::default() };
    let underlay = |m: &Mask, path: &mut PathBuilder| {
        if p.underlay {
            let up = FillParams { angle_deg: angle + 90.0, spacing: 2.0, stitch_len: 3.0, hidden: true, ..Default::default() };
            tatami(&m.eroded(0.5), up, path);
        }
    };
    match kind {
        Kind::Auto => {
            for comp in components(mask) {
                // Satyna tylko dla wąskich i wydłużonych kształtów (litery, linie), nie dla plam.
                let w = max_half_width(&comp) * 2.0;
                let area = comp.data.iter().filter(|&&b| b).count() as f32 / (comp.ppm * comp.ppm);
                if w <= AUTO_SATIN_MAX_W && area >= 3.0 * w * w {
                    satin_region(&comp, p.pull_comp, p.underlay, path);
                } else {
                    underlay(&comp, path);
                    tatami(&comp, base, path);
                }
            }
        }
        _ => {
            // Rozdzielone kawałki (litery, plamy) osobno, od lewej — bez przeskoków między nimi w każdym rzędzie.
            let mut comps = components(mask);
            comps.sort_by(|a, b| {
                let (ka, kb) = (mask_bbox(a).map_or(0.0, |b| b.0), mask_bbox(b).map_or(0.0, |b| b.0));
                ka.total_cmp(&kb)
            });
            for comp in &comps {
                match kind {
                    Kind::Contour => {
                        underlay(comp, path);
                        contour(comp, p.spacing, p.stitch_len, path);
                    }
                    Kind::Gradient => tatami(comp, FillParams { spacing_end: p.spacing * 4.0, ..base }, path),
                    Kind::Fur => tatami(
                        comp,
                        FillParams { spacing: p.spacing * 1.15, stitch_len: p.stitch_len * 1.3, ragged: 1.2, len_jitter: 0.8, ..base },
                        path,
                    ),
                    Kind::Cross => {
                        for a in [angle, angle + 90.0] {
                            tatami(comp, FillParams { angle_deg: a, spacing: 2.0, stitch_len: 3.0, ..base }, path);
                        }
                    }
                    _ => {
                        underlay(comp, path);
                        tatami(comp, base, path);
                    }
                }
            }
        }
    }
}

fn flush(design: &mut Design, path: &mut PathBuilder, thread: Option<Thread>) {
    if let (Some(thread), false) = (thread, path.pts.is_empty()) {
        path.finish();
        design.blocks.push(ColorBlock { thread, points: std::mem::take(&mut path.pts) });
    }
    *path = PathBuilder::default();
}

/// Wycina z obszarów części zakryte przez obszary leżące wyżej, zostawiając `overlap` mm zakładki.
pub fn remove_hidden(objects: &mut [Object], overlap: f32) {
    let covers: Vec<Option<Mask>> = objects
        .iter()
        .map(|o| match &o.geom {
            Geom::Region(m) => Some(m.eroded(overlap)),
            _ => None,
        })
        .collect();
    for i in 0..objects.len() {
        let Geom::Region(m) = &mut objects[i].geom else { continue };
        let bi = objects[i].bbox;
        let mut changed = false;
        for (j, cover) in covers.iter().enumerate().skip(i + 1) {
            let (Some(c), Some(bj)) = (cover, Some(objects[j].bbox)) else { continue };
            if bj.0 > bi.2 || bj.2 < bi.0 || bj.1 > bi.3 || bj.3 < bi.1 {
                continue;
            }
            for y in 0..m.h {
                for x in 0..m.w {
                    let k = y * m.w + x;
                    if m.data[k] && c.get_mm(m.ox + (x as f32 + 0.5) / m.ppm, m.oy + (y as f32 + 0.5) / m.ppm) {
                        m.data[k] = false;
                        changed = true;
                    }
                }
            }
        }
        if changed {
            if let Some(b) = mask_bbox(m) {
                objects[i].bbox = b;
            }
        }
    }
}

/// Granice wszystkich widocznych obiektów.
pub fn bounds(objects: &[Object]) -> Option<(f32, f32, f32, f32)> {
    objects.iter().filter(|o| o.shown()).map(|o| o.bbox).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

/// Kształt widoku „Kolory”: zamknięte kontury (mm) w kolorze nici. `nonzero` = satyny (obrys pasa), inaczej parzyste-nieparzyste (dziury).
#[derive(Clone, Debug, Serialize)]
pub struct FlatShape {
    /// Indeks obiektu (podgląd przy przesuwaniu / obracaniu).
    pub obj: usize,
    pub rgb: [u8; 3],
    pub rings: Arc<Vec<Vec<[f32; 2]>>>,
    pub nonzero: bool,
}

/// Wektorowy podgląd kolorów obiektów (ostry przy każdym powiększeniu); napis czcionką haftu = kształty liter.
pub fn flat_shapes(objects: &[Object]) -> Vec<FlatShape> {
    let mut out = Vec::new();
    for (obj, o) in objects.iter().enumerate().filter(|(_, o)| o.shown()) {
        let list: Vec<&Object> = if o.parts.is_empty() { vec![o] } else { o.parts.iter().collect() };
        for s in list {
            let rings = s.outline();
            if !rings.is_empty() {
                out.push(FlatShape { obj, rgb: s.thread.rgb, rings, nonzero: matches!(s.geom, Geom::Line { .. }) });
            }
        }
    }
    out
}

/// Douglas–Peucker: łamana uproszczona do odchyłki `tol` mm (końce zostają).
fn simplify(pts: &[[f32; 2]], tol: f32) -> Vec<[f32; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    let (first, last) = (0, pts.len() - 1);
    keep[first] = true;
    keep[last] = true;
    let mut stack = vec![(first, last)];
    while let Some((a, b)) = stack.pop() {
        let (p, q) = (pts[a], pts[b]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let l = dx.hypot(dy);
        let mut best = (0.0f32, 0usize);
        for i in a + 1..b {
            let r = pts[i];
            let d = if l > 1e-9 { ((r[0] - p[0]) * dy - (r[1] - p[1]) * dx).abs() / l } else { (r[0] - p[0]).hypot(r[1] - p[1]) };
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.0 > tol {
            keep[best.1] = true;
            stack.push((a, best.1));
            stack.push((best.1, b));
        }
    }
    pts.iter().zip(keep).filter_map(|(p, k)| k.then_some(*p)).collect()
}

/// Pas wokół linii o szerokości w każdym punkcie → zamknięty kontur.
fn stroke_ring(pts: &[(f32, f32)], ws: &[f32]) -> Vec<[f32; 2]> {
    let n = pts.len();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (pts[i.saturating_sub(1)], pts[(i + 1).min(n - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-6);
        let r = ws[i].max(0.3) / 2.0;
        let (nx, ny) = (-dy / l * r, dx / l * r);
        left.push([pts[i].0 + nx, pts[i].1 + ny]);
        right.push([pts[i].0 - nx, pts[i].1 - ny]);
    }
    right.reverse();
    left.extend(right);
    left
}

/// Indeks najbliższej nici (Lab).
pub fn nearest_thread(rgb: [u8; 3], threads: &[Thread]) -> usize {
    let lab = to_lab(rgb);
    (0..threads.len()).min_by(|&a, &b| dist2(lab, to_lab(threads[a].rgb)).total_cmp(&dist2(lab, to_lab(threads[b].rgb)))).unwrap_or(0)
}

/// Po ponownej segmentacji przenosi ręczne zmiany na obiekty o tym samym pierwotnym kolorze
/// (k-ty obiekt danego koloru ↔ k-ty obiekt tego koloru), a nie po pozycji na liście —
/// kolejność obszarów zmienia się razem z rozmiarem.
pub fn carry_edits(new: &mut [Object], old: &[Object]) {
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for n in new.iter_mut() {
        let code = &n.auto_thread.code;
        let k = seen.entry(code.clone()).or_default();
        let Some(o) = old.iter().filter(|o| &o.auto_thread.code == code).nth(*k) else { continue };
        *k += 1;
        // Nić tylko jeśli była zmieniona ręcznie.
        if o.thread != o.auto_thread {
            n.thread = o.thread.clone();
        }
        n.visible = o.visible;
        n.angle = o.angle;
        if n.kinds().contains(&o.kind) {
            n.kind = o.kind;
        }
    }
}
#[cfg(test)]
mod vector_tests {
    use super::Vector;

    #[test]
    fn old_files_without_rot_scale_load_and_linear_matches_rotate() {
        let v: Vector = serde_json::from_str(r#"{"pts":[[0,0],[10,0],[10,5]],"closed":true}"#).expect("stary format");
        assert_eq!((v.rot, v.scale), (0.0, None));
        let (mut a, mut b) = (v.clone(), v);
        a.rotate(5.0, 2.0, 30.0);
        let (s, c) = 30f32.to_radians().sin_cos();
        b.linear(5.0, 2.0, [c, -s, s, c]);
        assert_eq!(a.pts, b.pts);
        b.linear(5.0, 2.0, [2.0, 0.0, 0.0, 1.0]);
        assert!((b.pts[0][0] - (5.0 + 2.0 * (a.pts[0][0] - 5.0))).abs() < 1e-4);
    }

    #[test]
    fn bezier_passes_through_points_and_sharp_handles_keep_polyline() {
        let mut v = Vector { pts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], widths: vec![1.0, 3.0, 1.0], closed: false, smooth: true, handles: vec![], types: vec![], rail: None, subs: vec![], text: None, ..Default::default() };
        let (pts, w) = v.dense();
        assert_eq!(pts.first(), Some(&(0.0, 0.0)));
        assert_eq!(pts.last(), Some(&(10.0, 10.0)));
        assert!(pts.iter().any(|p| (p.0 - 10.0).abs() < 1e-4 && p.1.abs() < 1e-4), "krzywa przechodzi przez punkt środkowy");
        assert!(w.iter().all(|&x| (1.0..=3.0).contains(&x)));
        // Zerowe uchwyty = łamana (ostre narożniki).
        v.handles = vec![[0.0; 4]; 3];
        let (pts, _) = v.dense();
        assert!(pts.iter().all(|p| p.1.abs() < 1e-4 || (p.0 - 10.0).abs() < 1e-4));
    }

    #[test]
    fn rail_satin_builds_region_and_stitches_between_rails() {
        use super::{stitch, Object, Rail, StitchParams};
        let v = Vector {
            pts: vec![[0.0, 0.0], [20.0, 0.0]],
            widths: vec![],
            closed: false,
            smooth: true,
            handles: vec![[0.0; 4]; 2],
            types: vec![],
            rail: Some(Rail { pts: vec![[0.0, 4.0], [20.0, 2.0]], handles: vec![[0.0; 4]; 2], types: vec![] }),
            subs: vec![],
            text: None,
            ..Default::default()
        };
        let th = crate::threads::polyneon().remove(0);
        let mut objs = vec![Object::from_vector("s".into(), th, v).expect("obiekt")];
        assert_eq!(objs[0].kind, super::Kind::Satin);
        let d = stitch(&mut objs, StitchParams { spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, underlay: true });
        assert!(objs[0].stitches > 40, "ściegi: {}", objs[0].stitches);
        // Wszystkie ściegi satyny mieszczą się między szynami (z kompensacją).
        let pts = &d.blocks[0].points;
        assert!(pts.iter().all(|p| p.y > -1.0 && p.y < 5.0));
    }
}

