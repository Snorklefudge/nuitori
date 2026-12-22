//! Czcionki haftu Ink/Stitch (folder z `font.json` + SVG liter, np. `→.svg`).
//! Litera = warstwa `GlyphLayer-<znak>`; ścieżki z `inkstitch:satin_column` to satyny (szyny + szczeble),
//! pozostałe obrysy — ścieg prosty, wypełnienia — tatami. Układ tekstu jak w Ink/Stitch (lib/lettering/font.py).

use crate::vector::flatten;
use resvg::usvg;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Poly = Vec<(f32, f32)>;

/// Część litery w mm, (0, 0) = początek litery na linii bazowej.
#[derive(Clone, Debug)]
pub enum Part {
    /// Dwie szyny o tej samej liczbie punktów (punkty o tym samym numerze = szczebel).
    Satin(Poly, Poly),
    /// Satyna z jednej linii o stałej szerokości (mm).
    SatinLine(Poly, f32),
    Run(Poly),
    /// Kontury obszaru (pierwszy = zewnętrzny, reszta = dziury / kolejne kawałki).
    Fill(Vec<Poly>),
}

type Rgb = Option<[u8; 3]>;

struct Glyph {
    parts: Vec<Part>,
    /// Kolor każdej części z pliku czcionki (obrys satyny / ściegu, wypełnienie obszaru).
    colors: Vec<Rgb>,
    /// Lewa krawędź litery (px), jak `glyph.min_x` w Ink/Stitch.
    min_x: f32,
    width: f32,
}

pub struct Font {
    pub name: String,
    glyphs: HashMap<String, Glyph>,
    adv: HashMap<String, f32>,
    adv_default: Option<f32>,
    space: f32,
    kerning: HashMap<String, f32>,
    leading: f32,
    letter_case: String,
    default_glyph: String,
    /// Wysokość wersalików w px (linia bazowa − prowadnica „caps”, albo litery „H”).
    pub cap_px: f32,
}

const PX_MM: f32 = 25.4 / 96.0;

/// Foldery czcionek zainstalowanego Ink/Stitch.
pub fn font_dirs() -> Vec<PathBuf> {
    let Ok(appdata) = std::env::var("APPDATA") else { return vec![] };
    let base = PathBuf::from(appdata).join("inkscape").join("extensions").join("inkstitch");
    [base.join("inkstitch").join("fonts"), base.join("fonts")].into_iter().filter(|d| d.is_dir()).collect()
}

/// (nazwa, folder) czcionek; nazwa z `font.json`.
pub fn list() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = font_dirs()
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| variant_svg(p).is_some())
        .filter_map(|p| {
            let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p.join("font.json")).ok()?).ok()?;
            let name = meta["name"].as_str().map(str::to_owned).unwrap_or_else(|| p.file_name().unwrap().to_string_lossy().into_owned());
            Some((name, p))
        })
        .collect();
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    *dirs().lock().unwrap() = out.iter().cloned().collect();
    out
}

fn dirs() -> &'static Mutex<HashMap<String, PathBuf>> {
    static DIRS: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    DIRS.get_or_init(Default::default)
}

/// Folder czcionki po nazwie — z pamięci; pełne skanowanie (setki dużych font.json) tylko, gdy nazwy tam nie ma.
fn font_dir(name: &str) -> Option<PathBuf> {
    if let Some(d) = dirs().lock().unwrap().get(name) {
        return Some(d.clone());
    }
    list().into_iter().find(|(n, _)| n == name).map(|(_, d)| d)
}

/// SVG wariantu od lewej do prawej (`→.svg`), a gdy go brak — pierwszy SVG w folderze.
fn variant_svg(dir: &Path) -> Option<PathBuf> {
    let ltr = dir.join("→.svg");
    if ltr.is_file() {
        return Some(ltr);
    }
    let mut svgs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "svg")).collect();
    svgs.sort();
    svgs.into_iter().next()
}

/// Atrybuty ścieżki potrzebne do haftu (z surowego XML — usvg ich nie zachowuje).
struct PathInfo {
    glyph: String,
    satin: bool,
    reverse: String,
}

