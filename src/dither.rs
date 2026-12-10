//! The dither engine. Every style turns a working image into palette colours.
//!
//! Shared steps (see MECHANICS.md): the image is reduced by Scale (DPI)/50,
//! the luminance threshold shifts brightness, the style runs, and the result is
//! scaled back up with nearest-neighbour so pixels stay crisp.

use crate::algorithms::{self, Algo, CtrlDefault};
use crate::util::{hash2, luma};
use image::RgbaImage;
use serde_json::Value;
use std::collections::BTreeMap;
use std::f32::consts::PI;

#[path = "dither_styles.rs"]
mod styles;
use styles::*;

pub type Controls = BTreeMap<String, Value>;

pub struct DitherParams<'a> {
    pub style: &'a str,
    pub palette: &'a [[u8; 3]],
    pub ordered_cycling: bool,
    pub scale: f32,
    pub luminance_threshold: f32,
    pub controls: &'a Controls,
}

// ------------------------------------------------------------------ palette matcher

pub struct Pal {
    pub rgb: Vec<[u8; 3]>,
    f: Vec<[f32; 3]>,
    cycling: bool,
    lut: Vec<u8>,
    /// Threshold swing used by ordered styles: 255 / sqrt(n - 1).
    pub spread: f32,
    pub darkest: usize,
    pub lightest: usize,
}

impl Pal {
    pub fn new(colors: &[[u8; 3]], cycling: bool) -> Pal {
        let mut rgb = colors.to_vec();
        if rgb.is_empty() {
            rgb = vec![[0, 0, 0], [255, 255, 255]];
        }
        rgb.truncate(255);
        let f: Vec<[f32; 3]> = rgb.iter().map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect();
        let n = rgb.len() as f32;
        let lums: Vec<f32> = f.iter().map(|c| luma(c[0], c[1], c[2])).collect();
        let mut darkest = 0;
        let mut lightest = 0;
        for i in 0..lums.len() {
            if lums[i] < lums[darkest] {
                darkest = i;
            }
            if lums[i] > lums[lightest] {
                lightest = i;
            }
        }
        Pal { rgb, f, cycling, lut: vec![255u8; 1 << 18], spread: 255.0 / (n - 1.0).max(1.0).sqrt(), darkest, lightest }
    }

    #[inline]
    pub fn idx(&mut self, c: [f32; 3]) -> usize {
        let n = self.rgb.len();
        if n == 1 {
            return 0;
        }
        if self.cycling {
            let l = luma(c[0], c[1], c[2]).clamp(0.0, 255.0);
            return ((l / 256.0 * n as f32) as usize).min(n - 1);
        }
        let r = (c[0].clamp(0.0, 255.0) as usize) >> 2;
        let g = (c[1].clamp(0.0, 255.0) as usize) >> 2;
        let b = (c[2].clamp(0.0, 255.0) as usize) >> 2;
        let k = (r << 12) | (g << 6) | b;
        let v = self.lut[k];
        if v != 255 {
            return v as usize;
        }
        let centre = [(r << 2) as f32 + 1.5, (g << 2) as f32 + 1.5, (b << 2) as f32 + 1.5];
        let mut best = 0;
        let mut bd = f32::MAX;
        for (i, p) in self.f.iter().enumerate() {
            let d = (p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) + (p[2] - centre[2]).powi(2);
            if d < bd {
                bd = d;
                best = i;
            }
        }
        self.lut[k] = best as u8;
        best
    }

    #[inline]
    pub fn col(&self, i: usize) -> [f32; 3] {
        self.f[i]
    }
}

// ------------------------------------------------------------------ work context

pub(crate) struct W<'a> {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 3]>,
    pub pal: Pal,
    pub c: &'a Controls,
    pub algo: &'static Algo,
}

