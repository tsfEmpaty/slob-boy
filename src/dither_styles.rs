//! Per-style helpers used by the dither engine.

use super::W;
use crate::util::{hash2, luma, Rng};
use std::collections::HashMap;
use std::f32::consts::PI;

pub(super) const JJN: [(i32, i32, f32); 12] = [
    (1, 0, 7.),
    (2, 0, 5.),
    (-2, 1, 3.),
    (-1, 1, 5.),
    (0, 1, 7.),
    (1, 1, 5.),
    (2, 1, 3.),
    (-2, 2, 1.),
    (-1, 2, 3.),
    (0, 2, 5.),
    (1, 2, 3.),
    (2, 2, 1.),
];
pub(super) const STUCKI: [(i32, i32, f32); 12] = [
    (1, 0, 8.),
    (2, 0, 4.),
    (-2, 1, 2.),
    (-1, 1, 4.),
    (0, 1, 8.),
    (1, 1, 4.),
    (2, 1, 2.),
    (-2, 2, 1.),
    (-1, 2, 2.),
    (0, 2, 4.),
    (1, 2, 2.),
    (2, 2, 1.),
];

pub(super) fn norm(k: &[(i32, i32, f32)], d: f32) -> Vec<(i32, i32, f32)> {
    k.iter().map(|&(x, y, w)| (x, y, w / d)).collect()
}

#[inline]
fn err_of(old: [f32; 3], new: [f32; 3], s: f32) -> [f32; 3] {
    [
        (old[0].clamp(-64.0, 320.0) - new[0]) * s,
        (old[1].clamp(-64.0, 320.0) - new[1]) * s,
        (old[2].clamp(-64.0, 320.0) - new[2]) * s,
    ]
}

#[inline]
fn add(c: &mut W, n: usize, e: [f32; 3], wt: f32) {
    let p = &mut c.px[n];
    p[0] += e[0] * wt;
    p[1] += e[1] * wt;
    p[2] += e[2] * wt;
}

pub(super) fn diffuse(c: &mut W, kernel: &[(i32, i32, f32)], serpentine: bool, strength: f32) -> Vec<[u8; 3]> {
    let (w, h) = (c.w as i32, c.h as i32);
    let mut out = vec![[0u8; 3]; c.w * c.h];
    for y in 0..h {
        let rev = serpentine && y % 2 == 1;
        for xi in 0..w {
            let x = if rev { w - 1 - xi } else { xi };
            let i = (y * w + x) as usize;
            let old = c.px[i];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            let e = err_of(old, c.pal.col(k), strength);
            for &(dx, dy, wt) in kernel {
                let nx = if rev { x - dx } else { x + dx };
                let ny = y + dy;
                if nx < 0 || nx >= w || ny >= h {
                    continue;
                }
                add(c, (ny * w + nx) as usize, e, wt);
            }
        }
    }
    out
}

/// One-dimensional diffusion along columns (vertical) or rows, with optional
/// sideways bleed and exponential smoothing of the carried error.
pub(super) fn line_diffuse(c: &mut W, vertical: bool, strength: f32, bleed: f32, smooth: bool) -> Vec<[u8; 3]> {
    let (w, h) = (c.w, c.h);
    let mut out = vec![[0u8; 3]; w * h];
    let (outer, inner) = if vertical { (w, h) } else { (h, w) };
    for o in 0..outer {
        let mut carry = [0f32; 3];
        for n in 0..inner {
            let (x, y) = if vertical { (o, n) } else { (n, o) };
            let i = y * w + x;
            let old = [c.px[i][0] + carry[0], c.px[i][1] + carry[1], c.px[i][2] + carry[2]];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            let e = err_of(old, c.pal.col(k), strength);
            let keep = 1.0 - bleed;
            let next = [e[0] * keep, e[1] * keep, e[2] * keep];
            carry = if smooth {
                [carry[0] * 0.5 + next[0] * 0.5, carry[1] * 0.5 + next[1] * 0.5, carry[2] * 0.5 + next[2] * 0.5]
            } else {
                next
            };
            if bleed > 0.0 {
                let (sx, sy) = if vertical { (x + 1, y) } else { (x, y + 1) };
                if sx < w && sy < h {
                    add(c, sy * w + sx, e, bleed);
                }
            }
        }
    }
    out
}

pub(super) fn gaussian(c: &mut W) -> Vec<[u8; 3]> {
    let sigma = 0.6 + c.num("distributionSpread") * 0.25;
    let st = c.num("errorStrength") / 100.0;
    let mut k = Vec::new();
    for dy in 0..=2i32 {
        for dx in -2..=2i32 {
            if dy == 0 && dx <= 0 {
                continue;
            }
            k.push((dx, dy, (-((dx * dx + dy * dy) as f32) / (2.0 * sigma * sigma)).exp()));
        }
    }
    let sum: f32 = k.iter().map(|t| t.2).sum();
    let k: Vec<(i32, i32, f32)> = k.into_iter().map(|(a, b, wt)| (a, b, wt / sum)).collect();
    let w = c.w;
    for i in 0..c.px.len() {
        let n = (hash2((i % w) as i32, (i / w) as i32, 5) - 0.5) * 10.0;
        c.add_bias(i, n);
    }
    diffuse(c, &k, true, st)
}

