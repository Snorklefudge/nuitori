//! Analiza kształtów (masek): spójne składowe, transformata odległości, szkielet.
//! Na tym: wypełnienie konturowe (rzędy wzdłuż brzegu) i satyna wzdłuż szkieletu (napisy, wąskie elementy).

use crate::fill::{resample, tatami, FillParams, PathBuilder};
use crate::fill::Mask;
use std::collections::HashMap;

/// Spójne składowe (8-sąsiedztwo) jako osobne maski przycięte do swoich prostokątów.
pub fn components(mask: &Mask) -> Vec<Mask> {
    let (w, h) = (mask.w, mask.h);
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !mask.data[start] || seen[start] {
            continue;
        }
        let mut pix = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            pix.push(i);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if mask.data[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if pix.len() < 4 {
            continue;
        }
        let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut m = Mask::new(cw, ch, mask.ppm);
        m.ox = mask.ox + x0 as f32 / mask.ppm;
        m.oy = mask.oy + y0 as f32 / mask.ppm;
        for i in pix {
            m.data[(i / w - y0) * cw + (i % w - x0)] = true;
        }
        out.push(m);
    }
    out
}

/// Odległość (mm) każdego piksela maski od brzegu (chamfer 3-4, poza maską = 0).
pub fn distance(mask: &Mask) -> Vec<f32> {
    let (w, h) = (mask.w as isize, mask.h as isize);
    let big = f32::MAX / 4.0;
    let mut d: Vec<f32> = mask.data.iter().map(|&b| if b { big } else { 0.0 }).collect();
    let at = |d: &Vec<f32>, x: isize, y: isize| if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { d[(y * w + x) as usize] };
    let s2 = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if d[i] > 0.0 {
                let v = (at(&d, x - 1, y) + 1.0).min(at(&d, x, y - 1) + 1.0).min(at(&d, x - 1, y - 1) + s2).min(at(&d, x + 1, y - 1) + s2);
                d[i] = d[i].min(v);
            }
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = (y * w + x) as usize;
            if d[i] > 0.0 {
                let v = (at(&d, x + 1, y) + 1.0).min(at(&d, x, y + 1) + 1.0).min(at(&d, x + 1, y + 1) + s2).min(at(&d, x - 1, y + 1) + s2);
                d[i] = d[i].min(v);
            }
        }
    }
    // Środek piksela brzegowego leży ~0.5 px od krawędzi.
    d.iter().map(|&v| if v > 0.0 { (v - 0.5) / mask.ppm } else { 0.0 }).collect()
}

/// Dzieli kształt na część grubą (szerszą niż `max_w` mm, z otoczką) i cienką (reszta).
/// Gruba = otwarcie morfologiczne promieniem max_w/2 liczone po odległości od brzegu.
pub fn split_thick(mask: &Mask, max_w: f32) -> (Mask, Mask) {
    let (w, h) = (mask.w as isize, mask.h as isize);
    let r = max_w / 2.0;
    let core: Vec<bool> = distance(mask).into_iter().map(|d| d >= r).collect();
    let mut thick = Mask { data: vec![false; mask.data.len()], ..mask.clone() };
    let mut thin = mask.clone();
    if !core.contains(&true) {
        return (thick, thin);
    }
    // Odległość (px) do najbliższego piksela rdzenia; poza obrazem = daleko.
    let big = f32::MAX / 4.0;
    let mut d: Vec<f32> = core.iter().map(|&c| if c { 0.0 } else { big }).collect();
    let at = |d: &Vec<f32>, x: isize, y: isize| if x < 0 || y < 0 || x >= w || y >= h { big } else { d[(y * w + x) as usize] };
    let s2 = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let v = (at(&d, x - 1, y) + 1.0).min(at(&d, x, y - 1) + 1.0).min(at(&d, x - 1, y - 1) + s2).min(at(&d, x + 1, y - 1) + s2);
            d[i] = d[i].min(v);
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = (y * w + x) as usize;
            let v = (at(&d, x + 1, y) + 1.0).min(at(&d, x, y + 1) + 1.0).min(at(&d, x + 1, y + 1) + s2).min(at(&d, x - 1, y + 1) + s2);
            d[i] = d[i].min(v);
        }
    }
    let reach = r * mask.ppm + 1.0;
    for i in 0..mask.data.len() {
        if mask.data[i] && d[i] <= reach {
            thick.data[i] = true;
            thin.data[i] = false;
        }
    }
    (thick, thin)
}