impl<'a> W<'a> {
    pub fn num(&self, id: &str) -> f32 {
        if let Some(n) = self.c.get(id).and_then(|v| v.as_f64()) {
            return n as f32;
        }
        for c in self.algo.controls {
            if c.id == id {
                if let CtrlDefault::Num(n) = c.default {
                    return n as f32;
                }
            }
        }
        0.0
    }
    pub fn flag(&self, id: &str) -> bool {
        if let Some(b) = self.c.get(id).and_then(|v| v.as_bool()) {
            return b;
        }
        for c in self.algo.controls {
            if c.id == id {
                if let CtrlDefault::Bool(b) = c.default {
                    return b;
                }
            }
        }
        false
    }
    pub fn text(&self, id: &str) -> String {
        if let Some(s) = self.c.get(id).and_then(|v| v.as_str()) {
            return s.to_string();
        }
        for c in self.algo.controls {
            if c.id == id {
                if let CtrlDefault::Text(t) = c.default {
                    return t.to_string();
                }
            }
        }
        String::new()
    }
    #[inline]
    pub fn lum(&self, i: usize) -> f32 {
        let p = self.px[i];
        luma(p[0], p[1], p[2])
    }
    /// Pick a palette colour after shifting the pixel by an ordered threshold t in [0,1).
    #[inline]
    pub fn pick_t(&mut self, i: usize, t: f32) -> [u8; 3] {
        let s = (t - 0.5) * self.pal.spread;
        let p = self.px[i];
        let k = self.pal.idx([p[0] + s, p[1] + s, p[2] + s]);
        self.pal.rgb[k]
    }
    pub fn ordered(&mut self, t: impl Fn(usize, usize) -> f32) -> Vec<[u8; 3]> {
        let mut out = vec![[0u8; 3]; self.w * self.h];
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                out[i] = self.pick_t(i, t(x, y));
            }
        }
        out
    }
    /// Two-tone cell rendering: "ink" a step darker than the local colour, "paper" a step lighter.
    #[inline]
    pub fn tone(&mut self, c: [f32; 3], ink: bool) -> [u8; 3] {
        let s = self.pal.spread * if ink { -0.5 } else { 0.5 };
        let k = self.pal.idx([c[0] + s, c[1] + s, c[2] + s]);
        self.pal.rgb[k]
    }
    pub fn contrast(&mut self, amount: f32) {
        if amount == 1.0 {
            return;
        }
        for p in self.px.iter_mut() {
            for ch in p.iter_mut() {
                *ch = (*ch - 128.0) * amount + 128.0;
            }
        }
    }
    pub fn add_bias(&mut self, i: usize, v: f32) {
        let p = &mut self.px[i];
        p[0] += v;
        p[1] += v;
        p[2] += v;
    }
}

/// Triangle wave in [0,1): spends equal time at every threshold, so tones stay faithful.
#[inline]
pub(crate) fn tri(v: f32) -> f32 {
    (1.0 - (2.0 * v.rem_euclid(1.0) - 1.0).abs()).min(0.999)
}

// ------------------------------------------------------------------ entry point

pub fn process(img: &RgbaImage, p: &DitherParams) -> RgbaImage {
    let Some(algo) = algorithms::find(p.style) else { return img.clone() };
    if algo.id == "none" {
        return img.clone();
    }
    let (ow, oh) = (img.width() as usize, img.height() as usize);
    if ow == 0 || oh == 0 {
        return img.clone();
    }
    let factor = if algo.dpi { (p.scale / 50.0).clamp(0.02, 1.0) } else { 1.0 };
    let w = ((ow as f32 * factor).round() as usize).max(1);
    let h = ((oh as f32 * factor).round() as usize).max(1);
    let mut px = downsample(img, w, h);
    if algo.lum {
        let bias = (50.0 - p.luminance_threshold) * 1.28;
        if bias != 0.0 {
            for q in px.iter_mut() {
                q[0] += bias;
                q[1] += bias;
                q[2] += bias;
            }
        }
    }
    let mut ctx = W { w, h, px, pal: Pal::new(p.palette, p.ordered_cycling), c: p.controls, algo };
    let out = run_style(&mut ctx);
    // upscale nearest-neighbour, keep original alpha
    let mut res = RgbaImage::new(ow as u32, oh as u32);
    let src = img.as_raw();
    let dst: &mut [u8] = &mut res;
    for y in 0..oh {
        let sy = (y * h / oh).min(h - 1);
        for x in 0..ow {
            let sx = (x * w / ow).min(w - 1);
            let c = out[sy * w + sx];
            let k = (y * ow + x) * 4;
            dst[k] = c[0];
            dst[k + 1] = c[1];
            dst[k + 2] = c[2];
            dst[k + 3] = src[k + 3];
        }
    }
    res
}

