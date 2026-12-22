#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;

use stitch_engine::{formats, objects, pes, photo, render, threads, vector};
use stitch_engine::design::{ColorBlock, Design};
use stitch_engine::fill::{tatami, FillParams, Mask, PathBuilder};

const CLI_STITCH: objects::StitchParams =
    objects::StitchParams { spacing: 0.20, stitch_len: 4.0, pull_comp: 0.35, push_comp: 0.6, satin_spacing: 0.2, underlay: stitch_engine::fill::Underlay::Auto };

/// Zapis pliku maszyny (format wg rozszerzenia: pes, dst, jef, exp) + podglądu PNG (tryby bez okna, do testów).
fn export(objs: &mut [objects::Object], out: &str) {
    // Test: HAFT_KIND=contour|gradient|fur|cross|tatami wymusza rodzaj wypełnienia obszarów.
    use objects::Kind::*;
    let forced = match std::env::var("HAFT_KIND").as_deref() {
        Ok("contour") => Some(Contour),
        Ok("gradient") => Some(Gradient),
        Ok("fur") => Some(Fur),
        Ok("cross") => Some(Cross),
        Ok("tatami") => Some(Tatami),
        _ => None,
    };
    for o in objs.iter_mut().filter(|o| matches!(o.geom, objects::Geom::Region(_))) {
        if let Some(k) = forced {
            o.kind = k;
        }
    }
    let d = objects::stitch(objs, CLI_STITCH);
    let s = d.stats();
    let jumps = d.blocks.iter().flat_map(|b| &b.points).filter(|p| p.kind == stitch_engine::design::Move::Jump).count();
    if std::env::var("HAFT_DBG").is_ok() {
        for (i, b) in d.blocks.iter().enumerate() {
            let mut prev: Option<(f32, f32)> = None;
            let mut lens = vec![];
            for p in &b.points {
                if p.kind == stitch_engine::design::Move::TrimJump {
                    if let Some(q) = prev { lens.push(((p.x - q.0).hypot(p.y - q.1) * 10.0).round() / 10.0); }
                }
                prev = Some((p.x, p.y));
            }
            eprintln!("block {i} {} st={} trims={} lens={:?}", b.thread.name, b.points.iter().filter(|p| p.kind == stitch_engine::design::Move::Stitch).count(), lens.len(), lens);
        }
    }
    eprintln!("stitches={} trims={} jumps={} colors={} size={:.0}x{:.0} min={:.1}", s.stitches, s.trims, jumps, s.colors, s.width_mm, s.height_mm, s.minutes);
    let ext = std::path::Path::new(out).extension().and_then(|e| e.to_str()).unwrap_or("pes");
    std::fs::write(out, formats::write_machine(&d, ext, "NUITORI").expect("format: pes, dst, jef, exp")).expect("zapis pliku");
    render::render(&d, Some([255, 255, 255]), 10.0).0.save(format!("{out}.png")).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        // nuitori --sampler próbnik.pes  (próbnik gęstości / kompensacji / satyn na koszulkę)
        [_, "--sampler", out] => {
            export(&mut stitch_engine::sampler::sampler(), out);
            return;
        }
        // nuitori --sampler-mini próbnik.pes  (mały próbnik kontrolny na ustawieniach koszulki)
        [_, "--sampler-mini", out] => {
            export(&mut stitch_engine::sampler::mini(), out);
            return;
        }
        [_, "--test", out] => {
            std::fs::write(out, pes::write_pes(&test_design(), "TEST")).expect("zapis pliku");
            render::render(&test_design(), Some([255, 255, 255]), 20.0).0.save(format!("{out}.png")).unwrap();
            return;
        }
        // haft --photo wejście.png wyjście.pes kolory szerokość_mm
        [_, "--photo", input, out, colors, width] => {
            let img = image::open(input).expect("obraz").to_rgba8();
            let params = photo::PhotoParams {
                width_mm: width.parse().unwrap(),
                colors: colors.parse().unwrap(),
                remove_bg: true,
                bg_rgb: photo::guess_background(&img),
                bg_tol: 12.0,
                detail_mm: std::env::var("HAFT_DETAIL").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0),
                full_frame: false,
            };
            export(&mut photo::segment(&img, &params, &threads::polyneon()), out);
            return;
        }
        // nuitori --read plik.pes podgląd.png  (odczyt pliku maszyny)
        [_, "--read", input, out] => {
            let ext = std::path::Path::new(input).extension().and_then(|e| e.to_str()).unwrap_or("");
            let d = formats::read_machine(&std::fs::read(input).expect("plik"), ext).expect("odczyt");
            render::render(&d, Some([255, 255, 255]), 10.0).0.save(out).unwrap();
            return;
        }
        // haft --svg wejście.svg wyjście.pes szerokość_mm
        [_, "--svg", input, out, width] => {
            let tree = vector::load(&std::fs::read(input).expect("plik")).expect("SVG");
            export(&mut vector::segment(&tree, width.parse().unwrap(), &threads::polyneon()), out);
            return;
        }
        // nuitori --font "Emilio 20" "Tekst" wyjście.pes wysokość_mm  (czcionka haftu Ink/Stitch)
        [_, "--font", font, text, out, size] => {
            let t = threads::polyneon()[0].clone();
            let mut objs = stitch_engine::inkstitch::text_objects(font, text, size.parse().unwrap(), 0.0, 0.0, 0.0, &t, false).expect("czcionka");
            export(&mut objs, out);
            return;
        }
        _ => {}
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(api::AppState::new())
        .invoke_handler(tauri::generate_handler![
            api::open_file,
            api::get_aspect,
            api::update,
            api::edit_object,
            api::move_object,
            api::pick,
            api::sample_color,
            api::select,
            api::edit_image,
            api::layer_op,
            api::set_layer,
            api::optimize_order,
            api::fix_plan,
            api::fix_design,
            api::add_object,
            api::transform_object,
            api::set_vector,
            api::boolean_apply,
            api::group_apply,
            api::add_ref,
            api::ref_data,
            api::set_refs,
            api::trace_ref,
            api::end_trace,
            api::list_fonts,
            api::add_text,
            api::set_text,
            api::new_file,
            api::import_stitches,
            api::stitches_to_ref,
            api::import_svg,
            api::transform_stitches,
            api::is_dirty,
            api::copy_objects,
            api::paste_objects,
            api::bake,
            api::undo,
            api::save_project,
            api::autosave,
            api::recoveries,
            api::recover,
            api::discard_recovery,
            api::set_visibility,
            api::get_threads,
            api::set_owned,
            api::set_catalog,
            api::import_palette,
            api::open_palettes_dir,
            api::get_settings,
            api::set_settings,
            api::save,
            api::startup_file,
            api::can_send,
            api::open_link,
        ])
        .run(tauri::generate_context!())
        .expect("start aplikacji");
}