/// Wkleja wycięty kawałek (z `components`) z powrotem do maski `dst`.
pub fn paste(dst: &mut Mask, part: &Mask) {
    let dx = ((part.ox - dst.ox) * dst.ppm).round() as isize;
    let dy = ((part.oy - dst.oy) * dst.ppm).round() as isize;
    for y in 0..part.h {
        for x in 0..part.w {
            let (tx, ty) = (x as isize + dx, y as isize + dy);
            if part.data[y * part.w + x] && tx >= 0 && ty >= 0 && (tx as usize) < dst.w && (ty as usize) < dst.h {
                dst.data[ty as usize * dst.w + tx as usize] = true;
            }
        }
    }
}

// ---------------- wypełnienie konturowe ----------------

/// Rzędy biegnące równolegle do brzegu (jak warstwice), co `spacing` mm, od zewnątrz do środka.
/// Podkład obrysowy: ścieg prosty wzdłuż brzegów `inset` mm do środka.
pub fn edge_run(mask: &Mask, inset: f32, path: &mut PathBuilder) {
    let dist = distance(mask);
    let mut lines: Vec<_> = iso_lines(mask, &dist, inset).into_iter().filter(|l| poly_len(l) > 1.0).collect();
    // Najbliższy obrys najpierw, od punktu najbliższego igle; przejście wewnątrz kształtu ściegami (zakryje je wierzch), nie obcięciem.
    while !lines.is_empty() {
        let here = path.pos().unwrap_or((0.0, 0.0));
        let near = |l: &[(f32, f32)]| (0..l.len()).min_by(|&a, &b| dist2(l[a], here).total_cmp(&dist2(l[b], here))).unwrap();
        let i = (0..lines.len()).min_by(|&a, &b| dist2(lines[a][near(&lines[a])], here).total_cmp(&dist2(lines[b][near(&lines[b])], here))).unwrap();
        let mut l = lines.swap_remove(i);
        if dist2(l[0], *l.last().unwrap()) < 0.01 {
            l.pop();
            let k = near(&l).min(l.len() - 1);
            l.rotate_left(k);
            l.push(l[0]);
        }
        if path.pos().is_some() && crate::fill::in_mask(mask, here, l[0]) {
            for &(x, y) in &resample(&[here, l[0]], 2.0)[1..] {
                path.stitch(x, y);
            }
        }
        crate::fill::running(&l, 2.0, path);
    }
}

/// Przejście wewnątrz własnego kształtu ściegami zamiast obcięcia: po miejscach jeszcze nieszytych (zakryją je następne linie),
/// po gotowych tylko kawałek. Gdy się nie da, igła zostaje na miejscu i decyduje `PathBuilder::go`.
fn travel(mask: &Mask, dist: &[f32], covered: &Mask, to: (f32, f32), path: &mut PathBuilder) {
    let Some(here) = path.pos().filter(|h| dist2(*h, to) > crate::fill::MAX_TRAVEL_STITCH.powi(2)) else { return };
    let way = crate::route::route(here, to, |x, y| {
        if !mask.get_mm(x, y) {
            return 0.0;
        }
        let k = ((y - mask.oy) * mask.ppm) as usize * mask.w + ((x - mask.ox) * mask.ppm) as usize;
        match dist[k] {
            d if d < 0.4 => 2.5,
            _ if !covered.data[k] => 1.0,
            d if d <= 0.9 => 2.0,
            _ => crate::route::VISIBLE,
        }
    });
    for (x, y) in way.iter().flat_map(|w| resample(w, 2.0).into_iter().skip(1)) {
        path.stitch(x, y);
    }
}

