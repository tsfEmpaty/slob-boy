//! Number semantics of the original image worker, so the effects produce the
//! same bytes: `Uint8ClampedArray` stores, `Math.round`, the seeded
//! `sin()`-based random generator and the HSL helpers, all in f64 like JS.

/// Store into a `Uint8ClampedArray`: NaN → 0, clamp to 0..=255, round half to even.
#[inline]
pub fn clamped_u8(v: f64) -> u8 {
    if v.is_nan() {
        return 0;
    }
    v.clamp(0.0, 255.0).round_ties_even() as u8
}

/// JavaScript `Math.round` (halves go up, towards +∞).
#[inline]
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// JavaScript `%` on numbers (result has the sign of the dividend).
#[inline]
pub fn js_rem(a: f64, b: f64) -> f64 {
    a % b
}

/// The worker's seeded generator: `x = sin(seed++) * 10000; return x - floor(x)`.
pub struct SinRng {
    seed: f64,
}

impl SinRng {
    pub fn new(seed: f64) -> Self {
        SinRng { seed }
    }
    pub fn random(&mut self) -> f64 {
        let t = self.seed.sin() * 1e4;
        self.seed += 1.0;
        t - t.floor()
    }
    /// `Math.floor(random() * (hi - lo)) + lo`.
    pub fn randint(&mut self, lo: i64, hi: i64) -> i64 {
        (self.random() * (hi - lo) as f64).floor() as i64 + lo
    }
}

/// RGB (0..255) → HSL (0..1), as in the worker.
pub fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (r, g, b) = (r / 255.0, g / 255.0, b / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let (mut h, mut s) = (0.0, 0.0);
    if max != min {
        let d = max - min;
        s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
        h = if max == r {
            ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
        } else if max == g {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        };
    }
    (h, s, l)
}

fn hue_channel(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

/// HSL → RGB with `Math.round(x * 255)` per channel.
pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [f64; 3] {
    let (r, g, b) = if s == 0.0 {
        (l, l, l)
    } else {
        let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
        let p = 2.0 * l - q;
        (hue_channel(p, q, h + 1.0 / 3.0), hue_channel(p, q, h), hue_channel(p, q, h - 1.0 / 3.0))
    };
    [js_round(r * 255.0), js_round(g * 255.0), js_round(b * 255.0)]
}

/// Hue rotation used by Adjustments and Post Processing (`deg == 0` is a no-op).
pub fn hue_rotate(r: f64, g: f64, b: f64, deg: f64) -> [f64; 3] {
    if deg == 0.0 {
        return [r, g, b];
    }
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let mut h = js_rem(h + deg / 360.0, 1.0);
    if h < 0.0 {
        h += 1.0;
    }
    hsl_to_rgb(h, s, l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamped_store_rounds_half_to_even() {
        assert_eq!(clamped_u8(2.5), 2);
        assert_eq!(clamped_u8(3.5), 4);
        assert_eq!(clamped_u8(-4.0), 0);
        assert_eq!(clamped_u8(300.0), 255);
        assert_eq!(clamped_u8(f64::NAN), 0);
    }

    #[test]
    fn js_round_matches_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-2.6), -3.0);
    }

    #[test]
    fn sin_rng_matches_worker_sequence() {
        // Math.sin(42) * 1e4 = -9165.215479156338 → fraction 0.7845208438...
        let mut r = SinRng::new(42.0);
        let v = r.random();
        assert!((v - 0.784_520_843_8).abs() < 1e-6, "{v}");
    }
}
