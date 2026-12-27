//! The dither styles. Coordinates named `x`/`y` count blocks, `px`/`py` pixels.
//! Pixel lengths are multiplied by `Work::red` so reduced previews match exports.

use super::{gain, hash, lum, round, shift, sub, Rgb, Work};
use std::f64::consts::PI;

/// Error receivers: block offset and share of the error.
type Kernel = [(i64, i64, f64)];

const FLOYD: [(i64, i64, f64); 4] = [(1, 0, 0.4375), (-1, 1, 0.1875), (0, 1, 0.3125), (1, 1, 0.0625)];
const ATKINSON: [(i64, i64, f64); 6] =
    [(1, 0, 0.125), (2, 0, 0.125), (-1, 1, 0.125), (0, 1, 0.125), (1, 1, 0.125), (0, 2, 0.125)];
const STUCKI: [(i64, i64, f64); 12] = [
    (1, 0, 8. / 42.),
    (2, 0, 4. / 42.),
    (-2, 1, 2. / 42.),
    (-1, 1, 4. / 42.),
    (0, 1, 8. / 42.),
    (1, 1, 4. / 42.),
    (2, 1, 2. / 42.),
    (-2, 2, 1. / 42.),
    (-1, 2, 2. / 42.),
    (0, 2, 4. / 42.),
    (1, 2, 2. / 42.),
    (2, 2, 1. / 42.),
];