pub(super) fn ostromukhov(c: &mut W) -> Vec<[u8; 3]> {
    // Coefficients (right, down-left, down) at anchor tone levels, mirrored above 127.
    const A: [(f32, [f32; 3]); 8] = [
        (0.0, [13.0, 0.0, 5.0]),
        (24.0, [11.0, 4.0, 5.0]),
        (48.0, [7.0, 5.0, 4.0]),
        (64.0, [5.0, 3.0, 2.0]),
        (80.0, [4.0, 3.0, 3.0]),
        (96.0, [3.0, 2.0, 2.0]),
        (112.0, [5.0, 4.0, 3.0]),
        (127.0, [7.0, 3.0, 6.0]),
    ];
    let coef = |l: f32| -> [f32; 3] {
        let l = l.clamp(0.0, 255.0);
        let v = if l > 127.0 { 255.0 - l } else { l };
        let mut j = 0;
        while j + 1 < A.len() && A[j + 1].0 < v {
            j += 1;
        }
        let (a, b) = (A[j], A[(j + 1).min(A.len() - 1)]);
        let t = if b.0 > a.0 { ((v - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        let r = [a.1[0] + (b.1[0] - a.1[0]) * t, a.1[1] + (b.1[1] - a.1[1]) * t, a.1[2] + (b.1[2] - a.1[2]) * t];
        let s = r[0] + r[1] + r[2];
        [r[0] / s, r[1] / s, r[2] / s]
    };
    let st = c.num("errorStrength") / 100.0;
    let serp = c.flag("serpentine");
    let (w, h) = (c.w as i32, c.h as i32);
    let mut out = vec![[0u8; 3]; c.w * c.h];
    for y in 0..h {
        let rev = serp && y % 2 == 1;
        for xi in 0..w {
            let x = if rev { w - 1 - xi } else { xi };
            let i = (y * w + x) as usize;
            let old = c.px[i];
            let cf = coef(luma(old[0], old[1], old[2]));
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            let e = err_of(old, c.pal.col(k), st);
            let d = if rev { -1 } else { 1 };
            for (j, (dx, dy)) in [(d, 0), (-d, 1), (0, 1)].iter().enumerate() {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || nx >= w || ny >= h {
                    continue;
                }
                add(c, (ny * w + nx) as usize, e, cf[j]);
            }
        }
    }
    out
}

pub(super) fn cracked(c: &mut W) -> Vec<[u8; 3]> {
    let overlap = c.num("cracked") / 100.0;
    let (w, h) = (c.w, c.h);
    let lums: Vec<f32> = (0..w * h).map(|i| c.lum(i)).collect();
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let old = c.px[i];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            let e = err_of(old, c.pal.col(k), 1.0);
            let gx = lums[y * w + (x + 1).min(w - 1)] - lums[y * w + x.saturating_sub(1)];
            let gy = lums[(y + 1).min(h - 1) * w + x] - lums[y.saturating_sub(1) * w + x];
            let horizontal = gx.abs() <= gy.abs();
            let main = 1.0 - overlap * 0.5;
            let cross = overlap * 0.5;
            let (mx, my, cx, cy) = if horizontal { (x + 1, y, x, y + 1) } else { (x, y + 1, x + 1, y) };
            if mx < w && my < h {
                add(c, my * w + mx, e, main);
            }
            if cross > 0.0 && cx < w && cy < h {
                add(c, cy * w + cx, e, cross);
            }
        }
    }
    out
}

fn hilbert_d2xy(n: u32, d: u64) -> (u32, u32) {
    let (mut x, mut y, mut t) = (0u32, 0u32, d);
    let mut s = 1u32;
    while s < n {
        let rx = (1 & (t / 2)) as u32;
        let ry = (1 & (t ^ rx as u64)) as u32;
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - x;
                y = s - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += s * rx;
        y += s * ry;
        t /= 4;
        s *= 2;
    }
    (x, y)
}

pub(super) fn fractal(c: &mut W) -> Vec<[u8; 3]> {
    let strength = c.num("strength") / 100.0;
    let (w, h) = (c.w as u32, c.h as u32);
    let mut n = 1u32;
    while n < w.max(h) {
        n *= 2;
    }
    const Q: usize = 16;
    let weights: Vec<f32> = (0..Q).map(|i| (1.0f32 / 16.0).powf(i as f32 / (Q - 1) as f32)).collect();
    let wsum: f32 = weights.iter().sum();
    let mut hist: std::collections::VecDeque<[f32; 3]> = std::collections::VecDeque::from(vec![[0f32; 3]; Q]);
    let mut out = vec![[0u8; 3]; c.w * c.h];
    for d in 0..(n as u64 * n as u64) {
        let (x, y) = hilbert_d2xy(n, d);
        if x >= w || y >= h {
            continue;
        }
        let i = (y * w + x) as usize;
        let mut acc = [0f32; 3];
        for (j, e) in hist.iter().enumerate() {
            let wt = weights[Q - 1 - j] / wsum;
            acc[0] += e[0] * wt;
            acc[1] += e[1] * wt;
            acc[2] += e[2] * wt;
        }
        let p = c.px[i];
        let v = [p[0] + acc[0] * strength * 2.0, p[1] + acc[1] * strength * 2.0, p[2] + acc[2] * strength * 2.0];
        let k = c.pal.idx(v);
        out[i] = c.pal.rgb[k];
        hist.pop_front();
        hist.push_back(err_of(v, c.pal.col(k), 1.0));
    }
    out
}

pub(super) fn vortex_diffusion(c: &mut W) -> Vec<[u8; 3]> {
    let twist = c.num("twistStrength") / 100.0;
    let freq = c.num("spiralFrequency");
    let (w, h) = (c.w as i32, c.h as i32);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let maxr = (cx * cx + cy * cy).sqrt().max(1.0);
    let dirs: [(i32, i32); 4] = [(1, 0), (-1, 1), (0, 1), (1, 1)];
    let mut out = vec![[0u8; 3]; c.w * c.h];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let old = c.px[i];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            let e = err_of(old, c.pal.col(k), 1.0);
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let r = (dx * dx + dy * dy).sqrt() / maxr;
            let a = dy.atan2(dx);
            let theta = a + PI / 2.0 + twist * r * PI * 2.0 + (a * freq).sin() * 0.5;
            let (ts, tc) = theta.sin_cos();
            let mut ws = [0f32; 4];
            let mut sum = 0.0;
            for (j, (ddx, ddy)) in dirs.iter().enumerate() {
                let l = ((ddx * ddx + ddy * ddy) as f32).sqrt();
                let dot = (*ddx as f32 * tc + *ddy as f32 * ts) / l;
                ws[j] = dot.max(0.0) + 0.15;
                sum += ws[j];
            }
            for (j, (ddx, ddy)) in dirs.iter().enumerate() {
                let (nx, ny) = (x + ddx, y + ddy);
                if nx < 0 || nx >= w || ny >= h {
                    continue;
                }
                add(c, (ny * w + nx) as usize, e, ws[j] / sum);
            }
        }
    }
    out
}

