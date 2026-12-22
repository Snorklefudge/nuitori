//! Plik projektu `.nui` (dawniej `.sfg`, `.haft`): JSON z osadzonym oryginałem, jego edycją, zaznaczeniem i obiektami (geometria, nić, ścieg).
//! Format jest wersjonowany. Nowe pola dodawać z `#[serde(default)]`, żeby starsze pliki dalej się otwierały;
//! zmianę znaczenia istniejących pól oznaczać podbiciem `VERSION`.

use crate::objects::StitchParams;
use crate::photo::PhotoParams;
use crate::fill::Mask;
use crate::objects::{Geom, Kind, Object, Vector};
use crate::threads::Thread;
use crate::design::{Move, Pt};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use image::{GrayImage, Luma};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "nuitori";
/// Formaty projektów zapisanych przed zmianami nazwy (wczytywane bez zmian).
pub const FORMAT_OLD: &[&str] = &["stitchforge", "haft"];
pub const EXT: &str = "nui";
/// Rozszerzenia dawnych projektów (Stitchforge, Haft).
pub const EXT_OLD: &[&str] = &["sfg", "haft"];
pub const VERSION: u32 = 2; // 2: środek tamborka = (0, 0), przesunięcie obrazu w params

#[derive(Serialize, Deserialize)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub params: Params,
    /// Stan interfejsu (tamborek, materiał…) — zapisywany tak, jak przyszedł.
    #[serde(default)]
    pub ui: serde_json::Value,
    /// Oryginał; None = własny projekt bez obrazu (na przyszłość).
    #[serde(default)]
    pub source: Option<SourceData>,
    /// Zaznaczenie na oryginale, PNG (base64) w pikselach oryginału.
    #[serde(default)]
    pub selection: Option<String>,
    /// Edycja oryginału: maska pozostawionych pikseli (0 = wymazany), PNG (base64).
    #[serde(default)]
    pub keep: Option<String>,
    #[serde(default)]
    pub objects: Vec<ObjData>,
    /// Warstwy w kolejności szycia; puste = sama warstwa Oryginał (starsze pliki).
    #[serde(default)]
    pub layers: Vec<Layer>,
    /// Obrazy-podkłady do odrysowania (nie szyte).
    #[serde(default)]
    pub refs: Vec<RefImage>,
}

/// Obraz-podkład: leży pod haftem, da się go przesuwać, obracać i skalować jak obiekt; nie jest szyty.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct RefImage {
    pub id: u32,
    pub name: String,
    /// Plik obrazu jako data URL (współdzielony między krokami cofania).
    pub data: std::sync::Arc<String>,
    /// Proporcje h / w.
    pub aspect: f32,
    /// Środek (mm), szerokość (mm), obrót (° przeciwnie do wskazówek).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    #[serde(default)]
    pub rot: f32,
    #[serde(default = "half")]
    pub opacity: f32,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    /// Warstwa haftu, w której leży (0 = pierwsza warstwa haftu).
    #[serde(default)]
    pub layer: u32,
    /// Nad haftem zamiast pod nim.
    #[serde(default)]
    pub top: bool,
}

fn half() -> f32 {
    0.5
}
fn yes() -> bool {
    true
}

/// Warstwa: Oryginał (rastrowa, obiekty tworzone z obrazu) albo warstwa haftu (obiekty rysowane ręcznie).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    /// true = Oryginał (jedna, nieusuwalna).
    pub raster: bool,
    /// Krycie w widoku (mnożone przez krycie obiektów i obrazów), nie wpływa na haft.
    #[serde(default = "one")]
    pub opacity: f32,
}

impl Layer {
    pub fn original() -> Self {
        Layer { id: 0, name: "Original".into(), visible: true, raster: true, opacity: 1.0 }
    }
}

#[derive(Serialize, Deserialize)]
pub struct SourceData {
    pub name: String,
    pub svg: bool,
    /// Bajty pliku źródłowego (base64).
    pub data: String,
}