pub fn load(dir: &Path) -> Result<Font, String> {
    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("font.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let svg_path = variant_svg(dir).ok_or("brak pliku SVG czcionki")?;
    // Warstwy liter są ukryte (display:none) — usvg pominąłby je.
    let text = std::fs::read_to_string(&svg_path).map_err(|e| e.to_string())?.replace("display:none", "display:inline");

    let doc = roxmltree::Document::parse(&text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let vb: Vec<f32> = root.attribute("viewBox").unwrap_or("").split([' ', ',']).filter_map(|s| s.parse().ok()).collect();
    let vb_h = vb.get(3).copied();

    let inkscape = "http://www.inkscape.org/namespaces/inkscape";
    let sodipodi = "http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd";
    let ink = "http://inkstitch.org/namespace";
    // Prowadnice: pozycja w układzie Inkscape (oś Y w górę od dołu strony).
    let guide = |label: &str| {
        doc.descendants()
            .filter(|n| n.has_tag_name((sodipodi, "guide")) && n.attribute((inkscape, "label")) == Some(label))
            .find_map(|n| n.attribute("position")?.split(',').nth(1)?.trim().parse::<f32>().ok())
    };

    let mut info: HashMap<String, PathInfo> = HashMap::new();
    for layer in doc.descendants().filter(|n| n.attribute((inkscape, "groupmode")) == Some("layer")) {
        let Some(label) = layer.attribute((inkscape, "label")) else { continue };
        let Some(ch) = label.strip_prefix("GlyphLayer-") else { continue };
        for p in layer.descendants().filter(|n| n.has_tag_name("path")) {
            // Łączniki komend Ink/Stitch (strzałki do symboli) nie są ściegami.
            if p.attribute((inkscape, "connection-start")).is_some() || p.attribute((inkscape, "connection-end")).is_some() {
                continue;
            }
            let Some(id) = p.attribute("id") else { continue };
            info.insert(id.to_owned(), PathInfo {
                glyph: ch.to_owned(),
                satin: p.attribute((ink, "satin_column")).is_some_and(|v| v.eq_ignore_ascii_case("true")),
                reverse: p.attribute((ink, "reverse_rails")).unwrap_or("automatic").to_owned(),
            });
        }
    }

    let tree = usvg::Tree::from_str(&text, &usvg::Options::default()).map_err(|e| e.to_string())?;
    // usvg: współrzędne w px rozmiaru dokumentu. Jednostka użytkownika = px, chyba że jest viewBox.
    let page_px = tree.size().height();
    let vb_h = vb_h.filter(|h| *h > 0.0).unwrap_or(page_px);
    let unit = page_px / vb_h;
    let mut raw: HashMap<String, Vec<Part>> = HashMap::new();
    collect(tree.root(), &info, f32::MAX, &mut raw, &mut HashMap::new());
    // Prowadnice w układzie Inkscape: oś Y w górę od dołu strony.
    let guide_px = |label: &str| guide(label).map(|y| (vb_h - y) * unit);
    // Bez prowadnicy linii bazowej: dół litery „H” (Ink/Stitch przyjąłby 0, czyli górę strony).
    let bottom = |c: &str| raw.get(c).map(|p| p.iter().flat_map(part_points).map(|q| q.1).fold(f32::MIN, f32::max));
    let baseline = guide_px("baseline").or_else(|| ["H", "A", "I"].into_iter().find_map(bottom)).unwrap_or(0.0);
    let caps = guide_px("caps");

    let mut glyphs = HashMap::new();
    for (ch, parts) in raw {
        let xs = parts.iter().flat_map(part_points).map(|p| p.0);
        let (l, r) = xs.fold((f32::MAX, f32::MIN), |a, x| (a.0.min(x), a.1.max(x)));
        if l > r {
            continue;
        }
        // Do układu litery: x od lewej krawędzi, y od linii bazowej; px → mm dopiero przy składaniu.
        let parts = parts.into_iter().map(|p| map_part(p, |(x, y)| (x - l, y - baseline))).collect();
        glyphs.insert(ch, Glyph { parts, colors: Vec::new(), min_x: l, width: r - l });
    }

    // Odstępy z font.json są w px (jak w Ink/Stitch), niezależnie od viewBox pliku — tylko prowadnice są w jednostkach SVG.
    let f = |k: &str| meta[k].as_f64().map(|v| v as f32);
    let map = |k: &str| -> HashMap<String, f32> {
        meta[k].as_object().map_or_else(HashMap::new, |o| o.iter().filter_map(|(c, v)| Some((c.clone(), v.as_f64()? as f32))).collect())
    };
    let cap_px = caps.map(|c| baseline - c).filter(|h| *h > 0.0).unwrap_or_else(|| {
        let h = glyphs.get("H").or_else(|| glyphs.values().next());
        h.map_or(10.0, |g| -g.parts.iter().flat_map(part_points).map(|p| p.1).fold(0.0, f32::min))
    });
    // Drugi przebieg: szyny satyn z parami punktów co 1/40 wysokości wersalików.
    let (mut fine, mut fine_cols): (HashMap<String, Vec<Part>>, HashMap<String, Vec<Rgb>>) = (HashMap::new(), HashMap::new());
    collect(tree.root(), &info, cap_px / 40.0, &mut fine, &mut fine_cols);
    for (ch, g) in glyphs.iter_mut() {
        if let Some(parts) = fine.remove(ch) {
            g.parts = parts.into_iter().map(|p| map_part(p, |(x, y)| (x - g.min_x, y - baseline))).collect();
            g.colors = fine_cols.remove(ch).unwrap_or_default();
        }
        g.colors.resize(g.parts.len(), None);
    }
    Ok(Font {
        name: meta["name"].as_str().unwrap_or("Ink/Stitch").to_owned(),
        glyphs,
        adv: map("horiz_adv_x"),
        adv_default: f("horiz_adv_x_default"),
        space: f("horiz_adv_x_space").unwrap_or(20.0 * unit),
        kerning: map("kerning_pairs"),
        leading: f("leading").unwrap_or(100.0 * unit),
        letter_case: meta["letter_case"].as_str().unwrap_or("").to_owned(),
        default_glyph: meta["default_glyph"].as_str().unwrap_or("").to_owned(),
        cap_px,
    })
}

fn part_points(p: &Part) -> Box<dyn Iterator<Item = (f32, f32)> + '_> {
    match p {
        Part::Satin(a, b) => Box::new(a.iter().chain(b).copied()),
        Part::SatinLine(a, _) | Part::Run(a) => Box::new(a.iter().copied()),
        Part::Fill(c) => Box::new(c.iter().flatten().copied()),
    }
}

fn map_part(p: Part, f: impl Fn((f32, f32)) -> (f32, f32)) -> Part {
    let m = |v: Poly| v.into_iter().map(&f).collect::<Poly>();
    match p {
        Part::Satin(a, b) => Part::Satin(m(a), m(b)),
        Part::SatinLine(a, w) => Part::SatinLine(m(a), w),
        Part::Run(a) => Part::Run(m(a)),
        Part::Fill(c) => Part::Fill(c.into_iter().map(m).collect()),
    }
}

fn collect(group: &usvg::Group, info: &HashMap<String, PathInfo>, step: f32, out: &mut HashMap<String, Vec<Part>>, cols: &mut HashMap<String, Vec<Rgb>>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect(g, info, step, out, cols),
            usvg::Node::Path(path) => {
                let Some(pi) = info.get(path.id()) else { continue };
                let rgb = |p: &usvg::Paint| match p {
                    usvg::Paint::Color(c) => Some([c.red, c.green, c.blue]),
                    _ => None,
                };
                let color = if pi.satin || path.fill().is_none() { path.stroke().and_then(|s| rgb(s.paint())) } else { path.fill().and_then(|f| rgb(f.paint())) };
                let ts = path.abs_transform();
                let subs = flatten(path.data(), ts, &|x, y| (x, y));
                let parts = out.entry(pi.glyph.clone()).or_default();
                if pi.satin {
                    let lines: Vec<Poly> = subs.into_iter().map(|(mut p, closed)| {
                        if closed {
                            p.push(p[0]);
                        }
                        p
                    }).collect();
                    let scale = (ts.sx * ts.sy - ts.kx * ts.ky).abs().sqrt();
                    let width = path.stroke().map_or(1.0, |s| s.width().get() * scale);
                    parts.extend(satin(lines, &pi.reverse, width, step));
                } else if path.fill().is_some() {
                    parts.push(Part::Fill(subs.into_iter().map(|(p, _)| p).filter(|p| p.len() >= 3).collect()));
                } else if path.stroke().is_some() {
                    for (mut p, closed) in subs {
                        if closed {
                            p.push(p[0]);
                        }
                        parts.push(Part::Run(p));
                    }
                }
                let n = parts.len();
                cols.entry(pi.glyph.clone()).or_default().resize(n, color);
            }
            _ => {}
        }
    }
}

