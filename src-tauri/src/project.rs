//! Plik projektu `.sfg` (dawniej `.haft`): JSON z osadzonym oryginałem, jego edycją, zaznaczeniem i obiektami (geometria, nić, ścieg).
//! Format jest wersjonowany. Nowe pola dodawać z `#[serde(default)]`, żeby starsze pliki dalej się otwierały;
//! zmianę znaczenia istniejących pól oznaczać podbiciem `VERSION`.

use crate::api::Params;
use crate::fill::Mask;
use crate::objects::{Geom, Kind, Object};
use crate::threads::Thread;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use image::{GrayImage, Luma};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "stitchforge";
/// Format projektów zapisanych przed zmianą nazwy (wczytywany bez zmian).
pub const FORMAT_OLD: &str = "haft";
pub const EXT: &str = "sfg";
pub const VERSION: u32 = 1;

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
}

/// Warstwa: Oryginał (rastrowa, obiekty tworzone z obrazu) albo warstwa haftu (obiekty rysowane ręcznie).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    /// true = Oryginał (jedna, nieusuwalna).
    pub raster: bool,
}

impl Layer {
    pub fn original() -> Self {
        Layer { id: 0, name: "Oryginał".into(), visible: true, raster: true }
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
    pub kind: String,
    pub angle: f32,
    pub geom: GeomData,
    #[serde(default)]
    pub layer: u32,
}

/// Geometria w mm. Obszar to maska bitowa (PNG, base64) o rozdzielczości `ppm` z lewym-górnym rogiem w (ox, oy).
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum GeomData {
    Region { ppm: f32, ox: f32, oy: f32, w: usize, h: usize, mask: String },
    Line { pts: Vec<[f32; 2]>, width: f32 },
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
        };
        ObjData {
            name: o.name.clone(),
            thread: o.thread.clone(),
            auto_thread: o.auto_thread.clone(),
            visible: o.visible,
            kind: o.kind.name().into(),
            angle: o.angle,
            geom,
            layer: o.layer,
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
            GeomData::Line { pts, width } => Object::line(self.name, self.thread, pts.into_iter().map(|[x, y]| (x, y)).collect(), width),
        };
        Ok(o.map(|mut o| {
            if let Some(k) = Kind::from_name(&self.kind).filter(|k| Kind::options(&o.geom).contains(k)) {
                o.kind = k;
            }
            o.visible = self.visible;
            o.auto_thread = self.auto_thread;
            o.layer = self.layer;
            o
        }))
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
        let json = serde_json::to_string(&ObjData::from(&o)).unwrap();
        let back = serde_json::from_str::<ObjData>(&json).unwrap().into_object().unwrap().unwrap();
        let Geom::Region(m2) = &back.geom else { panic!() };
        assert_eq!(m2.data, m.data);
        assert_eq!((m2.ox, m2.oy, m2.ppm), (3.0, 4.0, 5.0));
        assert_eq!((back.kind, back.visible, back.angle, back.thread.code.as_str()), (Kind::Contour, false, 30.0, "1234"));
    }
}