/// Wzór testowy 40x30 mm: czerwony prostokąt (tatami z podkładem) + niebieski okrąg ściegiem prostym.
fn test_design() -> Design {
    let threads = threads::polyneon();
    let by_code = |code: &str| threads.iter().find(|t| t.code == code).cloned().unwrap();

    let mut mask = Mask::new(200, 150, 5.0);
    for y in 25..125 {
        for x in 25..175 {
            mask.data[y * 200 + x] = true;
        }
    }
    let mut path = PathBuilder::default();
    tatami(&mask.eroded(0.6), FillParams { angle_deg: 135.0, spacing: 1.5, stitch_len: 4.0, ..Default::default() }, &mut path);
    tatami(&mask, FillParams { angle_deg: 45.0, spacing: 0.22, stitch_len: 4.0, pull_comp: 0.2, ..Default::default() }, &mut path);
    path.finish();
    let red = ColorBlock { thread: by_code("1747"), points: path.pts };

    let mut path = PathBuilder::default();
    for i in 0..=120 {
        let a = i as f32 / 120.0 * std::f32::consts::TAU;
        let (x, y) = (20.0 + 18.0 * a.cos(), 15.0 + 13.0 * a.sin());
        if i == 0 { path.go(x, y) } else { path.stitch(x, y) }
    }
    path.finish();
    let blue = ColorBlock { thread: by_code("1842"), points: path.pts };
    Design { blocks: vec![red, blue], ..Default::default() }
}