pub(super) fn artifact_glitch(c: &mut W) -> Vec<[u8; 3]> {
    let band = (c.num("lineScale").max(1.0) * 2.0) as usize;
    let (w, h) = (c.w, c.h);
    for y in 0..h {
        let bias = (hash2((y / band) as i32, 3, 41) - 0.5) * 50.0;
        for x in 0..w {
            c.add_bias(y * w + x, bias);
        }
    }
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        let mut carry = [0f32; 3];
        let reset = ((hash2(y as i32, 9, 7) * 8.0) as usize + 4) * band;
        for x in 0..w {
            if x % reset == 0 {
                carry = [0.0; 3];
            }
            let i = y * w + x;
            let old = [c.px[i][0] + carry[0], c.px[i][1] + carry[1], c.px[i][2] + carry[2]];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            carry = err_of(old, c.pal.col(k), 0.9);
            if y + 1 < h {
                add(c, i + w, carry, 0.1);
            }
        }
    }
    out
}

pub(super) fn atkinson_vhs(c: &mut W) -> Vec<[u8; 3]> {
    let lines = c.num("lineCount").max(1.0) as usize;
    let (w, h) = (c.w, c.h);
    let mut rng = Rng::new(31);
    let band_h = (h / 40).max(2);
    for _ in 0..lines {
        let y0 = rng.range(0, h as i64) as usize;
        let lim = (w as i64 / 30).max(2);
        let shift = rng.range(-lim, lim + 1);
        let bright = (rng.f32() - 0.3) * 60.0;
        for y in y0..(y0 + band_h).min(h) {
            let row: Vec<[f32; 3]> = c.px[y * w..(y + 1) * w].to_vec();
            for x in 0..w {
                let sx = (x as i64 - shift).rem_euclid(w as i64) as usize;
                let p = row[sx];
                c.px[y * w + x] = [p[0] + bright, p[1] + bright, p[2] + bright];
            }
        }
    }
    let k = 1.0 / 8.0;
    diffuse(c, &[(1, 0, k), (2, 0, k), (-1, 1, k), (0, 1, k), (1, 1, k), (0, 2, k)], false, 1.0)
}

pub(super) fn contrast_aware(c: &mut W, vertical: bool) -> Vec<[u8; 3]> {
    let ls = c.num("lineScale");
    c.contrast(1.0 + (ls - 1.0) * 0.06);
    let (w, h) = (c.w, c.h);
    let lums: Vec<f32> = (0..w * h).map(|i| c.lum(i) / 255.0).collect();
    let mut out = vec![[0u8; 3]; w * h];
    let (outer, inner) = if vertical { (w, h) } else { (h, w) };
    for o in 0..outer {
        let mut carry = [0f32; 3];
        let mut prev = 0.0;
        for n in 0..inner {
            let (x, y) = if vertical { (o, n) } else { (n, o) };
            let i = y * w + x;
            let contrast = (lums[i] - prev).abs();
            prev = lums[i];
            let keep = 1.0 - (contrast * ls * 0.5).min(1.0) * 0.8;
            let old = [c.px[i][0] + carry[0] * keep, c.px[i][1] + carry[1] * keep, c.px[i][2] + carry[2] * keep];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            carry = err_of(old, c.pal.col(k), 1.0);
        }
    }
    out
}

