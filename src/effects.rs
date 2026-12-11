//! Image effects of the pipeline (everything except the dither styles).
//!
//! Each effect reproduces the original's image worker step by step, including
//! its number handling (f64 maths, `Uint8ClampedArray` rounding, the seeded
//! generator), so results match byte for byte. See MECHANICS.md.

use crate::jsnum::{clamped_u8, hsl_to_rgb, hue_rotate, js_rem, js_round, rgb_to_hsl, SinRng};
use image::RgbaImage;
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ settings

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Adjustments {
    pub enabled: bool,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub midtones: f32,
    pub highlights: f32,
    pub blur: f32,
    pub denoise: f32,
    pub hue: f32,
}
impl Default for Adjustments {
    fn default() -> Self {
        Adjustments {
            enabled: true,
            brightness: 100.0,
            contrast: 100.0,
            saturation: 100.0,
            midtones: 50.0,
            highlights: 50.0,
            blur: 0.0,
            denoise: 0.0,
            hue: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PostProcessing {
    pub enabled: bool,
    pub invert: bool,
    pub sharpen: f32,
    pub blur: f32,
    pub hue: f32,
}
impl Default for PostProcessing {
    fn default() -> Self {
        PostProcessing { enabled: true, invert: false, sharpen: 0.0, blur: 0.0, hue: 0.0 }
    }
}

pub const BLEND_MODES: &[(&str, &str)] = &[
    ("normal", "Normal"),
    ("multiply", "Multiply"),
    ("screen", "Screen"),
    ("overlay", "Overlay"),
    ("darken", "Darken"),
    ("lighten", "Lighten"),
    ("color-dodge", "Color Dodge"),
    ("color-burn", "Color Burn"),
    ("hard-light", "Hard Light"),
    ("soft-light", "Soft Light"),
    ("difference", "Difference"),
    ("exclusion", "Exclusion"),
    ("hue", "Hue"),
    ("saturation", "Saturation"),
    ("color", "Color"),
    ("luminosity", "Luminosity"),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tint {
    pub enabled: bool,
    pub color: [u8; 3],
    pub blend_mode: String,
    pub opacity: f32,
}
impl Default for Tint {
    fn default() -> Self {
        Tint { enabled: true, color: [255, 0, 0], blend_mode: "multiply".into(), opacity: 50.0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EpsilonGlow {
    pub enabled: bool,
    pub threshold: f32,
    pub threshold_smoothing: f32,
    pub radius: f32,
    pub radius_compensation: bool,
    pub intensity: f32,
    pub aspect_ratio: f32,
    pub direction: f32,
    pub falloff: f32,
    pub epsilon: f32,
    pub distance_scale: f32,
}
impl Default for EpsilonGlow {
    fn default() -> Self {
        EpsilonGlow {
            enabled: true,
            threshold: 25.0,
            threshold_smoothing: 25.0,
            radius: 25.0,
            radius_compensation: true,
            intensity: 500.0,
            aspect_ratio: 100.0,
            direction: 0.0,
            falloff: 10.0,
            epsilon: 50.0,
            distance_scale: 150.0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct JpegGlitch {
    pub enabled: bool,
    pub block_shift: f32,
    pub channel_swap: f32,
    pub scanline_offset: f32,
    pub block_scramble: f32,
    pub interlace_corruption: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Chromatic {
    pub enabled: bool,
    pub max_displace: f32,
    pub red: f32,
    pub green: f32,
    pub blue: f32,
}
impl Default for Chromatic {
    fn default() -> Self {
        Chromatic { enabled: true, max_displace: 0.0, red: 50.0, green: 50.0, blue: 50.0 }
    }
}

pub const TEMPORAL_PATTERNS: &[(&str, &str)] = &[
    ("noise", "Noise"),
    ("blue-noise", "Blue Noise"),
    ("wave", "Wave"),
    ("interference", "Interference"),
    ("horizontal-scan", "Horizontal Scan"),
    ("vertical-scan", "Vertical Scan"),
    ("diagonal", "Diagonal"),
    ("spiral", "Spiral"),
    ("random-walk", "Random Walk"),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Temporal {
    pub enabled: bool,
    pub intensity: f32,
    pub speed: f32,
    pub pattern: String,
}
impl Default for Temporal {
    fn default() -> Self {
        Temporal { enabled: true, intensity: 5.0, speed: 5.0, pattern: "noise".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Halftone {
    pub mode: String,
    pub cell_size: f32,
    pub dot_gain: f32,
    pub gray_angle: f32,
    pub cyan_angle: f32,
    pub magenta_angle: f32,
    pub yellow_angle: f32,
    pub black_angle: f32,
    pub gcr: f32,
    pub use_phase_offsets: bool,
    pub supersample: u32,
}
impl Default for Halftone {
    fn default() -> Self {
        Halftone {
            mode: "grayscale".into(),
            cell_size: 10.0,
            dot_gain: 0.2,
            gray_angle: 45.0,
            cyan_angle: 15.0,
            magenta_angle: 75.0,
            yellow_angle: 0.0,
            black_angle: 45.0,
            gcr: 1.0,
            use_phase_offsets: true,
            supersample: 4,
        }
    }
}

// ------------------------------------------------------------------ helpers

/// Run `f(row_index, row_bytes)` over the rows of an RGBA buffer on all cores.
/// Only for per-pixel work where rows are independent, so results stay exact.
pub fn par_rows(buf: &mut [u8], width: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let row = width * 4;
    if row == 0 {
        return;
    }
    let rows = buf.len() / row;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    let per = rows.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (ci, chunk) in buf.chunks_mut(per * row).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (ri, r) in chunk.chunks_mut(row).enumerate() {
                    f(ci * per + ri, r);
                }
            });
        }
    });
}

/// Box blur as in the worker: per pass a horizontal sliding window into a
/// fresh buffer, then a vertical one; every store rounds like `Uint8ClampedArray`.
fn box_blur(img: &mut RgbaImage, amount: f32) {
    if amount == 0.0 {
        return;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w == 0 || h == 0 {
        return;
    }
    let a = amount as f64;
    let passes = ((a / 15.0).floor() as usize).max(1);
    let r = ((a / 200.0 * 25.0).floor() as usize).max(1);
    let mut p: Vec<u8> = img.as_raw().clone();
    for _ in 0..passes {
        let src = p.clone();
        let mut b = vec![0u8; src.len()];
        par_rows(&mut b, w, |y, out| {
            let row = y * w * 4;
            let mut s = [0f64; 3];
            let mut n = 0f64;
            for x in 0..=r.min(w - 1) {
                let k = row + x * 4;
                s[0] += src[k] as f64;
                s[1] += src[k + 1] as f64;
                s[2] += src[k + 2] as f64;
                n += 1.0;
            }
            for x in 0..w {
                let k = row + x * 4;
                out[x * 4] = clamped_u8(s[0] / n);
                out[x * 4 + 1] = clamped_u8(s[1] / n);
                out[x * 4 + 2] = clamped_u8(s[2] / n);
                out[x * 4 + 3] = src[k + 3];
                if x >= r {
                    let q = row + (x - r) * 4;
                    s[0] -= src[q] as f64;
                    s[1] -= src[q + 1] as f64;
                    s[2] -= src[q + 2] as f64;
                    n -= 1.0;
                }
                if x + r + 1 < w {
                    let q = row + (x + r + 1) * 4;
                    s[0] += src[q] as f64;
                    s[1] += src[q + 1] as f64;
                    s[2] += src[q + 2] as f64;
                    n += 1.0;
                }
            }
        });
        p = b;
        let wv = p.clone();
        for x in 0..w {
            let mut s = [0f64; 3];
            let mut n = 0f64;
            for y in 0..=r.min(h - 1) {
                let k = (y * w + x) * 4;
                s[0] += wv[k] as f64;
                s[1] += wv[k + 1] as f64;
                s[2] += wv[k + 2] as f64;
                n += 1.0;
            }
            for y in 0..h {
                let k = (y * w + x) * 4;
                p[k] = clamped_u8(s[0] / n);
                p[k + 1] = clamped_u8(s[1] / n);
                p[k + 2] = clamped_u8(s[2] / n);
                p[k + 3] = wv[k + 3];
                if y >= r {
                    let q = ((y - r) * w + x) * 4;
                    s[0] -= wv[q] as f64;
                    s[1] -= wv[q + 1] as f64;
                    s[2] -= wv[q + 2] as f64;
                    n -= 1.0;
                }
                if y + r + 1 < h {
                    let q = ((y + r + 1) * w + x) * 4;
                    s[0] += wv[q] as f64;
                    s[1] += wv[q + 1] as f64;
                    s[2] += wv[q + 2] as f64;
                    n += 1.0;
                }
            }
        }
    }
    img.copy_from_slice(&p);
}

/// Edge-preserving (bilateral) denoise: radius max(1, round(d/20)), σ = 10 + d/100·60.
fn denoise(img: &mut RgbaImage, amount: f32) {
    if amount == 0.0 {
        return;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let d = amount as f64;
    let r = (js_round(d / 20.0) as usize).max(1);
    let sigma = 10.0 + d / 100.0 * 60.0;
    let l = 2.0 * sigma * sigma;
    let src = img.as_raw().clone();
    par_rows(img, w, |y, out| {
        for x in 0..w {
            let k0 = (y * w + x) * 4;
            let (cr, cg, cb) = (src[k0] as f64, src[k0 + 1] as f64, src[k0 + 2] as f64);
            let (mut ar, mut ag, mut ab, mut ws) = (0f64, 0f64, 0f64, 0f64);
            for yy in y.saturating_sub(r)..=(y + r).min(h - 1) {
                for xx in x.saturating_sub(r)..=(x + r).min(w - 1) {
                    let k = (yy * w + xx) * 4;
                    let (dr, dg, db) = (src[k] as f64 - cr, src[k + 1] as f64 - cg, src[k + 2] as f64 - cb);
                    let wt = (-(dr * dr + dg * dg + db * db) / l).exp();
                    ar += src[k] as f64 * wt;
                    ag += src[k + 1] as f64 * wt;
                    ab += src[k + 2] as f64 * wt;
                    ws += wt;
                }
            }
            out[x * 4] = clamped_u8(ar / ws);
            out[x * 4 + 1] = clamped_u8(ag / ws);
            out[x * 4 + 2] = clamped_u8(ab / ws);
            out[x * 4 + 3] = src[k0 + 3];
        }
    });
}

// ------------------------------------------------------------------ adjustments

pub fn apply_adjustments(img: &mut RgbaImage, a: &Adjustments) {
    box_blur(img, a.blur);
    denoise(img, a.denoise);
    let w = img.width() as usize;
    let (bri, con, sat, mid, hig, hue) = (
        a.brightness as f64,
        a.contrast as f64,
        a.saturation as f64,
        a.midtones as f64,
        a.highlights as f64,
        a.hue as f64,
    );
    par_rows(img, w, |_, row| {
        for p in row.chunks_mut(4) {
            let (mut r, mut g, mut b) = (p[0] as f64, p[1] as f64, p[2] as f64);
            if bri != 100.0 {
                let f = bri / 100.0;
                let c = |v: f64| (v * f).clamp(0.0, 255.0);
                (r, g, b) = (c(r), c(g), c(b));
            }
            if con != 100.0 {
                let s = (con - 100.0) / 100.0;
                let c = |v: f64| (((v / 255.0 - 0.5) * (1.0 + s) + 0.5) * 255.0).clamp(0.0, 255.0);
                (r, g, b) = (c(r), c(g), c(b));
            }
            if sat != 100.0 {
                let n = sat / 100.0;
                let o = 0.299 * r + 0.587 * g + 0.114 * b;
                let c = |v: f64| (o + n * (v - o)).clamp(0.0, 255.0);
                (r, g, b) = (c(r), c(g), c(b));
            }
            if mid != 50.0 {
                let s = (mid - 50.0) / 50.0;
                let c = |v: f64| {
                    let c = v / 255.0;
                    let n = (-((c - 0.5) * 2.0).powi(2)).exp();
                    ((c + s * n * 0.5) * 255.0).clamp(0.0, 255.0)
                };
                (r, g, b) = (c(r), c(g), c(b));
            }
            if hig != 50.0 {
                let s = (hig - 50.0) / 50.0;
                let c = |v: f64| {
                    let c = v / 255.0;
                    let n = ((c - 0.5).max(0.0) * 2.0).powi(2);
                    ((c + s * n * 0.5) * 255.0).clamp(0.0, 255.0)
                };
                (r, g, b) = (c(r), c(g), c(b));
            }
            if hue != 0.0 {
                [r, g, b] = hue_rotate(r, g, b, hue);
            }
            p[0] = clamped_u8(r);
            p[1] = clamped_u8(g);
            p[2] = clamped_u8(b);
        }
    });
}

// ------------------------------------------------------------------ post processing

pub fn apply_post(img: &mut RgbaImage, p: &PostProcessing) {
    if p.sharpen > 0.0 {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let a = p.sharpen as f64 / 100.0 * 5.0;
        let (u, l) = (1.0 + 4.0 * a, -a);
        let src = img.as_raw().clone();
        par_rows(img, w, |y, out| {
            if y == 0 || y + 1 >= h {
                return;
            }
            let f = w * 4;
            for x in 1..w.saturating_sub(1) {
                let m = y * f + x * 4;
                for ch in 0..3 {
                    let k = m + ch;
                    // the 3x3 kernel [0 l 0; l u l; 0 l 0]
                    let v = src[k - f] as f64 * l
                        + src[k - 4] as f64 * l
                        + src[k] as f64 * u
                        + src[k + 4] as f64 * l
                        + src[k + f] as f64 * l;
                    out[x * 4 + ch] = clamped_u8(v.clamp(0.0, 255.0));
                }
            }
        });
    }
    box_blur(img, p.blur);
    let w = img.width() as usize;
    let (inv, hue) = (p.invert, p.hue as f64);
    if inv || hue != 0.0 {
        par_rows(img, w, |_, row| {
            for px in row.chunks_mut(4) {
                if inv {
                    px[0] = 255 - px[0];
                    px[1] = 255 - px[1];
                    px[2] = 255 - px[2];
                }
                if hue != 0.0 {
                    let c = hue_rotate(px[0] as f64, px[1] as f64, px[2] as f64, hue);
                    px[0] = clamped_u8(c[0]);
                    px[1] = clamped_u8(c[1]);
                    px[2] = clamped_u8(c[2]);
                }
            }
        });
    }
}

// ------------------------------------------------------------------ tint

/// One blend mode; `e` = base channel, `t` = tint channel (0..255).
fn blend_channel(mode: &str, e: f64, t: f64) -> f64 {
    match mode {
        "normal" => t,
        "multiply" => e * t / 255.0,
        "screen" => 255.0 - (255.0 - e) * (255.0 - t) / 255.0,
        "overlay" => {
            if e < 128.0 {
                2.0 * e * t / 255.0
            } else {
                255.0 - 2.0 * (255.0 - e) * (255.0 - t) / 255.0
            }
        }
        "darken" => e.min(t),
        "lighten" => e.max(t),
        "color-dodge" => {
            if t == 255.0 {
                255.0
            } else {
                (e * 255.0 / (255.0 - t)).min(255.0)
            }
        }
        "color-burn" => {
            if t == 0.0 {
                0.0
            } else {
                (255.0 - (255.0 - e) * 255.0 / t).max(0.0)
            }
        }
        "hard-light" => {
            if t < 128.0 {
                2.0 * e * t / 255.0
            } else {
                255.0 - 2.0 * (255.0 - e) * (255.0 - t) / 255.0
            }
        }
        "soft-light" => {
            let (s, c) = (t / 255.0, e / 255.0);
            js_round((2.0 * c * s + c * c * (1.0 - 2.0 * s)) * 255.0)
        }
        "difference" => (e - t).abs(),
        "exclusion" => e + t - 2.0 * e * t / 255.0,
        _ => t,
    }
}

/// Blend a whole pixel (the HSL modes mix channels).
pub fn blend(mode: &str, base: [f64; 3], top: [f64; 3]) -> [f64; 3] {
    match mode {
        "hue" | "saturation" | "color" | "luminosity" => {
            let (bh, bs, bl) = rgb_to_hsl(base[0], base[1], base[2]);
            let (th, ts, tl) = rgb_to_hsl(top[0], top[1], top[2]);
            let (h, s, l) = match mode {
                "hue" => (th, bs, bl),
                "saturation" => (bh, ts, bl),
                "color" => (th, ts, bl),
                _ => (bh, bs, tl),
            };
            hsl_to_rgb(h, s, l)
        }
        m => [blend_channel(m, base[0], top[0]), blend_channel(m, base[1], top[1]), blend_channel(m, base[2], top[2])],
    }
}

pub fn apply_tint(img: &mut RgbaImage, t: &Tint) {
    if t.opacity == 0.0 {
        return;
    }
    let o = t.opacity as f64 / 100.0;
    let top = [t.color[0] as f64, t.color[1] as f64, t.color[2] as f64];
    let mode = t.blend_mode.clone();
    let w = img.width() as usize;
    par_rows(img, w, |_, row| {
        for p in row.chunks_mut(4) {
            let base = [p[0] as f64, p[1] as f64, p[2] as f64];
            let b = blend(&mode, base, top);
            for c in 0..3 {
                p[c] = clamped_u8(js_round(base[c] + (b[c] - base[c]) * o));
            }
        }
    });
}

// ------------------------------------------------------------------ chromatic

pub fn apply_chromatic(img: &mut RgbaImage, c: &Chromatic) {
    let m = c.max_displace as f64;
    let shift = |v: f32| {
        let a = (v as f64 - 50.0) / 50.0;
        (js_round(a * m) as i64, js_round(a * m * 0.5) as i64)
    };
    let d = [shift(c.red), shift(c.green), shift(c.blue)];
    if d.iter().all(|&(x, y)| x == 0 && y == 0) {
        return;
    }
    let (w, h) = (img.width() as i64, img.height() as i64);
    let src = img.as_raw().clone();
    par_rows(img, w as usize, |y, row| {
        for x in 0..w {
            for ch in 0..3 {
                let sy = (y as i64 - d[ch].1 + h) % h;
                let sx = (x - d[ch].0 + w) % w;
                row[x as usize * 4 + ch] = src[((sy.rem_euclid(h) * w + sx.rem_euclid(w)) * 4) as usize + ch];
            }
        }
    });
}

// ------------------------------------------------------------------ temporal variation

pub fn apply_temporal(img: &mut RgbaImage, t: &Temporal, time: f32) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let amp = t.intensity as f64 * 2.5;
    let p = (t.speed as f64).powi(3);
    let a = time as f64;
    let pattern = t.pattern.clone();
    par_rows(img, w, |y, row| {
        let m = y as f64;
        for x in 0..w {
            let g = x as f64;
            let v = match pattern.as_str() {
                "blue-noise" => {
                    let xx = (g * 12.9898 + m * 78.233 + a * p * 43.5453).sin() * 43758.5453;
                    let k = (g * 93.9898 + m * 67.345 + a * p * 23.1406).sin() * 27183.2818;
                    ((js_rem(xx, 1.0) + js_rem(k, 1.0)) / 2.0 - 0.5) * 2.0 * amp
                }
                "wave" => (g * 0.05 + m * 0.05 + a * p).sin() * amp,
                "interference" => {
                    ((g * 0.1 + a * p).sin() + (m * 0.15 + a * p * 1.3).sin() + ((g + m) * 0.08 + a * p * 0.9).sin())
                        * (amp / 3.0)
                }
                "horizontal-scan" => ((m + a * p * 50.0) * 0.3).sin() * amp,
                "vertical-scan" => ((g + a * p * 50.0) * 0.3).sin() * amp,
                "diagonal" => ((g + m + a * p * 50.0) * 0.2).sin() * amp,
                "spiral" => {
                    let (dx, dy) = (g - w as f64 / 2.0, m - h as f64 / 2.0);
                    ((dx * dx + dy * dy).sqrt() * 0.1 + dy.atan2(dx) * 2.0 + a * p).sin() * amp
                }
                "random-walk" => {
                    let r = js_rem(g * 7919.0 + m * 7927.0 + (a * p).floor(), 1e3);
                    ((r * 0.1).sin() * 0.5 + (r * 0.17).cos() * 0.5) * amp
                }
                "noise" => (g * 0.1 + a * p).sin() * (m * 0.1 + a * p * 0.7).cos() * amp,
                _ => 0.0,
            };
            for ch in 0..3 {
                let k = x * 4 + ch;
                row[k] = clamped_u8((row[k] as f64 + v).clamp(0.0, 255.0));
            }
        }
    });
}

// ------------------------------------------------------------------ JPEG glitch

const BLOCK: usize = 8;

fn copy_block(dst: &mut [u8], src: &[u8], w: usize, (sy, sx): (usize, usize), (dy, dx): (usize, usize)) {
    for yy in 0..BLOCK {
        let s = ((sy + yy) * w + sx) * 4;
        let d = ((dy + yy) * w + dx) * 4;
        dst[d..d + BLOCK * 4].copy_from_slice(&src[s..s + BLOCK * 4]);
    }
}

/// Block shift: 30 % of 8-px blocks jump up to ⌊amount/8⌋ blocks; positions
/// already written are skipped; black bytes fall back to the source.
fn block_shift(e: &[u8], w: usize, h: usize, amount: f64) -> Vec<u8> {
    let mut n = vec![0u8; e.len()];
    let a = ((amount / BLOCK as f64).floor() as i64).max(1);
    let mut rng = SinRng::new(42.0);
    let mut seen = std::collections::HashSet::new();
    let mut r = 0;
    while (r as i64) < h as i64 - BLOCK as i64 {
        let mut f = 0;
        while (f as i64) < w as i64 - BLOCK as i64 {
            if !seen.contains(&(r, f)) {
                if rng.random() < 0.3 {
                    let dy = rng.randint(-a, a + 1);
                    let dx = rng.randint(-a, a + 1);
                    let m = (r as i64 + dy * BLOCK as i64).clamp(0, (h - BLOCK) as i64) as usize;
                    let g = (f as i64 + dx * BLOCK as i64).clamp(0, (w - BLOCK) as i64) as usize;
                    copy_block(&mut n, e, w, (r, f), (m, g));
                    seen.insert((m, g));
                } else {
                    copy_block(&mut n, e, w, (r, f), (r, f));
                    seen.insert((r, f));
                }
            }
            f += BLOCK;
        }
        r += BLOCK;
    }
    // byte-wise restore, exactly as the worker does it (reads past the end are
    // `undefined`, which never equals 0)
    let len = n.len();
    for i in 0..len {
        let z1 = i + 1 < len && n[i + 1] == 0;
        let z2 = i + 2 < len && n[i + 2] == 0;
        if n[i] == 0 && z1 && z2 {
            for k in 0..4 {
                if i + k < len {
                    n[i + k] = e[i + k];
                }
            }
        }
    }
    n
}

fn block_scramble(e: &[u8], w: usize, h: usize, amount: f64) -> Vec<u8> {
    let mut n = vec![0u8; e.len()];
    let p = (amount / 20.0).min(1.0);
    let mut rng = SinRng::new(42.0);
    let mut blocks = Vec::new();
    let mut f = 0;
    while (f as i64) < h as i64 - BLOCK as i64 {
        let mut i = 0;
        while (i as i64) < w as i64 - BLOCK as i64 {
            blocks.push((f, i));
            i += BLOCK;
        }
        f += BLOCK;
    }
    let mut shuffled = blocks.clone();
    for f in (1..shuffled.len()).rev() {
        let i = rng.randint(0, f as i64 + 1) as usize;
        shuffled.swap(f, i);
    }
    for (k, &target) in blocks.iter().enumerate() {
        let src = if rng.random() < p { shuffled[k] } else { target };
        copy_block(&mut n, e, w, src, target);
    }
    for i in (0..n.len()).step_by(4) {
        if n[i] == 0 && n[i + 1] == 0 && n[i + 2] == 0 {
            n[i..i + 4].copy_from_slice(&e[i..i + 4]);
        }
    }
    n
}

fn channel_swap(e: &[u8], w: usize, h: usize, amount: f64) -> Vec<u8> {
    let mut n = e.to_vec();
    let c = amount / 100.0;
    let perms = [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let mut rng = SinRng::new(42.0);
    let mut l = 0;
    while (l as i64) < h as i64 - BLOCK as i64 {
        let mut r = 0;
        while (r as i64) < w as i64 - BLOCK as i64 {
            if rng.random() < c {
                let f = perms[rng.randint(0, perms.len() as i64) as usize];
                for yy in 0..BLOCK {
                    for xx in 0..BLOCK {
                        let p = ((l + yy) * w + r + xx) * 4;
                        let m = [e[p], e[p + 1], e[p + 2]];
                        n[p] = m[f[0]];
                        n[p + 1] = m[f[1]];
                        n[p + 2] = m[f[2]];
                    }
                }
            }
            r += BLOCK;
        }
        l += BLOCK;
    }
    n
}

fn scanline_offset(e: &[u8], w: usize, h: usize, amount: f64) -> Vec<u8> {
    let mut n = e.to_vec();
    let a = amount / 100.0;
    let u = (w as f64 * a * 0.3).floor() as i64;
    let mut rng = SinRng::new(42.0);
    for l in 0..h {
        if rng.random() < a * 0.5 {
            let r = rng.randint(-u, u + 1);
            if r != 0 {
                let f = l * w * 4;
                for x in 0..w {
                    let sx = ((x as i64 - r + w as i64) % w as i64).rem_euclid(w as i64) as usize;
                    n[f + x * 4..f + x * 4 + 4].copy_from_slice(&e[f + sx * 4..f + sx * 4 + 4]);
                }
            }
        }
    }
    n
}

fn interlace_corruption(e: &[u8], w: usize, h: usize, amount: f64) -> Vec<u8> {
    let mut n = e.to_vec();
    let a = amount / 100.0;
    let mut rng = SinRng::new(42.0);
    let row = w * 4;
    let mut u = 0;
    while u < h {
        if rng.random() < a {
            let l = rng.randint(0, 4);
            let r = u * row;
            if l == 0 && u > 0 {
                n.copy_within(r - row..r, r);
            } else if l == 1 && u + 1 < h {
                n.copy_within(r + row..r + 2 * row, r);
            } else if l == 2 && u > 0 && u + 1 < h {
                for i in 0..row {
                    n[r + i] = ((n[r - row + i] as u16 + n[r + row + i] as u16) / 2) as u8;
                }
            } else if l == 3 {
                let lim = (w as f64 / 10.0).floor() as i64;
                let f = rng.randint(-lim, lim + 1);
                for x in 0..w {
                    let m = ((x as i64 - f + w as i64) % w as i64).rem_euclid(w as i64) as usize;
                    n[r + x * 4..r + x * 4 + 4].copy_from_slice(&e[r + m * 4..r + m * 4 + 4]);
                }
            }
        }
        u += 2;
    }
    n
}

pub fn apply_jpeg_glitch(img: &mut RgbaImage, g: &JpegGlitch) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut o = img.as_raw().clone();
    if g.block_shift > 0.0 {
        o = block_shift(&o, w, h, g.block_shift as f64);
    }
    if g.block_scramble > 0.0 {
        o = block_scramble(&o, w, h, g.block_scramble as f64);
    }
    if g.channel_swap > 0.0 {
        o = channel_swap(&o, w, h, g.channel_swap as f64);
    }
    if g.scanline_offset > 0.0 {
        o = scanline_offset(&o, w, h, g.scanline_offset as f64);
    }
    if g.interlace_corruption > 0.0 {
        o = interlace_corruption(&o, w, h, g.interlace_corruption as f64);
    }
    img.copy_from_slice(&o);
}

// ------------------------------------------------------------------ epsilon glow
//
// Planes are Float32Array in the worker: values are stored as f32 while the
// arithmetic runs in f64. The helpers below keep that split.

fn gauss_kernel(sigma: f64) -> Vec<f32> {
    let t = (sigma * 3.0).ceil() as i64;
    let a = 2.0 * sigma * sigma;
    let mut k: Vec<f32> = Vec::with_capacity((2 * t + 1) as usize);
    let mut u = 0f64;
    for r in 0..(2 * t + 1) {
        let f = (r - t) as f64;
        let i = (-(f * f) / a).exp();
        k.push(i as f32);
        u += i;
    }
    let l = 1.0 / u;
    for v in k.iter_mut() {
        *v = (*v as f64 * l) as f32;
    }
    k
}

fn gauss_axis(p: &[f32], w: usize, h: usize, sigma: f64, horizontal: bool) -> Vec<f32> {
    let k = gauss_kernel(sigma);
    let t = (sigma * 3.0).ceil() as i64;
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0f64;
            for (j, kv) in k.iter().enumerate() {
                let o = j as i64 - t;
                let idx = if horizontal {
                    y * w + (x as i64 + o).clamp(0, w as i64 - 1) as usize
                } else {
                    (y as i64 + o).clamp(0, h as i64 - 1) as usize * w + x
                };
                s += p[idx] as f64 * *kv as f64;
            }
            out[y * w + x] = s as f32;
        }
    }
    out
}

fn box_axis(p: &[f32], w: usize, h: usize, r: usize, horizontal: bool) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    let inv = 1.0 / (2 * r + 1) as f64;
    let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
    let idx = |o: usize, i: usize| if horizontal { o * w + i } else { i * w + o };
    let last = inner as i64 - 1;
    for o in 0..outer {
        let mut s = 0f64;
        for i in -(r as i64)..=(r as i64) {
            s += p[idx(o, i.clamp(0, last) as usize)] as f64;
        }
        out[idx(o, 0)] = (s * inv) as f32;
        for i in 1..inner {
            let sub = (i as i64 - r as i64 - 1).max(0) as usize;
            let add = (i + r).min(inner - 1);
            s += p[idx(o, add)] as f64 - p[idx(o, sub)] as f64;
            out[idx(o, i)] = (s * inv) as f32;
        }
    }
    out
}

fn blur_plane(p: &[f32], w: usize, h: usize, sx: f64, sy: f64) -> Vec<f32> {
    if (sx + sy) / 2.0 > 8.0 {
        let rx = js_round((12.0 * sx * sx / 3.0).sqrt() / 2.0) as usize;
        let ry = js_round((12.0 * sy * sy / 3.0).sqrt() / 2.0) as usize;
        let mut q = p.to_vec();
        for _ in 0..3 {
            q = box_axis(&q, w, h, rx, true);
            q = box_axis(&q, w, h, ry, false);
        }
        return q;
    }
    let a = gauss_axis(p, w, h, sx, true);
    gauss_axis(&a, w, h, sy, false)
}

fn rotate_plane(p: &[f32], w: usize, h: usize, deg: f64) -> Vec<f32> {
    let a = deg * std::f64::consts::PI / 180.0;
    let (u, l) = (a.cos(), a.sin());
    let (r, f) = (w as f64 / 2.0, h as f64 / 2.0);
    let mirror = |v: i64, n: i64| -> usize {
        let mut v = v;
        while v < 0 || v >= n {
            if v < 0 {
                v = -v - 1;
            }
            if v >= n {
                v = 2 * n - v - 1;
            }
        }
        v.clamp(0, n - 1) as usize
    };
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (m, xx) = (x as f64 - r, y as f64 - f);
            let k = u * m - l * xx + r;
            let d = l * m + u * xx + f;
            let (x0, y0) = (k.floor() as i64, d.floor() as i64);
            let (tx, ty) = (k - x0 as f64, d - y0 as f64);
            let g = |xi: i64, yi: i64| p[mirror(yi, h as i64) * w + mirror(xi, w as i64)] as f64;
            out[y * w + x] = (g(x0, y0) * (1.0 - tx) * (1.0 - ty)
                + g(x0 + 1, y0) * tx * (1.0 - ty)
                + g(x0, y0 + 1) * (1.0 - tx) * ty
                + g(x0 + 1, y0 + 1) * tx * ty) as f32;
        }
    }
    out
}

/// 2048-entry falloff table 1/(dⁿ + ε) over 0..max distance, linearly interpolated.
fn falloff_weights(dist: &[f32], n: f64, eps: f64) -> Vec<f32> {
    const N: usize = 2048;
    let maxd = dist.iter().fold(0f32, |m, &v| if v > m { v } else { m }) as f64;
    if maxd == 0.0 {
        return vec![1.0; dist.len()];
    }
    let step = maxd / (N - 1) as f64;
    let table: Vec<f32> = (0..N)
        .map(|u| {
            let l = u as f64 * step;
            let v = if (n - 2.0).abs() < 1e-6 { 1.0 / (l * l + eps) } else { 1.0 / (l.powf(n) + eps) };
            v as f32
        })
        .collect();
    let scale = (N - 1) as f64 / maxd;
    dist.iter()
        .map(|&d| {
            let f = d as f64 * scale;
            let i = f.floor() as usize;
            let i = i.min(N - 1);
            let hi = (i + 1).min(N - 1);
            let p = f - i as f64;
            (table[i] as f64 * (1.0 - p) + table[hi] as f64 * p) as f32
        })
        .collect()
}

pub fn apply_glow(img: &mut RgbaImage, g: &EpsilonGlow) {
    let r = g.intensity as f64 / 100.0;
    if r == 0.0 {
        return;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let n = w * h;
    let a = g.threshold as f64 / 100.0;
    let u = g.threshold_smoothing as f64 / 100.0;
    let inv = 1.0 / 255.0;
    let raw = img.as_raw().clone();
    let lum: Vec<f32> = (0..n)
        .map(|i| {
            (0.2126 * (raw[i * 4] as f64 * inv)
                + 0.7152 * (raw[i * 4 + 1] as f64 * inv)
                + 0.0722 * (raw[i * 4 + 2] as f64 * inv)) as f32
        })
        .collect();
    let mask: Vec<f32> = if u <= 0.0 {
        lum.iter().map(|&e| if e as f64 >= a { 1.0 } else { 0.0 }).collect()
    } else {
        let lo = a - u * 0.5;
        let hi = a + u * 0.5;
        let f = 1.0 / (hi - lo).max(1e-6);
        lum.iter()
            .map(|&e| {
                let t = ((e as f64 - lo) * f).clamp(0.0, 1.0);
                (t * t * (3.0 - 2.0 * t)) as f32
            })
            .collect()
    };
    if mask.iter().fold(0f32, |m, &v| if v > m { v } else { m }) <= 0.0 {
        return;
    }
    let planes: Vec<Vec<f32>> =
        (0..3).map(|c| (0..n).map(|i| (raw[i * 4 + c] as f64 * inv * mask[i] as f64) as f32).collect()).collect();
    let mut blurred: Vec<Vec<f32>> = if g.radius <= 0.0 {
        planes
    } else {
        let rad = (g.radius as f64).max(0.1);
        let asp = (g.aspect_ratio as f64 / 100.0).max(1.0);
        let (sx, sy) = (rad * asp, rad / asp);
        let dir = g.direction as f64;
        std::thread::scope(|s| {
            let hs: Vec<_> = planes
                .iter()
                .map(|p| {
                    s.spawn(move || {
                        if dir != 0.0 {
                            let rot = rotate_plane(p, w, h, dir);
                            let b = blur_plane(&rot, w, h, sx, sy);
                            rotate_plane(&b, w, h, -dir)
                        } else {
                            blur_plane(p, w, h, sx, sy)
                        }
                    })
                })
                .collect();
            hs.into_iter().map(|hd| hd.join().unwrap_or_default()).collect()
        })
    };
    if blurred.iter().any(|p| p.len() != n) {
        return;
    }
    if g.radius_compensation {
        let mx = blurred.iter().flat_map(|p| p.iter()).fold(0f32, |m, &v| if v > m { v } else { m });
        if mx > 0.0 {
            let s = 1.0 / mx as f64;
            blurred.iter_mut().for_each(|p| p.iter_mut().for_each(|v| *v = (*v as f64 * s) as f32));
        }
    }
    // city-block distance to the bright area
    let mut dist: Vec<f32> = mask.iter().map(|&m| if m >= 0.5 { 0.0 } else { 999_999.0 }).collect();
    for y in 0..h {
        let l = y * w;
        for x in 1..w {
            let v = dist[l + x - 1] + 1.0;
            if v < dist[l + x] {
                dist[l + x] = v;
            }
        }
        for x in (0..w.saturating_sub(1)).rev() {
            let v = dist[l + x + 1] + 1.0;
            if v < dist[l + x] {
                dist[l + x] = v;
            }
        }
    }
    for x in 0..w {
        for y in 1..h {
            let v = dist[(y - 1) * w + x] + 1.0;
            if v < dist[y * w + x] {
                dist[y * w + x] = v;
            }
        }
        for y in (0..h.saturating_sub(1)).rev() {
            let v = dist[(y + 1) * w + x] + 1.0;
            if v < dist[y * w + x] {
                dist[y * w + x] = v;
            }
        }
    }
    let m = g.distance_scale as f64 / 100.0;
    if m != 1.0 {
        dist.iter_mut().for_each(|d| *d = (*d as f64 * m) as f32);
    }
    let weight = falloff_weights(&dist, g.falloff as f64 / 10.0, g.epsilon as f64 / 10.0);
    if weight.iter().fold(0f32, |mx, &v| if v > mx { v } else { mx }) == 0.0 {
        return;
    }
    let gain = r * 255.0;
    let tints = [1.0, 240.0 / 255.0, 220.0 / 255.0];
    let buf: &mut [u8] = img;
    for i in 0..n {
        let s = weight[i] as f64;
        for c in 0..3 {
            let add = blurred[c][i] as f64 * s * tints[c] * gain;
            // `Math.min(255, v + add + .5) | 0`
            buf[i * 4 + c] = (buf[i * 4 + c] as f64 + add + 0.5).min(255.0) as u8;
        }
    }
}

// ------------------------------------------------------------------ halftone

pub struct Dots {
    pub width: u32,
    pub height: u32,
    /// (x, y, radius) per ink screen; grayscale fills only `k`.
    pub c: Vec<(f64, f64, f64)>,
    pub m: Vec<(f64, f64, f64)>,
    pub y: Vec<(f64, f64, f64)>,
    pub k: Vec<(f64, f64, f64)>,
}

fn srgb_to_lin(v: f64) -> f64 {
    let t = v / 255.0;
    if t <= 0.04045 {
        t / 12.92
    } else {
        ((t + 0.055) / 1.055).powf(2.4)
    }
}

fn lin_to_srgb(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Dot gain: `clamp(v, 0, 1) ^ (1 + gain)`.
fn gain_curve(v: f64, gain: f64) -> f64 {
    v.clamp(0.0, 1.0).powf(1.0 + gain)
}

/// Average over a 4x4 grid of samples spread across a cell rotated by `angle`.
fn cell_average(w: usize, h: usize, cx: f64, cy: f64, cell: f64, angle: f64, sample: impl Fn(usize) -> f64) -> f64 {
    let half = cell / 2.0;
    let step = cell / 4.0;
    let (s, c) = (angle * std::f64::consts::PI / 180.0).sin_cos();
    let (mut sum, mut cnt) = (0f64, 0f64);
    for v in 0..4 {
        for u in 0..4 {
            let du = -half + u as f64 * step + step / 2.0;
            let dv = -half + v as f64 * step + step / 2.0;
            let px = js_round(cx + du * c + dv * s);
            let py = js_round(cy + (-du * s + dv * c));
            if px >= 0.0 && px < w as f64 && py >= 0.0 && py < h as f64 {
                sum += sample(py as usize * w + px as usize);
                cnt += 1.0;
            }
        }
    }
    if cnt > 0.0 {
        sum / cnt
    } else {
        0.0
    }
}

/// Grayscale screen: an axis-aligned grid of cells from cell/2; the angle turns
/// the sampling pattern. Ink = 1 − lum^(1+gain), radius = √ink · cell/2.
fn gray_dots(raw: &[u8], w: usize, h: usize, ht: &Halftone) -> Vec<(f64, f64, f64)> {
    let cell = ht.cell_size as f64;
    let half = cell / 2.0;
    let mut out = Vec::new();
    if cell <= 0.0 {
        return out;
    }
    let mut y = half;
    while y < h as f64 {
        let mut x = half;
        while x < w as f64 {
            let lum = cell_average(w, h, x, y, cell, ht.gray_angle as f64, |i| {
                let q = 0.2126 * srgb_to_lin(raw[i * 4] as f64)
                    + 0.7152 * srgb_to_lin(raw[i * 4 + 1] as f64)
                    + 0.0722 * srgb_to_lin(raw[i * 4 + 2] as f64);
                lin_to_srgb(q)
            });
            let ink = 1.0 - gain_curve(lum, ht.dot_gain as f64);
            let r = ink.sqrt() * half;
            if r > 0.0 {
                out.push((x, y, r));
            }
            x += cell;
        }
        y += cell;
    }
    out
}

/// One CMYK screen: a grid rotated by `angle` around the image centre and
/// shifted diagonally by `phase` pixels.
fn screen_dots(
    plane: &[f64],
    w: usize,
    h: usize,
    cell: f64,
    angle: f64,
    gain: f64,
    phase: f64,
) -> Vec<(f64, f64, f64)> {
    let k = cell / 2.0;
    let (sn, cs) = (angle * std::f64::consts::PI / 180.0).sin_cos();
    let n = (((w * w + h * h) as f64).sqrt() / cell).ceil() as i64 + 2;
    let mut out = Vec::new();
    for j in -n..n {
        for i in -n..n {
            let z = (i as f64 + 0.5) * cell + phase;
            let nn = (j as f64 + 0.5) * cell + phase;
            let a = z * cs + nn * sn + w as f64 / 2.0;
            let te = -z * sn + nn * cs + h as f64 / 2.0;
            if a < 0.0 || a >= w as f64 || te < 0.0 || te >= h as f64 {
                continue;
            }
            let q = cell_average(w, h, a, te, cell, angle, |i| plane[i]);
            let r = gain_curve(q, gain).sqrt() * k;
            if r > 0.0 {
                out.push((a, te, r));
            }
        }
    }
    out
}

/// CMYK split with grey-component replacement `gcr`.
fn to_cmyk(r: f64, g: f64, b: f64, gcr: f64) -> [f64; 4] {
    let c = 1.0 - r.max(g).max(b);
    if c >= 1.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let d = c * gcr;
    if d >= 1.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let p = 1.0 - d;
    [
        ((1.0 - r - d) / p).clamp(0.0, 1.0),
        ((1.0 - g - d) / p).clamp(0.0, 1.0),
        ((1.0 - b - d) / p).clamp(0.0, 1.0),
        d.clamp(0.0, 1.0),
    ]
}

pub fn halftone_dots(img: &RgbaImage, ht: &Halftone) -> Dots {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let mut d = Dots { width: w as u32, height: h as u32, c: vec![], m: vec![], y: vec![], k: vec![] };
    if ht.mode != "cmyk" {
        d.k = gray_dots(raw, w, h, ht);
        return d;
    }
    let n = w * h;
    let mut planes = vec![vec![0f64; n]; 4];
    for i in 0..n {
        let v = to_cmyk(
            raw[i * 4] as f64 / 255.0,
            raw[i * 4 + 1] as f64 / 255.0,
            raw[i * 4 + 2] as f64 / 255.0,
            ht.gcr as f64,
        );
        for p in 0..4 {
            planes[p][i] = v[p];
        }
    }
    let cell = ht.cell_size as f64;
    let gain = ht.dot_gain as f64;
    let ph = if ht.use_phase_offsets { cell } else { 0.0 };
    d.c = screen_dots(&planes[0], w, h, cell, ht.cyan_angle as f64, gain, 0.0);
    d.m = screen_dots(&planes[1], w, h, cell, ht.magenta_angle as f64, gain, ph * 0.25);
    d.y = screen_dots(&planes[2], w, h, cell, ht.yellow_angle as f64, gain, ph * 0.5);
    d.k = screen_dots(&planes[3], w, h, cell, ht.black_angle as f64, gain, ph * 0.75);
    d
}

/// Paper value per pixel (255 = no ink): dots drawn at `ss`× size, then averaged with `| 0`.
fn rasterize(dots: &[(f64, f64, f64)], w: usize, h: usize, ss: usize) -> Vec<u8> {
    let ss = ss.max(1);
    let (sw, sh) = (w * ss, h * ss);
    let mut hi = vec![255u8; sw * sh];
    for &(x, y, r) in dots {
        let (b, xx, k) = (x * ss as f64, y * ss as f64, r * ss as f64);
        let k2 = k * k;
        let x0 = (b - k).floor().max(0.0) as usize;
        let x1 = ((b + k).ceil() as i64).min(sw as i64 - 1);
        let y0 = (xx - k).floor().max(0.0) as usize;
        let y1 = ((xx + k).ceil() as i64).min(sh as i64 - 1);
        if x1 < 0 || y1 < 0 {
            continue;
        }
        for py in y0..=y1 as usize {
            let v = py as f64 - xx;
            let v2 = v * v;
            for px in x0..=x1 as usize {
                let dx = px as f64 - b;
                if dx * dx + v2 <= k2 {
                    hi[py * sw + px] = 0;
                }
            }
        }
    }
    let area = (ss * ss) as u32;
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut s = 0u32;
            for yy in 0..ss {
                let row = (y * ss + yy) * sw + x * ss;
                for xx in 0..ss {
                    s += hi[row + xx] as u32;
                }
            }
            out[y * w + x] = (s / area) as u8;
        }
    }
    out
}

pub fn apply_halftone(img: &mut RgbaImage, ht: &Halftone) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let d = halftone_dots(img, ht);
    let ss = ht.supersample.max(1) as usize;
    let buf: &mut [u8] = img;
    if ht.mode == "cmyk" {
        let (cc, mm, yy, kk) = std::thread::scope(|s| {
            let a = s.spawn(|| rasterize(&d.c, w, h, ss));
            let b = s.spawn(|| rasterize(&d.m, w, h, ss));
            let c = s.spawn(|| rasterize(&d.y, w, h, ss));
            let k = rasterize(&d.k, w, h, ss);
            (a.join().unwrap_or_default(), b.join().unwrap_or_default(), c.join().unwrap_or_default(), k)
        });
        if cc.len() != w * h || mm.len() != w * h || yy.len() != w * h {
            return;
        }
        for i in 0..w * h {
            let (hc, qm, ry, wk) = (
                1.0 - cc[i] as f64 / 255.0,
                1.0 - mm[i] as f64 / 255.0,
                1.0 - yy[i] as f64 / 255.0,
                1.0 - kk[i] as f64 / 255.0,
            );
            buf[i * 4] = ((1.0 - hc) * (1.0 - wk) * 255.0) as u8;
            buf[i * 4 + 1] = ((1.0 - qm) * (1.0 - wk) * 255.0) as u8;
            buf[i * 4 + 2] = ((1.0 - ry) * (1.0 - wk) * 255.0) as u8;
            buf[i * 4 + 3] = 255;
        }
    } else {
        let k = rasterize(&d.k, w, h, ss);
        for i in 0..w * h {
            buf[i * 4] = k[i];
            buf[i * 4 + 1] = k[i];
            buf[i * 4 + 2] = k[i];
            buf[i * 4 + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_rounds_like_clamped_array() {
        // a 3x1 image [0, 1, 0]: window radius 1 → averages 0.5, 0.333, 0.5 → 0, 0, 0
        let mut img = RgbaImage::from_raw(3, 1, vec![0, 0, 0, 255, 1, 1, 1, 255, 0, 0, 0, 255]).unwrap();
        box_blur(&mut img, 1.0);
        assert_eq!(img.as_raw()[0], 0);
        assert_eq!(img.as_raw()[4], 0);
    }

    #[test]
    fn falloff_table_is_one_without_distance() {
        assert_eq!(falloff_weights(&[0.0, 0.0], 1.0, 5.0), vec![1.0, 1.0]);
    }

    #[test]
    fn cmyk_split() {
        assert_eq!(to_cmyk(0.0, 0.0, 0.0, 1.0), [0.0, 0.0, 0.0, 1.0]);
        let v = to_cmyk(1.0, 0.0, 0.0, 1.0);
        assert_eq!(v, [0.0, 1.0, 1.0, 0.0]);
    }
}