pub(super) fn run(s: &mut Work, id: &str) {
    match id {
        "color-separation" => s.each(|s, _, _, c| s.pal.pick(c)),
        // ---------------- error diffusion
        "artifact-modulation" => diffuse(s, &ATKINSON.map(|(dx, dy, _)| (dx, dy, 1.0 / 6.0))),
        "atkinson" => {
            let r = s.num("errorReduction", 0.1, 10.0);
            diffuse(s, &ATKINSON.map(|(dx, dy, w)| (dx, dy, w / r)))
        }
        "floyd-steinberg" => diffuse(s, &FLOYD),
        "stucki" => diffuse(s, &STUCKI),
        "burkes" => diffuse(
            s,
            &[
                (1, 0, 0.25),
                (2, 0, 0.125),
                (-2, 1, 0.0625),
                (-1, 1, 0.125),
                (0, 1, 0.25),
                (1, 1, 0.125),
                (2, 1, 0.0625),
            ],
        ),
        "jarvis-judice-ninke" => diffuse(
            s,
            &[
                (1, 0, 7. / 48.),
                (2, 0, 5. / 48.),
                (-2, 1, 3. / 48.),
                (-1, 1, 5. / 48.),
                (0, 1, 7. / 48.),
                (1, 1, 5. / 48.),
                (2, 1, 3. / 48.),
                (-2, 2, 1. / 48.),
                (-1, 2, 3. / 48.),
                (0, 2, 5. / 48.),
                (1, 2, 3. / 48.),
                (2, 2, 1. / 48.),
            ],
        ),
        "sierra" => diffuse(
            s,
            &[
                (1, 0, 5. / 32.),
                (2, 0, 3. / 32.),
                (-2, 1, 2. / 32.),
                (-1, 1, 4. / 32.),
                (0, 1, 5. / 32.),
                (1, 1, 4. / 32.),
                (2, 1, 2. / 32.),
                (-1, 2, 2. / 32.),
                (0, 2, 3. / 32.),
                (1, 2, 2. / 32.),
            ],
        ),
        "two-row-sierra" => diffuse(
            s,
            &[
                (1, 0, 0.25),
                (2, 0, 0.1875),
                (-2, 1, 0.0625),
                (-1, 1, 0.125),
                (0, 1, 0.1875),
                (1, 1, 0.125),
                (2, 1, 0.0625),
            ],
        ),
        "sierra-lite" => diffuse(s, &[(1, 0, 0.5), (-1, 1, 0.25), (0, 1, 0.25)]),
        "stevenson-arce" => diffuse(
            s,
            &[
                (2, 0, 0.16),
                (-3, 1, 0.06),
                (-1, 1, 0.13),
                (1, 1, 0.15),
                (3, 1, 0.08),
                (-2, 2, 0.06),
                (0, 2, 0.13),
                (2, 2, 0.06),
                (-1, 3, 0.025),
                (1, 3, 0.06),
            ],
        ),
        "ostromukhov" => {
            const TONES: [[(i64, i64, f64); 4]; 3] = [
                [(1, 0, 0.4), (-1, 1, 0.1), (0, 1, 0.3), (1, 1, 0.2)],
                [(1, 0, 0.35), (-1, 1, 0.15), (0, 1, 0.35), (1, 1, 0.15)],
                [(1, 0, 0.3), (-1, 1, 0.2), (0, 1, 0.3), (1, 1, 0.2)],
            ];
            diffuse_by(s, |c| {
                let v = lum(c);
                &TONES[if v < 85.0 {
                    0
                } else if v < 170.0 {
                    1
                } else {
                    2
                }]
            })
        }
        "gaussian" => gaussian(s),
        "cracked-diffuse" => cracked(s),
        "fractal-diffuse" => fractal(s),
        "vortex-diffusion" => vortex_diffusion(s),
        // ---------------- glitch
        "artifact-modulation-glitch" => artifact_glitch(s),
        "atkinson-line-modulation" => {
            let m = s.num("modulationStrength", 1.0, 10.0) / 10.0;
            let h = 1.0 + s.num("horizontalBias", 1.0, 10.0) / 5.0;
            let kernel = ATKINSON.map(|(dx, dy, w)| {
                let k = match dy {
                    0 => h,
                    2 => 1.0 / h,
                    _ => 1.0,
                };
                (dx, dy, w * k)
            });
            for y in 0..s.bh {
                let wave = (y as f64 * 0.1).sin() * 20.0 * m;
                for x in 0..s.bw {
                    let c = s.get(x, y);
                    let level = 127.5 + wave + lum(c) / 255.0 * 30.0 * m;
                    let p = s.pal.pick(shift(c, (level - 127.5) * 0.2));
                    s.put(x, y, p);
                    spread(s, (x, y), false, sub(c, p), &kernel, 1.0, f64::round_ties_even);
                }
            }
        }
        "stucki-diffusion-lines" => {
            let e = 1.0 + s.num("lineEmphasis", 1.0, 10.0) / 5.0;
            let kernel = STUCKI.map(|(dx, dy, w)| (dx, dy, w * if dy == 0 { e } else { 1.0 / e }));
            let dark = s.pal.darkest();
            for y in 0..s.bh {
                for x in 0..s.bw {
                    let c = s.get(x, y);
                    if s.masked(c) {
                        s.put(x, y, dark);
                        continue;
                    }
                    let p = s.pal.pick(c);
                    s.put(x, y, p);
                    spread(s, (x, y), false, sub(c, p), &kernel, 1.0, f64::round_ties_even);
                }
            }
        }
        "atkinson-vhs" => atkinson_vhs(s),
        "contrast-aware-x" => contrast_aware(s, true),
        "contrast-aware-y" => contrast_aware(s, false),
        "glitch" => glitch(s),
        "modulated-diffuse-x" => modulated(s, true),
        "modulated-diffuse-y" => modulated(s, false),
        "ordered-modulation" => ordered_modulation(s),
        "smooth-diffuse" => {
            let k = 1.0 + s.num("lineScale", 1.0, 10.0) / 10.0;
            let (l, m) = (s.lt / 255.0, s.num("smoothness", 1.0, 10.0) / 10.0);
            for y in 0..s.bh {
                let mut e = [0.0; 3];
                for x in 0..s.bw {
                    let c = gain(s.get(x, y), k, e);
                    let p = s.pal.pick(c);
                    s.put(x, y, p);
                    e = sub(c, p).map(|v| v * l * m);
                }
            }
        }
        "uniform-modulation-x" => uniform(s, true),
        "uniform-modulation-y" => uniform(s, false),
        "wave-modulation-x" => wave_modulation(s, true),
        "wave-modulation-y" => wave_modulation(s, false),
        "waveform" => waveform(s),
        "waveform-alt" => waveform_alt(s),
        // ---------------- ordered
        "bayer-matrix" => bayer_matrix(s),
        "bayer-void" => {
            let warp = s.num("warpIntensity", 1.0, 200.0) * s.red;
            let (w, h) = (s.w, s.h);
            for (py, row) in s.px.chunks_exact_mut(w * 3).enumerate() {
                let d = (round(warp * (py as f64 / h as f64).powi(2)) as usize).min(w - 1);
                row.copy_within(0..(w - d) * 3, d * 3);
                let edge = [row[0], row[1], row[2]];
                row[..d * 3].as_chunks_mut::<3>().0.fill(edge);
            }
            let m = bayer(4);
            s.each_masked(|s, x, y, c| {
                if s.pal.cycling {
                    s.pal.cycled(c)
                } else {
                    s.pal.nearest(shift(c, (m[y % 4 * 4 + x % 4] - 0.5) * 0.5 * 255.0))
                }
            })
        }
        "bit-tone" => {
            const ORDER: [[u8; 4]; 4] = [[7, 13, 11, 4], [12, 16, 14, 8], [10, 15, 6, 2], [5, 9, 3, 1]];
            let d = round(s.num("dotSize", 1.0, 20.0)) as usize;
            s.pattern(|_, x, y, _| (ORDER[y / d % 4][x / d % 4] - 1) as f64 / 15.0)
        }
        "mosaic" => {
            let side = round(s.num("blockSize", 1.0, 50.0)) as usize * s.b;
            let dark = s.pal.darkest();
            for y in (0..s.h).step_by(side) {
                for x in (0..s.w).step_by(side) {
                    let r = (x, (x + side).min(s.w), y, (y + side).min(s.h));
                    let c = s.mean(r);
                    let p = if s.masked(c) { dark } else { s.pal.pick(c) };
                    s.fill(r, p);
                }
            }
        }
        "random-ordered" => s.each_masked(|s, x, y, c| s.pal.pick(shift(c, (hash(x as i64, y as i64) - 0.5) * 32.0))),
        // ---------------- patterned
        "block-tone" => block_tone(s),
        "camo" => camo(s),
        "checkers" => {
            let n = match s.text("checkersSize") {
                "small" => 1,
                "large" => 10,
                _ => 6,
            };
            s.pattern(|_, x, y, _| if (x / n + y / n) % 2 == 0 { 0.875 } else { 0.125 })
        }
        "circle-grid" => shape_grid(s, |dx, dy, b| dx * dx + dy * dy <= (b / 2.0) * (b / 2.0)),
        "diamond-grid" => shape_grid(s, |dx, dy, b| dx.abs() + dy.abs() <= b / 2.0),
        "heart-grid" => shape_grid(s, |dx, dy, b| {
            let r = b / 2.5;
            let (u, v) = (dx / r, -(dy - b * 0.04) / r);
            let q = u * u + v * v - 1.0;
            q * q * q - u * u * v * v * v <= 0.0
        }),
        "square-mosaic" => square_mosaic(s),
        "crosshatch" => {
            let n = round(s.num("lineSpacing", 1.0, 20.0)).clamp(2.0, 10.0) as i64;
            s.pattern(|_, x, y, c| {
                let (x, y) = (x as i64, y as i64);
                let dark = 1.0 - lum(c) / 255.0;
                let on = |min: f64, v: i64| dark > min && v.rem_euclid(n * 2) < n;
                (on(0.2, x + y) || on(0.4, x - y) || on(0.6, y) || on(0.8, x)) as u8 as f64
            })
        }
        "diamond" => {
            let n = round(s.num("period", 1.0, 20.0)) as usize;
            let mid = (n - 1) as f64 / 2.0;
            let half = if mid > 0.0 { mid } else { 1.0 };
            let l = s.lt / 255.0;
            s.each(|s, x, y, c| {
                let steps = s.pal.steps();
                if s.pal.cycling || steps == 0.0 {
                    return s.pal.pick(c);
                }
                let d = ((y % n) as f64 - mid).abs() + ((x % n) as f64 - mid).abs();
                let m = (d / half * steps).floor() / steps;
                s.pal.ramp_at((lum(c) / 255.0 * steps + (1.0 - m * l)).floor())
            })
        }
        "gridlock-traffic" => {
            let weight = s.lt * s.pal.steps() / 255.0;
            s.each(|s, x, y, c| {
                let (x, y) = (x as i64, y as i64);
                if (x + 2 * y) % 6 == 0 || (x - 2 * y) % 6 == 0 {
                    s.pal.level(c, weight)
                } else {
                    s.pal.darkest()
                }
            })
        }
        "pop-tone" => pop_tone(s),
        "print-pattern" => {
            let cell = round(s.num("dotScale", 3.0, 20.0)) * s.red;
            // the dot screen is weighted on a 0..100 scale
            let weight = 255.0 / 100.0;
            let grids = [PI / 6.0, PI / 3.0].map(|a| (a.cos(), a.sin()));
            s.pattern(|s, x, y, c| {
                let (px, py) = s.centre(x, y);
                let r = cell / 2.0 * (1.0 - lum(c) / 255.0);
                let mut t: f64 = 0.0;
                for (cos, sin) in grids {
                    let snap = |v: f64| (v / cell).floor() * cell + cell / 2.0;
                    let (u, v) = (snap(px * cos + py * sin), snap(-px * sin + py * cos));
                    let d = hypot(px - (u * cos - v * sin), py - (u * sin + v * cos));
                    if d < r {
                        t = t.max((r - d) / r);
                    }
                }
                t * weight
            })
        }
        "stippling" => {
            let density = s.num("dotDensity", 1.0, 20.0) / 10.0;
            s.each_masked(|s, x, y, c| {
                let dot = hash(x as i64, y as i64) < (1.0 - lum(c) / 255.0) * density;
                s.pal.wave(c, dot as u8 as f64)
            })
        }
        // ---------------- polygon
        "hexa-poly" => {
            let r = s.b as f64 / 2.0;
            flat_cells(s, |px, py| {
                let (row, col) = hex_cell(px, py, r);
                (row, col, false)
            })
        }
        "penta-poly" => {
            let r = s.b as f64 / 2.0;
            let vertical = s.flag("vertical");
            let root = 3f64.sqrt();
            flat_cells(s, |px, py| {
                let u = (root / 3.0 * px - py / 3.0) / r;
                let v = 2.0 / 3.0 * py / r;
                let w = -u - v;
                let (mut q, mut k, z) = (round(u), round(v), round(w));
                let (du, dv, dw) = ((q - u).abs(), (k - v).abs(), (z - w).abs());
                if du > dv && du > dw {
                    q = -k - z;
                } else if dv > dw {
                    k = -q - z;
                }
                let second = if vertical { px >= r * root * (q + k / 2.0) } else { py >= r * 1.5 * k };
                (k as i64, q as i64, second)
            })
        }
        "tri-poly" => {
            let b = s.b as f64;
            flat_cells(s, |px, py| {
                let row = (py / b).floor();
                let u = px - (row as i64 & 1) as f64 * (b / 2.0);
                let col = (u / b).floor();
                let f = (u - col * b) / b;
                if (f - 0.5).abs() * 2.0 <= (py - row * b) / b {
                    (row as i64, col as i64, false)
                } else {
                    (row as i64, col as i64 - (f < 0.5) as i64, true)
                }
            })
        }
        "low-poly" => {
            // lattice vectors of the tessellation: (1, 0) and (vx, vy)
            let (vx, vy) = match s.text("triangleType") {
                "pyramid" => (0.5, 3f64.sqrt() / 2.0),
                "sawtooth" => (0.0, 1.0),
                "half-equilateral" => (0.0, 3f64.sqrt()),
                "golden-triangle" => (0.5, (5.0 + 5f64.sqrt() * 2.0).sqrt() / 2.0),
                "arrowhead" => (0.5, (5.0 - 5f64.sqrt() * 2.0).sqrt() / 2.0),
                _ => (0.5, 1.0),
            };
            let k = 1.0 / (vy * s.b as f64);
            flat_cells(s, |px, py| {
                let (u, v) = ((px * vy - py * vx) * k, py * k);
                let (i, j) = (u.floor(), v.floor());
                (j as i64, i as i64, (u - i) + (v - j) >= 1.0)
            })
        }
        // ---------------- special effects
        "beehive" => {
            let d = s.num("cellSize", 2.0, 40.0);
            let row_h = d * 0.866;
            let m = bayer(4);
            s.pattern(|_, x, y, _| {
                let (fx, fy) = (x as f64, y as f64);
                let row = (fy / row_h).floor();
                let mut best = f64::INFINITY;
                for r in [row, row + 1.0] {
                    let off = if r as i64 & 1 == 1 { d * 0.5 } else { 0.0 };
                    let col = ((fx - off) / d).floor();
                    for q in [col, col + 1.0] {
                        let dx = fx - (q * d + d * 0.5 + off);
                        let dy = fy - (r * row_h + row_h * 0.5);
                        best = best.min(dx * dx + dy * dy);
                    }
                }
                let e = best.sqrt() * (1.0 / (d * 0.5));
                (e * e).min(1.0) * 0.6 + m[(y & 3) * 4 + (x & 3)] * 0.4
            })
        }
        "diagonal" => diagonal(s),
        "displace-contour" => displace_contour(s),
        "dotted-lines" => {
            let density = s.num("lineDensity", 1.0, 30.0);
            let dots = s.num("dotting", 0.0, 100.0) / 100.0;
            let (sin, cos) = (s.num("lineAngle", 0.0, 360.0) * (PI / 180.0)).sin_cos();
            let f = density * (PI * 2.0) / ((s.w * s.w + s.h * s.h) as f64).sqrt();
            let g = f * 0.7;
            let b = s.b as f64;
            s.pal.cycling = false;
            s.each_masked(|s, x, y, c| {
                let (px, py) = (x as f64 * b + b * 0.5, y as f64 * b + b * 0.5);
                let line = ((px * cos + py * sin) * f).sin();
                let dot = ((-px * sin + py * cos) * g).sin() * dots;
                s.pal.level(c, (line + dot + (1.0 + dots)) * (1.0 / ((1.0 + dots) * 2.0)))
            })
        }
        "noise" => s.each_masked(|s, x, y, c| s.pal.wave(c, hash(x as i64, y as i64))),
        "orb-diffuse-x" => {
            orbs(s);
            modulated(s, true)
        }
        "orb-diffuse-y" => {
            orbs(s);
            modulated(s, false)
        }
        "orb-diffuse" => {
            orbs(s);
            diffuse(s, &FLOYD)
        }
        "orb-matrix" => {
            orbs(s);
            bayer_matrix(s)
        }
        "radial-burst" => {
            let d = s.num("divisor", 1.0, 20.0) * s.red;
            let (cx, cy) = (s.w as f64 / 2.0, s.h as f64 / 2.0);
            s.pattern(|s, x, y, _| {
                let (px, py) = s.centre(x, y);
                let (dx, dy) = (px - cx, py - cy);
                (((dx * dx + dy * dy).sqrt() / d).sin() + 1.0) * 0.5
            })
        }
        "radial-peaks" => radial_peaks(s),
        "sine-distort" => {
            let (fa, fb) = (s.num("freqA", 1.0, 30.0), s.num("freqB", 1.0, 30.0));
            let (sin, cos) = (s.num("angle", 0.0, 360.0) * (PI / 180.0)).sin_cos();
            let k = 1.0 / s.bw.max(s.bh) as f64;
            s.each(|s, x, y, c| {
                let (x, y) = (x as f64, y as f64);
                let a = (PI * 2.0 * fa * x * k).sin();
                let b = (PI * 2.0 * fb * (x * cos + y * sin) * k).sin();
                s.pal.wave(c, (a + b + 2.0) * 0.25)
            })
        }
        "sine-wave-modulation" => {
            let k = 0.01 + s.num("waveFrequency", 1.0, 20.0) / 20.0 * 0.2;
            let a = s.num("waveThreshold", 1.0, 30.0) / 5.0;
            s.each(|s, x, y, c| {
                let v = lum(c) / 255.0;
                let (x, y) = (x as f64, y as f64);
                let base = (y * k).sin() * a;
                let t = (base + (y * k + x * v * 0.5).sin() * a * v) * 0.5 + 0.5;
                s.pal.wave(c, t.clamp(0.0, 1.0))
            })
        }
        "thresholder" => thresholder(s),
        "topography" => topography(s),
        "vortex" => {
            let k = s.num("swirl", 1.0, 20.0);
            let (cx, cy, red) = (s.w as f64 / 2.0, s.h as f64 / 2.0, s.red);
            s.pattern(|s, x, y, _| {
                let (px, py) = s.centre(x, y);
                let (dx, dy) = (px - cx, py - cy);
                ((dy.atan2(dx) * k + (dx * dx + dy * dy).sqrt() / red / k).sin() + 1.0) * 0.5
            })
        }
        "wave" => {
            let f = s.num("frequency", 1.0, 20.0);
            let (w, red) = (s.w as f64, s.red);
            s.pattern(|s, x, y, _| {
                let (px, py) = s.centre(x, y);
                ((2.0 * PI * (px / w) * f + py / red / (f + 1.0)).sin() + 1.0) * 0.5
            })
        }
        _ => {}
    }
}