pub(super) fn glitch(c: &mut W, fs: &[(i32, i32, f32)]) -> Vec<[u8; 3]> {
    let inten = c.num("glitchIntensity").max(1.0);
    let mut out = diffuse(c, fs, false, 1.0);
    let (w, h) = (c.w, c.h);
    let mut rng = Rng::new(1337);
    for _ in 0..(inten * 3.0) as usize {
        let y0 = rng.range(0, h as i64) as usize;
        let bh = rng.range(1, (h as i64 / 25).max(2) + 1) as usize;
        let shift = rng.range(-(w as i64) / 6, w as i64 / 6 + 1);
        for y in y0..(y0 + bh).min(h) {
            let row: Vec<[u8; 3]> = out[y * w..(y + 1) * w].to_vec();
            for x in 0..w {
                out[y * w + x] = row[(x as i64 - shift).rem_euclid(w as i64) as usize];
            }
        }
    }
    for _ in 0..(inten as usize) {
        let bw = (rng.range(4, (w as i64 / 5).max(5)) as usize).min(w);
        let bh = (rng.range(2, (h as i64 / 12).max(3)) as usize).min(h);
        let (sx, sy) = (rng.range(0, (w - bw) as i64 + 1) as usize, rng.range(0, (h - bh) as i64 + 1) as usize);
        let (dx, dy) = (rng.range(0, (w - bw) as i64 + 1) as usize, rng.range(0, (h - bh) as i64 + 1) as usize);
        for yy in 0..bh {
            for xx in 0..bw {
                out[(dy + yy) * w + dx + xx] = out[(sy + yy) * w + sx + xx];
            }
        }
    }
    out
}

pub(super) fn smooth_diffuse(c: &mut W) -> Vec<[u8; 3]> {
    let ls = c.num("lineScale").max(1.0) as usize;
    let s = c.num("smoothness") / 11.0;
    let (w, h) = (c.w, c.h);
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        let mut carry = [0f32; 3];
        for x in 0..w {
            let i = y * w + x;
            let old = [c.px[i][0] + carry[0], c.px[i][1] + carry[1], c.px[i][2] + carry[2]];
            let k = c.pal.idx(old);
            out[i] = c.pal.rgb[k];
            let e = err_of(old, c.pal.col(k), 1.0);
            for ch in 0..3 {
                carry[ch] = carry[ch] * s + e[ch] * (1.0 - s);
            }
            if y % ls != ls - 1 && y + 1 < h {
                add(c, i + w, e, 0.5);
            }
        }
    }
    out
}

pub(super) fn waveform(c: &mut W) -> Vec<[u8; 3]> {
    let dens = c.num("waveDensity");
    let (w, h) = (c.w, c.h);
    let mut t = vec![0f32; w * h];
    for y in 0..h {
        let mut ph = 0.0f32;
        for x in 0..w {
            let l = (c.lum(y * w + x) / 255.0).clamp(0.0, 1.0);
            ph += (0.04 + dens * 0.015) * (0.3 + (1.0 - l) * 1.4);
            t[y * w + x] = super::tri(ph + y as f32 * 0.11);
        }
    }
    c.ordered(|x, y| t[y * w + x])
}

pub(super) fn matrix_n(s: &str) -> usize {
    match s {
        "2x2" => 2,
        "8x8" => 8,
        "16x16" => 16,
        _ => 4,
    }
}

/// Normalised Bayer threshold matrix (values in (0,1)).
pub fn bayer(n: usize) -> Vec<f32> {
    let mut m = vec![0u32; 1];
    let mut size = 1;
    while size < n {
        let ns = size * 2;
        let mut nm = vec![0u32; ns * ns];
        for y in 0..size {
            for x in 0..size {
                let v = m[y * size + x] * 4;
                nm[y * ns + x] = v;
                nm[y * ns + x + size] = v + 2;
                nm[(y + size) * ns + x] = v + 3;
                nm[(y + size) * ns + x + size] = v + 1;
            }
        }
        m = nm;
        size = ns;
    }
    let total = (n * n) as f32;
    m.into_iter().map(|v| (v as f32 + 0.5) / total).collect()
}

/// Round spot function: centre of a cell has the highest threshold.
pub(super) fn spot_round(u: f32, v: f32) -> f32 {
    let fu = u.rem_euclid(1.0) - 0.5;
    let fv = v.rem_euclid(1.0) - 0.5;
    (1.0 - (fu * fu + fv * fv).sqrt() / 0.7072).clamp(0.0, 0.999)
}

fn block_avg(c: &W, bx: usize, by: usize, bw: usize, bh: usize) -> [f32; 3] {
    let mut s = [0f32; 3];
    let mut n = 0.0;
    for y in by..(by + bh).min(c.h) {
        for x in bx..(bx + bw).min(c.w) {
            let p = c.px[y * c.w + x];
            s[0] += p[0];
            s[1] += p[1];
            s[2] += p[2];
            n += 1.0;
        }
    }
    let n = f32::max(n, 1.0);
    [s[0] / n, s[1] / n, s[2] / n]
}