pub fn contour(mask: &Mask, spacing: f32, len: f32, path: &mut PathBuilder) {
    let dist = distance(mask);
    let max = dist.iter().copied().fold(0.0, f32::max);
    // Krótszy ścieg, żeby nie ścinać zakrętów warstwic.
    let len = len.min(1.8);
    let mut covered = Mask { data: vec![false; mask.data.len()], ..mask.clone() };
    let mut lines: Vec<(usize, Vec<(f32, f32)>)> = std::iter::successors(Some(spacing / 2.0), |l| Some(l + spacing)).take_while(|l| *l < max).enumerate()
        .flat_map(|(n, level)| iso_lines(mask, &dist, level).into_iter().filter(|l| poly_len(l) > 1.0).map(move |l| (n, l)))
        .collect();
    // Najbliższa nieszyta linia, niezależnie od poziomu: odnoga kształtu szyta do końca, dopiero potem następna
    // (poziom po poziomie igła skakała między odnogami przy każdej warstwicy). Start od brzegu, zamknięte pętle od punktu przy igle.
    let mut first = true;
    while !lines.is_empty() {
        let here = path.pos().unwrap_or((0.0, 0.0));
        let near = |l: &[(f32, f32)]| {
            let closed = dist2(l[0], l[l.len() - 1]) < 0.01;
            let step = if closed { 1 } else { l.len() - 1 };
            (0..l.len()).step_by(step).map(|k| (dist2(l[k], here), k)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
        };
        // Przy podobnej odległości najpierw linia bliżej brzegu, żeby nie zostawiać jej na powrót.
        let (_, _, i, k) = lines.iter().enumerate().filter(|(_, l)| !first || l.0 == lines[0].0)
            .map(|(i, (n, l))| { let (d, k) = near(l); ((d.sqrt() / 0.1) as u32, *n, i, k) })
            .min().unwrap();
        let mut l = lines.remove(i).1;
        if dist2(l[0], *l.last().unwrap()) < 0.01 {
            l.pop();
            let k = k.min(l.len() - 1);
            l.rotate_left(k);
            l.push(l[0]);
        } else if k != 0 {
            l.reverse();
        }
        let pts = resample(&l, len);
        if !std::mem::take(&mut first) {
            travel(mask, &dist, &covered, pts[0], path);
        }
        path.go(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            path.stitch(x, y);
        }
        for w in pts.windows(2) {
            stamp(&mut covered, w[0], w[1], spacing * 0.6);
        }
    }
    // Dopełnienie: szpary na „grzbietach”, gdzie spotykają się warstwice z przeciwnych stron.
    let gaps = Mask { data: mask.data.iter().zip(&covered.data).map(|(&m, &c)| m && !c).collect(), ..mask.clone() };
    let r = (0.4 * mask.ppm).ceil() as isize;
    let mut comps: Vec<Mask> = components(&gaps).into_iter()
        .filter(|c| c.data.iter().filter(|&&b| b).count() as f32 / (c.ppm * c.ppm) >= 0.15).collect();
    while !comps.is_empty() {
        let here = path.pos().unwrap_or((0.0, 0.0));
        let mid = |c: &Mask| (c.ox + c.w as f32 / c.ppm / 2.0, c.oy + c.h as f32 / c.ppm / 2.0);
        let i = (0..comps.len()).min_by(|&a, &b| dist2(mid(&comps[a]), here).total_cmp(&dist2(mid(&comps[b]), here))).unwrap();
        let comp = comps.swap_remove(i);
        // Do najbliższego punktu szpary; dalej prowadzi już tatami.
        let to = (0..comp.data.len()).filter(|&k| comp.data[k])
            .map(|k| (comp.ox + ((k % comp.w) as f32 + 0.5) / comp.ppm, comp.oy + ((k / comp.w) as f32 + 0.5) / comp.ppm))
            .min_by(|a, b| dist2(*a, here).total_cmp(&dist2(*b, here)));
        if let Some(to) = to {
            travel(mask, &dist, &covered, to, path);
        }
        // Szparę poszerzamy o 0.4 mm (w obrębie kształtu), żeby rzędy tatami miały długość.
        // Maska tylko wielkości szpary: szpar bywają tysiące.
        let (ox, oy) = (((comp.ox - mask.ox) * mask.ppm).round() as isize, ((comp.oy - mask.oy) * mask.ppm).round() as isize);
        let (x0, y0) = ((ox - r).max(0), (oy - r).max(0));
        let (x1, y1) = ((ox + comp.w as isize + r).min(mask.w as isize), (oy + comp.h as isize + r).min(mask.h as isize));
        let mut fill = Mask::new((x1 - x0) as usize, (y1 - y0) as usize, mask.ppm);
        (fill.ox, fill.oy) = (mask.ox + x0 as f32 / mask.ppm, mask.oy + y0 as f32 / mask.ppm);
        for y in 0..comp.h as isize {
            for x in 0..comp.w as isize {
                if !comp.data[y as usize * comp.w + x as usize] {
                    continue;
                }
                for fy in (oy + y - r).max(y0)..(oy + y + r + 1).min(y1) {
                    for fx in (ox + x - r).max(x0)..(ox + x + r + 1).min(x1) {
                        fill.data[(fy - y0) as usize * fill.w + (fx - x0) as usize] |= mask.data[fy as usize * mask.w + fx as usize];
                    }
                }
            }
        }
        tatami(&fill, FillParams { angle_deg: 45.0, spacing, stitch_len: len, ..Default::default() }, path);
    }
}

/// Zaznacza w masce koło o promieniu `r` mm przesuwane wzdłuż odcinka a–b.
fn stamp(m: &mut Mask, a: (f32, f32), b: (f32, f32), r: f32) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) * m.ppm).ceil().max(1.0) as usize;
    let rp = (r * m.ppm).ceil() as isize;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let (cx, cy) = (((a.0 + (b.0 - a.0) * t) - m.ox) * m.ppm, ((a.1 + (b.1 - a.1) * t) - m.oy) * m.ppm);
        for dy in -rp..=rp {
            for dx in -rp..=rp {
                let (x, y) = (cx as isize + dx, cy as isize + dy);
                if x >= 0 && y >= 0 && (x as usize) < m.w && (y as usize) < m.h && ((dx * dx + dy * dy) as f32) <= (r * m.ppm).powi(2) {
                    m.data[y as usize * m.w + x as usize] = true;
                }
            }
        }
    }
}

