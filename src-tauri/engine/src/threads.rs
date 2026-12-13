//! Nici: katalogi firm (.gpl z Ink/Stitch + własne pliki użytkownika), paleta Brother PEC i dobór najbliższego koloru.

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Thread {
    pub rgb: [u8; 3],
    pub name: String,
    pub code: String,
}

const POLYNEON_GPL: &str = include_str!("../palettes/madeira_polyneon.gpl");

pub fn polyneon() -> Vec<Thread> {
    parse_gpl(POLYNEON_GPL)
}

/// Katalogi innych firm (pliki .gpl z Ink/Stitch sklejone w jeden).
const BUNDLED_GPL: &str = include_str!("../palettes/catalogs.gpl");
/// Katalog domyślny; jego kody są bez przedrostka (zgodność ze starszymi projektami i ustawieniami).
pub const DEFAULT_CATALOG: &str = "Madeira Polyneon";

/// Katalog nici jednej firmy / serii.
#[derive(Clone, Debug)]
pub struct Catalog {
    pub name: String,
    pub threads: Vec<Thread>,
}

/// Katalog z pliku .gpl: nazwa z linii „Name:” (bez „Ink/Stitch: ”), inaczej `fallback`.
/// Kody dostają przedrostek nazwy katalogu („Isacord Polyester 0015”) — numery różnych firm się powtarzają.
/// Powtórzone kody w jednym katalogu: zostaje pierwszy.
pub fn catalog_from_gpl(text: &str, fallback: &str) -> Catalog {
    let name = text.lines().find_map(|l| l.strip_prefix("Name:")).map(|n| n.trim().trim_start_matches("Ink/Stitch:").trim().to_string())
        .filter(|n| !n.is_empty()).unwrap_or_else(|| fallback.to_string());
    let mut seen = std::collections::HashSet::new();
    let threads = parse_gpl(text).into_iter()
        .map(|t| Thread { code: if name == DEFAULT_CATALOG { t.code } else { format!("{name} {}", t.code) }, ..t })
        .filter(|t| seen.insert(t.code.clone()))
        .collect();
    Catalog { name, threads }
}

/// Wszystkie katalogi: Madeira Polyneon, wbudowane, potem pliki .gpl z `user_dir` (ten sam tytuł zastępuje wbudowany).
pub fn catalogs(user_dir: Option<&std::path::Path>) -> Vec<Catalog> {
    let mut all = vec![Catalog { name: DEFAULT_CATALOG.into(), threads: polyneon() }];
    let mut chunk = String::new();
    for line in BUNDLED_GPL.lines().chain(std::iter::once("GIMP Palette")) {
        if line.trim() == "GIMP Palette" && !chunk.is_empty() {
            all.push(catalog_from_gpl(&chunk, "?"));
            chunk.clear();
        }
        chunk.push_str(line);
        chunk.push('\n');
    }
    all.retain(|c| !c.threads.is_empty());
    let mut files: Vec<_> = user_dir.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten()
        .map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("gpl"))).collect();
    files.sort();
    for p in files {
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let c = catalog_from_gpl(&text, &p.file_stem().unwrap_or_default().to_string_lossy());
        if c.threads.is_empty() {
            continue;
        }
        all.retain(|o| o.name != c.name);
        all.push(c);
    }
    all
}

/// Format GIMP Palette: "R G B  Nazwa ... Numer" (numer to ostatnie słowo).
pub fn parse_gpl(text: &str) -> Vec<Thread> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let r = parts.next()?.parse().ok()?;
            let g = parts.next()?.parse().ok()?;
            let b = parts.next()?.parse().ok()?;
            let rest: Vec<&str> = parts.collect();
            let (code, name) = rest.split_last()?;
            Some(Thread { rgb: [r, g, b], name: name.join(" "), code: code.to_string() })
        })
        .collect()
}

/// Paleta nici Brother zapisywana w bloku PEC (indeksy 1..=64).
pub const PEC_PALETTE: [[u8; 3]; 64] = [
    [14, 31, 124], [10, 85, 163], [0, 135, 119], [75, 107, 175], [237, 23, 31], [209, 92, 0],
    [145, 54, 151], [228, 154, 203], [145, 95, 172], [158, 214, 125], [232, 169, 0],
    [254, 186, 53], [255, 255, 0], [112, 188, 31], [186, 152, 0], [168, 168, 168],
    [125, 111, 0], [255, 255, 179], [79, 85, 86], [0, 0, 0], [11, 61, 145], [119, 1, 118],
    [41, 49, 51], [42, 19, 1], [246, 74, 138], [178, 118, 36], [252, 187, 197], [254, 55, 15],
    [240, 240, 240], [106, 28, 138], [168, 221, 196], [37, 132, 187], [254, 179, 67],
    [255, 243, 107], [208, 166, 96], [209, 84, 0], [102, 186, 73], [19, 74, 70],
    [135, 135, 135], [216, 204, 198], [67, 86, 7], [253, 217, 222], [249, 147, 188],
    [0, 56, 34], [178, 175, 212], [104, 106, 176], [239, 227, 185], [247, 56, 102],
    [181, 75, 100], [19, 43, 26], [199, 1, 86], [254, 158, 50], [168, 222, 235],
    [0, 103, 62], [78, 41, 144], [47, 126, 32], [255, 204, 204], [255, 217, 17],
    [9, 91, 166], [240, 249, 112], [227, 243, 91], [255, 153, 0], [255, 240, 141],
    [255, 200, 200],
];

/// Indeks PEC (1..=64) najbliższy danemu kolorowi.
pub fn nearest_pec(rgb: [u8; 3]) -> u8 {
    nearest(rgb, PEC_PALETTE.iter().copied()) as u8 + 1
}

/// Indeks najbliższego koloru wg odległości w przestrzeni Lab.
pub fn nearest(rgb: [u8; 3], palette: impl Iterator<Item = [u8; 3]>) -> usize {
    let target = to_lab(rgb);
    palette
        .enumerate()
        .map(|(i, c)| (i, dist2(target, to_lab(c))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

pub fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

pub fn to_lab(rgb: [u8; 3]) -> [f32; 3] {
    let lin = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let (r, g, b) = (lin(rgb[0]), lin(rgb[1]), lin(rgb[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalogs_have_unique_prefixed_codes() {
        let all = catalogs(None);
        assert!(all.len() > 60, "{}", all.len());
        assert_eq!(all[0].name, DEFAULT_CATALOG);
        assert!(all[0].threads.iter().any(|t| t.code == "1800"));
        let isa = all.iter().find(|c| c.name == "Isacord Polyester").expect("Isacord");
        assert!(isa.threads.iter().any(|t| t.code == "Isacord Polyester 0015"));
        let mut seen = std::collections::HashSet::new();
        for c in &all {
            for t in &c.threads {
                assert!(seen.insert(&t.code), "powtórzony kod {}", t.code);
            }
        }
    }
}
