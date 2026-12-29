//! Checks that every style and effect runs and keeps the image size.

use crate::algorithms::{self, ALGOS};
use crate::dither::{process, Controls, DitherParams};
use crate::pipeline::{render, render_preview, EffectSettings, Kind, Project};
use image::{Rgba, RgbaImage};

fn sample(w: u32, h: u32) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let fx = x as f32 / w as f32;
        let fy = y as f32 / h as f32;
        let d = ((fx - 0.4).powi(2) + (fy - 0.45).powi(2)).sqrt();
        let base = (1.0 - d * 1.6).clamp(0.0, 1.0);
        Rgba([
            (base * 255.0 * (0.6 + 0.4 * fx)) as u8,
            (base * 230.0 * (0.5 + 0.5 * fy)) as u8,
            ((1.0 - fx) * 180.0 * base + 40.0 * fy) as u8,
            255,
        ])
    })
}

#[test]
fn every_style_runs() {
    let img = sample(96, 64);
    let pal = [[0, 0, 0], [255, 255, 255]];
    let pal8: Vec<[u8; 3]> = crate::palettes_data::BUILTIN
        .iter()
        .find(|p| p.1 == "Arcade Night")
        .unwrap()
        .2
        .iter()
        .map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8])
        .collect();
    for a in ALGOS {
        for (palette, cyc) in [(&pal[..], false), (&pal8[..], false), (&pal8[..], true)] {
            let controls: Controls = algorithms::default_controls(a);
            for scale in [45.0, 10.0, 1.0] {
                let p = DitherParams {
                    style: a.id,
                    palette,
                    ordered_cycling: cyc,
                    scale,
                    luminance_threshold: 50.0,
                    controls: &controls,
                    reduction: 1.0,
                };
                let out = process(&img, &p);
                assert_eq!(out.dimensions(), img.dimensions(), "{}", a.id);
            }
        }
    }
}

#[test]
fn every_effect_runs() {
    let img = sample(80, 60);
    let mut proj = Project::default();
    for k in Kind::ADDABLE {
        proj.add_effect(k);
    }
    for e in proj.pipeline.iter_mut() {
        match &mut e.settings {
            EffectSettings::Adjustments(a) => {
                a.blur = 40.0;
                a.denoise = 30.0;
                a.hue = 40.0;
                a.contrast = 140.0;
            }
            EffectSettings::Dither(d) => d.style = "floyd-steinberg".into(),
            EffectSettings::PostProcessing(p) => {
                p.sharpen = 40.0;
                p.invert = true;
            }
            EffectSettings::EpsilonGlow(g) => g.direction = 30.0,
            EffectSettings::JpegGlitch(g) => {
                g.block_shift = 10.0;
                g.channel_swap = 50.0;
                g.scanline_offset = 40.0;
                g.block_scramble = 10.0;
                g.interlace_corruption = 50.0;
            }
            EffectSettings::Chromatic(c) => {
                c.max_displace = 6.0;
                c.red = 0.0;
                c.blue = 100.0;
            }
            _ => {}
        }
    }
    for q in [1.0, 0.5] {
        let out = render_preview(&img, &proj, 1.5, q, 1.0);
        assert_eq!(out.dimensions(), img.dimensions());
    }
    // halftone in both modes, rotated
    let mut p2 = Project::default();
    p2.transform.rotation = 1;
    p2.dither_mut().category = "halftone".into();
    let out = render(&img, &p2, 0.0);
    assert_eq!(out.dimensions(), (60, 80));
    p2.dither_mut().halftone.mode = "cmyk".into();
    let out = render(&img, &p2, 0.0);
    assert_eq!(out.dimensions(), (60, 80));
}