fn poly_len(l: &[(f32, f32)]) -> f32 {
    l.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum()
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// Linie poziomicy `level` (marching squares), połączone w łamane, w mm.
pub(crate) fn iso_lines(mask: &Mask, dist: &[f32], level: f32) -> Vec<Vec<(f32, f32)>> {
    let (w, h) = (mask.w as isize, mask.h as isize);
    let val = |x: isize, y: isize| if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { dist[(y * w + x) as usize] };
    let s = 1.0 / mask.ppm;
    let to_mm = |x: f32, y: f32| (mask.ox + (x + 0.5) * s, mask.oy + (y + 0.5) * s);
    // Krawędź siatki: (x, y, 0 = pozioma do x+1, 1 = pionowa do y+1).
    let key = |x: isize, y: isize, o: isize| (((y + 2) * (w + 4) + (x + 2)) * 2 + o) as u64;
    let mut segs: Vec<(u64, u64, (f32, f32), (f32, f32))> = Vec::new();
    for y in -1..h {
        for x in -1..w {
            let (a, b, c, d) = (val(x, y), val(x + 1, y), val(x + 1, y + 1), val(x, y + 1));
            let idx = (a > level) as u8 | ((b > level) as u8) << 1 | ((c > level) as u8) << 2 | ((d > level) as u8) << 3;
            if idx == 0 || idx == 15 {
                continue;
            }
            let lerp = |p: f32, q: f32| ((level - p) / (q - p)).clamp(0.0, 1.0);
            let (xf, yf) = (x as f32, y as f32);
            let top = (key(x, y, 0), to_mm(xf + lerp(a, b), yf));
            let right = (key(x + 1, y, 1), to_mm(xf + 1.0, yf + lerp(b, c)));
            let bottom = (key(x, y + 1, 0), to_mm(xf + lerp(d, c), yf + 1.0));
            let left = (key(x, y, 1), to_mm(xf, yf + lerp(a, d)));
            let pairs: &[(_, _)] = match idx {
                1 | 14 => &[(left, top)],
                2 | 13 => &[(top, right)],
                3 | 12 => &[(left, right)],
                4 | 11 => &[(right, bottom)],
                6 | 9 => &[(top, bottom)],
                7 | 8 => &[(left, bottom)],
                5 => &[(left, top), (right, bottom)],
                10 => &[(top, right), (left, bottom)],
                _ => &[],
            };
            for (p, q) in pairs {
                segs.push((p.0, q.0, p.1, q.1));
            }
        }
    }
    // Łączenie odcinków przez wspólne krawędzie.
    let mut by_edge: HashMap<u64, Vec<usize>> = HashMap::new();
    for (i, s) in segs.iter().enumerate() {
        by_edge.entry(s.0).or_default().push(i);
        by_edge.entry(s.1).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut lines = Vec::new();
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut line = vec![segs[start].2, segs[start].3];
        // W obie strony od odcinka startowego.
        for forward in [true, false] {
            let mut edge = if forward { segs[start].1 } else { segs[start].0 };
            while let Some(&next) = by_edge.get(&edge).and_then(|v| v.iter().find(|&&j| !used[j])) {
                used[next] = true;
                let s = segs[next];
                let (pt, other) = if s.0 == edge { (s.3, s.1) } else { (s.2, s.0) };
                if forward { line.push(pt) } else { line.insert(0, pt) }
                edge = other;
            }
        }
        if line.len() >= 3 {
            lines.push(line);
        }
    }
    lines
}

// ---------------- satyna po szkielecie ----------------

/// Największa odległość od brzegu (mm) = połowa najszerszego miejsca.
pub fn max_half_width(mask: &Mask) -> f32 {
    distance(mask).into_iter().fold(0.0, f32::max)
}

/// Satyna wzdłuż szkieletu kształtu; szerokość z lokalnej odległości od brzegu.
pub fn satin_region(mask: &Mask, pull_comp: f32, underlay: crate::fill::Underlay, path: &mut PathBuilder) {
    order_columns(satin_columns(mask), pull_comp, underlay, path);
}

/// Kolumny satyny kształtu: osie szkieletu jako (x, y, pół szerokości) w mm.
pub fn satin_columns(mask: &Mask) -> Vec<Vec<(f32, f32, f32)>> {
    let dist = distance(mask);
    let skel = thin(mask);
    let (w, h) = (mask.w as isize, mask.h as isize);
    let on = |x: isize, y: isize| x >= 0 && y >= 0 && x < w && y < h && skel[(y * w + x) as usize];
    let nbrs = |x: isize, y: isize| {
        let mut v = Vec::with_capacity(8);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx != 0 || dy != 0) && on(x + dx, y + dy) {
                    v.push((x + dx, y + dy));
                }
            }
        }
        v
    };
    // Liczba przejść tło→szkielet wokół piksela: 1 = koniec, 2 = linia, 3+ = rozwidlenie.
    let degree = |x: isize, y: isize| {
        let ring = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
        let p: Vec<bool> = ring.iter().map(|&(dx, dy)| on(x + dx, y + dy)).collect();
        (0..8).filter(|&i| !p[i] && p[(i + 1) % 8]).count()
    };

    // Gałęzie: od końców/rozwidleń do kolejnych końców/rozwidleń.
    let idx = |x: isize, y: isize| (y * w + x) as usize;
    let mut visited_edge: std::collections::HashSet<(usize, usize)> = Default::default();
    let mut branches: Vec<(Vec<(isize, isize)>, bool, bool)> = Vec::new(); // (piksele, start=koniec, meta=koniec)
    let nodes: Vec<(isize, isize)> =
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| on(x, y) && degree(x, y) != 2).collect();
    let trace = |start: (isize, isize), first: (isize, isize), visited_edge: &mut std::collections::HashSet<(usize, usize)>| {
        let mut b = vec![start, first];
        visited_edge.insert((idx(start.0, start.1), idx(first.0, first.1)));
        visited_edge.insert((idx(first.0, first.1), idx(start.0, start.1)));
        let (mut prev, mut cur) = (start, first);
        while degree(cur.0, cur.1) == 2 {
            // Pomijamy piksele sąsiadujące z poprzednim (schodki), chyba że nie ma innych.
            let cand: Vec<(isize, isize)> = nbrs(cur.0, cur.1).into_iter().filter(|n| *n != prev && !b.contains(n)).collect();
            let Some(&next) = cand.iter().find(|n| (n.0 - prev.0).abs().max((n.1 - prev.1).abs()) > 1).or(cand.first()) else { break };
            visited_edge.insert((idx(cur.0, cur.1), idx(next.0, next.1)));
            visited_edge.insert((idx(next.0, next.1), idx(cur.0, cur.1)));
            b.push(next);
            (prev, cur) = (cur, next);
        }
        b
    };
    for &n in &nodes {
        for m in nbrs(n.0, n.1) {
            if visited_edge.contains(&(idx(n.0, n.1), idx(m.0, m.1))) {
                continue;
            }
            let b = trace(n, m, &mut visited_edge);
            let (s, e) = (b[0], *b.last().unwrap());
            branches.push((b, degree(s.0, s.1) <= 1, degree(e.0, e.1) <= 1));
        }
    }
    // Pętle bez końców (np. litera O). Piksele pominięte na schodkach leżą obok śladu —
    // liczą się jako odwiedzone, inaczej każdy startowałby nową, prawie pełną pętlę.
    let mut seen = vec![false; (w * h) as usize];
    let mark = |b: &[(isize, isize)], seen: &mut Vec<bool>| {
        for &(x, y) in b {
            seen[idx(x, y)] = true;
            for n in nbrs(x, y) {
                seen[idx(n.0, n.1)] = true;
            }
        }
    };
    for (b, _, _) in &branches {
        mark(b, &mut seen);
    }
    for y in 0..h {
        for x in 0..w {
            if !on(x, y) || degree(x, y) != 2 || seen[idx(x, y)] {
                continue;
            }
            let first = nbrs(x, y)[0];
            let mut b = trace((x, y), first, &mut visited_edge);
            mark(&b, &mut seen);
            let end = *b.last().unwrap();
            // Zamykamy tylko, gdy ślad faktycznie wrócił do początku.
            if (end.0 - x).abs().max((end.1 - y).abs()) <= 2 {
                b.push((x, y));
            }
            if b.len() > 2 {
                branches.push((b, false, false));
            }
        }
    }
    // Bez dublowania: każdy piksel szkieletu należy do jednej kolumny. Na schodkach szkieletu fałszywe „końce”
    // startują ślady po tych samych pikselach; zostają tylko ich niepokryte kawałki (najdłuższe gałęzie najpierw).
    branches.sort_by_key(|b| std::cmp::Reverse(b.0.len()));
    let mut taken = vec![false; (w * h) as usize];
    let mut unique = Vec::new();
    for (b, s_end, e_end) in branches {
        let free: Vec<bool> = b.iter().map(|&(x, y)| !taken[idx(x, y)]).collect();
        let mut i = 0;
        while i < b.len() {
            if !free[i] {
                i += 1;
                continue;
            }
            let j = (i..b.len()).find(|&k| !free[k]).unwrap_or(b.len());
            // Kawałek z jednym pikselem zakładki na styku z zajętymi (ciągłość satyny).
            let (a, z) = (i.saturating_sub(1), (j + 1).min(b.len()));
            if j - i >= 3 {
                unique.push((b[a..z].to_vec(), s_end && i == 0, e_end && j == b.len()));
            }
            i = j;
        }
        for &(x, y) in &b {
            taken[idx(x, y)] = true;
        }
    }
    let mut branches = unique;
    if branches.is_empty() {
        return Vec::new();
    }

    // Krótkie „ostrogi” z cieniowania szkieletu — wyrzucamy, jeśli są inne gałęzie.
    let px = 1.0 / mask.ppm;
    let d_at = |p: (isize, isize)| dist[idx(p.0, p.1)];
    if branches.len() > 1 {
        branches.retain(|(b, s_end, e_end)| {
            let len = b.len() as f32 * px;
            let maxd = b.iter().map(|&p| d_at(p)).fold(0.0, f32::max);
            !((*s_end || *e_end) && len < maxd * 2.5)
        });
    }

    let cols: Vec<Vec<(f32, f32, f32)>> = branches
        .iter()
        .map(|(b, s_end, e_end)| {
            let mut pts: Vec<(f32, f32, f32)> = b
                .iter()
                .map(|&(x, y)| (mask.ox + (x as f32 + 0.5) * px, mask.oy + (y as f32 + 0.5) * px, d_at((x, y))))
                .collect();
            // Przy rozwidleniach odległość od brzegu rośnie (węzeł jest szerszy niż ramiona):
            // ograniczamy szerokość do typowej dla gałęzi, inaczej końce rozlewają się w wachlarz.
            let mut ds: Vec<f32> = pts.iter().map(|p| p.2).collect();
            ds.sort_by(f32::total_cmp);
            let cap = ds[ds.len() / 2] * 1.15;
            for p in &mut pts {
                p.2 = p.2.min(cap);
            }
            smooth(&mut pts, 3);
            // Wydłuż końce do brzegu kształtu.
            // Koniec wolny: zwężenie do brzegu. Koniec w rozwidleniu: zakładka na sąsiednią kolumnę
            // (pełną szerokością), inaczej na styku pod kątem zostaje klin gołego materiału.
            let closed = !*s_end && !*e_end && b.first() == b.last();
            if pts.len() > 2 && !closed {
                let e = if *s_end { extend(pts[0], pts[2]) } else { overlap(pts[0], pts[2]) };
                pts.insert(0, e);
                let n = pts.len();
                let e = if *e_end { extend(pts[n - 1], pts[n - 3]) } else { overlap(pts[n - 1], pts[n - 3]) };
                pts.push(e);
            }
            pts
        })
        .collect();
    cols
}