pub(super) fn mosaic(c: &mut W) -> Vec<[u8; 3]> {
    let b = c.num("blockSize").max(1.0) as usize;
    let (w, h) = (c.w, c.h);
    let m = bayer(4);
    let mut out = vec![[0u8; 3]; w * h];
    for by in (0..h).step_by(b) {
        for bx in (0..w).step_by(b) {
            let a = block_avg(c, bx, by, b, b);
            let t = m[((by / b) % 4) * 4 + (bx / b) % 4];
            let sh = (t - 0.5) * c.pal.spread;
            let k = c.pal.idx([a[0] + sh, a[1] + sh, a[2] + sh]);
            let col = c.pal.rgb[k];
            for y in by..(by + b).min(h) {
                for x in bx..(bx + b).min(w) {
                    out[y * w + x] = col;
                }
            }
        }
    }
    out
}

pub(super) fn cell_size(c: &W) -> f32 {
    (c.w.min(c.h) as f32 / 48.0).max(4.0)
}

pub(super) fn key3(a: i32, b: i32, k: i32) -> u64 {
    ((a as i64 as u64 & 0x1F_FFFF) << 42) | ((b as i64 as u64 & 0x1F_FFFF) << 21) | (k as u64 & 0x1F_FFFF)
}

/// Average colour per cell, quantised, painted flat.
pub(super) fn flat_cells(c: &mut W, cell: impl Fn(usize, usize) -> u64) -> Vec<[u8; 3]> {
    let (w, h) = (c.w, c.h);
    let mut ids = vec![0u32; w * h];
    let mut map: HashMap<u64, u32> = HashMap::new();
    let mut sums: Vec<[f32; 4]> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let key = cell(x, y);
            let next = sums.len() as u32;
            let id = *map.entry(key).or_insert(next);
            if id == next {
                sums.push([0.0; 4]);
            }
            let p = c.px[y * w + x];
            let s = &mut sums[id as usize];
            s[0] += p[0];
            s[1] += p[1];
            s[2] += p[2];
            s[3] += 1.0;
            ids[y * w + x] = id;
        }
    }
    let mut cols: Vec<[u8; 3]> = Vec::with_capacity(sums.len());
    for s in &sums {
        let k = c.pal.idx([s[0] / s[3], s[1] / s[3], s[2] / s[3]]);
        cols.push(c.pal.rgb[k]);
    }
    ids.iter().map(|&i| cols[i as usize]).collect()
}

pub(super) fn hex_cell(x: usize, y: usize, r: f32) -> (i32, i32) {
    // pointy-top axial coordinates
    let px = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    let q = (3f32.sqrt() / 3.0 * px - py / 3.0) / r;
    let rr = (2.0 / 3.0 * py) / r;
    let s = -q - rr;
    let (mut rx, mut ry, rz) = (q.round(), rr.round(), s.round());
    let (dx, dy, dz) = ((rx - q).abs(), (ry - rr).abs(), (rz - s).abs());
    if dx > dy && dx > dz {
        rx = -ry - rz;
    } else if dy > dz {
        ry = -rx - rz;
    }
    (rx as i32, ry as i32)
}

pub(super) fn hex_center(q: i32, r: i32, size: f32) -> (f32, f32) {
    (size * 3f32.sqrt() * (q as f32 + r as f32 / 2.0), size * 1.5 * r as f32)
}

pub(super) fn tri_cell(x: usize, y: usize, b: f32, hgt: f32) -> u64 {
    let fx = x as f32 + 0.5;
    let fy = y as f32 + 0.5;
    let r = (fy / hgt).floor() as i32;
    let vy = fy / hgt - r as f32;
    let s = fx / (b / 2.0) + if r % 2 != 0 { 1.0 } else { 0.0 };
    let k = s.floor() as i32;
    let fs = s - k as f32;
    let rising = (k + r).rem_euclid(2) == 0;
    let left = if rising { fs < 1.0 - vy } else { fs < vy };
    key3(r, if left { k } else { k + 1 }, 1)
}

pub(super) fn rect_split(x: usize, y: usize, b: f32, hgt: f32) -> u64 {
    let fx = x as f32 / b;
    let fy = y as f32 / hgt;
    let (i, j) = (fx.floor() as i32, fy.floor() as i32);
    let upper = (fx - i as f32) > (fy - j as f32);
    key3(i, j, upper as i32 + 2)
}

pub(super) enum Shape {
    Circle,
    Diamond,
    Heart,
    Square,
}

pub(super) fn shape_grid(c: &mut W, shape: Shape) -> Vec<[u8; 3]> {
    let cs = cell_size(c).round().max(4.0) as usize;
    let (w, h) = (c.w, c.h);
    let bg = c.pal.rgb[c.pal.darkest];
    let mut out = vec![bg; w * h];
    for by in (0..h).step_by(cs) {
        for bx in (0..w).step_by(cs) {
            let a = block_avg(c, bx, by, cs, cs);
            let k = c.pal.idx(a);
            let col = c.pal.rgb[k];
            for y in by..(by + cs).min(h) {
                for x in bx..(bx + cs).min(w) {
                    let u = ((x - bx) as f32 + 0.5) / cs as f32 * 2.0 - 1.0;
                    let v = ((y - by) as f32 + 0.5) / cs as f32 * 2.0 - 1.0;
                    let inside = match shape {
                        Shape::Circle => u * u + v * v <= 0.82,
                        Shape::Diamond => u.abs() + v.abs() <= 0.95,
                        Shape::Square => u.abs() <= 0.82 && v.abs() <= 0.82,
                        Shape::Heart => {
                            let (hx, hy) = (u * 1.25, -v * 1.25 + 0.25);
                            let a = hx * hx + hy * hy - 1.0;
                            a * a * a - hx * hx * hy * hy * hy <= 0.0
                        }
                    };
                    if inside {
                        out[y * w + x] = col;
                    }
                }
            }
        }
    }
    out
}