// ---- satyna: szyny i szczeble ----

fn len(p: &[(f32, f32)]) -> f32 {
    p.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum()
}

/// Punkt łamanej w odległości `s` od początku.
fn at(p: &[(f32, f32)], mut s: f32) -> (f32, f32) {
    for w in p.windows(2) {
        let d = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if s <= d && d > 0.0 {
            let t = s / d;
            return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
        }
        s -= d;
    }
    *p.last().unwrap()
}

/// Odległość wzdłuż łamanej `p` do punktu przecięcia z odcinkiem `a`–`b`.
fn cross_at(p: &[(f32, f32)], a: (f32, f32), b: (f32, f32)) -> Option<f32> {
    let mut acc = 0.0;
    for w in p.windows(2) {
        let (p0, p1) = (w[0], w[1]);
        let d = (p1.0 - p0.0, p1.1 - p0.1);
        let e = (b.0 - a.0, b.1 - a.1);
        let den = d.0 * e.1 - d.1 * e.0;
        if den.abs() > 1e-9 {
            let t = ((a.0 - p0.0) * e.1 - (a.1 - p0.1) * e.0) / den;
            let u = ((a.0 - p0.0) * d.1 - (a.1 - p0.1) * d.0) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                return Some(acc + t * d.0.hypot(d.1));
            }
        }
        acc += d.0.hypot(d.1);
    }
    None
}