fn downsample(img: &RgbaImage, w: usize, h: usize) -> Vec<[f32; 3]> {
    let (ow, oh) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let mut out = vec![[0f32; 3]; w * h];
    if w == ow && h == oh {
        for i in 0..w * h {
            out[i] = [raw[i * 4] as f32, raw[i * 4 + 1] as f32, raw[i * 4 + 2] as f32];
        }
        return out;
    }
    for y in 0..h {
        let y0 = y * oh / h;
        let y1 = ((y + 1) * oh / h).max(y0 + 1).min(oh);
        for x in 0..w {
            let x0 = x * ow / w;
            let x1 = ((x + 1) * ow / w).max(x0 + 1).min(ow);
            let mut s = [0f32; 3];
            let mut n = 0f32;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let k = (yy * ow + xx) * 4;
                    s[0] += raw[k] as f32;
                    s[1] += raw[k + 1] as f32;
                    s[2] += raw[k + 2] as f32;
                    n += 1.0;
                }
            }
            out[y * w + x] = [s[0] / n, s[1] / n, s[2] / n];
        }
    }
    out
}

fn run_style(c: &mut W) -> Vec<[u8; 3]> {
    let st = |c: &W| c.num("errorStrength") / 100.0;
    let fs = norm(&[(1, 0, 7.), (-1, 1, 3.), (0, 1, 5.), (1, 1, 1.)], 16.);
    match c.algo.id {
        "color-separation" => c.ordered(|_, _| 0.5),
        // ---------------- error diffusion
        "artifact-modulation" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(c, &[(1, 0, 0.25), (-1, 1, 0.25), (0, 1, 0.25), (1, 1, 0.25)], serp, s)
        }
        "atkinson" => {
            let wgt = 1.0 / (8.0 * c.num("errorReduction").max(0.1));
            let serp = c.flag("serpentine");
            diffuse(c, &[(1, 0, wgt), (2, 0, wgt), (-1, 1, wgt), (0, 1, wgt), (1, 1, wgt), (0, 2, wgt)], serp, 1.0)
        }
        "burkes" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(
                c,
                &norm(&[(1, 0, 8.), (2, 0, 4.), (-2, 1, 2.), (-1, 1, 4.), (0, 1, 8.), (1, 1, 4.), (2, 1, 2.)], 32.),
                serp,
                s,
            )
        }
        "floyd-steinberg" => {
            let serp = c.flag("serpentine");
            diffuse(c, &fs, serp, 1.0)
        }
        "jarvis-judice-ninke" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(c, &norm(&JJN, 48.), serp, s)
        }
        "stucki" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(c, &norm(&STUCKI, 42.), serp, s)
        }
        "sierra" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(
                c,
                &norm(
                    &[
                        (1, 0, 5.),
                        (2, 0, 3.),
                        (-2, 1, 2.),
                        (-1, 1, 4.),
                        (0, 1, 5.),
                        (1, 1, 4.),
                        (2, 1, 2.),
                        (-1, 2, 2.),
                        (0, 2, 3.),
                        (1, 2, 2.),
                    ],
                    32.,
                ),
                serp,
                s,
            )
        }
        "two-row-sierra" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(
                c,
                &norm(&[(1, 0, 4.), (2, 0, 3.), (-2, 1, 1.), (-1, 1, 2.), (0, 1, 3.), (1, 1, 2.), (2, 1, 1.)], 16.),
                serp,
                s,
            )
        }
        "sierra-lite" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(c, &norm(&[(1, 0, 2.), (-1, 1, 1.), (0, 1, 1.)], 4.), serp, s)
        }
        "stevenson-arce" => {
            let (s, serp) = (st(c), c.flag("serpentine"));
            diffuse(
                c,
                &norm(
                    &[
                        (2, 0, 32.),
                        (-3, 1, 12.),
                        (-1, 1, 26.),
                        (1, 1, 30.),
                        (3, 1, 16.),
                        (-2, 2, 12.),
                        (0, 2, 26.),
                        (2, 2, 12.),
                        (-3, 3, 5.),
                        (-1, 3, 12.),
                        (1, 3, 12.),
                        (3, 3, 5.),
                    ],
                    200.,
                ),
                serp,
                s,
            )
        }
        "gaussian" => gaussian(c),
        "ostromukhov" => ostromukhov(c),
        "cracked-diffuse" => cracked(c),
        "fractal-diffuse" => fractal(c),
        "vortex-diffusion" => vortex_diffusion(c),
        // ---------------- glitch
        "artifact-modulation-glitch" => artifact_glitch(c),
        "atkinson-line-modulation" => {
            let m = c.num("modulationStrength");
            let hb = c.num("horizontalBias") / 5.0;
            for y in 0..c.h {
                let off = (y as f32 * 0.9).sin() * m * 4.0;
                for x in 0..c.w {
                    let i = y * c.w + x;
                    c.add_bias(i, off);
                }
            }
            let k = 1.0 / 8.0;
            diffuse(
                c,
                &[(1, 0, k * hb), (2, 0, k * hb), (-1, 1, k), (0, 1, k), (1, 1, k), (0, 2, k / hb.max(0.2))],
                false,
                1.0,
            )
        }
        "atkinson-vhs" => atkinson_vhs(c),
        "contrast-aware-x" => contrast_aware(c, true),
        "contrast-aware-y" => contrast_aware(c, false),
        "glitch" => glitch(c, &fs),
        "modulated-diffuse-x" | "modulated-diffuse-y" => {
            let a = 1.0 + (c.num("lineScale") - 1.0) * 0.08;
            c.contrast(a);
            let vertical = c.algo.id.ends_with('x');
            line_diffuse(c, vertical, 1.0, 0.0, false)
        }
        "ordered-modulation" => {
            let ls = c.num("lineScale").max(1.0);
            let m = bayer(4);
            c.ordered(|x, y| {
                let b = m[(y % 4) * 4 + x % 4];
                let line = 0.5 + 0.5 * (2.0 * PI * y as f32 / (ls * 2.0)).sin();
                (b * 0.6 + line * 0.4).fract()
            })
        }
        "smooth-diffuse" => smooth_diffuse(c),
        "stucki-diffusion-lines" => {
            let e = 1.0 + (c.num("lineEmphasis") - 1.0) * 0.3;
            let k: Vec<(i32, i32, f32)> =
                STUCKI.iter().map(|&(dx, dy, wt)| (dx, dy, if dy == 0 { wt * e } else { wt / e })).collect();
            let sum: f32 = k.iter().map(|t| t.2).sum();
            let k: Vec<(i32, i32, f32)> = k.into_iter().map(|(a, b, wt)| (a, b, wt / sum)).collect();
            diffuse(c, &k, false, 1.0)
        }
        "uniform-modulation-x" | "uniform-modulation-y" => {
            let vertical = c.algo.id.ends_with('x');
            let a = 1.0 + (c.num("lineScale") - 1.0) * 0.08;
            c.contrast(a);
            let bleed = c.num("bleedFraction") / 100.0;
            let smooth = c.flag("smoothingFactor");
            line_diffuse(c, vertical, 1.0, bleed, smooth)
        }
        "wave-modulation-x" | "wave-modulation-y" => {
            let vertical = c.algo.id.ends_with('x');
            let f = c.num("frequency");
            let a = c.num("amplitude") * 1.28;
            let (w, h) = (c.w, c.h);
            for y in 0..h {
                for x in 0..w {
                    let ph = if vertical { x as f32 / w as f32 } else { y as f32 / h as f32 };
                    c.add_bias(y * w + x, (2.0 * PI * ph * f).sin() * a);
                }
            }
            line_diffuse(c, vertical, 1.0, 0.0, false)
        }
        "waveform" => waveform(c),
        "waveform-alt" => {
            let blend = (c.num("modulationBlend") / 20.0).clamp(0.05, 1.0);
            let m = bayer(4);
            let lums: Vec<f32> = (0..c.w * c.h).map(|i| c.lum(i) / 255.0).collect();
            let w = c.w;
            c.ordered(|x, y| {
                let l = lums[y * w + x];
                let band = tri(y as f32 / 6.0 + l * 3.0);
                let b = m[(y % 4) * 4 + x % 4];
                b * (1.0 - blend) + band * blend
            })
        }
        // ---------------- ordered
        "bayer-matrix" => {
            let n = matrix_n(&c.text("matrixSize"));
            let m = bayer(n);
            c.ordered(|x, y| m[(y % n) * n + x % n])
        }
        "bayer-void" => {
            let warp = c.num("warpIntensity") / 10.0;
            let m = bayer(8);
            c.ordered(|x, y| {
                let xs = (x as f32 + (y as f32 * 0.08).sin() * warp).round() as i64;
                m[(y % 8) * 8 + xs.rem_euclid(8) as usize]
            })
        }
        "bit-tone" => {
            let cell = c.num("dotSize").max(1.0) * 4.0;
            c.ordered(|x, y| spot_round(x as f32 / cell, y as f32 / cell))
        }
        "mosaic" => mosaic(c),
        "random-ordered" => c.ordered(|x, y| hash2(x as i32, y as i32, 11)),
        // ---------------- patterned
        "block-tone" => {
            let cell = c.num("dotSize").max(2.0);
            c.ordered(|x, y| spot_round(x as f32 / cell, y as f32 / cell))
        }
        "camo" => camo(c),
        "checkers" => {
            let s = match c.text("checkersSize").as_str() {
                "small" => 2,
                "large" => 10,
                _ => 6,
            };
            c.ordered(|x, y| if ((x / s) + (y / s)) % 2 == 0 { 0.3 } else { 0.7 })
        }
        "circle-grid" => shape_grid(c, Shape::Circle),
        "diamond-grid" => shape_grid(c, Shape::Diamond),
        "heart-grid" => shape_grid(c, Shape::Heart),
        "square-mosaic" => shape_grid(c, Shape::Square),
        "crosshatch" => crosshatch(c),
        "diamond" => {
            let p = c.num("period").max(1.0) * 2.0;
            c.ordered(|x, y| {
                let u = (x as f32 % p) - p / 2.0;
                let v = (y as f32 % p) - p / 2.0;
                ((u.abs() + v.abs()) / p).min(0.999)
            })
        }
        "gridlock-traffic" => c.ordered(|x, y| {
            let tri = |v: f32| 1.0 - (2.0 * v - 1.0).abs();
            let a = ((x + y) % 8) as f32 / 8.0;
            let b = ((x as i64 - y as i64).rem_euclid(8)) as f32 / 8.0;
            ((tri(a) + tri(b)) / 2.0).min(0.999)
        }),
        "pop-tone" => pop_tone(c),
        "print-pattern" => {
            let cell = c.num("dotScale").max(3.0);
            let (sa, ca) = (PI / 4.0).sin_cos();
            c.ordered(|x, y| {
                let u = (x as f32 * ca - y as f32 * sa) / cell;
                let v = (x as f32 * sa + y as f32 * ca) / cell;
                (0.5 + 0.25 * ((2.0 * PI * u).cos() + (2.0 * PI * v).cos())).clamp(0.0, 0.999)
            })
        }
        "stippling" => {
            let d = c.num("dotDensity");
            let block = if d < 8.0 { 2 } else { 1 };
            c.ordered(|x, y| hash2((x / block) as i32, (y / block) as i32, 23 + d as u32))
        }
        // ---------------- polygon
        "hexa-poly" => {
            let r = cell_size(c) * 0.75;
            flat_cells(c, |x, y| {
                let (q, rr) = hex_cell(x, y, r);
                key3(q, rr, 0)
            })
        }
        "penta-poly" => {
            let r = cell_size(c) * 0.75;
            let vertical = c.flag("vertical");
            flat_cells(c, |x, y| {
                let (q, rr) = hex_cell(x, y, r);
                let (cx, cy) = hex_center(q, rr, r);
                let half = if vertical { (x as f32 + 0.5 < cx) as i32 } else { (y as f32 + 0.5 < cy) as i32 };
                key3(q, rr, half)
            })
        }
        "tri-poly" => {
            let b = cell_size(c) * 1.2;
            flat_cells(c, |x, y| tri_cell(x, y, b, b * 0.866))
        }
        "low-poly" => {
            let b = cell_size(c) * 1.5;
            match c.text("triangleType").as_str() {
                "pyramid" => flat_cells(c, |x, y| tri_cell(x, y, b, b * 0.866)),
                "golden-triangle" => flat_cells(c, |x, y| tri_cell(x, y, b, b * 1.539)),
                "arrowhead" => flat_cells(c, |x, y| tri_cell(x, y, b, b * 0.363)),
                "sawtooth" => flat_cells(c, |x, y| rect_split(x, y, b, b)),
                "half-equilateral" => flat_cells(c, |x, y| rect_split(x, y, b, b * 0.577)),
                _ => flat_cells(c, |x, y| tri_cell(x, y, b, b)),
            }
        }
        // ---------------- special effects
        "beehive" => beehive(c),
        "diagonal" => sobel_wire(c),
        "displace-contour" => displace_contour(c),
        "dotted-lines" => dotted_lines(c),
        "noise" => c.ordered(|x, y| hash2(x as i32, y as i32, 97)),
        "orb-diffuse-x" | "orb-diffuse-y" | "orb-diffuse" | "orb-matrix" => orbs(c, &fs),
        "radial-burst" => {
            let d = c.num("divisor").max(1.0) * 2.0;
            let (cx, cy) = (c.w as f32 / 2.0, c.h as f32 / 2.0);
            c.ordered(|x, y| {
                let r = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                tri(r / (d * 2.0))
            })
        }
        "radial-peaks" => radial_peaks(c),
        "sine-distort" => {
            let (fa, fb) = (c.num("freqA"), c.num("freqB"));
            let (sa, ca) = c.num("angle").to_radians().sin_cos();
            let span = c.w.max(c.h) as f32;
            c.ordered(|x, y| {
                let u = x as f32 * ca - y as f32 * sa;
                let v = x as f32 * sa + y as f32 * ca;
                (0.5 + 0.24 * ((2.0 * PI * u * fa / span).sin() + (2.0 * PI * v * fb / span).sin())).clamp(0.0, 0.999)
            })
        }
        "sine-wave-modulation" => {
            let f = c.num("waveFrequency");
            let a = c.num("waveThreshold") * 3.0;
            let (w, h) = (c.w, c.h);
            for y in 0..h {
                for x in 0..w {
                    c.add_bias(y * w + x, (2.0 * PI * x as f32 * f / w as f32 + y as f32 * 0.05).sin() * a);
                }
            }
            let m = bayer(4);
            c.ordered(|x, y| m[(y % 4) * 4 + x % 4])
        }
        "thresholder" => {
            let f = c.num("modulationFrequency");
            let h = c.h as f32;
            c.ordered(move |_, y| 0.5 + 0.35 * (2.0 * PI * y as f32 * f * 4.0 / h).sin())
        }
        "topography" => topography(c),
        "vortex" => vortex(c),
        "wave" => {
            let f = c.num("frequency");
            c.ordered(|x, y| {
                let yy = y as f32 + (x as f32 * f * 0.02).sin() * f;
                let v = (yy / 6.0).rem_euclid(1.0);
                (1.0 - (2.0 * v - 1.0).abs()).min(0.999)
            })
        }
        _ => c.ordered(|_, _| 0.5),
    }
}
