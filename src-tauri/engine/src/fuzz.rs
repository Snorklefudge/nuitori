//! Losowe kształty z losowymi ustawieniami: silnik nie może się zawiesić, wywalić ani wyjechać ściegiem poza wzór.
//! Dłuższy przebieg: `SEED=1000 COUNT=500 cargo test --release fuzz_long -- --ignored --nocapture`.

use crate::design::{Design, Move};
use crate::fill::{Pattern, Underlay};
use crate::formats;
use crate::motif::Motif;
use crate::objects::*;
use crate::threads;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn n(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn f(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() % 100_000) as f32 / 100_000.0
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.n(v.len())]
    }
}

fn ring(r: &mut Rng, cx: f32, cy: f32, size: f32) -> Vec<[f32; 2]> {
    let n = 3 + r.n(20);
    let squash = r.pick(&[1.0, 1.0, 1.0, 0.3, 0.03]); // także cienkie paski
    let mut pts: Vec<[f32; 2]> = match r.n(4) {
        // przypadkowe punkty: wielokąt przecinający sam siebie
        0 => (0..n).map(|_| [cx + r.f(-size, size), cy + r.f(-size, size) * squash]).collect(),
        _ => (0..n).map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let q = size * r.f(0.35, 1.0);
            [cx + q * a.cos(), cy + q * a.sin() * squash]
        }).collect(),
    };
    if r.n(4) == 0 {
        let i = r.n(pts.len());
        pts.insert(i, pts[i]); // powtórzony punkt
    }
    pts
}

fn object(r: &mut Rng, i: usize) -> Option<Object> {
    let (cx, cy) = (r.f(-40.0, 40.0), r.f(-40.0, 40.0));
    let size = r.pick(&[0.4, 1.5, 5.0, 12.0, 25.0, 45.0]);
    let mut v = Vector { pts: ring(r, cx, cy, size), smooth: r.n(2) == 0, closed: r.n(3) != 0, ..Default::default() };
    if v.closed {
        for _ in 0..r.pick(&[0, 0, 1, 3]) {
            let (dx, dy) = (r.f(-0.5, 0.5) * size, r.f(-0.5, 0.5) * size);
            v.subs.push(Rail { pts: ring(r, cx + dx, cy + dy, size * 0.3), ..Default::default() });
        }
    } else if r.n(2) == 0 {
        v.widths = v.pts.iter().map(|_| r.f(0.0, 6.0)).collect();
    } else if r.n(3) == 0 {
        let d = r.f(0.0, 8.0);
        v.rail = Some(Rail { pts: v.pts.iter().map(|p| [p[0] + d, p[1] + r.f(-1.0, 1.0)]).collect(), ..Default::default() });
    }
    let thread = threads::polyneon()[r.n(6) * 7].clone();
    let mut o = Object::from_vector(format!("o{i}"), thread, v)?;
    o.kind = r.pick(o.kinds());
    o.angle = r.f(-180.0, 180.0);
    o.opts.pattern = r.pick(&[Pattern::Plain, Pattern::Brick, Pattern::Zigzag, Pattern::Wave, Pattern::Diamond]);
    o.opts.bend = r.pick(&[0.0, 0.0, 30.0, -100.0, 100.0]);
    o.opts.waves = 1 + r.n(8) as u8;
    o.opts.motif = r.pick(&[Motif::Scales, Motif::Diamonds, Motif::Waves, Motif::Hearts, Motif::Stars]);
    o.opts.motif_size = Some(r.f(3.0, 15.0));
    Some(o)
}

fn bounds(d: &Design) -> (f32, f32, f32, f32) {
    d.blocks.iter().flat_map(|b| &b.points).filter(|p| p.kind == Move::Stitch)
        .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y)))
}

fn case(seed: u64) -> (Vec<Object>, StitchParams) {
    let mut r = Rng(seed);
    let objs = (0..1 + r.n(6)).filter_map(|i| object(&mut r, i)).collect();
    let p = StitchParams {
        spacing: r.pick(&[0.12, 0.2, 0.2, 0.4, 1.0]),
        stitch_len: r.f(2.0, 6.0),
        pull_comp: r.f(0.0, 0.8),
        push_comp: r.pick(&[0.0, 0.6, 1.5]),
        satin_spacing: r.pick(&[0.12, 0.2, 0.5]),
        underlay: r.pick(&[Underlay::None, Underlay::Auto]),
    };
    (objs, p)
}