fn intersects(a: &[(f32, f32)], b: &[(f32, f32)]) -> bool {
    b.windows(2).any(|w| cross_at(a, w[0], w[1]).is_some())
}

fn dst(a: (f32, f32), b: (f32, f32)) -> f32 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

fn is_closed(p: &[(f32, f32)]) -> bool {
    p.len() > 3 && dst(p[0], *p.last().unwrap()) <= 1e-3 * len(p).max(1.0)
}

/// Podwójne pole wielokąta ze znakiem (kierunek obiegu).
fn area(p: &[(f32, f32)]) -> f32 {
    p.windows(2).map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1).sum()
}

/// Zamknięta łamana zaczynająca się (i kończąca) w odległości `s` od dotychczasowego początku.
fn reroot(p: &[(f32, f32)], s: f32) -> Poly {
    let mut acc = 0.0;
    let mut idx = p.len() - 2;
    for (i, w) in p.windows(2).enumerate() {
        let d = dst(w[0], w[1]);
        if acc + d >= s {
            idx = i;
            break;
        }
        acc += d;
    }
    let q = at(p, s);
    let mut out = vec![q];
    out.extend_from_slice(&p[idx + 1..]);
    out.extend_from_slice(&p[1..=idx]);
    out.push(q);
    out.dedup_by(|x, y| dst(*x, *y) < 1e-6);
    out
}

