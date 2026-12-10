//! Regenerates the app icon files in assets/icon/: `cargo run --example make_icon`.

use image::{imageops::FilterType, Rgba, RgbaImage};
use std::io::Write;

fn rounded_rect_alpha(x: f32, y: f32, m: f32, size: f32, r: f32) -> f32 {
    // signed-distance coverage of a rounded square
    let (lo, hi) = (m + r, size - m - r);
    let dx = (lo - x).max(x - hi).max(0.0);
    let dy = (lo - y).max(y - hi).max(0.0);
    let d = (dx * dx + dy * dy).sqrt() - r;
    (0.5 - d).clamp(0.0, 1.0)
}

fn draw(size: u32) -> RgbaImage {
    let s = size as f32;
    let mut img = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    let (m, r) = (s * 0.04, s * 0.21);
    for y in 0..size {
        for x in 0..size {
            let a = rounded_rect_alpha(x as f32 + 0.5, y as f32 + 0.5, m, s, r);
            if a > 0.0 {
                let inner = rounded_rect_alpha(x as f32 + 0.5, y as f32 + 0.5, m + s / 128.0, s, r - s / 128.0);
                let c = if inner < 1.0 { [42u8, 50, 60] } else { [14, 16, 20] };
                img.put_pixel(x, y, Rgba([c[0], c[1], c[2], (a * 255.0) as u8]));
            }
        }
    }
    let bayer = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    let cells = 24;
    let cell = s * 0.72 / cells as f32;
    let o = s * 0.14;
    let (cx, cy, rad) = (s / 2.0, s / 2.0, s * 0.34);
    let (lx, ly) = (cx - rad * 0.38, cy - rad * 0.42);
    for yy in 0..cells {
        for xx in 0..cells {
            let px = o + (xx as f32 + 0.5) * cell;
            let py = o + (yy as f32 + 0.5) * cell;
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            if d > rad {
                continue;
            }
            let shade = 1.0 - (((px - lx).powi(2) + (py - ly).powi(2)).sqrt() / (rad * 1.55)).min(1.0);
            let th = (bayer[(yy % 4) * 4 + xx % 4] + 0.5) / 16.0;
            let col = if shade > th {
                Some([232u8, 237, 242])
            } else if d > rad * 0.86 && (xx + yy) % 2 == 0 {
                Some([138, 171, 204])
            } else {
                None
            };
            if let Some(c) = col {
                let half = cell * 0.42;
                for y in (py - half).max(0.0) as u32..((py + half) as u32).min(size) {
                    for x in (px - half).max(0.0) as u32..((px + half) as u32).min(size) {
                        img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
                    }
                }
            }
        }
    }
    img
}

fn png_bytes(img: &RgbaImage) -> Vec<u8> {
    let mut v = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png).unwrap();
    v
}

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("icon");
    std::fs::create_dir_all(&dir).unwrap();
    let big = draw(1024);
    let at = |n: u32| image::imageops::resize(&big, n, n, FilterType::Lanczos3);
    at(512).save(dir.join("icon.png")).unwrap();
    for n in [32u32, 128, 256] {
        at(n).save(dir.join(format!("{n}x{n}.png"))).unwrap();
    }
    let sizes = [16u32, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&n| png_bytes(&at(n))).collect();
    let mut ico = Vec::new();
    ico.write_all(&0u16.to_le_bytes()).unwrap();
    ico.write_all(&1u16.to_le_bytes()).unwrap();
    ico.write_all(&(sizes.len() as u16).to_le_bytes()).unwrap();
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (i, &n) in sizes.iter().enumerate() {
        let b = if n >= 256 { 0u8 } else { n as u8 };
        ico.extend_from_slice(&[b, b, 0, 0]);
        ico.write_all(&1u16.to_le_bytes()).unwrap();
        ico.write_all(&32u16.to_le_bytes()).unwrap();
        ico.write_all(&(pngs[i].len() as u32).to_le_bytes()).unwrap();
        ico.write_all(&offset.to_le_bytes()).unwrap();
        offset += pngs[i].len() as u32;
    }
    for p in &pngs {
        ico.extend_from_slice(p);
    }
    std::fs::write(dir.join("icon.ico"), ico).unwrap();
    println!("icons written to {}", dir.display());
}