/// Kolejność kolumn w sieci (węzły = skupiska końców kolumn). Z węzła boczne gałęzie idą „tam i z powrotem”:
/// przejście ściegiem po osi na koniec gałęzi, a satyna wraca do węzła i to przejście zakrywa. Ostatnia
/// (najdłuższa) gałąź jest szyta dalej. Obcięcie tylko między rozłącznymi częściami sieci.
fn order_columns(cols: Vec<Vec<(f32, f32, f32)>>, pull_comp: f32, underlay: crate::fill::Underlay, path: &mut PathBuilder) {
    const JOIN: f32 = 2.0;
    let mut nodes: Vec<(f32, f32)> = Vec::new();
    let mut node_of = |p: (f32, f32)| {
        nodes.iter().position(|n| (n.0 - p.0).hypot(n.1 - p.1) <= JOIN).unwrap_or_else(|| {
            nodes.push(p);
            nodes.len() - 1
        })
    };
    let ends: Vec<(usize, usize)> = cols.iter().map(|c| {
        let (a, b) = (c[0], c[c.len() - 1]);
        (node_of((a.0, a.1)), node_of((b.0, b.1)))
    }).collect();
    let len = |c: &[(f32, f32, f32)]| c.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f32>();
    let mut g = Graph { cols: &cols, ends: &ends, used: vec![false; cols.len()], pull_comp, underlay };
    loop {
        let here = path.pos().unwrap_or((0.0, 0.0));
        let start = (0..cols.len()).filter(|&i| !g.used[i])
            .flat_map(|i| [(ends[i].0, cols[i][0]), (ends[i].1, cols[i][cols[i].len() - 1])])
            .min_by(|a, b| dist2((a.1.0, a.1.1), here).total_cmp(&dist2((b.1.0, b.1.1), here)));
        let Some((mut node, _)) = start else { break };
        // Z węzła: boczne gałęzie z powrotem, najdłuższa dalej.
        loop {
            let mut inc: Vec<usize> = g.incident(node);
            if inc.is_empty() {
                break;
            }
            inc.sort_by(|&a, &b| len(&cols[a]).total_cmp(&len(&cols[b])));
            let last = inc.pop().unwrap();
            for c in inc {
                if !g.used[c] {
                    g.out_and_back(node, c, path);
                }
            }
            if g.used[last] {
                continue;
            }
            g.used[last] = true;
            let (c, other) = g.oriented(last, node);
            satin_column(&c, pull_comp, underlay, path);
            node = other;
        }
    }
}

