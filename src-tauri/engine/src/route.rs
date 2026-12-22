//! Przejście igły bez obcięcia: najtańsza droga po miejscach, które zakryje późniejszy ścieg.

use std::collections::BinaryHeap;

/// Bok pola siatki (mm).
const CELL: f32 = 0.3;
/// Droga może obejść przeszkodę najwyżej tyle poza prostokątem a–b (mm).
const MARGIN: f32 = 10.0;
/// Najdłuższe przejście (mm). Obcięcie trwa tyle co ok. 130 mm ściegów, ale długie przejścia usztywniają haft.
const MAX_LEN: f32 = 40.0;
/// Pole o takim koszcie widać po wyszyciu (przejście po gotowych rzędach); razem najwyżej MAX_VISIBLE mm.
pub const VISIBLE: f32 = 4.0;
const MAX_VISIBLE: f32 = 8.0;
/// Koszt pola, którego nic nie zakryje (nić na gołym materiale) i ile mm takich pól wolno razem.
const BARE: f32 = 3.0;
pub const MAX_BARE: f32 = 1.5;

/// Siatka obejmująca a–b z marginesem: (lewy górny róg, szerokość, wysokość).
fn grid(a: (f32, f32), b: (f32, f32)) -> ((f32, f32), usize, usize) {
    let o = (a.0.min(b.0) - MARGIN, a.1.min(b.1) - MARGIN);
    let n = |d: f32| ((d + 2.0 * MARGIN) / CELL).ceil() as usize + 1;
    (o, n((a.0 - b.0).abs()), n((a.1 - b.1).abs()))
}

/// Wnętrze pierścieni (parzyste–nieparzyste) na siatce drogi a–b: 0 = poza, 1 = brzeg, 2 = środek.
pub fn raster(rings: &[Vec<[f32; 2]>], a: (f32, f32), b: (f32, f32)) -> impl Fn(f32, f32) -> u8 {
    let (o, w, h) = grid(a, b);
    let mut on = vec![false; w * h];
    for cy in 0..h {
        for s in crate::fill::crossings(rings, o.1 + (cy as f32 + 0.5) * CELL).chunks_exact(2) {
            let c = |x: f32| ((x - o.0) / CELL - 0.5).ceil().clamp(0.0, w as f32) as usize;
            on[cy * w + c(s[0])..cy * w + c(s[1]).max(c(s[0]))].fill(true);
        }
    }
    move |x, y| {
        let (cx, cy) = (((x - o.0) / CELL) as usize, ((y - o.1) / CELL) as usize);
        if x < o.0 || y < o.1 || cx >= w || cy >= h || !on[cy * w + cx] {
            return 0;
        }
        let k = cy * w + cx;
        let core = cx > 0 && cy > 0 && cx + 1 < w && cy + 1 < h && on[k - 1] && on[k + 1] && on[k - w] && on[k + w];
        1 + u8::from(core)
    }
}

#[derive(PartialEq)]
struct Node(f32, usize);
impl Eq for Node {}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0) // najtańszy pierwszy
    }
}

