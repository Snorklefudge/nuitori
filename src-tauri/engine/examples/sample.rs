// Podgląd satyny: `cargo run --release --example sample -- "<czcionka Ink/Stitch>" "tekst" <wysokość mm> out.png`
// albo `-- shapes out.png` — zestaw testowych satyn (szeroka, łuk, zwężenie, szyny).
use stitch_engine::objects::{stitch, Object, Rail, StitchParams, Vector};
use stitch_engine::render::render;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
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
        let c = arc(130.0, 20.0, 8.0, -3.0, 0.5, 30);
        v.push(line(c.clone(), vec![4.0; c.len()]));
        v.into_iter().enumerate().flat_map(|(i, v)| {
            let mut o = Object::from_vector(format!("s{i}"), th.clone(), v)?;
            o.kind = stitch_engine::objects::Kind::Satin;
            Some(o)
        }).collect()
    } else {
        stitch_engine::inkstitch::text_objects(&a[0], &a[1], a[2].parse().unwrap(), 0.0, 0.0, 0.0, &th).unwrap()
    };
    if let Ok(k) = std::env::var("PART") {
        let ks: Vec<usize> = k.split(',').map(|x| x.parse().unwrap()).collect();
        let all = stitch_engine::threads::polyneon();
        for (i, o) in objs.iter_mut().enumerate() {
            if ks.contains(&i) { o.thread = all[20].clone(); }
        }
    }
    for (i, o) in objs.iter().enumerate() { eprintln!("{i}: {} {:?}", o.name, o.bbox); }
    let d = stitch(&mut objs, StitchParams { spacing: 0.45, stitch_len: 3.0, pull_comp: 0.3, underlay: true });
    let st = d.stats();
    eprintln!("stitches {}", st.stitches);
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