struct Graph<'a> {
    cols: &'a [Vec<(f32, f32, f32)>],
    ends: &'a [(usize, usize)],
    used: Vec<bool>,
    pull_comp: f32,
    underlay: crate::fill::Underlay,
}

impl Graph<'_> {
    fn incident(&self, node: usize) -> Vec<usize> {
        (0..self.cols.len()).filter(|&i| !self.used[i] && (self.ends[i].0 == node || self.ends[i].1 == node)).collect()
    }

    /// Kolumna skierowana od węzła `from` i węzeł na jej drugim końcu.
    fn oriented(&self, i: usize, from: usize) -> (Vec<(f32, f32, f32)>, usize) {
        let mut c = self.cols[i].clone();
        if self.ends[i].0 == from {
            (c, self.ends[i].1)
        } else {
            c.reverse();
            (c, self.ends[i].0)
        }
    }

    /// Przejście po osi kolumny na jej drugi koniec, tam (rekurencyjnie) dalsze gałęzie, satyna z powrotem do `from`.
    fn out_and_back(&mut self, from: usize, i: usize, path: &mut PathBuilder) {
        self.used[i] = true;
        let (c, other) = self.oriented(i, from);
        if other == from {
            // Pętla wraca sama.
            satin_column(&c, self.pull_comp, self.underlay, path);
            return;
        }
        let axis: Vec<(f32, f32)> = c.iter().map(|p| (p.0, p.1)).collect();
        let pts = crate::fill::resample(&axis, 2.0);
        path.go(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            path.stitch(x, y);
        }
        for j in self.incident(other) {
            if !self.used[j] {
                self.out_and_back(other, j, path);
            }
        }
        let mut back = c;
        back.reverse();
        satin_column(&back, self.pull_comp, self.underlay, path);
    }
}