/// Ścieżka satyny Ink/Stitch → szyny z parami punktów (wg szczebli). Jedna podścieżka = satyna o szerokości obrysu.
fn satin(paths: Vec<Poly>, reverse: &str, width: f32, step: f32) -> Option<Part> {
    let paths: Vec<Poly> = paths.into_iter().filter(|p| p.len() > 1).collect();
    if paths.len() == 1 {
        return Some(Part::SatinLine(paths.into_iter().next().unwrap(), width));
    }
    if paths.len() < 2 {
        return None;
    }
    // Szyny: ścieżki przecinane przez więcej niż 2 inne (przy 3 ścieżkach — przez dokładnie 1); jak w Ink/Stitch.
    let n = paths.len();
    let rails: Vec<usize> = if n == 2 {
        vec![0, 1]
    } else {
        let counts: Vec<usize> = (0..n).map(|i| (0..n).filter(|&j| j != i && intersects(&paths[i], &paths[j])).count()).collect();
        let cand: Vec<usize> = (0..n).filter(|&i| if n == 3 { counts[i] == 1 } else { counts[i] > 2 } && len(&paths[i]) > 0.1).collect();
        if cand.len() == 2 {
            cand
        } else {
            let mut by_len: Vec<usize> = (0..n).collect();
            by_len.sort_by(|&a, &b| len(&paths[b]).total_cmp(&len(&paths[a])));
            by_len[..2].to_vec()
        }
    };
    let (mut a, mut b) = (paths[rails[0]].clone(), paths[rails[1]].clone());
    let rungs: Vec<&Poly> = (0..n).filter(|i| !rails.contains(i)).map(|i| &paths[i]).collect();
    // Zamknięte szyny (obwódka wokół dziury): obie pętle zaczynają się na pierwszym szczeblu i biegną w tę samą stronę,
    // inaczej ściegi przechodzą w poprzek dziury (skręcona satyna).
    let closed = is_closed(&a) && is_closed(&b);
    if closed {
        let cross = |r: &Poly, p: &Poly| r.windows(2).find_map(|w| cross_at(p, w[0], w[1]));
        match rungs.first().and_then(|r| Some((cross(r, &a)?, cross(r, &b)?))) {
            Some((sa, sb)) => {
                a = reroot(&a, sa);
                b = reroot(&b, sb);
            }
            None => {
                let near = b.windows(2).scan(0.0f32, |acc, w| { let s = *acc; *acc += (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1); Some((s, w[0])) })
                    .min_by(|x, y| dst(x.1, a[0]).total_cmp(&dst(y.1, a[0]))).map_or(0.0, |x| x.0);
                b = reroot(&b, near);
            }
        }
        // kierunek: drugi szczebel w podobnym ułamku długości obu pętli; bez niego — znak pola
        let (la, lb) = (len(&a), len(&b));
        let same = match rungs.get(1).and_then(|r| Some((cross(r, &a)?, cross(r, &b)?))) {
            Some((sa, sb)) => (sa / la - sb / lb).abs() <= (sa / la - (1.0 - sb / lb)).abs(),
            None => area(&a).signum() == area(&b).signum(),
        };
        if !same {
            b.reverse();
        }
    }
    let reverse = if closed { "none" } else { reverse };
    let (ra, rb) = match reverse {
        "first" => (true, false),
        "second" => (false, true),
        "both" => (true, true),
        "none" => (false, false),
        _ => {
            // Automatycznie: odwróć drugą szynę, gdy punkty po przeciwnej stronie są bliżej.
            let (la, lb) = (len(&a), len(&b));
            let dist = |rev: bool| -> f32 {
                (0..10).map(|i| {
                    let t = i as f32 / 10.0;
                    let p = at(&a, t * la);
                    let q = at(&b, if rev { (1.0 - t) * lb } else { t * lb });
                    (p.0 - q.0).hypot(p.1 - q.1)
                }).sum()
            };
            (false, dist(true) < dist(false))
        }
    };
    if ra {
        a.reverse();
    }
    if rb {
        b.reverse();
    }

    // Pary odległości (wzdłuż a, wzdłuż b) w miejscach szczebli; bez szczebli — węzły (gdy jest ich tyle samo) albo tylko końce.
    let (la, lb) = (len(&a), len(&b));
    let mut pairs: Vec<(f32, f32)> = vec![(0.0, 0.0)];
    if rungs.is_empty() && a.len() == b.len() {
        let cum = |p: &Poly| p.windows(2).scan(0.0, |s, w| { *s += (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1); Some(*s) }).collect::<Vec<f32>>();
        pairs.extend(cum(&a).into_iter().zip(cum(&b)));
    } else {
        for r in rungs {
            let (sa, sb) = (r.windows(2).find_map(|w| cross_at(&a, w[0], w[1])), r.windows(2).find_map(|w| cross_at(&b, w[0], w[1])));
            // zamknięte szyny: szczebel na początku pętli (0 na jednej, pełna długość na drugiej) już jest parą (0, 0)
            let edge = |s: f32, l: f32| s < 1e-3 * l || s > l * (1.0 - 1e-3);
            if let (Some(sa), Some(sb)) = (sa, sb) {
                if closed && (edge(sa, la) || edge(sb, lb)) {
                    continue;
                }
                pairs.push((sa, sb));
            }
        }
        pairs.push((la, lb));
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    // Tylko szczeble rosnące na obu szynach.
    let mut mono: Vec<(f32, f32)> = Vec::new();
    for p in pairs {
        if mono.last().is_none_or(|l| p.0 >= l.0 && p.1 >= l.1) {
            mono.push(p);
        }
    }
    let (mut oa, mut ob) = (vec![at(&a, 0.0)], vec![at(&b, 0.0)]);
    for w in mono.windows(2) {
        let (da, db) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let k = ((da.max(db) / step).ceil() as usize).clamp(1, 10_000); // co `step` px na dłuższej szynie
        for i in 1..=k {
            let t = i as f32 / k as f32;
            oa.push(at(&a, w[0].0 + da * t));
            ob.push(at(&b, w[0].1 + db * t));
        }
    }
    (oa.len() >= 2).then_some(Part::Satin(oa, ob))
}

// ---- układ tekstu ----

impl Font {
    /// Tekst → części w mm; (0, 0) = lewy koniec linii bazowej pierwszego wiersza.
    /// `scale` = mm na px czcionki, `spacing` = dodatkowy odstęp liter (mm).
    pub fn layout(&self, text: &str, scale: f32, spacing: f32) -> Vec<(char, Part, Rgb)> {
        let mut out = Vec::new();
        let sp = spacing / scale;
        for (line_no, line) in text.lines().enumerate() {
            let y = line_no as f32 * self.leading;
            let mut x = 0.0f32;
            for word in line.split(' ') {
                let word = match self.letter_case.as_str() {
                    "upper" => word.to_uppercase(),
                    "lower" => word.to_lowercase(),
                    _ => word.to_owned(),
                };
                let mut last: Option<String> = None;
                for ch in word.chars() {
                    let key = ch.to_string();
                    let glyph = self.glyphs.get(&key).or_else(|| (self.default_glyph != " ").then(|| self.glyphs.get(&self.default_glyph)).flatten());
                    let Some(g) = glyph else {
                        x += self.space;
                        last = None;
                        continue;
                    };
                    if let Some(l) = &last {
                        let kern = self.kerning.get(&format!("{l} {key}")).or_else(|| self.kerning.get(&format!("{l}{key}"))).copied().unwrap_or(0.0);
                        x += g.min_x - kern + sp;
                    }
                    for (p, c) in g.parts.iter().zip(&g.colors) {
                        out.push((ch, map_part(p.clone(), |(px, py)| ((x + px) * scale * PX_MM, (y + py) * scale * PX_MM)), *c));
                    }
                    x += self.adv.get(&key).copied().or(self.adv_default).unwrap_or(g.width + g.min_x) - g.min_x;
                    last = Some(key);
                }
                x += self.space;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_with_rungs_pairs_points() {
        // Dwie poziome szyny i dwa szczeble (#): pary punktów leżą naprzeciw siebie.
        let a = vec![(0.0, 0.0), (10.0, 0.0)];
        let b = vec![(0.0, 4.0), (10.0, 4.0)];
        let r1 = vec![(2.0, -1.0), (2.0, 5.0)];
        let r2 = vec![(8.0, -1.0), (8.0, 5.0)];
        let Some(Part::Satin(oa, ob)) = satin(vec![r1, a, r2, b], "automatic", 1.0, 0.5) else { panic!() };
        assert_eq!(oa.len(), ob.len());
        for (p, q) in oa.iter().zip(&ob) {
            assert!((p.0 - q.0).abs() < 1e-3 && (p.1 - 0.0).abs() < 1e-3 && (q.1 - 4.0).abs() < 1e-3);
        }
    }

    #[test]
    fn reversed_rail_is_detected() {
        let a = vec![(0.0, 0.0), (10.0, 0.0)];
        let b = vec![(10.0, 4.0), (0.0, 4.0)];
        let Some(Part::Satin(oa, ob)) = satin(vec![a, b], "automatic", 1.0, 0.5) else { panic!() };
        assert!((oa[0].0 - ob[0].0).abs() < 1e-3);
    }

    /// Ink/Stitch zainstalowany lokalnie: każda czcionka się wczytuje i składa tekst.
    #[test]
    fn lettering_stays_editable() {
        use crate::objects::{stitch, Object, StitchParams, TextSpec};
        let Some((name, _)) = list().into_iter().next() else { return };
        let th = crate::threads::Thread { code: "1".into(), name: "t".into(), rgb: [0, 0, 0] };
        let spec = TextSpec { text: "Ab".into(), font: format!("{PREFIX}{name}"), size: 10.0, bold: false, italic: false, spacing: 0.0, angle: 0.0, mono: false };
        let mut o = Object::new_lettering("t".into(), th, spec, 50.0, 40.0).unwrap();
        let w1 = o.bbox.2 - o.bbox.0;
        o.vector.as_mut().unwrap().text.as_mut().unwrap().text = "Abcd".into();
        assert!(o.rebuild());
        assert!(o.bbox.2 - o.bbox.0 > w1);
        assert!(((o.bbox.0 + o.bbox.2) / 2.0 - 50.0).abs() < 0.5);
        o.translate(10.0, 0.0);
        assert!(o.rebuild());
        assert!(((o.bbox.0 + o.bbox.2) / 2.0 - 60.0).abs() < 0.5);
        let (w, h) = (o.bbox.2 - o.bbox.0, o.bbox.3 - o.bbox.1);
        o.vector.as_mut().unwrap().text.as_mut().unwrap().angle = 90.0;
        assert!(o.rebuild());
        assert!(((o.bbox.2 - o.bbox.0) - h).abs() < 0.5 && ((o.bbox.3 - o.bbox.1) - w).abs() < 0.5);
        assert!((crate::objects::frame_metrics(o.vector.as_ref().unwrap()).unwrap().2 - 90.0).abs() < 0.1);
        // Kolejne przebudowania nie przesuwają napisu.
        let c0 = ((o.bbox.0 + o.bbox.2) / 2.0, (o.bbox.1 + o.bbox.3) / 2.0);
        for _ in 0..5 {
            assert!(o.rebuild());
        }
        let c1 = ((o.bbox.0 + o.bbox.2) / 2.0, (o.bbox.1 + o.bbox.3) / 2.0);
        assert!((c0.0 - c1.0).abs() < 0.01 && (c0.1 - c1.1).abs() < 0.01, "{c0:?} -> {c1:?}");
        // Skala obiektu 2 × 1 w osiach napisu (obrócony o 90°: na ekranie rośnie wysokość), wysokość liter bez zmian.
        let (bw, bh) = (o.bbox.2 - o.bbox.0, o.bbox.3 - o.bbox.1);
        let size = o.vector.as_ref().unwrap().text.as_ref().unwrap().size;
        o.vector.as_mut().unwrap().scale = Some([2.0, 1.0]);
        assert!(o.rebuild());
        let (bw2, bh2) = (o.bbox.2 - o.bbox.0, o.bbox.3 - o.bbox.1);
        assert!((bh2 / bh - 2.0).abs() < 0.08 && (bw2 - bw).abs() < 0.5, "{bw}x{bh} -> {bw2}x{bh2}");
        assert_eq!(o.vector.as_ref().unwrap().scale, Some([2.0, 1.0]));
        assert_eq!(o.vector.as_ref().unwrap().text.as_ref().unwrap().size, size);
        assert!(o.rebuild());
        assert!(((o.bbox.3 - o.bbox.1) - bh2).abs() < 0.05);
        o.vector.as_mut().unwrap().scale = None;
        assert!(o.rebuild());
        let p = StitchParams { spacing: 0.4, stitch_len: 3.0, pull_comp: 0.2, push_comp: 0.0, satin_spacing: 0.2, underlay: crate::fill::Underlay::None };
        let d1 = stitch(std::slice::from_mut(&mut o), p);
        assert!(o.stitches > 50);
        // Drugie przeliczenie z pamięci ściegów — identyczny wynik.
        assert!(o.parts.iter().all(|q| q.stitch_cache.is_some()));
        let d2 = stitch(std::slice::from_mut(&mut o), p);
        let pts = |d: &crate::design::Design| d.blocks.iter().flat_map(|b| b.points.iter().map(|q| (q.x, q.y))).collect::<Vec<_>>();
        assert_eq!(pts(&d1), pts(&d2));
        assert!(!o.outline().is_empty());
        // Zapis projektu i odczyt: napis wraca jako edytowalny, z literami i kątem.
        let data = crate::project::ObjData::from(&o);
        let json = serde_json::to_string(&data).unwrap();
        let back = serde_json::from_str::<crate::project::ObjData>(&json).unwrap().into_object().unwrap().unwrap();
        assert!(back.lettering() && !back.parts.is_empty());
        assert_eq!(back.vector.as_ref().unwrap().text.as_ref().unwrap().angle, 90.0);
        assert!((back.bbox.2 - back.bbox.0 - (o.bbox.2 - o.bbox.0)).abs() < 0.5);
    }

    #[test]
    fn multicolor_font_keeps_colors_grouped() {
        use crate::objects::{stitch, Object, StitchParams, TextSpec};
        let Some((name, _)) = list().into_iter().find(|(n, _)| n.contains("Abril")) else { return };
        let th = crate::threads::Thread { code: "1".into(), name: "t".into(), rgb: [0, 0, 0] };
        let spec = |mono| TextSpec { text: "Nu".into(), font: format!("{PREFIX}{name}"), size: 20.0, bold: false, italic: false, spacing: 0.0, angle: 0.0, mono };
        let p = StitchParams { spacing: 0.4, stitch_len: 3.0, pull_comp: 0.2, push_comp: 0.0, satin_spacing: 0.2, underlay: crate::fill::Underlay::None };
        let mut o = Object::new_lettering("t".into(), th.clone(), spec(false), 0.0, 0.0).unwrap();
        let d = stitch(std::slice::from_mut(&mut o), p);
        let colors: std::collections::HashSet<_> = o.parts.iter().map(|q| q.thread.code.clone()).collect();
        assert!(colors.len() >= 2, "kolory czcionki");
        assert_eq!(d.blocks.len(), colors.len(), "jeden blok na kolor");
        let mut m = Object::new_lettering("t".into(), th, spec(true), 0.0, 0.0).unwrap();
        assert_eq!(stitch(std::slice::from_mut(&mut m), p).blocks.len(), 1);
    }

    #[test]
    fn installed_fonts_load() {
        for (name, dir) in list() {
            let f = load(&dir).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!f.glyphs.is_empty(), "{name}: no glyphs");
            assert!(f.cap_px > 0.0, "{name}: cap height");
        }
    }
}


// ---- obiekty ----

use crate::objects::{Object, Rail, Vector};
use crate::threads::Thread;
use std::sync::{Arc, Mutex, OnceLock};

/// Wczytane czcionki (wczytanie dużej czcionki trwa do sekundy).
fn cached(dir: &Path) -> Result<Arc<Font>, String> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<Font>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(f) = cache.lock().unwrap().get(dir) {
        return Ok(f.clone());
    }
    let f = Arc::new(load(dir)?);
    cache.lock().unwrap().insert(dir.to_owned(), f.clone());
    Ok(f)
}

/// Prefiks nazw czcionek Ink/Stitch na liście czcionek narzędzia Tekst.
pub const PREFIX: &str = "✿ ";

/// Tekst czcionką haftu → obiekty (satyny, ściegi proste, wypełnienia), środek w (cx, cy) mm.
/// `size` = wysokość wersalików (mm), `spacing` = dodatkowy odstęp liter (mm).
/// Czcionka haftu ma co najmniej dwa kolory (np. kwiaty i liście) — wtedy można szyć jej kolorami.
pub fn multicolor(font: &str) -> bool {
    let name = font.strip_prefix(PREFIX).unwrap_or(font);
    let Some(dir) = font_dir(name) else { return false };
    let Ok(f) = cached(&dir) else { return false };
    let mut first: Option<[u8; 3]> = None;
    f.glyphs.values().flat_map(|g| g.colors.iter().flatten()).any(|c| *first.get_or_insert(*c) != *c)
}

/// `mono` = wszystko nicią `thread`; inaczej czcionka wielokolorowa szyje się swoimi kolorami (najbliższe nici Polyneon),
/// części pogrupowane kolorami (mniej zmian nici).
pub fn text_objects(font: &str, text: &str, size: f32, spacing: f32, cx: f32, cy: f32, thread: &Thread, mono: bool) -> Result<Vec<Object>, String> {
    let name = font.strip_prefix(PREFIX).unwrap_or(font);
    let dir = font_dir(name).ok_or_else(|| format!("no Ink/Stitch font {name}"))?;
    let f = cached(&dir)?;
    let parts = f.layout(text, size / (f.cap_px * PX_MM), spacing);
    // Kolory czcionki: tylko gdy ma ich co najmniej dwa (czarne / brak koloru = jedna nić użytkownika).
    let mut order: Vec<[u8; 3]> = Vec::new();
    for c in parts.iter().filter_map(|p| p.2) {
        if !order.contains(&c) {
            order.push(c);
        }
    }
    let multi = !mono && order.len() >= 2;
    let palette = if multi { crate::threads::polyneon() } else { Vec::new() };
    let thread_of = |c: Rgb| match c.filter(|_| multi) {
        Some(c) => palette[crate::objects::nearest_thread(c, &palette)].clone(),
        None => thread.clone(),
    };
    let mut parts = parts;
    if multi {
        // stabilnie: w obrębie koloru kolejność liter bez zmian
        parts.sort_by_key(|p| p.2.and_then(|c| order.iter().position(|o| *o == c)).unwrap_or(0));
    }
    let (x0, y0, x1, y1) = parts.iter().flat_map(|(_, p, _)| part_points(p)).fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, p| (a.0.min(p.0), a.1.min(p.1), a.2.max(p.0), a.3.max(p.1)));
    if x0 > x1 {
        return Err("no glyphs for this text / font".into());
    }
    let (dx, dy) = (cx - (x0 + x1) / 2.0, cy - (y0 + y1) / 2.0);
    let pts = |p: &Poly| p.iter().map(|&(x, y)| [x + dx, y + dy]).collect::<Vec<[f32; 2]>>();
    let straight = |n: usize| vec![[0.0f32; 4]; n];
    let mut out = Vec::new();
    for (i, (ch, part, color)) in parts.iter().enumerate() {
        let n = i + 1;
        let (label, v) = match part {
            Part::Satin(a, b) => ("satin", Vector { pts: pts(a), widths: vec![], closed: false, smooth: false, handles: straight(a.len()), types: vec![],
                rail: Some(Rail { pts: pts(b), handles: straight(b.len()), types: vec![] }), subs: vec![], text: None, ..Default::default() }),
            Part::SatinLine(a, w) => ("satin", Vector { pts: pts(a), widths: vec![w * size / (f.cap_px * PX_MM) * PX_MM; a.len()], closed: false, smooth: false,
                handles: straight(a.len()), types: vec![], rail: None, subs: vec![], text: None, ..Default::default() }),
            Part::Run(a) => ("run", Vector { pts: pts(a), widths: vec![], closed: false, smooth: false, handles: straight(a.len()), types: vec![], rail: None, subs: vec![], text: None, ..Default::default() }),
            Part::Fill(c) if !c.is_empty() => ("fill", Vector { pts: pts(&c[0]), widths: vec![], closed: true, smooth: false, handles: straight(c[0].len()), types: vec![], rail: None,
                subs: c[1..].iter().map(|r| Rail { pts: pts(r), handles: straight(r.len()), types: vec![] }).collect(), text: None, ..Default::default() }),
            Part::Fill(_) => continue,
        };
        out.extend(Object::from_vector(format!("{ch} {label} {n}"), thread_of(*color), v));
    }
    Ok(out)
}
