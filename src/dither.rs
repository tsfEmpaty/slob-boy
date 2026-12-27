//! The dither engine. Every style turns the image into palette colours.
//!
//! Shared rules: Scale (DPI) sets the size of one dither block in pixels, a
//! block is read as its average colour and written as one flat colour, and
//! diffused error is added to the pixels of neighbouring blocks. All arithmetic
//! is in f64 with half-up rounding so that patterns come out the same everywhere.

use crate::algorithms::{self, Algo, CtrlDefault};
use image::RgbaImage;
use serde_json::Value;
use std::collections::BTreeMap;

#[path = "dither_styles.rs"]
mod styles;

pub type Controls = BTreeMap<String, Value>;

pub struct DitherParams<'a> {
    pub style: &'a str,
    pub palette: &'a [[u8; 3]],
    pub ordered_cycling: bool,
    pub scale: f32,
    pub luminance_threshold: f32,
    pub controls: &'a Controls,
    /// Size of this image relative to the full-size source: 1 for final
    /// renders, less for reduced previews. Pixel sizes shrink with it.
    pub reduction: f32,
}

/// Colour in 0..=255 per channel, not necessarily whole or in range.
pub(crate) type Rgb = [f64; 3];

#[inline]
pub(crate) fn lum(c: Rgb) -> f64 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// Round to nearest with halves going up, also for negative numbers.
#[inline]
pub(crate) fn round(v: f64) -> f64 {
    let f = v.floor();
    if v - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

#[inline]
pub(crate) fn shift(c: Rgb, d: f64) -> Rgb {
    [c[0] + d, c[1] + d, c[2] + d]
}

/// Contrast gain plus carried error, limited to the displayable range.
#[inline]
pub(crate) fn gain(c: Rgb, k: f64, e: Rgb) -> Rgb {
    [0, 1, 2].map(|i| (c[i] * k + e[i]).clamp(0.0, 255.0))
}

#[inline]
pub(crate) fn sub(a: Rgb, b: Rgb) -> Rgb {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Stateless noise in [0, 1) for a position.
#[inline]
pub(crate) fn hash(x: i64, y: i64) -> f64 {
    let mut h = (x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263))) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    h as f64 / 4_294_967_296.0
}

/// Side of one dither block in source pixels for a Scale (DPI) value.
pub fn block_size(scale: f32) -> usize {
    round(51.0 - scale as f64).clamp(1.0, 50.0) as usize
}

// ------------------------------------------------------------------ palette

pub(crate) struct Pal {
    pub rgb: Vec<Rgb>,
    /// Colours from darkest to lightest.
    pub ramp: Vec<Rgb>,
    pub cycling: bool,
}

impl Pal {
    fn new(colors: &[[u8; 3]], cycling: bool) -> Pal {
        let mut rgb: Vec<Rgb> = colors.iter().map(|c| c.map(f64::from)).collect();
        if rgb.is_empty() {
            rgb = vec![[0.0; 3], [255.0; 3]];
        }
        let mut ramp = rgb.clone();
        ramp.sort_by(|a, b| lum(*a).total_cmp(&lum(*b)));
        Pal { rgb, ramp, cycling }
    }
    pub fn darkest(&self) -> Rgb {
        self.ramp[0]
    }
    /// The first of the lightest colours in palette order.
    pub fn lightest(&self) -> Rgb {
        self.rgb.iter().skip(1).fold(self.rgb[0], |a, &b| if lum(b) > lum(a) { b } else { a })
    }
    /// Number of steps between the darkest and the lightest colour.
    pub fn steps(&self) -> f64 {
        (self.rgb.len() - 1) as f64
    }
    pub fn nearest(&self, c: Rgb) -> Rgb {
        let mut best = self.rgb[0];
        let mut bd = f64::INFINITY;
        for &p in &self.rgb {
            let [r, g, b] = sub(c, p);
            let d = r * r + g * g + b * b;
            if d < bd {
                bd = d;
                best = p;
            }
        }
        best
    }
    /// Ordered Cycling: brightness walks through the palette in its own order.
    pub fn cycled(&self, c: Rgb) -> Rgb {
        let n = self.rgb.len();
        self.rgb[((lum(c) / 255.0 * n as f64).floor().max(0.0) as usize).min(n - 1)]
    }
    /// Nearest colour, or the cycled one when Ordered Cycling is on.
    pub fn pick(&self, c: Rgb) -> Rgb {
        if self.cycling {
            self.cycled(c)
        } else {
            self.nearest(c)
        }
    }
    pub fn ramp_at(&self, level: f64) -> Rgb {
        self.ramp[level.clamp(0.0, self.steps()) as usize]
    }
    /// Ramp colour for a brightness; moves one step up when the remainder exceeds `t`.
    pub fn level(&self, c: Rgb, t: f64) -> Rgb {
        if self.cycling {
            return self.cycled(c);
        }
        let f = lum(c) / 255.0 * self.steps();
        let k = f.floor();
        self.ramp_at(if f - k > t { k + 1.0 } else { k })
    }
    /// Two-sided pattern `t` in 0..1: brightens or darkens by up to `amp / 2`, then nearest.
    pub fn wave(&self, c: Rgb, t: f64) -> Rgb {
        if self.cycling {
            let v = (lum(c) / 255.0 + (t - 0.5) * 0.5).clamp(0.0, 1.0);
            return self.rgb[(v * self.steps() + 0.5).floor() as usize];
        }
        self.nearest(shift(c, (t - 0.5) * 64.0))
    }
}