/// Punkt przedłużający kolumnę od `end` w kierunku od `inner`, o lokalną połowę szerokości.
fn extend(end: (f32, f32, f32), inner: (f32, f32, f32)) -> (f32, f32, f32) {
    let (dx, dy) = (end.0 - inner.0, end.1 - inner.1);
    let l = dx.hypot(dy).max(1e-6);
    let k = end.2 * 0.8;
    (end.0 + dx / l * k, end.1 + dy / l * k, end.2 * 0.5)
}

/// Przedłużenie końca w rozwidleniu o połowę szerokości, bez zwężania.
fn overlap(end: (f32, f32, f32), inner: (f32, f32, f32)) -> (f32, f32, f32) {
    let (dx, dy) = (end.0 - inner.0, end.1 - inner.1);
    let l = dx.hypot(dy).max(1e-6);
    (end.0 + dx / l * end.2, end.1 + dy / l * end.2, end.2)
}

fn smooth(pts: &mut [(f32, f32, f32)], r: usize) {
    let src = pts.to_vec();
    let n = src.len();
    for i in 0..n {
        let (a, b) = (i.saturating_sub(r), (i + r).min(n - 1));
        let k = (b - a + 1) as f32;
        let s = src[a..=b].iter().fold((0.0, 0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1, s.2 + p.2));
        pts[i] = (s.0 / k, s.1 / k, s.2 / k);
    }
}