#[derive(Serialize, Deserialize)]
pub struct ObjData {
    pub name: String,
    pub thread: Thread,
    pub auto_thread: Thread,
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "one")]
    pub opacity: f32,
    pub kind: String,
    pub angle: f32,
    pub geom: GeomData,
    #[serde(default)]
    pub layer: u32,
    /// Kształt wektorowy obiektów rysowanych ręcznie (źródło geometrii).
    #[serde(default)]
    pub vector: Option<Vector>,
    #[serde(default)]
    pub opts: crate::objects::StitchOpts,
}

/// Geometria w mm. Obszar to maska bitowa (PNG, base64) o rozdzielczości `ppm` z lewym-górnym rogiem w (ox, oy).
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum GeomData {
    Region { ppm: f32, ox: f32, oy: f32, w: usize, h: usize, mask: String },
    Line { pts: Vec<[f32; 2]>, width: f32 },
    /// Wczytane ściegi: [x, y, ruch] (0 = ścieg, 1 = skok, 2 = obcięcie + skok).
    Stitches { pts: Vec<[f32; 3]> },
}

pub fn b64(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

pub fn unb64(s: &str) -> Result<Vec<u8>, String> {
    B64.decode(s).map_err(|e| format!("uszkodzone dane w projekcie: {e}"))
}

pub fn gray_to_b64(img: &GrayImage) -> String {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
    b64(buf.get_ref())
}

pub fn gray_from_b64(s: &str) -> Result<GrayImage, String> {
    Ok(image::load_from_memory(&unb64(s)?).map_err(|e| e.to_string())?.to_luma8())
}

impl From<&Object> for ObjData {
    fn from(o: &Object) -> Self {
        let geom = match &o.geom {
            Geom::Region(m) => {
                let img = GrayImage::from_fn(m.w as u32, m.h as u32, |x, y| Luma([if m.data[y as usize * m.w + x as usize] { 255 } else { 0 }]));
                GeomData::Region { ppm: m.ppm, ox: m.ox, oy: m.oy, w: m.w, h: m.h, mask: gray_to_b64(&img) }
            }
            Geom::Line { pts, width } => GeomData::Line { pts: pts.iter().map(|&(x, y)| [x, y]).collect(), width: *width },
            Geom::Stitches(pts) => GeomData::Stitches {
                pts: pts.iter().map(|p| [p.x, p.y, match p.kind { Move::Stitch => 0.0, Move::Jump => 1.0, Move::TrimJump => 2.0 }]).collect(),
            },
        };
        ObjData {
            name: o.name.clone(),
            thread: o.thread.clone(),
            auto_thread: o.auto_thread.clone(),
            visible: o.visible,
            locked: o.locked,
            opacity: o.opacity,
            kind: o.kind.name().into(),
            angle: o.angle,
            geom,
            layer: o.layer,
            vector: o.vector.clone(),
            opts: o.opts,
        }
    }
}

impl ObjData {
    /// None dla pustej geometrii.
    pub fn into_object(self) -> Result<Option<Object>, String> {
        let o = match self.geom {
            GeomData::Region { ppm, ox, oy, w, h, mask } => {
                let img = gray_from_b64(&mask)?;
                if (img.width() as usize, img.height() as usize) != (w, h) {
                    return Err(format!("maska obiektu „{}” ma zły rozmiar", self.name));
                }
                let mut m = Mask::new(w, h, ppm);
                (m.ox, m.oy) = (ox, oy);
                for (d, p) in m.data.iter_mut().zip(img.pixels()) {
                    *d = p[0] >= 128;
                }
                Object::region(self.name, self.thread, self.angle, m)
            }
            GeomData::Stitches { pts } => Object::stitches(self.name, self.thread, pts.into_iter().map(|[x, y, k]| Pt {
                x, y, kind: if k == 0.0 { Move::Stitch } else if k == 1.0 { Move::Jump } else { Move::TrimJump },
            }).collect()),
            GeomData::Line { pts, width } => Object::line(self.name, self.thread, pts.into_iter().map(|[x, y]| (x, y)).collect(), width),
        };
        Ok(o.map(|mut o| {
            let kind = Kind::from_name(&self.kind);
            o.visible = self.visible;
            o.locked = self.locked;
            o.opacity = self.opacity.clamp(0.05, 1.0);
            o.auto_thread = self.auto_thread;
            o.layer = self.layer;
            o.opts = self.opts;
            if self.vector.is_some() {
                o.vector = self.vector;
                o.rebuild();
            }
            if let Some(k) = kind.filter(|k| o.kinds().contains(k)) {
                o.kind = k;
                // Zamknięty kształt szyty po ścieżce: geometria linii zamiast obszaru.
                if o.vector.is_some() {
                    o.rebuild();
                }
            }
            o
        }))
    }
}

// ---------- ustawienia wzoru (wymieniane z interfejsem) ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Params {
    pub width_mm: f32,
    pub colors: usize,
    pub remove_bg: bool,
    pub bg_rgb: [u8; 3],
    pub bg_tol: f32,
    pub detail_mm: f32,
    pub spacing: f32,
    pub stitch_len: f32,
    pub pull_comp: f32,
    /// Kompensacja pchania (0 w starszych projektach).
    #[serde(default)]
    pub push_comp: f32,
    /// Odstęp przejść satyny (mm). Starsze projekty: stałe 0,2 jak wtedy.
    #[serde(default = "satin_spacing")]
    pub satin_spacing: f32,
    pub underlay: bool,
    /// Poziom podkładu z presetu materiału (None = Auto, jak w starszych projektach).
    #[serde(default)]
    pub underlay_level: Option<crate::fill::Underlay>,
    /// Przesunięcie obrazu (Oryginału) względem środka tamborka, mm.
    #[serde(default)]
    pub img_x: f32,
    #[serde(default)]
    pub img_y: f32,
    /// Obraz tylko jako podkład do rysowania (bez zamiany na ściegi).
    #[serde(default)]
    pub image_ref: bool,
    /// Obrót obrazu-podkładu (°) — tylko w trybie podkładu.
    #[serde(default)]
    pub img_rot: f32,
    /// Konwersja obrazu-podkładu: cały kadr obrazu, bez przycinania do motywu — wynik leży tam, gdzie obraz.
    #[serde(default)]
    pub full_frame: bool,
}