fn check(seed: u64) {
    let (mut objs, p) = case(seed);
    if objs.is_empty() {
        return;
    }
    let b = objs.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, o| (b.0.min(o.bbox.0), b.1.min(o.bbox.1), b.2.max(o.bbox.2), b.3.max(o.bbox.3)));
    // Aplikacja idzie po narysowanej linii, także tam, gdzie obszar jest za cienki na maskę.
    let pts = objs.iter().filter_map(|o| o.vector.as_ref()).flat_map(|v| v.pts.iter().chain(v.subs.iter().chain(&v.rail).flat_map(|s| &s.pts)));
    let b = pts.fold(b, |b, p| (b.0.min(p[0]), b.1.min(p[1]), b.2.max(p[0]), b.3.max(p[1])));
    let d = stitch(&mut objs, p);
    for pt in d.blocks.iter().flat_map(|b| &b.points) {
        assert!(pt.x.is_finite() && pt.y.is_finite(), "punkt nie jest liczbą");
    }
    let q = bounds(&d);
    if q.0 > q.2 {
        return; // nic do szycia (kształty za małe)
    }
    let out = (b.0 - q.0).max(b.1 - q.1).max(q.2 - b.2).max(q.3 - b.3);
    assert!(out <= 2.0, "ścieg {out:.1} mm poza wzorem");

    // Kolejność z przycisku: każdy obiekt dokładnie raz.
    let mut order = color_order(&objs);
    order.sort_unstable();
    assert!(order.iter().copied().eq(0..objs.len()), "zgubiony obiekt w kolejności");

    // Pliki maszyny: ten sam rozmiar i tyle samo kolorów po odczycie.
    for ext in ["pes", "dst", "jef", "exp"] {
        let back = formats::read_machine(&formats::write_machine(&d, ext, "TEST").unwrap(), ext).unwrap();
        let w = bounds(&back);
        assert!(((w.2 - w.0) - (q.2 - q.0)).abs() < 0.35 && ((w.3 - w.1) - (q.3 - q.1)).abs() < 0.35, "{ext}: inny rozmiar po odczycie {q:?} {w:?}");
        assert_eq!(back.blocks.len(), d.blocks.len(), "{ext}: liczba kolorów");
    }
    let pdf = crate::template::pdf(&d, "TEST", &crate::template::Texts { up: "UP".into(), scale: "50 mm".into(), steps: vec![] });
    assert!(!pdf.windows(3).any(|w| w == b"NaN" || w == b"inf"), "zła liczba w szablonie PDF");
}

fn run(from: u64, count: u64) {
    let mut bad = vec![];
    for seed in from..from + count {
        let t = Instant::now();
        eprintln!("ziarno {seed}");
        let res = catch_unwind(AssertUnwindSafe(|| check(seed)));
        let s = t.elapsed().as_secs_f32();
        if let Err(e) = res {
            bad.push(format!("{seed}: {}", e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()));
        } else if s > 4.0 {
            bad.push(format!("{seed}: {s:.1} s"));
        }
    }
    assert!(bad.is_empty(), "\nBŁĘDY {}\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn random_shapes() {
    run(0, 60);
}

#[test]
#[ignore]
fn fuzz_long() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    run(env("SEED", 1000), env("COUNT", 300));
}

/// Rozbiór jednego przypadku: `SEED=1010 cargo test --release fuzz_one -- --ignored --nocapture`.
#[test]
#[ignore]
fn fuzz_one() {
    for seed in std::env::var("SEED").unwrap().split(',').map(|s| s.parse::<u64>().unwrap()) {
        let (mut objs, p) = case(seed);
        println!("== {seed} {p:?}");
        for o in &objs {
            let t = Instant::now();
            stitch(&mut [o.clone()], p);
            println!("  {} sam: {:.2?} {:?}", o.name, t.elapsed(), o.opts);
        }
        let t = Instant::now();
        let d = stitch(&mut objs, p);
        let sum = d.blocks.iter().flat_map(|b| &b.points).fold(0u64, |h, p| (h ^ (p.x.to_bits() as u64) << 32 ^ p.y.to_bits() as u64).wrapping_mul(0x100_0000_01B3));
        println!("  razem {:.2?} suma {sum:x}", t.elapsed());
        let t = Instant::now();
        color_order(&objs);
        println!("  kolejność {:.2?}", t.elapsed());
        for o in &objs {
            let v = o.vector.as_ref().unwrap();
            println!("  obj {} {:?} {} ramka {:.1?} punktów {} zamk {} szer {} szyna {} dziury {} ściegi {}", o.name, o.kind, o.thread.code, o.bbox, v.pts.len(), v.closed, v.widths.len(), v.rail.is_some(), v.subs.len(), o.stitches);
        }
        let show = |t: &str, d: &Design| for b in &d.blocks {
            let one = Design { blocks: vec![b.clone()], ..Default::default() };
            println!("  {t} {} pkt {} ściegi {} ramka {:.1?} pierwsze {:?}", b.thread.code, b.points.len(), b.points.iter().filter(|p| p.kind == Move::Stitch).count(), bounds(&one), b.points.iter().take(3).map(|p| (p.x, p.y, p.kind)).collect::<Vec<_>>());
        };
        show("silnik", &d);
        show("pes", &formats::read_machine(&formats::write_machine(&d, "pes", "T").unwrap(), "pes").unwrap());
    }
}