pub(super) fn crosshatch(c: &mut W) -> Vec<[u8; 3]> {
    let sp = 3 + c.num("lineSpacing") as i64;
    let (w, h) = (c.w, c.h);
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let l = c.lum(i) / 255.0;
            let (xi, yi) = (x as i64, y as i64);
            let ink = (l < 0.85 && (xi + yi).rem_euclid(sp) == 0)
                || (l < 0.62 && (xi - yi).rem_euclid(sp) == 0)
                || (l < 0.4 && yi.rem_euclid(sp) == 0)
                || (l < 0.2 && xi.rem_euclid(sp) == 0);
            let p = c.px[i];
            let k = if ink {
                c.pal.idx([p[0] * 0.25, p[1] * 0.25, p[2] * 0.25])
            } else {
                c.pal.idx([p[0] + 60.0, p[1] + 60.0, p[2] + 60.0])
            };
            out[i] = c.pal.rgb[k];
        }
    }
    out
}

pub(super) fn camo(c: &mut W) -> Vec<[u8; 3]> {
    let density = c.num("density").max(3.0);
    let (w, h) = (c.w, c.h);
    let area = (w * h) as f32 / (density * 6.0);
    let g = area.sqrt().max(2.0);
    let seed_at = |gx: i64, gy: i64| -> (f32, f32) {
        ((gx as f32 + hash2(gx as i32, gy as i32, 71)) * g, (gy as f32 + hash2(gx as i32, gy as i32, 73)) * g)
    };
    flat_cells(c, |x, y| {
        let (cx, cy) = ((x as f32 / g) as i64, (y as f32 / g) as i64);
        let mut best = (0i64, 0i64);
        let mut bd = f32::MAX;
        for oy in -1..=1 {
            for ox in -1..=1 {
                let (sx, sy) = seed_at(cx + ox, cy + oy);
                let d = (sx - x as f32).powi(2) + (sy - y as f32).powi(2);
                if d < bd {
                    bd = d;
                    best = (cx + ox, cy + oy);
                }
            }
        }
        key3(best.0 as i32, best.1 as i32, 9)
    })
}

pub(super) fn pop_tone(c: &mut W) -> Vec<[u8; 3]> {
    let s = (24.0 - c.num("density") * 0.2).max(3.0);
    let (sa, ca) = c.num("variation").to_radians().sin_cos();
    let (w, h) = (c.w, c.h);
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let u = (x as f32 * ca + y as f32 * sa) / s;
            let v = (-(x as f32) * sa + y as f32 * ca) / s;
            let (cu, cv) = (u.floor() + 0.5, v.floor() + 0.5);
            let sxf = (cu * ca - cv * sa) * s;
            let syf = (cu * sa + cv * ca) * s;
            let (sx, sy) = (sxf.clamp(0.0, (w - 1) as f32) as usize, syf.clamp(0.0, (h - 1) as f32) as usize);
            let col = c.px[sy * w + sx];
            let l = luma(col[0], col[1], col[2]).clamp(0.0, 255.0) / 255.0;
            let rad = (1.0 - l).sqrt() * 0.62;
            let d = ((u - cu).powi(2) + (v - cv).powi(2)).sqrt();
            out[y * w + x] = c.tone(col, d <= rad);
        }
    }
    out
}

pub(super) fn beehive(c: &mut W) -> Vec<[u8; 3]> {
    let r = c.num("cellSize").max(2.0) / 2.0 + 1.0;
    let (w, h) = (c.w, c.h);
    let mut sums: HashMap<(i32, i32), [f32; 4]> = HashMap::new();
    let mut ids = vec![(0i32, 0i32); w * h];
    for y in 0..h {
        for x in 0..w {
            let id = hex_cell(x, y, r);
            ids[y * w + x] = id;
            let p = c.px[y * w + x];
            let s = sums.entry(id).or_insert([0.0; 4]);
            s[0] += p[0];
            s[1] += p[1];
            s[2] += p[2];
            s[3] += 1.0;
        }
    }
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let id = ids[y * w + x];
            let s = sums[&id];
            let avg = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
            let l = luma(avg[0], avg[1], avg[2]).clamp(0.0, 255.0) / 255.0;
            let (cx, cy) = hex_center(id.0, id.1, r);
            let (dx, dy) = ((x as f32 + 0.5 - cx).abs(), (y as f32 + 0.5 - cy).abs());
            let hd = (dx * 3f32.sqrt() / 2.0 + dy * 0.5).max(dy) / r;
            out[y * w + x] = c.tone(avg, hd <= (1.0 - l) * 0.95);
        }
    }
    out
}