// ------------------------------------------------------------------ work context

pub(crate) struct Work<'a> {
    pub w: usize,
    pub h: usize,
    /// Block side in pixels, and the image size in blocks.
    pub b: usize,
    pub bw: usize,
    pub bh: usize,
    /// Three bytes per pixel, changed in place while a style runs.
    pub px: Vec<u8>,
    pub pal: Pal,
    /// Luminance Threshold, 0..=100.
    pub lt: f64,
    /// See `DitherParams::reduction`.
    pub red: f64,
    controls: &'a Controls,
    algo: &'static Algo,
}

impl Work<'_> {
    fn default(&self, id: &str) -> Option<CtrlDefault> {
        self.algo.controls.iter().find(|c| c.id == id).map(|c| c.default)
    }
    pub fn has(&self, id: &str) -> bool {
        self.default(id).is_some()
    }
    pub fn num(&self, id: &str, lo: f64, hi: f64) -> f64 {
        let v = self.controls.get(id).and_then(Value::as_f64).or(match self.default(id) {
            Some(CtrlDefault::Num(n)) => Some(n),
            _ => None,
        });
        v.unwrap_or(lo).clamp(lo, hi)
    }
    pub fn flag(&self, id: &str) -> bool {
        self.controls
            .get(id)
            .and_then(Value::as_bool)
            .unwrap_or(matches!(self.default(id), Some(CtrlDefault::Bool(true))))
    }
    pub fn text(&self, id: &str) -> &str {
        match (self.controls.get(id).and_then(Value::as_str), self.default(id)) {
            (Some(s), _) => s,
            (None, Some(CtrlDefault::Text(t))) => t,
            _ => "",
        }
    }
    /// Replace every block by its unrounded average, as whole pixel values.
    pub fn flatten(&mut self) {
        for y in 0..self.bh {
            for x in 0..self.bw {
                let r = self.rect(x, y);
                self.fill(r, self.mean(r).map(f64::round_ties_even));
            }
        }
    }
    /// Pixel rectangle of a block: x0, x1, y0, y1.
    #[inline]
    pub fn rect(&self, x: usize, y: usize) -> (usize, usize, usize, usize) {
        let (x0, y0) = (x * self.b, y * self.b);
        (x0, (x0 + self.b).min(self.w), y0, (y0 + self.b).min(self.h))
    }
    /// Block centre in pixels; a one-pixel block is addressed by its corner.
    #[inline]
    pub fn centre(&self, x: usize, y: usize) -> (f64, f64) {
        if self.b == 1 {
            return (x as f64, y as f64);
        }
        let b = self.b as f64;
        (x as f64 * b + b / 2.0, y as f64 * b + b / 2.0)
    }
    #[inline]
    pub fn at(&self, x: usize, y: usize) -> Rgb {
        let i = (y * self.w + x) * 3;
        [self.px[i] as f64, self.px[i + 1] as f64, self.px[i + 2] as f64]
    }
    /// Unrounded average colour of a pixel rectangle.
    pub fn mean(&self, (x0, x1, y0, y1): (usize, usize, usize, usize)) -> Rgb {
        let mut s = [0u64; 3];
        for y in y0..y1 {
            for p in self.px[(y * self.w + x0) * 3..(y * self.w + x1) * 3].as_chunks::<3>().0 {
                s[0] += p[0] as u64;
                s[1] += p[1] as u64;
                s[2] += p[2] as u64;
            }
        }
        let n = ((x1 - x0) * (y1 - y0)) as f64;
        s.map(|v| v as f64 / n)
    }
    /// Block colour: the average with whole channels.
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> Rgb {
        if self.b == 1 {
            return self.at(x, y);
        }
        self.mean(self.rect(x, y)).map(round)
    }
    pub fn fill(&mut self, (x0, x1, y0, y1): (usize, usize, usize, usize), c: Rgb) {
        let c = c.map(|v| round(v).clamp(0.0, 255.0) as u8);
        for y in y0..y1 {
            for p in self.px[(y * self.w + x0) * 3..(y * self.w + x1) * 3].as_chunks_mut::<3>().0 {
                *p = c;
            }
        }
    }
    #[inline]
    pub fn put(&mut self, x: usize, y: usize, c: Rgb) {
        self.fill(self.rect(x, y), c);
    }
    /// Add error to every pixel of a block; positions outside the image are ignored.
    pub fn add(&mut self, x: i64, y: i64, e: Rgb, rounding: fn(f64) -> f64) {
        if x < 0 || y < 0 || x >= self.bw as i64 || y >= self.bh as i64 {
            return;
        }
        let (x0, x1, y0, y1) = self.rect(x as usize, y as usize);
        for y in y0..y1 {
            for p in self.px[(y * self.w + x0) * 3..(y * self.w + x1) * 3].as_chunks_mut::<3>().0 {
                for (v, d) in p.iter_mut().zip(e) {
                    *v = rounding(*v as f64 + d).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    /// Blocks darker than the Luminance Threshold go straight to the darkest colour.
    #[inline]
    pub fn masked(&self, c: Rgb) -> bool {
        self.lt > 0.0 && lum(c) < self.lt
    }
    /// Recolour blocks in reading order.
    pub fn each(&mut self, mut f: impl FnMut(&Self, usize, usize, Rgb) -> Rgb) {
        for y in 0..self.bh {
            for x in 0..self.bw {
                let c = f(self, x, y, self.get(x, y));
                self.put(x, y, c);
            }
        }
    }
    /// Like `each`, with the dark mask applied first.
    pub fn each_masked(&mut self, mut f: impl FnMut(&Self, usize, usize, Rgb) -> Rgb) {
        let dark = self.pal.darkest();
        self.each(|s, x, y, c| if s.masked(c) { dark } else { f(s, x, y, c) });
    }
    /// Threshold patterns: `t` in 0..1 per block, weighted by the Luminance Threshold.
    pub fn pattern(&mut self, mut t: impl FnMut(&Self, usize, usize, Rgb) -> f64) {
        let weight = self.lt * self.pal.steps() / 255.0;
        self.each(|s, x, y, c| s.pal.level(c, t(s, x, y, c) * weight));
    }
}

// ------------------------------------------------------------------ entry point

pub fn process(img: &RgbaImage, p: &DitherParams) -> RgbaImage {
    let Some(algo) = algorithms::find(p.style) else { return img.clone() };
    let (w, h) = (img.width() as usize, img.height() as usize);
    if algo.id == "none" || w == 0 || h == 0 {
        return img.clone();
    }
    let red = if p.reduction > 0.0 { (p.reduction as f64).min(1.0) } else { 1.0 };
    let b = if algo.dpi { round(block_size(p.scale) as f64 * red).max(1.0) as usize } else { 1 };
    let mut work = Work {
        w,
        h,
        b,
        bw: w.div_ceil(b),
        bh: h.div_ceil(b),
        px: img.pixels().flat_map(|q| [q[0], q[1], q[2]]).collect(),
        pal: Pal::new(p.palette, p.ordered_cycling),
        lt: p.luminance_threshold as f64,
        red,
        controls: p.controls,
        algo,
    };
    styles::run(&mut work, algo.id);
    // the source keeps its transparency
    let mut out = img.clone();
    for (o, c) in out.pixels_mut().zip(work.px.as_chunks::<3>().0) {
        o.0[..3].copy_from_slice(c);
    }
    out
}