/// Krycie i obcięcia każdego rodzaju wypełnienia na tych samych losowych kształtach (porównanie wersji):
/// gołe pola 0,2 mm dalej niż 0,5 mm od brzegu.
#[test]
#[ignore]
fn fill_cover() {
    let one = |kind: Kind| {
        let (mut bare, mut all, mut st, mut tr, mut n) = (0, 0, 0, 0, 0);
        for seed in 0..200 {
            let mut r = Rng(seed);
            let Some(mut o) = object(&mut r, 0) else { continue };
            let Geom::Region(m) = o.geom.clone() else { continue };
            o.kind = kind;
            o.opts = StitchOpts::default();
            let d = stitch(&mut [o], StitchParams { spacing: 0.2, stitch_len: 4.0, pull_comp: 0.0, push_comp: 0.0, satin_spacing: 0.2, underlay: Underlay::None });
            let mut hit = std::collections::HashSet::new();
            for w in d.blocks.iter().flat_map(|b| b.points.windows(2)).filter(|w| w[1].kind == Move::Stitch) {
                let k = ((w[1].x - w[0].x).hypot(w[1].y - w[0].y) / 0.05).ceil().max(1.0) as i32;
                for i in 0..=k {
                    let t = i as f32 / k as f32;
                    let (x, y) = (w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t);
                    for (dx, dy) in [(0.0, 0.0), (0.15, 0.0), (-0.15, 0.0), (0.0, 0.15), (0.0, -0.15)] {
                        hit.insert((((x + dx) / 0.2).floor() as i32, ((y + dy) / 0.2).floor() as i32));
                    }
                }
            }
            let e = m.eroded(0.5);
            for y in (0..e.h).step_by(2) {
                for x in (0..e.w).step_by(2) {
                    if e.data[y * e.w + x] {
                        all += 1;
                        let (px, py) = (e.ox + (x as f32 + 0.5) / e.ppm, e.oy + (y as f32 + 0.5) / e.ppm);
                        bare += !hit.contains(&((px / 0.2).floor() as i32, (py / 0.2).floor() as i32)) as usize;
                    }
                }
            }
            (st, tr, n) = (st + d.stats().stitches, tr + d.stats().trims, n + 1);
        }
        println!("  {kind:?}: kształtów {n}, gołe {:.2} %, ściegi {st}, obcięcia {tr}", 100.0 * bare as f32 / all as f32);
    };
    std::thread::scope(|s| for k in [Kind::Tatami, Kind::Contour, Kind::Gradient, Kind::Fur, Kind::Cross, Kind::Motif] { s.spawn(move || one(k)); });
}

/// Kontur z odnogami i dziurą („dłoń”): odnogi szyte po kolei, bez skakania przy każdej warstwicy (było 46 obcięć).
#[test]
fn contour_finishes_one_branch_at_a_time() {
    let mut m = crate::fill::Mask::new(700, 500, 10.0);
    for (i, d) in m.data.iter_mut().enumerate() {
        let (x, y) = ((i % 700) as f32, (i / 700) as f32);
        let arm = |(a, b): (f32, f32)| {
            let (vx, vy) = (a - 350.0, b - 330.0);
            let t = (((x - 350.0) * vx + (y - 330.0) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
            (x - 350.0 - t * vx).hypot(y - 330.0 - t * vy) < 34.0
        };
        let r = (x - 350.0).hypot(y - 330.0);
        *d = r > 55.0 && (r < 150.0 || [(120.0, 200.0), (230.0, 90.0), (370.0, 70.0), (520.0, 120.0), (610.0, 260.0)].into_iter().any(arm));
    }
    let mut o = Object::region("k".into(), threads::polyneon()[3].clone(), 0.0, m).unwrap();
    o.kind = Kind::Contour;
    let d = stitch(&mut [o], StitchParams { spacing: 0.35, stitch_len: 4.0, pull_comp: 0.0, push_comp: 0.0, satin_spacing: 0.2, underlay: Underlay::None });
    assert!(d.stats().trims <= 8, "{} obcięć", d.stats().trims);
}