/// Distance that keeps full precision for any size of the arguments.
fn hypot(a: f64, b: f64) -> f64 {
    let max = a.abs().max(b.abs());
    if max == 0.0 {
        return 0.0;
    }
    ((a / max).powi(2) + (b / max).powi(2)).sqrt() * max
}

// ------------------------------------------------------------------ error diffusion

fn diffuse(s: &mut Work, kernel: &Kernel) {
    diffuse_by(s, |_| kernel);
}

/// Classic diffusion with the dark mask, optional serpentine scan and Error Strength.
fn diffuse_by<'k>(s: &mut Work, kernel: impl Fn(Rgb) -> &'k Kernel) {
    let serpentine = s.flag("serpentine");
    let strength = if s.has("errorStrength") { s.num("errorStrength", 0.0, 200.0) / 100.0 } else { 1.0 };
    let dark = s.pal.darkest();
    for y in 0..s.bh {
        let back = serpentine && y % 2 == 1;
        for i in 0..s.bw {
            let x = if back { s.bw - 1 - i } else { i };
            let c = s.get(x, y);
            if s.masked(c) {
                s.put(x, y, dark);
                continue;
            }
            let p = s.pal.pick(c);
            s.put(x, y, p);
            spread(s, (x, y), back, sub(c, p), kernel(c), strength, round);
        }
    }
}

fn spread(
    s: &mut Work,
    (x, y): (usize, usize),
    back: bool,
    e: Rgb,
    kernel: &Kernel,
    strength: f64,
    rounding: fn(f64) -> f64,
) {
    for &(dx, dy, w) in kernel {
        let nx = if back { x as i64 - dx } else { x as i64 + dx };
        s.add(nx, y as i64 + dy, e.map(|v| v * w * strength), rounding);
    }
}

fn gaussian(s: &mut Work) {
    let sigma = 0.5 + s.num("distributionSpread", 1.0, 20.0) / 20.0 * 3.5;
    let strength = s.num("errorStrength", 0.0, 200.0) / 100.0;
    let area = 2.0 * PI * sigma * sigma;
    let mut kernel = Vec::new();
    for dy in 0i64..=2 {
        for dx in -2i64..=2 {
            if dy > 0 || dx > 0 {
                let d = ((dx * dx + dy * dy) as f64).sqrt();
                kernel.push((dx, dy, (-(d * d) / (2.0 * sigma * sigma)).exp() / area));
            }
        }
    }
    let grain = |x: usize, y: usize| {
        let (x, y) = (x as i64, y as i64);
        let u = hash(x, y);
        let u = if u == 0.0 { 1e-10 } else { u };
        (u.ln() * -2.0).sqrt() * (2.0 * PI * hash(x + 7919, y + 6271)).cos() * sigma
    };
    let dark = s.pal.darkest();
    for y in 0..s.bh {
        for x in 0..s.bw {
            let mut c = s.get(x, y);
            if s.b == 1 {
                let n = grain(x, y) * (0.5 + lum(c) / 255.0 * 0.5) * 0.1;
                c = gain(c, 1.0, [n * 255.0; 3]);
            }
            if s.masked(c) {
                s.put(x, y, dark);
                continue;
            }
            let p = s.pal.pick(c);
            s.put(x, y, p);
            spread(s, (x, y), false, sub(c, p), &kernel, strength, round);
        }
    }
}

/// Pixels with unrounded, unlimited values for styles that keep fractional error.
struct Buffer {
    w: usize,
    px: Vec<[f32; 3]>,
}

impl Buffer {
    fn new(s: &Work) -> Buffer {
        Buffer { w: s.w, px: s.px.as_chunks::<3>().0.iter().map(|p| p.map(f32::from)).collect() }
    }
    fn mean(&self, (x0, x1, y0, y1): (usize, usize, usize, usize)) -> Rgb {
        let mut sum = [0.0; 3];
        for y in y0..y1 {
            for p in &self.px[y * self.w + x0..y * self.w + x1] {
                for (t, v) in sum.iter_mut().zip(p) {
                    *t += *v as f64;
                }
            }
        }
        let n = ((x1 - x0) * (y1 - y0)) as f64;
        sum.map(|v| v / n)
    }
    fn add(&mut self, (x0, x1, y0, y1): (usize, usize, usize, usize), e: Rgb) {
        for y in y0..y1 {
            for p in &mut self.px[y * self.w + x0..y * self.w + x1] {
                for (v, d) in p.iter_mut().zip(e) {
                    *v = (*v as f64 + d) as f32;
                }
            }
        }
    }
}