/// Droga a → b. `cost`: 0 = nie wolno, 1 = zostanie zakryte, więcej = gorzej. Okolica a i b jest zawsze dostępna.
pub fn route(a: (f32, f32), b: (f32, f32), cost: impl Fn(f32, f32) -> f32) -> Option<Vec<(f32, f32)>> {
    let dist = |p: (f32, f32), q: (f32, f32)| (p.0 - q.0).hypot(p.1 - q.1);
    if dist(a, b) > MAX_LEN {
        return None;
    }
    let (o, w, h) = grid(a, b);
    let at = |k: usize| (o.0 + ((k % w) as f32 + 0.5) * CELL, o.1 + ((k / w) as f32 + 0.5) * CELL);
    let cell = |p: (f32, f32)| ((p.1 - o.1) / CELL) as usize * w + ((p.0 - o.0) / CELL) as usize;
    // Końce kształtów leżą na brzegu, więc przy a i b nić może kawałek wystawać (razem MAX_BARE).
    let price = |p: (f32, f32)| match cost(p.0, p.1) {
        c if c > 0.0 => c,
        _ if dist(p, a) < 2.5 || dist(p, b) < 0.8 => BARE,
        _ => 0.0,
    };
    let (start, goal) = (cell(a), cell(b));
    let mut known = vec![f32::NAN; w * h];
    let mut best = vec![f32::MAX; w * h];
    let mut from = vec![usize::MAX; w * h];
    let mut heap = BinaryHeap::from([Node(0.0, start)]);
    best[start] = 0.0;
    let mut done = vec![false; w * h];
    while let Some(Node(_, k)) = heap.pop() {
        if k == goal {
            break;
        }
        if std::mem::replace(&mut done[k], true) {
            continue;
        }
        let (cx, cy) = ((k % w) as isize, (k / w) as isize);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                continue;
            }
            let n = ny as usize * w + nx as usize;
            if known[n].is_nan() {
                known[n] = price(at(n));
            }
            if known[n] <= 0.0 {
                continue;
            }
            let g = best[k] + known[n] * CELL * if dx != 0 && dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
            if g < best[n] {
                best[n] = g;
                from[n] = k;
                heap.push(Node(g + dist(at(n), b), n));
            }
        }
    }
    if start != goal && from[goal] == usize::MAX {
        return None;
    }
    let mut cells = vec![goal];
    while *cells.last().unwrap() != start {
        cells.push(from[*cells.last().unwrap()]);
    }
    cells.reverse();
    let step = |k: &[usize]| dist(at(k[0]), at(k[1]));
    let len: f32 = cells.windows(2).map(step).sum();
    let seen: f32 = cells.windows(2).filter(|k| known[k[1]] >= VISIBLE).map(step).sum();
    let bare: f32 = cells.windows(2).filter(|k| known[k[1]] == BARE).map(step).sum();
    if len > MAX_LEN || seen > MAX_VISIBLE || bare > MAX_BARE {
        return None;
    }
    // Schodki siatki → proste odcinki, o ile skrót nie kosztuje więcej niż droga (nie ścina rogów po gorszych polach).
    let mut out = vec![a];
    let mut i = 0;
    while i + 1 < cells.len() {
        let mut j = i + 1;
        while j + 1 < cells.len() {
            let (p, q) = (at(cells[i]), at(cells[j + 1]));
            let l = dist(p, q);
            let n = (l / (CELL / 2.0)).ceil() as usize;
            let line: f32 = (1..=n).map(|t| {
                let t = t as f32 / n as f32;
                let c = known[cell((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t))];
                if c > 0.0 { c * l / n as f32 } else { f32::MAX } // także NaN = pole nieodwiedzone
            }).sum();
            if line > (best[cells[j + 1]] - best[cells[i]]) * 1.02 {
                break;
            }
            j += 1;
        }
        i = j;
        out.push(at(cells[i]));
    }
    *out.last_mut().unwrap() = b;
    if out.len() == 1 {
        out = vec![a, b];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_goes_around_a_hole_and_refuses_a_gap() {
        // Kwadrat 20 × 20 z dziurą 8 × 14 pośrodku: prosto się nie da, dookoła tak.
        let sq = |x0: f32, y0: f32, x1: f32, y1: f32| vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let rings = vec![sq(0.0, 0.0, 20.0, 20.0), sq(6.0, 3.0, 14.0, 17.0)];
        let (a, b) = ((2.0, 10.0), (18.0, 10.0));
        let own = raster(&rings, a, b);
        let r = route(a, b, |x, y| [0.0, 2.0, 1.0][own(x, y) as usize]).expect("droga dookoła dziury");
        assert_eq!((r[0], *r.last().unwrap()), (a, b));
        for w in r.windows(2) {
            for t in 0..=20 {
                let t = t as f32 / 20.0;
                let (x, y) = (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
                assert!(!(x > 6.2 && x < 13.8 && y > 3.2 && y < 16.8), "przez dziurę: {x} {y}");
            }
        }
        // Dwa osobne kwadraty 8 mm od siebie: nie ma jak przejść po zakrytym.
        let apart = vec![sq(0.0, 0.0, 5.0, 5.0), sq(13.0, 0.0, 18.0, 5.0)];
        let (a, b) = ((4.0, 2.0), (14.0, 2.0));
        let own = raster(&apart, a, b);
        assert!(route(a, b, |x, y| own(x, y) as f32).is_none());
        // Szpara 2,2 mm: obie strony w zasięgu a i b, ale nić leżałaby na gołym materiale.
        let near = vec![sq(0.0, 0.0, 5.0, 5.0), sq(7.2, 0.0, 12.0, 5.0)];
        let (a, b) = ((4.9, 2.0), (11.0, 2.0));
        let own = raster(&near, a, b);
        assert!(route(a, b, |x, y| own(x, y) as f32).is_none());
    }
}