pub(super) fn sobel_wire(c: &mut W) -> Vec<[u8; 3]> {
    let sens = c.num("edgeSensitivity");
    let (w, h) = (c.w, c.h);
    let lums: Vec<f32> = (0..w * h).map(|i| c.lum(i)).collect();
    let at = |x: i64, y: i64| lums[(y.clamp(0, h as i64 - 1) as usize) * w + x.clamp(0, w as i64 - 1) as usize];
    let thr = 90.0 / sens.max(1.0).sqrt();
    let bg = c.pal.rgb[c.pal.darkest];
    let mut out = vec![bg; w * h];
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let gx = -at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1)
                + at(x + 1, y - 1)
                + 2.0 * at(x + 1, y)
                + at(x + 1, y + 1);
            let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)
                + at(x - 1, y + 1)
                + 2.0 * at(x, y + 1)
                + at(x + 1, y + 1);
            if (gx * gx + gy * gy).sqrt() > thr {
                let i = (y as usize) * w + x as usize;
                let p = c.px[i];
                let k = c.pal.idx([p[0] + 80.0, p[1] + 80.0, p[2] + 80.0]);
                out[i] = if k == c.pal.darkest { c.pal.rgb[c.pal.lightest] } else { c.pal.rgb[k] };
            }
        }
    }
    out
}

pub(super) fn box_blur_lum(l: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 {
        return l.to_vec();
    }
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r).min(w - 1));
            let s: f32 = l[y * w + a..=y * w + b].iter().sum();
            tmp[y * w + x] = s / (b - a + 1) as f32;
        }
    }
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        let (a, b) = (y.saturating_sub(r), (y + r).min(h - 1));
        for x in 0..w {
            let mut s = 0.0;
            for yy in a..=b {
                s += tmp[yy * w + x];
            }
            out[y * w + x] = s / (b - a + 1) as f32;
        }
    }
    out
}

pub(super) fn displace_contour(c: &mut W) -> Vec<[u8; 3]> {
    let disp = c.num("contourThreshold") * 0.4;
    let mode = c.num("lineMode").max(1.0);
    let smooth = c.num("smoothing") as usize;
    let sp = 3.0 * c.num("lineSpacing") + 2.0;
    let (w, h) = (c.w, c.h);
    let lums: Vec<f32> = (0..w * h).map(|i| c.lum(i).clamp(0.0, 255.0) / 255.0).collect();
    let bl = box_blur_lum(&lums, w, h, smooth * 2);
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let l = bl[i];
            let yy = y as f32 + (l - 0.5) * disp * 2.0;
            let v = yy.rem_euclid(sp);
            let thick = ((1.0 - l) * 0.6 + 0.1) * mode * sp * 0.5;
            let p = c.px[i];
            out[i] = c.tone(p, v < thick);
        }
    }
    out
}

pub(super) fn dotted_lines(c: &mut W) -> Vec<[u8; 3]> {
    let density = c.num("lineDensity").max(1.0);
    let dotting = c.num("dotting") / 100.0;
    let (sa, ca) = c.num("lineAngle").to_radians().sin_cos();
    let (w, h) = (c.w, c.h);
    let s = (w.max(h) as f32 / (density * 6.0)).max(2.0);
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let u = x as f32 * ca + y as f32 * sa;
            let v = -(x as f32) * sa + y as f32 * ca;
            let l = c.lum(i).clamp(0.0, 255.0) / 255.0;
            let dv = ((v / s).rem_euclid(1.0) - 0.5).abs();
            let along = 0.5 + 0.5 * (2.0 * PI * u / s).cos();
            let ink = dv < (1.0 - l) * 0.5 && along >= dotting * l;
            let p = c.px[i];
            out[i] = c.tone(p, ink);
        }
    }
    out
}

pub(super) fn orbs(c: &mut W, fs: &[(i32, i32, f32)]) -> Vec<[u8; 3]> {
    let count = c.num("orbCount").max(1.0) as usize;
    let size = c.num("orbSize").max(1.0);
    let inten = c.num("orbIntensity") / 100.0;
    let rnd = c.num("orbRandom") / 100.0;
    let off = c.num("orbOffset") / 100.0;
    let vert = c.flag("orbVertical");
    let (w, h) = (c.w, c.h);
    let mut rng = Rng::new(808);
    let mut centers = Vec::new();
    for k in 0..count {
        let t = (k as f32 + 0.5) / count as f32;
        let jx = (rng.f32() - 0.5) * rnd;
        let jy = (rng.f32() - 0.5) * rnd;
        let (mut cx, mut cy) = ((t + jx / count as f32 * 2.0) * w as f32, (0.5 + jy) * h as f32);
        if vert {
            cy += off * h as f32 / 2.0;
        } else {
            cx += off * w as f32 / 2.0;
        }
        centers.push((cx, cy));
    }
    let sigma = (size * w.max(h) as f32 / 800.0 / 2.0).max(1.0);
    for y in 0..h {
        for x in 0..w {
            let mut g = 0.0f32;
            for (cx, cy) in &centers {
                let d2 = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
                g += (-d2 / (2.0 * sigma * sigma)).exp();
            }
            let a = g.min(1.0) * inten;
            for v in c.px[y * w + x].iter_mut() {
                *v += (255.0 - *v) * a;
            }
        }
    }
    match c.algo.id {
        "orb-diffuse-x" | "orb-diffuse-y" => {
            let a = 1.0 + (c.num("lineScale") - 1.0) * 0.08;
            c.contrast(a);
            let vertical = c.algo.id.ends_with('x');
            line_diffuse(c, vertical, 1.0, 0.0, false)
        }
        "orb-matrix" => {
            let n = matrix_n(&c.text("matrixSize"));
            let m = bayer(n);
            c.ordered(|x, y| m[(y % n) * n + x % n])
        }
        _ => {
            let serp = c.flag("serpentine");
            diffuse(c, fs, serp, 1.0)
        }
    }
}