/// Kolumna satyny o zmiennej szerokości (punkt szkieletu + połowa szerokości) — wspólna satyna z fill.rs.
fn satin_column(c: &[(f32, f32, f32)], pull_comp: f32, underlay: crate::fill::Underlay, path: &mut PathBuilder) {
    let line: Vec<(f32, f32)> = c.iter().map(|p| (p.0, p.1)).collect();
    let widths: Vec<f32> = c.iter().map(|p| (p.2 * 2.0).max(0.6)).collect();
    crate::fill::satin_var(&line, &widths, pull_comp, underlay, None, path);
}

/// Szkieletyzacja Zhang–Suen.
fn thin(mask: &Mask) -> Vec<bool> {
    let (w, h) = (mask.w as isize, mask.h as isize);
    let mut img = mask.data.clone();
    let get = |img: &Vec<bool>, x: isize, y: isize| x >= 0 && y >= 0 && x < w && y < h && img[(y * w + x) as usize];
    loop {
        let mut changed = false;
        for step in 0..2 {
            let mut del = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    if !get(&img, x, y) {
                        continue;
                    }
                    let p = [
                        get(&img, x, y - 1),
                        get(&img, x + 1, y - 1),
                        get(&img, x + 1, y),
                        get(&img, x + 1, y + 1),
                        get(&img, x, y + 1),
                        get(&img, x - 1, y + 1),
                        get(&img, x - 1, y),
                        get(&img, x - 1, y - 1),
                    ];
                    let b = p.iter().filter(|&&v| v).count();
                    let a = (0..8).filter(|&i| !p[i] && p[(i + 1) % 8]).count();
                    let ok = if step == 0 {
                        !(p[0] && p[2] && p[4]) && !(p[2] && p[4] && p[6])
                    } else {
                        !(p[0] && p[2] && p[6]) && !(p[0] && p[4] && p[6])
                    };
                    if (2..=6).contains(&b) && a == 1 && ok {
                        del.push((y * w + x) as usize);
                    }
                }
            }
            changed |= !del.is_empty();
            for i in del {
                img[i] = false;
            }
        }
        if !changed {
            return img;
        }
    }
}
