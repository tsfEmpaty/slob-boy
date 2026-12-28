//! Fills polygons with exact pixel coverage, for the mascot and the app icon.

pub type P = [f32; 2];

/// One layer of coverage. Polygons in a layer must share one winding: then
/// neighbours that touch add up to full coverage and leave no seam.
pub struct Layer {
    w: usize,
    h: usize,
    /// Coverage change per pixel, with two spare columns at the end of a row.
    delta: Vec<f32>,
    /// Coverage 0..1 of every pixel, row by row, once finished.
    pub cover: Vec<f32>,
    /// Touched rows and columns.
    rows: std::ops::Range<usize>,
    cols: std::ops::Range<usize>,
}

impl Layer {
    pub fn new(w: usize, h: usize) -> Self {
        Layer { w, h, delta: vec![0.0; (w + 2) * h], cover: vec![0.0; w * h], rows: h..0, cols: w..0 }
    }

    pub fn fill(&mut self, points: &[P]) {
        for (i, a) in points.iter().enumerate() {
            self.edge(*a, points[(i + 1) % points.len()]);
        }
    }

    fn edge(&mut self, a: P, b: P) {
        if a[1] == b[1] {
            return;
        }
        let (dir, a, b) = if a[1] < b[1] { (1.0, a, b) } else { (-1.0, b, a) };
        let slope = (b[0] - a[0]) / (b[1] - a[1]);
        let right = self.w as f32;
        let rows = a[1].max(0.0) as usize..(b[1].ceil().max(0.0) as usize).min(self.h);
        if rows.is_empty() {
            return;
        }
        self.rows = self.rows.start.min(rows.start)..self.rows.end.max(rows.end);
        let (from, to) = (a[0].min(b[0]).clamp(0.0, right) as usize, a[0].max(b[0]).clamp(0.0, right) as usize + 2);
        self.cols = self.cols.start.min(from)..self.cols.end.max(to.min(self.w));
        for y in rows {
            let top = a[1].max(y as f32);
            let bottom = b[1].min(y as f32 + 1.0);
            let d = (bottom - top) * dir;
            let at = |y: f32| (a[0] + (y - a[1]) * slope).clamp(0.0, right);
            let (p, q) = (at(top), at(bottom));
            let (x0, x1) = (p.min(q), p.max(q));
            let row = &mut self.delta[y * (self.w + 2)..][..self.w + 2];
            let first = x0 as usize;
            if x1 <= first as f32 + 1.0 {
                let rest = (x0 + x1) / 2.0 - first as f32;
                row[first] += d * (1.0 - rest);
                row[first + 1] += d * rest;
                continue;
            }
            // the area right of the edge grows quadratically inside each pixel
            let area = |x: f32| {
                let t = (x - x0).clamp(0.0, x1 - x0);
                t * t / (2.0 * (x1 - x0)) + (x - x1).max(0.0)
            };
            let (mut before, mut cover) = (0.0, 0.0);
            for (i, cell) in row.iter_mut().enumerate().skip(first) {
                let upto = area(i as f32 + 1.0);
                *cell += d * (upto - before - cover);
                cover = upto - before;
                before = upto;
                if i as f32 >= x1 {
                    break;
                }
            }
        }
    }

    /// Turns what was filled into coverage.
    pub fn finish(&mut self) {
        for y in self.rows.clone() {
            let mut sum = 0.0;
            let delta = &self.delta[y * (self.w + 2)..][self.cols.clone()];
            for (o, d) in self.cover[y * self.w..][self.cols.clone()].iter_mut().zip(delta) {
                sum += d;
                *o = sum.abs().min(1.0);
            }
        }
    }

    /// Makes everything finished about one pixel thicker on every side.
    pub fn thicken(&mut self) {
        if self.rows.is_empty() {
            return;
        }
        let (w, thin) = (self.w, self.cover.clone());
        // the new rows have to be known, or they would never be cleared
        self.rows = self.rows.start.saturating_sub(1)..(self.rows.end + 1).min(self.h);
        for y in self.rows.clone() {
            for x in 0..w {
                let at = |x: usize, y: usize| if x < w && y < self.h { thin[y * w + x] } else { 0.0 };
                let near = at(x.wrapping_sub(1), y).max(at(x + 1, y)).max(at(x, y.wrapping_sub(1))).max(at(x, y + 1));
                self.cover[y * w + x] = at(x, y).max(near * 0.85);
            }
        }
    }

    /// Empties the layer for the next picture; reusing it is much faster than a new one.
    pub fn clear(&mut self) {
        for y in std::mem::replace(&mut self.rows, self.h..0) {
            self.delta[y * (self.w + 2)..][..self.w + 2].fill(0.0);
            self.cover[y * self.w..][..self.w].fill(0.0);
        }
        self.cols = self.w..0;
    }
}

/// A square around `c`, turned by `angle` radians.
pub fn square(c: P, side: f32, angle: f32) -> [P; 4] {
    let (s, k) = (angle.sin() * side / 2.0, angle.cos() * side / 2.0);
    [[-k + s, -s - k], [k + s, s - k], [k - s, s + k], [-k - s, -s + k]].map(|v| [c[0] + v[0], c[1] + v[1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_is_exact() {
        // a turned square that also leaves the canvas on two sides
        for (c, side, angle) in [([10.3, 9.7], 9.0, 0.4), ([10.0, 10.0], 1.5, 0.0), ([8.0, 8.0], 0.3, 1.0)] {
            let mut l = Layer::new(20, 20);
            l.fill(&square(c, side, angle));
            l.finish();
            let sum: f32 = l.cover.iter().sum();
            assert!((sum - side * side).abs() < 1e-2, "{sum} for side {side}");
        }
        let mut l = Layer::new(4, 4);
        l.fill(&square([2.0, 2.0], 40.0, 0.7));
        l.finish();
        assert!(l.cover.iter().all(|v| (v - 1.0).abs() < 1e-4));
    }

    #[test]
    fn cleared_layers_start_empty() {
        let mut l = Layer::new(20, 20);
        l.fill(&square([15.0, 9.0], 16.0, 0.5));
        l.finish();
        l.thicken();
        l.clear();
        assert!(l.cover.iter().all(|v| *v == 0.0));
        l.fill(&square([5.0, 5.0], 4.0, 0.0));
        l.finish();
        assert!((l.cover.iter().sum::<f32>() - 16.0).abs() < 1e-3);
    }

    #[test]
    fn neighbours_leave_no_seam() {
        let mut l = Layer::new(12, 12);
        let (a, b, c, d) = ([1.3, 1.1], [6.4, 0.7], [6.9, 10.2], [0.8, 9.9]);
        let (e, f) = ([11.7, 1.5], [11.2, 10.8]);
        l.fill(&[a, b, c, d]);
        l.fill(&[b, e, f, c]);
        l.finish();
        let v = &l.cover;
        assert!((3..9).all(|y| (3..10).all(|x| (v[y * 12 + x] - 1.0).abs() < 1e-4)));
    }
}