fn cracked(s: &mut Work) {
    let k = s.num("cracked", 0.0, 100.0) / 100.0;
    let (main, side) = (1.0 - k * 0.5, k * 0.5);
    let mut buf = Buffer::new(s);
    let (w, src) = (s.w, s.px.clone());
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 3;
        lum([src[i], src[i + 1], src[i + 2]].map(f64::from))
    };
    let dark = s.pal.darkest();
    for y in 0..s.bh {
        for x in 0..s.bw {
            let c = buf.mean(s.rect(x, y)).map(|v| v.clamp(0.0, 255.0));
            if s.masked(c) {
                s.put(x, y, dark);
                continue;
            }
            let p = s.pal.pick(c);
            s.put(x, y, p);
            let e = sub(c, p);
            let (mut gx, mut gy) = (0.0, 0.0);
            if s.b == 1 {
                if x > 0 && x < s.bw - 1 {
                    gx = (at(x + 1, y) - at(x - 1, y)).abs();
                }
                if y > 0 && y < s.bh - 1 {
                    gy = (at(x, y + 1) - at(x, y - 1)).abs();
                }
            } else {
                let v = lum(c);
                if x > 0 {
                    gx = (v - at((x - 1) * s.b, y * s.b)).abs();
                }
                if y > 0 {
                    gy = (v - at(x * s.b, (y - 1) * s.b)).abs();
                }
            }
            // follow the edge: along the row when the change is mostly vertical
            let (right, down) = if gy >= gx { (main, side) } else { (side, main) };
            if right > 0.0 && x + 1 < s.bw {
                buf.add(s.rect(x + 1, y), e.map(|v| v * right));
            }
            if down > 0.0 && y + 1 < s.bh {
                buf.add(s.rect(x, y + 1), e.map(|v| v * down));
            }
        }
    }
}

