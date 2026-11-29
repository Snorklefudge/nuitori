//! Analiza kształtów (masek): spójne składowe, transformata odległości, szkielet.
//! Na tym: wypełnienie konturowe (rzędy wzdłuż brzegu) i satyna wzdłuż szkieletu (napisy, wąskie elementy).

use crate::fill::{resample, tatami, FillParams, PathBuilder, SATIN_MAX_W};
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

// ---------------- wypełnienie konturowe ----------------

/// Rzędy biegnące równolegle do brzegu (jak warstwice), co `spacing` mm, od zewnątrz do środka.
pub fn contour(mask: &Mask, spacing: f32, len: f32, path: &mut PathBuilder) {
    let dist = distance(mask);
    let max = dist.iter().copied().fold(0.0, f32::max);
    // Krótszy ścieg, żeby nie ścinać zakrętów warstwic.
    let len = len.min(1.8);
    let mut covered = Mask { data: vec![false; mask.data.len()], ..mask.clone() };
    let mut level = spacing / 2.0;
    while level < max {
        let mut lines: Vec<Vec<(f32, f32)>> =
            iso_lines(mask, &dist, level).into_iter().filter(|l| poly_len(l) > 1.0).collect();
        // Najbliższa linia najpierw; zamknięte pętle zaczynamy w punkcie najbliższym igle.
        while !lines.is_empty() {
            let here = path.pos().unwrap_or((0.0, 0.0));
            let (i, k) = lines
                .iter()
                .enumerate()
                .flat_map(|(i, l)| {
                    let closed = dist2(l[0], *l.last().unwrap()) < 0.01;
                    let ks: Vec<usize> = if closed { (0..l.len()).collect() } else { vec![0, l.len() - 1] };
                    ks.into_iter().map(move |k| (i, k, l[k]))
                })
                .min_by(|a, b| dist2(a.2, here).total_cmp(&dist2(b.2, here)))
                .map(|(i, k, _)| (i, k))
                .unwrap();
            let mut l = lines.swap_remove(i);
            if dist2(l[0], *l.last().unwrap()) < 0.01 {
                l.pop();
                let k = k.min(l.len() - 1);
                l.rotate_left(k);
                l.push(l[0]);
            } else if k != 0 {
                l.reverse();
            }
            let pts = resample(&l, len);
            path.go(pts[0].0, pts[0].1);
            for &(x, y) in &pts[1..] {
                path.stitch(x, y);
            }
            for w in pts.windows(2) {
                stamp(&mut covered, w[0], w[1], spacing * 0.6);
            }
        }
        level += spacing;
    }
    // Dopełnienie: szpary na „grzbietach”, gdzie spotykają się warstwice z przeciwnych stron.
    let gaps = Mask { data: mask.data.iter().zip(&covered.data).map(|(&m, &c)| m && !c).collect(), ..mask.clone() };
    let r = (0.4 * mask.ppm).ceil() as isize;
    for comp in components(&gaps) {
        if (comp.data.iter().filter(|&&b| b).count() as f32) / (comp.ppm * comp.ppm) < 0.15 {
            continue;
        }
        // Szparę poszerzamy o 0.4 mm (w obrębie kształtu), żeby rzędy tatami miały długość.
        let mut fill = Mask { data: vec![false; mask.data.len()], ..mask.clone() };
        let (ox, oy) = (((comp.ox - mask.ox) * mask.ppm).round() as isize, ((comp.oy - mask.oy) * mask.ppm).round() as isize);
        for y in 0..comp.h as isize {
            for x in 0..comp.w as isize {
                if !comp.data[(y * comp.w as isize + x) as usize] {
                    continue;
                }
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (fx, fy) = (ox + x + dx, oy + y + dy);
                        if fx >= 0 && fy >= 0 && (fx as usize) < mask.w && (fy as usize) < mask.h {
                            let i = fy as usize * mask.w + fx as usize;
                            fill.data[i] |= mask.data[i];
                        }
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
pub fn satin_region(mask: &Mask, pull_comp: f32, path: &mut PathBuilder) {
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
    // Pętle bez końców (np. litera O).
    for y in 0..h {
        for x in 0..w {
            if !on(x, y) || degree(x, y) != 2 || visited_edge.iter().any(|e| e.0 == idx(x, y)) {
                continue;
            }
            let first = nbrs(x, y)[0];
            let mut b = trace((x, y), first, &mut visited_edge);
            b.push((x, y));
            branches.push((b, false, false));
        }
    }
    if branches.is_empty() {
        return;
    }

    // Krótkie „ostrogi” z cieniowania szkieletu — wyrzucamy, jeśli są inne gałęzie.
    let px = 1.0 / mask.ppm;
    let d_at = |p: (isize, isize)| dist[idx(p.0, p.1)];
    if branches.len() > 1 {
        branches.retain(|(b, s_end, e_end)| {
            let len = b.len() as f32 * px;
            let maxd = b.iter().map(|&p| d_at(p)).fold(0.0, f32::max);
            !((*s_end || *e_end) && len < maxd * 1.5)
        });
    }

    let mut cols: Vec<Vec<(f32, f32, f32)>> = branches
        .iter()
        .map(|(b, s_end, e_end)| {
            let mut pts: Vec<(f32, f32, f32)> = b
                .iter()
                .map(|&(x, y)| (mask.ox + (x as f32 + 0.5) * px, mask.oy + (y as f32 + 0.5) * px, d_at((x, y))))
                .collect();
            smooth(&mut pts, 3);
            // Wydłuż końce do brzegu kształtu.
            if *s_end && pts.len() > 2 {
                let e = extend(pts[0], pts[2.min(pts.len() - 1)]);
                pts.insert(0, e);
            }
            if *e_end && pts.len() > 2 {
                let n = pts.len();
                let e = extend(pts[n - 1], pts[n - 3]);
                pts.push(e);
            }
            pts
        })
        .collect();

    // Kolejność: najbliższa kolumna najpierw.
    while !cols.is_empty() {
        let here = path.pos().unwrap_or((0.0, 0.0));
        let (i, rev) = cols
            .iter()
            .enumerate()
            .flat_map(|(i, c)| [(i, false, c[0]), (i, true, *c.last().unwrap())])
            .min_by(|a, b| dist2((a.2.0, a.2.1), here).total_cmp(&dist2((b.2.0, b.2.1), here)))
            .map(|(i, r, _)| (i, r))
            .unwrap();
        let mut c = cols.swap_remove(i);
        if rev {
            c.reverse();
        }
        satin_column(&c, pull_comp, path);
    }
}

/// Punkt przedłużający kolumnę od `end` w kierunku od `inner`, o lokalną połowę szerokości.
fn extend(end: (f32, f32, f32), inner: (f32, f32, f32)) -> (f32, f32, f32) {
    let (dx, dy) = (end.0 - inner.0, end.1 - inner.1);
    let l = dx.hypot(dy).max(1e-6);
    let k = end.2 * 0.8;
    (end.0 + dx / l * k, end.1 + dy / l * k, end.2 * 0.5)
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

/// Kolumna satyny o zmiennej szerokości: podkład środkiem, potem zygzak z powrotem.
fn satin_column(c: &[(f32, f32, f32)], pull_comp: f32, path: &mut PathBuilder) {
    let line: Vec<(f32, f32)> = c.iter().map(|p| (p.0, p.1)).collect();
    if line.len() < 2 {
        return;
    }
    // Podkład.
    let under = resample(&line, 2.0);
    path.go(under[0].0, under[0].1);
    for &(x, y) in &under[1..] {
        path.stitch(x, y);
    }
    // Długość łuku do interpolacji szerokości.
    let mut acc = vec![0.0f32];
    for w in line.windows(2) {
        acc.push(acc.last().unwrap() + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
    }
    let half_at = |s: f32| {
        let i = acc.partition_point(|&a| a < s).clamp(1, acc.len() - 1);
        let t = ((s - acc[i - 1]) / (acc[i] - acc[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        c[i - 1].2 + (c[i].2 - c[i - 1].2) * t
    };
    let total = *acc.last().unwrap();
    let pts = resample(&line, 0.4);
    let n = pts.len();
    for k in (0..n).rev() {
        let (a, b) = (pts[k.saturating_sub(1)], pts[(k + 1).min(n - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-6);
        let (nx, ny) = (-dy / l, dx / l);
        let s = total * k as f32 / (n - 1).max(1) as f32;
        let half = (half_at(s) + pull_comp).clamp(0.3, SATIN_MAX_W / 2.0);
        let side = if k % 2 == 0 { half } else { -half };
        path.stitch(pts[k].0 + nx * side, pts[k].1 + ny * side);
    }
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