fn satin_spacing() -> f32 {
    crate::fill::SATIN_SPACING
}

impl Params {
    pub fn photo(&self) -> PhotoParams {
        PhotoParams {
            width_mm: self.width_mm,
            colors: self.colors,
            remove_bg: self.remove_bg,
            bg_rgb: self.bg_rgb,
            bg_tol: self.bg_tol,
            detail_mm: self.detail_mm,
            full_frame: self.full_frame,
        }
    }

    pub fn stitch(&self) -> StitchParams {
        StitchParams { spacing: self.spacing, stitch_len: self.stitch_len, pull_comp: self.pull_comp, push_comp: self.push_comp, satin_spacing: self.satin_spacing, underlay: if self.underlay { self.underlay_level.unwrap_or_default() } else { crate::fill::Underlay::None } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_roundtrip() {
        let t = Thread { rgb: [10, 20, 30], name: "Test".into(), code: "1234".into() };
        let mut m = Mask::new(20, 10, 5.0);
        (m.ox, m.oy) = (3.0, 4.0);
        for i in 0..m.data.len() {
            m.data[i] = (i * 7) % 3 == 0;
        }
        let mut o = Object::region("A".into(), t.clone(), 30.0, m.clone()).unwrap();
        o.kind = Kind::Contour;
        o.visible = false;
        o.opts = crate::objects::StitchOpts { pattern: crate::fill::Pattern::Brick, bend: -40.0, waves: 3, motif: crate::motif::Motif::Hearts, motif_size: Some(9.0), ..Default::default() };
        let json = serde_json::to_string(&ObjData::from(&o)).unwrap();
        let back = serde_json::from_str::<ObjData>(&json).unwrap().into_object().unwrap().unwrap();
        let Geom::Region(m2) = &back.geom else { panic!() };
        assert_eq!(m2.data, m.data);
        assert_eq!((m2.ox, m2.oy, m2.ppm), (3.0, 4.0, 5.0));
        assert_eq!(back.opts, o.opts);
        assert_eq!((back.kind, back.visible, back.angle, back.thread.code.as_str()), (Kind::Contour, false, 30.0, "1234"));
    }
}

fn one() -> f32 {
    1.0
}