/// Draws every style into shots/styles.png: `cargo test contact_sheet -- --ignored`.
#[test]
#[ignore = "writes a picture for review"]
fn contact_sheet() {
    let img = sample(160, 110);
    let pal: Vec<[u8; 3]> = vec![[12, 12, 16], [230, 235, 240]];
    let cols = 10u32;
    let rows = (ALGOS.len() as u32).div_ceil(cols);
    let mut sheet = RgbaImage::from_pixel(cols * 164, rows * 114, Rgba([40, 40, 40, 255]));
    for (i, a) in ALGOS.iter().enumerate() {
        let controls = algorithms::default_controls(a);
        let p = DitherParams {
            style: a.id,
            palette: &pal,
            ordered_cycling: false,
            scale: 45.0,
            luminance_threshold: 50.0,
            controls: &controls,
            reduction: 1.0,
        };
        let out = process(&img, &p);
        let (cx, cy) = ((i as u32 % cols) * 164 + 2, (i as u32 / cols) * 114 + 2);
        image::imageops::overlay(&mut sheet, &out, cx as i64, cy as i64);
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shots");
    let _ = std::fs::create_dir_all(&dir);
    sheet.save(dir.join("styles.png")).unwrap();
}

fn dither(img: &RgbaImage, style: &str, palette: &[[u8; 3]], scale: f32, lt: f32, reduction: f32) -> RgbaImage {
    let controls = algorithms::default_controls(algorithms::find(style).unwrap());
    let ordered_cycling = false;
    process(
        img,
        &DitherParams {
            style,
            palette,
            ordered_cycling,
            scale,
            luminance_threshold: lt,
            controls: &controls,
            reduction,
        },
    )
}

#[test]
fn extreme_inputs_run() {
    for a in ALGOS {
        for (w, h) in [(1, 1), (1, 40), (33, 2)] {
            for pal in [&[][..], &[[90, 10, 200]][..], &[[7, 7, 7]; 5][..]] {
                for scale in [-1e9, 1.0, 50.0, 400.0] {
                    let out = dither(&sample(w, h), a.id, pal, scale, 100.0, 0.3);
                    assert_eq!(out.dimensions(), (w, h), "{}", a.id);
                }
            }
        }
    }
}

#[test]
fn scale_sets_flat_blocks_and_previews_shrink_them() {
    let pal = [[0, 0, 0], [255, 255, 255]];
    for (scale, reduction, side) in [(45.0, 1.0, 6), (50.0, 1.0, 1), (41.0, 0.5, 5)] {
        let out = dither(&sample(61, 47), "floyd-steinberg", &pal, scale, 0.0, reduction);
        assert!(out.enumerate_pixels().all(|(x, y, p)| p == out.get_pixel(x / side * side, y / side * side)));
        let last = out.get_pixel(0, 0);
        assert!(out.pixels().any(|p| p != last), "both colours are used");
    }
}

#[test]
fn dark_mask_and_transparency() {
    let img = RgbaImage::from_pixel(12, 12, Rgba([40, 40, 40, 77]));
    let pal = [[200, 200, 200], [9, 9, 9]];
    let masked = dither(&img, "floyd-steinberg", &pal, 50.0, 41.0, 1.0);
    assert!(masked.pixels().all(|p| p.0 == [9, 9, 9, 77]));
    let open = dither(&img, "floyd-steinberg", &pal, 50.0, 0.0, 1.0);
    assert!(open.pixels().any(|p| p.0 == [200, 200, 200, 77]));
}

#[test]
fn star_is_asked_for_once() {
    let mut s = crate::settings::AppSettings::default();
    assert_eq!([s.count_export(), s.count_export(), s.count_export()], [false, false, true]);
    s.star_asked = true;
    let json = serde_json::to_string(&s).unwrap();
    let mut s: crate::settings::AppSettings = serde_json::from_str(&json).unwrap();
    assert!(!s.count_export());
    // settings saved by older versions
    let old: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
    assert!(!old.star_asked && old.exports == 0);
}

#[test]
fn updates_are_looked_for_once_a_day() {
    let day = crate::update::CHECK_EVERY;
    let mut s: crate::settings::AppSettings = serde_json::from_str("{}").unwrap();
    assert!(s.update_check_due(day * 9));
    s.updates_checked = day * 9;
    assert!(!s.update_check_due(day * 10 - 1) && s.update_check_due(day * 10));
    s.check_updates = false;
    assert!(!s.update_check_due(day * 99));
}

#[test]
fn hex_colours() {
    use crate::util::parse_hex;
    assert_eq!(parse_hex(" #0a0B0c "), Some([10, 11, 12]));
    assert_eq!(parse_hex("fff"), Some([255, 255, 255]));
    // six bytes, but not six characters
    for bad in ["", "12345", "gggggg", "1\u{430}234", "\u{20ac}\u{20ac}"] {
        assert_eq!(parse_hex(bad), None, "{bad}");
    }
}

#[test]
fn palette_json_roundtrip() {
    let p = crate::palette::Palette {
        id: "x".into(),
        category: "Test".into(),
        name: "Two".into(),
        colors: vec![[1, 2, 3], [250, 251, 252]],
        user: true,
    };
    let json = crate::palette::palette_to_json(&p);
    let back = crate::palette::parse_palette_json(&json, "fallback").unwrap();
    assert_eq!(back.colors, p.colors);
    assert_eq!(back.name, "Two");
}

#[test]
fn project_serialises() {
    let mut p = Project::default();
    p.add_effect(Kind::Tint);
    let s = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&s).unwrap();
    assert_eq!(back, p);
}
