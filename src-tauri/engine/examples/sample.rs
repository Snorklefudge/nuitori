// Podgląd satyny: `cargo run --release --example sample -- "<czcionka Ink/Stitch>" "tekst" <wysokość mm> out.png`
// albo `-- shapes out.png` — zestaw testowych satyn (szeroka, łuk, zwężenie, szyny).
use stitch_engine::objects::{stitch, Object, Rail, StitchParams, Vector};
use stitch_engine::render::render;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if std::env::var("TIMING").is_ok() {
        use stitch_engine::objects::TextSpec;
        let th = stitch_engine::threads::polyneon().remove(3);
        let spec = TextSpec { text: a[1].clone(), font: format!("✿ {}", a[0]), size: a[2].parse().unwrap(), bold: false, italic: false, spacing: 0.0, angle: 0.0, mono: false };
        let p = StitchParams { spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, push_comp: 0.0, satin_spacing: 0.2, underlay: stitch_engine::fill::Underlay::Auto };
        let _ = Object::new_lettering("w".into(), th.clone(), spec.clone(), 0.0, 0.0); // rozgrzanie (wczytanie czcionki)
        for size in [20.0f32, 20.5, 21.0] {
            let t0 = std::time::Instant::now();
            let mut o = Object::new_lettering("t".into(), th.clone(), TextSpec { size, ..spec.clone() }, 0.0, 0.0).unwrap();
            let t1 = t0.elapsed();
            let d = stitch(std::slice::from_mut(&mut o), p);
            let t2 = t0.elapsed();
            let ol = o.outline().len();
            let t3 = t0.elapsed();
            eprintln!("size {size}: build {:?} stitch {:?} outline {:?} parts {} stitches {} rings {ol}", t1, t2 - t1, t3 - t2, o.parts.len(), d.stats().stitches);
        }
        return;
    }
    let th = stitch_engine::threads::polyneon().remove(3);
    let mut objs: Vec<Object> = if a[0] == "shapes" {
        let line = |pts: Vec<[f32; 2]>, w: Vec<f32>| Vector { handles: vec![[0.0; 4]; pts.len()], pts, widths: w, smooth: true, ..Default::default() };
        let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32, n: usize| (0..=n).map(|i| { let t = a0 + (a1 - a0) * i as f32 / n as f32; [cx + r * t.cos(), cy + r * t.sin()] }).collect::<Vec<_>>();
        let rail = |a: Vec<[f32; 2]>, b: Vec<[f32; 2]>| Vector { handles: vec![[0.0; 4]; a.len()], pts: a, rail: Some(Rail { handles: vec![[0.0; 4]; b.len()], pts: b, types: vec![] }), ..Default::default() };
        let mut v = vec![
            line(vec![[0.0, 0.0], [40.0, 0.0]], vec![3.0, 3.0]),
            line(vec![[0.0, 15.0], [40.0, 15.0]], vec![12.0, 12.0]),
            line(vec![[0.0, 32.0], [20.0, 36.0], [40.0, 32.0]], vec![0.5, 6.0, 0.5]),
            rail(arc(70.0, 20.0, 6.0, -1.6, 1.6, 24), arc(70.0, 20.0, 12.0, -1.6, 1.6, 24)),
            rail(arc(100.0, 20.0, 1.0, -1.6, 1.6, 24), arc(100.0, 20.0, 5.0, -1.6, 1.6, 24)),
        ];
        if std::env::var("FILLS").is_ok() {
            let closed = |pts: Vec<[f32; 2]>, subs: Vec<Vec<[f32; 2]>>| Vector { handles: vec![[0.0; 4]; pts.len()], pts, closed: true,
                subs: subs.into_iter().map(|h| Rail { handles: vec![[0.0; 4]; h.len()], pts: h, types: vec![] }).collect(), ..Default::default() };
            let ring = |cx: f32, r: f32| arc(cx, 20.0, r, 0.0, 6.2, 60);
            let mut cshape = arc(60.0, 20.0, 15.0, 0.6, 5.7, 40);
            cshape.extend(arc(60.0, 20.0, 8.0, 5.7, 0.6, 40));
            let v = vec![closed(ring(20.0, 15.0), vec![ring(20.0, 8.0)]), closed(cshape, vec![])];
            let mut objs: Vec<Object> = v.into_iter().enumerate().flat_map(|(i, v)| Object::from_vector(format!("f{i}"), th.clone(), v)).collect();
            objs.iter_mut().for_each(|o| o.kind = stitch_engine::objects::Kind::Tatami);
            let d = stitch(&mut objs, StitchParams { spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, push_comp: 0.0, satin_spacing: 0.2, underlay: stitch_engine::fill::Underlay::Auto });
            eprintln!("fills stitches {} trims {}", d.stats().stitches, d.stats().trims);
            for o in &objs { if let Some(c) = &o.stitch_cache { let t: Vec<String> = c.1.iter().enumerate().filter(|(_, p)| p.kind == stitch_engine::design::Move::TrimJump).map(|(i, p)| { let q = if i > 0 { &c.1[i - 1] } else { p }; format!("#{i}({:.0},{:.0})<-({:.0},{:.0})", p.x, p.y, q.x, q.y) }).collect(); eprintln!("{} n={} {}", o.name, c.1.len(), t.join(" ")); } }
            render(&d, Some([245, 245, 240]), 12.0).0.save(a.last().unwrap()).unwrap();
            return;
        }
        let c = arc(130.0, 20.0, 8.0, -3.0, 0.5, 30);
        v.push(line(c.clone(), vec![4.0; c.len()]));
        v.into_iter().enumerate().flat_map(|(i, v)| {
            let mut o = Object::from_vector(format!("s{i}"), th.clone(), v)?;
            o.kind = stitch_engine::objects::Kind::Satin;
            Some(o)
        }).collect()
    } else {
        stitch_engine::inkstitch::text_objects(&a[0], &a[1], a[2].parse().unwrap(), 0.0, 0.0, 0.0, &th, false).unwrap()
    };
    if let Ok(k) = std::env::var("PART") {
        let ks: Vec<usize> = k.split(',').map(|x| x.parse().unwrap()).collect();
        let all = stitch_engine::threads::polyneon();
        for (i, o) in objs.iter_mut().enumerate() {
            if ks.contains(&i) { o.thread = all[20].clone(); }
        }
    }
    for (i, o) in objs.iter().enumerate() { eprintln!("{i}: {} {:?}", o.name, o.bbox); }
    let d = stitch(&mut objs, StitchParams { spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, push_comp: 0.0, satin_spacing: 0.2, underlay: stitch_engine::fill::Underlay::Auto });
    if std::env::var("TRIMS").is_ok() {
        let mut prev: Option<(String, (f32, f32))> = None;
        let mut hist = std::collections::BTreeMap::new();
        for o in &objs {
            let Some(c) = &o.stitch_cache else { continue };
            let pts = &c.1;
            let trims = pts.iter().filter(|p| p.kind == stitch_engine::design::Move::TrimJump).count();
            let first = pts.iter().find(|p| p.kind == stitch_engine::design::Move::TrimJump).map(|p| (p.x, p.y));
            if let (Some((pn, pe)), Some(f)) = (&prev, first) {
                let d = (f.0 - pe.0).hypot(f.1 - pe.1);
                *hist.entry(format!("{}->{}", pn.split(' ').nth(1).unwrap_or(""), o.name.split(' ').nth(1).unwrap_or(""))).or_insert(0) += 1;
                eprintln!("  T {d:.1}mm {pn} -> {}", o.name);
                if d < 6.0 {
                    let v = o.vector.as_ref().unwrap();
                    let dd = |q: [f32; 2]| (q[0] - pe.0).hypot(q[1] - pe.1);
                    let mut ends = vec![("a0", dd(v.pts[0])), ("a1", dd(*v.pts.last().unwrap()))];
                    if let Some(r) = &v.rail { ends.push(("b0", dd(r.pts[0]))); ends.push(("b1", dd(*r.pts.last().unwrap()))); }
                    let mid0 = v.rail.as_ref().map(|r| dd([(v.pts[0][0] + r.pts[0][0]) / 2.0, (v.pts[0][1] + r.pts[0][1]) / 2.0]));
                    let n = v.pts.len(); let mid1 = v.rail.as_ref().map(|r| dd([(v.pts[n-1][0] + r.pts[n-1][0]) / 2.0, (v.pts[n-1][1] + r.pts[n-1][1]) / 2.0]));
                    let ol = o.outline();
                    let ins = |x: f32, y: f32| { let mut odd = false; for r in ol.iter() { let n = r.len(); for i in 0..n { let (a, b) = (r[i], r[(i + 1) % n]); if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) { odd = !odd; } } } odd };
                    eprintln!("    inside: prev_end {} target {} rings {} kind {:?} geom_region {}", ins(pe.0, pe.1), ins(f.0, f.1), ol.len(), o.kind, matches!(o.geom, stitch_engine::objects::Geom::Region(_)));
                    eprintln!("  trim {d:.1}mm {pn} -> {} ends {:?} mid0 {:?} mid1 {:?}", o.name, ends.iter().map(|e| format!("{}={:.1}", e.0, e.1)).collect::<Vec<_>>(), mid0, mid1);
                }
            }
            if std::env::var("ENDS").is_ok() { let v = o.vector.as_ref().unwrap(); let f = |q: &[f32; 2]| format!("({:.1},{:.1})", q[0], q[1]);
                eprintln!("    {} first {:?} last {:?} a {}..{} b {:?}", o.name, pts.iter().find(|p| p.kind == stitch_engine::design::Move::Stitch).map(|p| (p.x as i32, p.y as i32)), pts.last().map(|p| (p.x as i32, p.y as i32)),
                    f(&v.pts[0]), f(v.pts.last().unwrap()), v.rail.as_ref().map(|r| (f(&r.pts[0]), f(r.pts.last().unwrap())))); }
            if trims > 1 { eprintln!("  internal trims {} in {}", trims - 1, o.name); }
            prev = pts.last().map(|p| (o.name.clone(), (p.x, p.y)));
        }
        eprintln!("trim between kinds: {hist:?}");
    }
    let st = d.stats();
    eprintln!("stitches {} trims {}", st.stitches, st.trims);
    // jak src/lib/density.ts: nić (mm) i wkłucia na komórkę 1 mm
    let (mut cov, mut pen) = (std::collections::HashMap::new(), std::collections::HashMap::new());
    let key = |x: f32, y: f32| (x.floor() as i32, y.floor() as i32);
    for b in &d.blocks {
        let mut prev: Option<(f32, f32)> = None;
        for p in &b.points {
            if p.kind == stitch_engine::design::Move::Stitch {
                *pen.entry(key(p.x, p.y)).or_insert(0) += 1;
                if let Some((x0, y0)) = prev {
                    let l = (p.x - x0).hypot(p.y - y0);
                    let n = (l / 0.25).ceil().max(1.0) as usize;
                    for j in 0..n { let t = (j as f32 + 0.5) / n as f32; *cov.entry(key(x0 + (p.x - x0) * t, y0 + (p.y - y0) * t)).or_insert(0.0) += l / n as f32; }
                }
            }
            prev = Some((p.x, p.y));
        }
    }
    let warn = cov.iter().filter(|&(k, &c)| c > 8.5 || pen.get(k).copied().unwrap_or(0) > 10).count();
    let bad = cov.iter().filter(|&(k, &c)| c > 12.0 || pen.get(k).copied().unwrap_or(0) > 15).count();
    let mut cs: Vec<f32> = cov.values().copied().collect(); cs.sort_by(f32::total_cmp);
    eprintln!("cells {} warn {warn} bad {bad} cov median {:.1} p90 {:.1}", cs.len(), cs[cs.len() / 2], cs[cs.len() * 9 / 10]);
    let (img, _) = render(&d, Some([245, 245, 240]), 12.0);
    img.save(a.last().unwrap()).unwrap();
}