pub(super) fn radial_peaks(c: &mut W) -> Vec<[u8; 3]> {
    let thr = 128.0 + (50.0 - c.num("peakThreshold")) * 2.5;
    let min_d = (c.num("minPeakDistance") * c.w.max(c.h) as f32 / 800.0).max(4.0);
    let max_p = c.num("maxPeaks").max(1.0) as usize;
    let d = c.num("divisor").max(1.0) * 2.0;
    let interf = c.flag("interference");
    let (w, h) = (c.w, c.h);
    let lums: Vec<f32> = (0..w * h).map(|i| c.lum(i)).collect();
    let bl = box_blur_lum(&lums, w, h, ((min_d / 6.0) as usize).max(1));
    let step = ((min_d / 2.0) as usize).max(2);
    let mut cand: Vec<(f32, f32, f32)> = Vec::new();
    for y in (step / 2..h).step_by(step) {
        for x in (step / 2..w).step_by(step) {
            let v = bl[y * w + x];
            if v < thr {
                continue;
            }
            let mut is_max = true;
            for dy in [-(step as i64), 0, step as i64] {
                for dx in [-(step as i64), 0, step as i64] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if (dx, dy) != (0, 0)
                        && nx >= 0
                        && ny >= 0
                        && (nx as usize) < w
                        && (ny as usize) < h
                        && bl[ny as usize * w + nx as usize] > v
                    {
                        is_max = false;
                    }
                }
            }
            if is_max {
                cand.push((x as f32, y as f32, v));
            }
        }
    }
    cand.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let mut peaks: Vec<(f32, f32)> = Vec::new();
    for (x, y, _) in cand {
        if peaks.len() >= max_p {
            break;
        }
        if peaks.iter().all(|p| ((p.0 - x).powi(2) + (p.1 - y).powi(2)).sqrt() >= min_d) {
            peaks.push((x, y));
        }
    }
    if peaks.is_empty() {
        peaks.push((w as f32 / 2.0, h as f32 / 2.0));
    }
    c.ordered(|x, y| {
        if interf {
            let s: f32 = peaks
                .iter()
                .map(|p| (((x as f32 - p.0).powi(2) + (y as f32 - p.1).powi(2)).sqrt() / d * PI).sin())
                .sum();
            (0.5 + 0.49 * s / peaks.len() as f32).clamp(0.0, 0.999)
        } else {
            let r = peaks
                .iter()
                .map(|p| ((x as f32 - p.0).powi(2) + (y as f32 - p.1).powi(2)).sqrt())
                .fold(f32::MAX, f32::min);
            super::tri(r / (d * 2.0))
        }
    })
}

pub(super) fn topography(c: &mut W) -> Vec<[u8; 3]> {
    let warp = c.num("warpIntensity");
    let levels = 6.0 + warp;
    let (w, h) = (c.w, c.h);
    let lums: Vec<f32> = (0..w * h).map(|i| c.lum(i).clamp(0.0, 255.0) / 255.0).collect();
    let bl = box_blur_lum(&lums, w, h, 2);
    let mut out = vec![[0u8; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let wv = ((x as f32 * 0.05).sin() + (y as f32 * 0.04).cos()) * 0.01 * warp;
            let q = (bl[i] + wv) * levels;
            let band = q.floor() / levels;
            let line = q.rem_euclid(1.0) < 0.14;
            let p = c.px[i];
            let shade = (band - bl[i]) * 255.0;
            let k = c.pal.idx([p[0] + shade, p[1] + shade, p[2] + shade]);
            out[i] = if line {
                // contour lines contrast with the band they cross
                let fill = c.pal.col(k);
                let dark = luma(fill[0], fill[1], fill[2]) < 128.0;
                c.tone(
                    [
                        p[0] + if dark { 110.0 } else { -110.0 },
                        p[1] + if dark { 110.0 } else { -110.0 },
                        p[2] + if dark { 110.0 } else { -110.0 },
                    ],
                    !dark,
                )
            } else {
                c.pal.rgb[k]
            };
        }
    }
    out
}

pub(super) fn vortex(c: &mut W) -> Vec<[u8; 3]> {
    let swirl = c.num("swirl") * 0.3;
    let (w, h) = (c.w, c.h);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let rmax = cx.min(cy).max(1.0);
    let src = c.px.clone();
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let r = (dx * dx + dy * dy).sqrt();
            let k = (1.0 - (r / rmax)).max(0.0);
            let (s, co) = (swirl * k * k).sin_cos();
            let sx = (cx + dx * co - dy * s).round().clamp(0.0, (w - 1) as f32) as usize;
            let sy = (cy + dx * s + dy * co).round().clamp(0.0, (h - 1) as f32) as usize;
            c.px[y * w + x] = src[sy * w + sx];
        }
    }
    let m = bayer(4);
    c.ordered(|x, y| m[(y % 4) * 4 + x % 4])
}