/// Position `d` on a Hilbert curve covering an n by n square.
fn hilbert(n: usize, mut d: usize) -> (usize, usize) {
    let (mut x, mut y, mut k) = (0, 0, 1);
    while k < n {
        let rx = (d >> 1) & 1;
        let ry = (d ^ rx) & 1;
        if ry == 0 {
            if rx == 1 {
                x = k - 1 - x;
                y = k - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += k * rx;
        y += k * ry;
        d >>= 2;
        k *= 2;
    }
    (x, y)
}

fn fractal(s: &mut Work) {
    const LEN: usize = 16;
    let strength = s.num("strength", 0.0, 100.0) / 100.0;
    let mut weights: [f32; LEN] = std::array::from_fn(|i| (1.0 / (1 + i) as f64) as f32);
    let sum: f64 = weights.iter().map(|w| *w as f64).sum();
    for w in &mut weights {
        *w = (*w as f64 / sum * strength) as f32;
    }
    // error owed to the next blocks along the curve
    let mut ahead = [[0f32; 3]; LEN];
    let dark = s.pal.darkest();
    let n = s.bw.max(s.bh).next_power_of_two();
    let mut next = 0;
    while next < n * n {
        let d = next;
        let (x, y) = hilbert(n, d);
        // the largest square the curve fills from here that is fully outside the image
        let outside = |side: usize| x / side * side >= s.bw || y / side * side >= s.bh;
        let mut side = 1;
        while side < n && d % (side * side * 4) == 0 && outside(side * 2) {
            side *= 2;
        }
        next += side * side;
        if outside(1) {
            continue;
        }
        let m = s.mean(s.rect(x, y));
        let c = [0, 1, 2].map(|i| (m[i] + ahead[0][i] as f64).clamp(0.0, 255.0));
        ahead.copy_within(1.., 0);
        ahead[LEN - 1] = [0.0; 3];
        if s.masked(c) {
            s.put(x, y, dark);
            continue;
        }
        let p = s.pal.pick(c);
        s.put(x, y, p);
        let e = sub(c, p);
        for (slot, w) in ahead.iter_mut().zip(weights) {
            for (v, d) in slot.iter_mut().zip(e) {
                *v = (*v as f64 + d * w as f64) as f32;
            }
        }
    }
}

fn vortex_diffusion(s: &mut Work) {
    let twist = s.num("twistStrength", -100.0, 100.0) / 100.0;
    let freq = s.num("spiralFrequency", 1.0, 10.0);
    let step = 255.0 / s.pal.steps();
    let keep = s.lt / 255.0;
    let mut buf = Buffer::new(s);
    let (w, h, b) = (s.w as f64, s.h as f64, s.b as f64);
    let (cx, cy) = (w * 0.5, h * 0.5);
    let radius = hypot(cx, cy);
    for y in 0..s.bh {
        for x in 0..s.bw {
            let (px, py) = s.centre(x, y);
            let (dx, dy) = (px - cx, py - cy);
            let r = hypot(dx, dy);
            let a = dy.atan2(dx) + twist * (r / radius).powf(freq) * 2.0 * PI;
            let (sin, cos) = a.sin_cos();
            let (sx, sy) = (cx + r * cos, cy + r * sin);
            if s.b == 1 {
                let x0 = sx.floor().min(w - 2.0).max(0.0);
                let y0 = sy.floor().min(h - 2.0).max(0.0);
                let (fx, fy) = (sx - x0, sy - y0);
                let get =
                    |x: f64, y: f64| buf.px[(y as usize).min(s.h - 1) * s.w + (x as usize).min(s.w - 1)].map(f64::from);
                let (p00, p10) = (get(x0, y0), get(x0 + 1.0, y0));
                let (p01, p11) = (get(x0, y0 + 1.0), get(x0 + 1.0, y0 + 1.0));
                let c = [0, 1, 2].map(|i| {
                    p00[i] * (1.0 - fx) * (1.0 - fy)
                        + p10[i] * fx * (1.0 - fy)
                        + p01[i] * (1.0 - fx) * fy
                        + p11[i] * fx * fy
                });
                let level = ((c[0] + c[1] + c[2]) / 3.0 / step + 0.5).floor();
                let p = if s.pal.cycling { s.pal.cycled(c) } else { s.pal.ramp_at(level) };
                s.put(x, y, p);
                let e = sub(c, p).map(|v| v * keep);
                for (kx, ky, k) in FLOYD {
                    let (kx, ky) = (kx as f64, ky as f64);
                    let nx = x as f64 + (kx * cos - ky * sin + 0.5).floor();
                    let ny = y as f64 + (kx * sin + ky * cos + 0.5).floor();
                    if nx >= 0.0 && nx < w && ny >= 0.0 && ny < h {
                        for (v, d) in buf.px[ny as usize * s.w + nx as usize].iter_mut().zip(e) {
                            *v = (*v as f64 + d * k).clamp(0.0, 255.0) as f32;
                        }
                    }
                }
            } else {
                let col = (sx.clamp(0.0, w - 1.0) / b).floor() as usize;
                let row = (sy.clamp(0.0, h - 1.0) / b).floor() as usize;
                let c = buf.mean(s.rect(col.min(s.bw - 1), row.min(s.bh - 1)));
                let p = if s.pal.cycling { s.pal.cycled(c) } else { s.pal.ramp_at((lum(c) / step + 0.5).floor()) };
                s.put(x, y, p);
                let e = sub(c, p).map(|v| v * keep);
                for (kx, ky, k) in FLOYD {
                    let (nx, ny) = (x as i64 + kx, y as i64 + ky);
                    if nx >= 0 && nx < s.bw as i64 && ny < s.bh as i64 {
                        buf.add(s.rect(nx as usize, ny as usize), e.map(|v| v * k));
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ glitch

fn artifact_glitch(s: &mut Work) {
    let k = 1.0 + s.num("lineScale", 1.0, 10.0) / 10.0;
    let share = s.lt / 100.0 / 4.0;
    let mut buf = Buffer::new(s);
    for y in 0..s.bh {
        for i in 0..s.bw {
            let x = if y % 2 == 1 { s.bw - 1 - i } else { i };
            // with blocks the carried error is rounded into the pixels, single pixels keep fractions
            let c = if s.b == 1 { buf.px[y * s.w + x].map(f64::from) } else { s.get(x, y) };
            let c = gain(c, k, [0.0; 3]);
            let p = s.pal.pick(c);
            s.put(x, y, p);
            let e = sub(c, p).map(|v| v * share);
            for nx in x + 1..=(x + 4).min(s.bw - 1) {
                let r = s.rect(nx, y);
                buf.add(r, e);
                // blocks already finished on the way back keep their colour
                if s.b > 1 && y % 2 == 0 {
                    for py in r.2..r.3 {
                        for px in r.0..r.1 {
                            let v = buf.px[py * s.w + px].map(|v| (v as f64).round_ties_even().clamp(0.0, 255.0) as u8);
                            s.px[(py * s.w + px) * 3..][..3].copy_from_slice(&v);
                        }
                    }
                }
            }
        }
    }
}

fn atkinson_vhs(s: &mut Work) {
    let l = s.lt / 255.0;
    let (bw, bh) = (s.bw as f64, s.bh as f64);
    let period = (bh / (s.num("lineCount", 1.0, 20.0) + 1.0)).floor().max(1.0) as usize;
    let reach = (bw * 0.15 * l).floor();
    let q = 0.1 + l * 0.4;
    for y in 0..s.bh {
        let row = y as i64;
        let bright = y % period == 0;
        // a displaced run of blocks: start, length and offset
        let (mut from, mut len, mut off) = (0, 0, 0);
        if hash(row, 0) < l * 0.2 {
            off = ((hash(row, 1) * (reach * 2.0 + 1.0)).floor() - reach) as i64;
            let n = (hash(row, 2) * (bw / 3.0 - bw / 10.0) + bw / 10.0).floor();
            from = (hash(row, 3) * (bw - n)).floor() as usize;
            len = n as usize;
        }
        for x in 0..s.bw {
            let sx =
                if (from..from + len).contains(&x) { (x as i64 + off).rem_euclid(s.bw as i64) as usize } else { x };
            let mut c = s.get(sx, y);
            if bright {
                c = c.map(|v| v * 1.3);
            } else if hash(x as i64, row) < l * 0.01 {
                c = [255.0; 3];
            } else {
                c = shift(c, (x as f64 * q).sin() * (y as f64 * q).cos() * 20.0 * l);
            }
            let p = s.pal.pick(gain(c, 1.0, [0.0; 3]));
            s.put(x, y, if y % 2 == 0 { p.map(|v| v * 0.85) } else { p });
        }
    }
}

/// Walk the blocks line by line: columns top-down when `vertical`, else rows.
fn lines(s: &Work, vertical: bool) -> (usize, usize, impl Fn(usize, usize) -> (usize, usize)) {
    let (outer, inner) = if vertical { (s.bw, s.bh) } else { (s.bh, s.bw) };
    (outer, inner, move |line, i| if vertical { (line, i) } else { (i, line) })
}

fn contrast_aware(s: &mut Work, vertical: bool) {
    let a = s.num("lineScale", 1.0, 20.0) / 10.0;
    let (outer, inner, at) = lines(s, vertical);
    for line in 0..outer {
        let mut e = [0.0; 3];
        for i in 0..inner {
            let (x, y) = at(line, i);
            let c = gain(s.get(x, y), 1.0 + a, e);
            // brightness range of the 3x3 neighbourhood, finished blocks included
            let (mut lo, mut hi) = (255f64, 0f64);
            for dy in 0..3 {
                for dx in 0..3 {
                    let nx = (x + dx).saturating_sub(1).min(s.bw - 1);
                    let ny = (y + dy).saturating_sub(1).min(s.bh - 1);
                    let [r, g, b] = s.get(nx, ny);
                    let m = (r + g + b) / 3.0;
                    lo = lo.min(m);
                    hi = hi.max(m);
                }
            }
            let d = (lum(c) - s.lt * (1.0 + a * ((hi - lo) / 255.0))) * 0.2;
            let p = s.pal.pick(shift(c, d));
            s.put(x, y, p);
            e = sub(c, p);
        }
    }
}

/// One-dimensional diffusion with extra contrast.
fn modulated(s: &mut Work, vertical: bool) {
    let k = 1.0 + s.num("lineScale", 1.0, 20.0) / 10.0;
    let l = s.lt / 255.0;
    let (outer, inner, at) = lines(s, vertical);
    for line in 0..outer {
        let mut e = [0.0; 3];
        for i in 0..inner {
            let (x, y) = at(line, i);
            let c = gain(s.get(x, y), k, e);
            let p = s.pal.pick(shift(c, (lum(c) / 255.0 - l) * 32.0));
            s.put(x, y, p);
            e = sub(c, p);
        }
    }
}

fn ordered_modulation(s: &mut Work) {
    let a = s.num("lineScale", 1.0, 20.0);
    let k = 1.0 + a / 10.0;
    let row: [f64; 8] = std::array::from_fn(|i| (i * 2 + i / 4) as f64 / 63.0);
    let period = (s.bw as f64 / a.max(1.0)).max(1.0);
    for y in 0..s.bh {
        let swing = 4.0 * (a / 20.0);
        let off = ((2.0 * PI * (y as f64 % period) / period).sin() * swing).floor() as i64;
        let mut e = [0.0; 3];
        for i in 0..s.bw {
            let x = if y % 2 == 1 { s.bw - 1 - i } else { i };
            let c = gain(s.get(x, y), k, e);
            let m = row[(x as i64 + off).rem_euclid(8) as usize];
            let p = s.pal.pick(shift(c, (lum(c) / 255.0 - m) * 32.0));
            s.put(x, y, p);
            e = sub(c, p);
        }
    }
}

fn glitch(s: &mut Work) {
    let g = s.num("glitchIntensity", 1.0, 20.0) / 20.0;
    let src = s.px.clone();
    let (w, h) = (s.w, s.h);
    let (fw, fh) = (w as f64, h as f64);
    let mut seed = 42u64;
    let mut rnd = || {
        seed = seed * 16807 % 2_147_483_647;
        seed as f64 / 2_147_483_647.0
    };
    let copy = |px: &mut [u8], to: usize, from: usize| px[to * 3..][..3].copy_from_slice(&src[from * 3..][..3]);
    let reach = (fw * 0.2 * g).floor();
    for _ in 0..(5.0 + g * 20.0).floor() as usize {
        let band = (rnd() * (fh / 10.0)).floor() + 1.0;
        let top = (rnd() * (fh - band)).floor() as usize;
        let off = ((rnd() * (reach * 2.0 + 1.0)).floor() - reach) as i64;
        let rows = top..(top + band as usize).min(h);
        match (rnd() * 3.0).floor() as u8 {
            0 => {
                for y in rows {
                    for x in 0..w {
                        copy(&mut s.px, y * w + x, y * w + (x as i64 + off).rem_euclid(w as i64) as usize);
                    }
                }
            }
            1 => {
                let n = (rnd() * (fw / 3.0 - fw / 10.0) + fw / 10.0).floor();
                let left = (rnd() * (fw - n)).floor() as usize;
                let off = round(((rnd() * 21.0).floor() - 10.0) * s.red) as i64;
                for y in 0..h {
                    let from = (y as i64 + off).rem_euclid(h as i64) as usize;
                    for x in left..(left + n as usize).min(w) {
                        copy(&mut s.px, y * w + x, from * w + x);
                    }
                }
            }
            _ => {
                let amount = rnd() * g;
                for p in &mut s.px.as_chunks_mut::<3>().0[rows.start * w..rows.end * w] {
                    if rnd() < 0.5 {
                        let d = (rnd() * 100.0 - 50.0) * amount;
                        *p = p.map(|v| (v as f64 + d).clamp(0.0, 255.0).round_ties_even() as u8);
                    }
                }
            }
        }
    }
    let t = s.lt / 100.0;
    s.each(|s, _, _, c| s.pal.level(c, t));
}

fn uniform(s: &mut Work, vertical: bool) {
    let k = 1.0 + s.num("lineScale", 1.0, 20.0) / 10.0;
    let smooth = s.flag("smoothingFactor");
    let bleed = s.num("bleedFraction", 0.0, 100.0) / 100.0;
    let step = 255.0 / s.pal.steps();
    let l = s.lt / 255.0;
    let (outer, inner, at) = lines(s, vertical);
    let mut next = vec![[0f64; 3]; inner];
    for line in 0..outer {
        // error from the neighbouring line, topped up along this one
        let mut owed = std::mem::replace(&mut next, vec![[0f64; 3]; inner]);
        let mut carry = [0.0; 3];
        for n in 0..inner {
            let i = if line % 2 == 0 { n } else { inner - 1 - n };
            let (x, y) = at(line, i);
            let e = [0, 1, 2].map(|j| owed[i][j] + carry[j]);
            let c = gain(s.get(x, y), k, e);
            let m = (c[0] + c[1] + c[2]) / 3.0;
            let p = s.pal.ramp_at(round((m + (m / 255.0 - l) * 32.0) / step));
            s.put(x, y, p);
            let e = sub(c, p);
            if smooth {
                carry = e;
            }
            for (dist, share) in [(1, 0.75), (2, 0.25)] {
                let to = if line % 2 == 0 { Some(i + dist).filter(|&t| t < inner) } else { i.checked_sub(dist) };
                if let Some(to) = to {
                    for (v, d) in owed[to].iter_mut().zip(e) {
                        *v += d * share * (1.0 - bleed);
                    }
                }
            }
            for (v, d) in next[i].iter_mut().zip(carry) {
                *v += d * bleed * l;
            }
        }
    }
}

fn wave_modulation(s: &mut Work, vertical: bool) {
    let f = s.num("frequency", 1.0, 30.0);
    let a = s.num("amplitude", 0.0, 100.0) / 100.0;
    let dark = s.pal.darkest();
    let (outer, inner, at) = lines(s, vertical);
    let k = if inner > 1 { f * (PI * 2.0) / inner as f64 } else { 0.0 };
    for line in 0..outer {
        let mut e = [0.0; 3];
        for i in 0..inner {
            let (x, y) = at(line, i);
            let c = s.get(x, y);
            if s.masked(c) {
                s.put(x, y, dark);
                e = [0.0; 3];
                continue;
            }
            let c = gain(c, 1.0, e);
            let p = s.pal.pick(c);
            s.put(x, y, p);
            let share = 0.5 + a * 0.5 * (i as f64 * k).sin();
            e = sub(c, p).map(|v| v * share);
        }
    }
}

fn waveform(s: &mut Work) {
    let d = s.num("waveDensity", 1.0, 20.0) / 5.0;
    let l = s.lt / 128.0;
    let (mut phase, mut line) = (0.0, 0);
    // masked blocks never get here, so a line may start with any block
    s.each_masked(|s, _, y, c| {
        if y != line {
            (phase, line) = (0.0, y);
        }
        phase += d * (1.0 - lum(c) / 255.0 * l) + 0.1;
        s.pal.wave(c, (f64::sin(phase) + 1.0) * 0.5)
    });
}

fn waveform_alt(s: &mut Work) {
    let p = ((s.num("modulationBlend", 1.0, 20.0) - 1.0) / 19.0).powf(1.4);
    let q = 1.0 - p;
    let l = s.lt / 128.0;
    let dark = s.pal.darkest();
    let mean = |[r, g, b]: Rgb| (r + g + b) / 3.0;
    for y in 0..s.bh {
        // line tone and slope are sampled at one pixel per block
        let tone: f64 = (0..s.bw).map(|x| mean(s.at(x, y))).sum::<f64>() / (s.bw as f64 * 255.0);
        let speed = (0.05 + p * 0.7) * (1.0 - 0.7 * tone);
        let mut phase = 0.0;
        for x in 0..s.bw {
            let c = s.get(x, y);
            if s.masked(c) {
                s.put(x, y, dark);
                continue;
            }
            let v = lum(c) / 255.0;
            let amp = (0.5 + q * 0.5) * (1.0 + (1.0 - v) * q);
            phase += speed * (1.0 + (1.0 - v) * p);
            let mut slope = 0.0;
            if x > 0 && x < s.bw - 1 {
                slope = (mean(s.at(x + 1, y)) - mean(s.at(x - 1, y))) / 255.0;
            }
            let wave = amp * (phase * (PI * 2.0) + (v * q + slope) * (PI * 2.0)).sin();
            let on = wave > -0.1 + 0.25 * v * l;
            s.put(x, y, s.pal.wave(c, on as u8 as f64));
        }
    }
}

// ------------------------------------------------------------------ ordered

/// Bayer thresholds in (0, 1), row by row. `n` is 2, 4, 8 or 16.
fn bayer(n: usize) -> Vec<f64> {
    const FOUR: [u32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let (mut m, mut size) = if n == 2 { (vec![0, 2, 3, 1], 2) } else { (FOUR.to_vec(), 4) };
    while size < n {
        let big = size * 2;
        m = (0..big * big)
            .map(|i| {
                let (x, y) = (i % big, i / big);
                m[y % size * size + x % size] * 4 + [0, 2, 3, 1][y / size * 2 + x / size]
            })
            .collect();
        size = big;
    }
    m.iter().map(|&v| (v as f64 + 0.5) / (size * size) as f64).collect()
}

fn bayer_matrix(s: &mut Work) {
    let n = match s.text("matrixSize") {
        "2x2" => 2,
        "8x8" => 8,
        "16x16" => 16,
        _ => 4,
    };
    let m = bayer(n);
    s.pattern(|_, x, y, _| m[y % n * n + x % n]);
}

// ------------------------------------------------------------------ patterned

fn block_tone(s: &mut Work) {
    let dot = round(round(s.num("dotSize", 3.0, 30.0)) * s.red).max(1.0) as usize;
    let half = dot as f64 / 2.0;
    let weight = s.lt * s.pal.steps() / 255.0;
    if s.b > 1 {
        s.flatten();
    }
    for y0 in (0..s.h).step_by(dot) {
        for x0 in (0..s.w).step_by(dot) {
            let (x1, y1) = ((x0 + dot).min(s.w), (y0 + dot).min(s.h));
            let mut sum = 0.0;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += lum(s.at(x, y));
                }
            }
            let tone = sum / ((x1 - x0) * (y1 - y0)) as f64;
            let r = 0.75 * dot as f64 * (1.0 - (tone / 255.0).powf(0.8));
            for y in y0..y1 {
                for x in x0..x1 {
                    let d = hypot(y as f64 - (y0 as f64 + half), x as f64 - (x0 as f64 + half));
                    let t = if d < r { (r - d) / r } else { 0.0 };
                    let p = s.pal.level(s.at(x, y), t * weight);
                    s.fill((x, x + 1, y, y + 1), p);
                }
            }
        }
    }
}

fn camo(s: &mut Work) {
    let g = round(120.0 / s.num("density", 3.0, 100.0)).max(2.0) as usize;
    let (gw, gh) = (s.bw.div_ceil(g), s.bh.div_ceil(g));
    // one seed point per grid cell, coloured by the block under it
    let mut seeds = Vec::with_capacity(gw * gh);
    for gy in 0..gh {
        for gx in 0..gw {
            let jitter = |x: usize, y: usize| hash(x as i64, y as i64) * g as f64 * 0.8;
            let sx = ((gx * g) as f64 + jitter(gx, gy)).floor().min((s.bw - 1) as f64);
            let sy = ((gy * g) as f64 + jitter(gx + 7919, gy + 6271)).floor().min((s.bh - 1) as f64);
            let c = s.pal.pick(s.mean(s.rect(sx as usize, sy as usize)));
            seeds.push((sx, sy, c));
        }
    }
    s.each_masked(|_, x, y, _| {
        let (cx, cy) = (x / g, y / g);
        let mut best = f64::INFINITY;
        let mut color = seeds[0].2;
        for gy in cy.saturating_sub(1)..=(cy + 1).min(gh - 1) {
            for gx in cx.saturating_sub(1)..=(cx + 1).min(gw - 1) {
                let (sx, sy, c) = seeds[gy * gw + gx];
                let d = (x as f64 - sx).powi(2) + (y as f64 - sy).powi(2);
                if d < best {
                    best = d;
                    color = c;
                }
            }
        }
        color
    });
}

/// One flat shape per block on the lightest colour. `inside` gets the offset
/// from the block centre and the block side.
fn shape_grid(s: &mut Work, inside: impl Fn(f64, f64, f64) -> bool) {
    if s.b == 1 {
        return s.each(|s, _, _, c| s.pal.pick(c));
    }
    let b = s.b as f64;
    let paper = s.pal.lightest();
    let mask: Vec<bool> =
        (0..s.b * s.b).map(|i| inside((i % s.b) as f64 - b / 2.0, (i / s.b) as f64 - b / 2.0, b)).collect();
    for y in 0..s.bh {
        for x in 0..s.bw {
            let r = s.rect(x, y);
            let p = s.pal.pick(s.mean(r));
            for py in r.2..r.3 {
                for px in r.0..r.1 {
                    let ink = mask[(py - r.2) * s.b + px - r.0];
                    s.fill((px, px + 1, py, py + 1), if ink { p } else { paper });
                }
            }
        }
    }
}

fn square_mosaic(s: &mut Work) {
    if s.b == 1 {
        return s.each(|s, _, _, c| s.pal.pick(c));
    }
    let m = round(s.b as f64 / 6.0).max(1.0) as usize;
    let grout = s.pal.lightest();
    for y in 0..s.bh {
        for x in 0..s.bw {
            let r = s.rect(x, y);
            let p = s.pal.pick(s.mean(r));
            s.fill(r, grout);
            let (x0, x1, y0, y1) = (r.0 + m, r.1.saturating_sub(m), r.2 + m, r.3.saturating_sub(m));
            if x0 < x1 && y0 < y1 {
                s.fill((x0, x1, y0, y1), p);
            }
        }
    }
}

fn pop_tone(s: &mut Work) {
    if s.b == 1 {
        return s.each(|s, _, _, c| s.pal.pick(c));
    }
    let density = s.num("density", 0.0, 100.0) / 100.0;
    let (sin, cos) = (s.num("variation", 0.0, 90.0) * PI / 180.0).sin_cos();
    let linear = |v: f64| {
        let v = v / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (w, h, b) = (s.w as f64, s.h as f64, s.b as f64);
    let (half, cell) = (b / 2.0, b / 4.0);
    // dots may touch the next block, so they are read from the untouched image
    let mut dots = Vec::new();
    for y in 0..s.bh {
        for x in 0..s.bw {
            let (cx, cy) = (x as f64 * b + half, y as f64 * b + half);
            let (mut light, mut sum, mut n) = (0.0, [0.0; 3], 0.0);
            for i in 0..16 {
                let u = -half + (i % 4) as f64 * cell + cell / 2.0;
                let v = -half + (i / 4) as f64 * cell + cell / 2.0;
                let px = round(cx + (u * cos - v * sin));
                let py = round(cy + (u * sin + v * cos));
                if px >= 0.0 && px < w && py >= 0.0 && py < h {
                    let c = s.at(px as usize, py as usize);
                    light += 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2]);
                    sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
                    n += 1.0;
                }
            }
            if n == 0.0 {
                continue;
            }
            let r = (1.0 - (light / n).powf(1.0 / (1.0 + density))).sqrt() * half;
            if r >= 0.5 {
                dots.push((cx, cy, r, s.pal.pick(sum.map(|v| v / n))));
            }
        }
    }
    let paper = s.pal.lightest();
    s.fill((0, s.w, 0, s.h), paper);
    for (cx, cy, r, p) in dots {
        for py in (cy - r).floor().max(0.0) as usize..=(cy + r).ceil().min(h - 1.0) as usize {
            for px in (cx - r).floor().max(0.0) as usize..=(cx + r).ceil().min(w - 1.0) as usize {
                if (px as f64 - cx).powi(2) + (py as f64 - cy).powi(2) <= r * r {
                    s.fill((px, px + 1, py, py + 1), p);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ polygon

/// Row and column of the pointy-top hexagon of circumradius `r` under a pixel.
fn hex_cell(px: f64, py: f64, r: f64) -> (i64, i64) {
    let (cw, ch) = (3f64.sqrt() * r, 1.5 * r);
    let row = (py / ch).floor() as i64;
    let col = ((px - (row & 1) as f64 * cw * 0.5) / cw).floor() as i64;
    let mut best = (row, col);
    let mut bd = f64::INFINITY;
    for j in row - 1..=row + 1 {
        for i in col - 1..=col + 1 {
            let dx = px - (i as f64 * cw + (j & 1) as f64 * cw * 0.5 + cw * 0.5);
            let dy = py - (j as f64 * ch + r);
            let d = dx * dx + dy * dy;
            if d < bd {
                bd = d;
                best = (j, i);
            }
        }
    }
    best
}

/// Paint every cell with the palette colour of its average. `key` names the
/// cell of a pixel: row, column and which half of it.
fn flat_cells(s: &mut Work, key: impl Fn(f64, f64) -> (i64, i64, bool)) {
    if s.b == 1 {
        return s.each(|s, _, _, c| s.pal.pick(c));
    }
    let mut ids = Vec::with_capacity(s.w * s.h);
    let mut index = std::collections::HashMap::new();
    let mut cells: Vec<([u64; 3], u64)> = Vec::new();
    let mut last = None;
    for (i, p) in s.px.as_chunks::<3>().0.iter().enumerate() {
        let k = key((i % s.w) as f64, (i / s.w) as f64);
        let id = match last {
            Some((prev, id)) if prev == k => id,
            _ => *index.entry(k).or_insert_with(|| {
                cells.push(([0; 3], 0));
                cells.len() - 1
            }),
        };
        last = Some((k, id));
        let (sum, n) = &mut cells[id];
        for (t, v) in sum.iter_mut().zip(p) {
            *t += *v as u64;
        }
        *n += 1;
        ids.push(id as u32);
    }
    let colors: Vec<[u8; 3]> =
        cells.iter().map(|(sum, n)| s.pal.pick(sum.map(|v| v as f64 / *n as f64)).map(|v| v as u8)).collect();
    for (p, id) in s.px.as_chunks_mut::<3>().0.iter_mut().zip(ids) {
        *p = colors[id as usize];
    }
}

// ------------------------------------------------------------------ special effects

/// Average of a full-size map over one block.
fn block_mean(s: &Work, map: &[f32], x: usize, y: usize) -> f64 {
    let (x0, x1, y0, y1) = s.rect(x, y);
    let sum: f64 = (y0..y1).flat_map(|y| &map[y * s.w + x0..y * s.w + x1]).map(|v| *v as f64).sum();
    sum / ((x1 - x0) * (y1 - y0)) as f64
}

fn diagonal(s: &mut Work) {
    let k = s.num("edgeSensitivity", 1.0, 20.0) / 10.0;
    let (w, h) = (s.w, s.h);
    let gray: Vec<f64> =
        s.px.as_chunks::<3>().0.iter().map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0).collect();
    let mut edges = vec![0f32; w * h];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let g = |dx: usize, dy: usize| gray[(y + dy - 1) * w + x + dx - 1];
            let gx = g(2, 0) - g(0, 0) + (g(2, 1) - g(0, 1)) * 2.0 + g(2, 2) - g(0, 2);
            let gy = g(0, 2) - g(0, 0) + (g(1, 2) - g(1, 0)) * 2.0 + g(2, 2) - g(2, 0);
            edges[y * w + x] = ((gx * gx + gy * gy).sqrt() * k).min(255.0) as f32;
        }
    }
    let limit = s.lt / 128.0 * 50.0;
    let light = s.pal.lightest();
    s.each(|s, x, y, c| {
        if block_mean(s, &edges, x, y) > limit {
            light
        } else if s.pal.cycling {
            s.pal.cycled(c)
        } else {
            s.pal.nearest(shift(c, -(((x + y) % 4 * 10) as f64)))
        }
    });
}

fn displace_contour(s: &mut Work) {
    let drop = s.num("contourThreshold", 0.0, 100.0) * s.red;
    let mode = round(s.num("lineMode", 1.0, 3.0)) * s.red;
    let radius = round(round(s.num("smoothing", 0.0, 5.0)) * s.red) as usize;
    let gap = round(round(s.num("lineSpacing", 1.0, 5.0)) * s.red).max(1.0) as usize;
    let (w, h) = (s.w, s.h);
    let gray = smoothed_gray(&s.px, w, h, radius);
    let mut map = vec![0f32; w * h];
    for y in (0..h).step_by(gap) {
        for x in 0..w {
            let v = gray[y * w + x] / 255.0;
            let top = y + (v * drop).floor() as usize;
            let thick = round(mode * (1.0 - v) * 2.0).max(1.0) as usize;
            for ly in top..(top + thick).min(h) {
                map[ly * w + x] = 1.0;
            }
        }
    }
    s.pattern(|s, x, y, _| block_mean(s, &map, x, y));
}

/// Channel average after a box blur that ignores positions outside the image.
fn smoothed_gray(px: &[u8], w: usize, h: usize, r: usize) -> Vec<f64> {
    // running sums let the blur cost the same for every radius
    let mut sums = vec![[0u64; 3]; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = [0u64; 3];
        for x in 0..w {
            for i in 0..3 {
                row[i] += px[(y * w + x) * 3 + i] as u64;
                sums[(y + 1) * (w + 1) + x + 1][i] = sums[y * (w + 1) + x + 1][i] + row[i];
            }
        }
    }
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(r), (x + r + 1).min(w));
            let (y0, y1) = (y.saturating_sub(r), (y + r + 1).min(h));
            let n = ((x1 - x0) * (y1 - y0)) as f64;
            let at = |x: usize, y: usize, i: usize| sums[y * (w + 1) + x][i];
            let c = [0, 1, 2].map(|i| {
                let sum = at(x1, y1, i) + at(x0, y0, i) - at(x0, y1, i) - at(x1, y0, i);
                (sum as f64 / n).round_ties_even()
            });
            out.push((c[0] + c[1] + c[2]) / 3.0);
        }
    }
    out
}

/// Soft white orbs blended over the image before dithering.
fn orbs(s: &mut Work) {
    let count = round(s.num("orbCount", 1.0, 50.0)) as i64;
    let size = round(s.num("orbSize", 10.0, 400.0)) * s.red;
    let strength = s.num("orbIntensity", 0.0, 100.0) / 100.0;
    let seed = round(s.num("orbRandom", 0.0, 100.0)) as i64 * 97;
    let slide = s.num("orbOffset", -100.0, 100.0) / 100.0;
    let vertical = s.flag("orbVertical");
    let (w, h) = (s.w as f64, s.h as f64);
    let wrap = |v: f64, n: f64| ((v + slide * n) % n + n) % n;
    for i in 0..count {
        let mut cx = hash(i * 3 + seed, i * 7 + 1) * w;
        let mut cy = hash(i * 5 + 2, i * 11 + 3 + seed) * h;
        let r = size * (0.6 + hash(i * 13 + 4 + seed, i * 17 + 5) * 0.8);
        if vertical {
            cy = wrap(cy, h);
        } else {
            cx = wrap(cx, w);
        }
        for y in (cy - r).floor().max(0.0) as usize..=(cy + r).ceil().min(h - 1.0) as usize {
            for x in (cx - r).floor().max(0.0) as usize..=(cx + r).ceil().min(w - 1.0) as usize {
                let (dx, dy) = (x as f64 - cx, y as f64 - cy);
                let d = dx * dx + dy * dy;
                if d < r * r {
                    let a = ((d.sqrt() / r * PI).cos() + 1.0) * 0.5 * strength;
                    let c = s.at(x, y).map(|v| v + (255.0 - v) * a);
                    s.fill((x, x + 1, y, y + 1), c);
                }
            }
        }
    }
}

fn radial_peaks(s: &mut Work) {
    let d = s.num("divisor", 1.0, 20.0) * s.red;
    let peaks = find_peaks(s);
    let interference = s.flag("interference");
    s.pattern(|s, x, y, _| {
        let (px, py) = s.centre(x, y);
        let squares = peaks.iter().map(|&(cx, cy)| (px - cx).powi(2) + (py - cy).powi(2));
        let wave = if interference {
            squares.map(|q| (q.sqrt() / d).sin()).sum::<f64>() / peaks.len() as f64
        } else {
            (squares.fold(f64::INFINITY, f64::min).sqrt() / d).sin()
        };
        (wave + 1.0) * 0.5
    });
}

/// Bright cores of the image, strongest first; the image centre when there are none.
fn find_peaks(s: &Work) -> Vec<(f64, f64)> {
    let min_light = s.num("peakThreshold", 0.0, 255.0);
    let min_dist = s.num("minPeakDistance", 10.0, 400.0) * s.red;
    let max_count = s.num("maxPeaks", 1.0, 50.0);
    let (w, h) = (s.w, s.h);
    let r = round(w.min(h) as f64 / 80.0).max(2.0) as usize;
    let light: Vec<f32> = s.px.as_chunks::<3>().0.iter().map(|p| lum(p.map(f64::from)) as f32).collect();
    let map = box_blur(&box_blur(&light, w, h, r, false), w, h, r, true);
    let step = round(r as f64 / 2.0).max(1.0) as usize;
    let mut found = Vec::new();
    for y in (step..h.saturating_sub(step)).step_by(step) {
        for x in (step..w.saturating_sub(step)).step_by(step) {
            let v = map[y * w + x];
            let around = [y - step, y, y + step].into_iter().flat_map(|y| [x - step, x, x + step].map(|x| (x, y)));
            if v as f64 >= min_light && around.into_iter().all(|(x, y)| map[y * w + x] <= v) {
                found.push((x as f64, y as f64, v));
            }
        }
    }
    found.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut peaks: Vec<(f64, f64)> = Vec::new();
    for (x, y, _) in found {
        if peaks.len() as f64 >= max_count {
            break;
        }
        if peaks.iter().all(|p| (x - p.0).powi(2) + (y - p.1).powi(2) >= min_dist * min_dist) {
            peaks.push((x, y));
        }
    }
    if peaks.is_empty() {
        peaks.push((round(w as f64 / 2.0), round(h as f64 / 2.0)));
    }
    peaks
}

/// Sliding average along rows or columns; outside the image counts as black.
fn box_blur(src: &[f32], w: usize, h: usize, r: usize, vertical: bool) -> Vec<f32> {
    let (outer, inner) = if vertical { (w, h) } else { (h, w) };
    let at = |line: usize, i: usize| if vertical { i * w + line } else { line * w + i };
    let mut out = vec![0f32; w * h];
    for line in 0..outer {
        let mut sum: f64 = (0..r.min(inner)).map(|i| src[at(line, i)] as f64).sum();
        for i in 0..inner {
            if i + r < inner {
                sum += src[at(line, i + r)] as f64;
            }
            if i > r {
                sum -= src[at(line, i - r - 1)] as f64;
            }
            out[at(line, i)] = (sum / (r * 2 + 1) as f64) as f32;
        }
    }
    out
}

fn thresholder(s: &mut Work) {
    let f = s.num("modulationFrequency", 1.0, 20.0) / 10.0;
    let l = s.lt / 255.0;
    let (w, h) = (s.w as f64, s.h as f64);
    // single pixels look at the untouched image, blocks at the partly finished one
    let src = (s.b == 1).then(|| s.px.clone());
    let edge = if s.b == 1 { 2 } else { 1 };
    s.each(|s, x, y, c| {
        let (px, py) = s.centre(x, y);
        let ring = hypot(px - w / 2.0, py - h / 2.0) / (w / 2.0);
        let wave = |v: f64, a: f64| (v * f * 2.0 * PI).sin() * a;
        let mut near = 0.0;
        if x >= edge && x + edge < s.bw && y >= edge && y + edge < s.bh {
            let light = |x: usize, y: usize| match &src {
                Some(p) => lum([0, 1, 2].map(|i| p[(y * s.w + x) * 3 + i] as f64)),
                None => lum(s.get(x, y)),
            };
            let sum = light(x, y - 1) + light(x, y + 1) + light(x - 1, y) + light(x + 1, y);
            near = (sum / 1020.0 - 0.5) * 0.2;
        }
        let t = l + wave(px / w - 0.5, 0.2) + wave(py / h - 0.5, 0.2) + wave(ring, 0.15) + near;
        s.pal.level(c, t.clamp(0.1, 0.9))
    });
}

fn topography(s: &mut Work) {
    let warp = s.num("warpIntensity", 1.0, 20.0) / 10.0;
    let k = warp * 0.1 / s.red;
    let levels = 6 + (warp * 2.0).floor() as usize;
    let width = 3.0 + warp * 1.5;
    let (cx, cy) = (s.w as f64 / 2.0, s.h as f64 / 2.0);
    let mut map = vec![0f32; s.w * s.h];
    for (i, out) in map.iter_mut().enumerate() {
        let (x, y) = (i % s.w, i / s.w);
        let [r, g, b] = s.at(x, y);
        let (x, y) = (x as f64, y as f64);
        let (dx, dy) = (x - cx, y - cy);
        let ring = hypot(dx, dy) / (s.w as f64 / 4.0);
        let stripes = (x * k + y * k).sin();
        let spiral = (ring * 5.0 + dy.atan2(dx) * 3.0).sin() * (1.0 - 0.5 * (-ring).exp());
        let grid = (x * k * 2.0).sin() * (y * k * 2.0).cos();
        let field = 0.4 * stripes + 0.4 * spiral + 0.2 * grid;
        let v = ((r + g + b) / 3.0 + field * 30.0 * warp).clamp(0.0, 255.0);
        let mut line: f64 = 0.0;
        for n in 0..levels {
            let base = n as f64 / levels as f64 * 255.0;
            let d = (v - base + (n as f64 * 0.5 + field).sin() * 10.0 * warp).abs();
            if d < width {
                line = line.max(1.0 - d / width);
            }
        }
        *out = line as f32;
    }
    let l = s.lt / 255.0;
    s.each(|s, x, y, c| s.pal.level(c, block_mean(s, &map, x, y) * l));
}
