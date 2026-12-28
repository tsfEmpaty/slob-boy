//! Printable ASCII as pictures: an atlas to draw characters at any place and
//! bent any way, and the shape of each one, to find what fits an outline.

use eframe::egui::{self, pos2, Color32, ColorImage, FontId, Mesh, Pos2, Rect};

/// A character cell is compared in this many columns and rows.
pub const COLS: usize = 3;
pub const ROWS: usize = 4;
/// How much of each part of a cell is covered, 0..1, row by row.
pub type Shape = [f32; COLS * ROWS];

const CHARS: std::ops::RangeInclusive<u8> = b'!'..=b'~';
const PER_ROW: usize = 16;
/// The cell after the last character is solid.
const BLOCK: u8 = *CHARS.end() + 1;
/// Where letters stand in a cell, from its top.
const BASELINE: f32 = 0.77;
/// Height of a cell for its width; just enough for every letter.
pub const TALL: f32 = 1.75;
/// Coverage a solid cell is compared with: even `@` is mostly gaps.
const SOLID: f32 = 0.42;

pub struct Glyphs {
    uv: Vec<Rect>,
    shapes: Vec<Shape>,
}

impl Glyphs {
    /// Draws the characters into cells `width` points wide.
    pub fn bake(ctx: &egui::Context, width: f32) -> (ColorImage, Glyphs) {
        let ppp = ctx.pixels_per_point();
        let w = ((width * ppp).ceil() as usize).max(COLS);
        let h = (w as f32 * TALL).round() as usize;
        // the font has no bold, so strokes are drawn a little wider
        let bold = (w / 9).max(1);
        // a clear pixel on every side keeps neighbours apart when scaled
        let (pitch_x, pitch_y) = (w + 2, h + 2);
        let size = [PER_ROW * pitch_x, (CHARS.count() + 1).div_ceil(PER_ROW) * pitch_y];
        let mut pixels = vec![Color32::TRANSPARENT; size[0] * size[1]];
        let mut out = Glyphs { uv: Vec::new(), shapes: Vec::new() };
        ctx.fonts_mut(|fonts| {
            let advance = fonts.glyph_width(&FontId::monospace(100.0), 'M') / 100.0;
            let font = FontId::monospace(w as f32 / ppp / advance);
            let found: Vec<_> = CHARS
                .map(|c| {
                    let row = fonts.layout_no_wrap((c as char).to_string(), font.clone(), Color32::WHITE);
                    row.rows[0].glyphs[0].uv_rect
                })
                .collect();
            let (atlas, [atlas_w, _]) = (fonts.image(), fonts.font_image_resolution());
            for (i, glyph) in found.iter().enumerate() {
                let corner = [i % PER_ROW * pitch_x + 1, i / PER_ROW * pitch_y + 1];
                let left = (glyph.offset.x * ppp - bold as f32 / 2.0).round() as i32;
                let top = (glyph.offset.y * ppp + BASELINE * h as f32).round() as i32;
                let mut shape = [0.0; COLS * ROWS];
                for v in glyph.min[1]..glyph.max[1] {
                    for u in glyph.min[0]..glyph.max[0] {
                        let (x, y) = (left + (u - glyph.min[0]) as i32, top + (v - glyph.min[1]) as i32);
                        let c = atlas.pixels()[v as usize * atlas_w + u as usize];
                        for x in
                            (x..=x + bold as i32).filter(|x| (0..w as i32).contains(x) && (0..h as i32).contains(&y))
                        {
                            let (x, y) = (x as usize, y as usize);
                            let to = &mut pixels[(corner[1] + y) * size[0] + corner[0] + x];
                            shape[y * ROWS / h * COLS + x * COLS / w] += c.a().saturating_sub(to.a()) as f32 / 255.0;
                            *to = if c.a() > to.a() { c } else { *to };
                        }
                    }
                }
                let part = (w * h) as f32 / shape.len() as f32;
                out.shapes.push(shape.map(|v| v / part));
                let at = |x: usize, y: usize| pos2(x as f32 / size[0] as f32, y as f32 / size[1] as f32);
                out.uv.push(Rect::from_min_max(at(corner[0], corner[1]), at(corner[0] + w, corner[1] + h)));
            }
            let i = found.len();
            let corner = [i % PER_ROW * pitch_x, i / PER_ROW * pitch_y];
            for y in corner[1]..corner[1] + pitch_y {
                pixels[y * size[0] + corner[0]..][..pitch_x].fill(Color32::WHITE);
            }
            let middle = [corner[0] + pitch_x / 2, corner[1] + pitch_y / 2];
            let middle = pos2(middle[0] as f32 / size[0] as f32, middle[1] as f32 / size[1] as f32);
            out.uv.push(Rect::from_min_max(middle, middle));
        });
        (ColorImage::new(size, pixels), out)
    }

    /// The character that looks most like `cover`.
    pub fn nearest(&self, cover: &Shape) -> u8 {
        let off = |s: &Shape| -> f32 { s.iter().zip(cover).map(|(a, b)| (a - b * SOLID).powi(2)).sum() };
        let best = self.shapes.iter().map(off).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        CHARS.start() + best.map_or(0, |(i, _)| i as u8)
    }

    /// Adds a character; `corners` go clockwise from the top left.
    pub fn put(&self, mesh: &mut Mesh, c: u8, corners: [Pos2; 4], color: Color32) {
        self.quad(mesh, c, corners, [color; 4]);
    }

    /// Adds a plain area with a colour for every corner.
    pub fn glow(&self, mesh: &mut Mesh, corners: [Pos2; 4], colors: [Color32; 4]) {
        self.quad(mesh, BLOCK, corners, colors);
    }

    fn quad(&self, mesh: &mut Mesh, c: u8, corners: [Pos2; 4], colors: [Color32; 4]) {
        let uv = self.uv[(c - CHARS.start()) as usize];
        let first = mesh.vertices.len() as u32;
        let uvs = [uv.left_top(), uv.right_top(), uv.right_bottom(), uv.left_bottom()];
        for ((pos, uv), color) in corners.into_iter().zip(uvs).zip(colors) {
            mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_follow_shapes() {
        let ctx = egui::Context::default();
        let mut glyphs = None;
        ctx.run_ui(Default::default(), |ui| glyphs = Some(Glyphs::bake(ui.ctx(), 12.0).1)).textures_delta.clear();
        let glyphs = glyphs.unwrap();
        let rows = |v: [f32; ROWS]| -> Shape { std::array::from_fn(|i| v[i / COLS]) };
        assert!(b"_".contains(&glyphs.nearest(&rows([0.0, 0.0, 0.0, 0.6]))));
        assert!(b"\"^'`".contains(&glyphs.nearest(&rows([0.7, 0.0, 0.0, 0.0]))));
        assert!(b"@#MWNB08QRD&%g".contains(&glyphs.nearest(&rows([1.0; ROWS]))));
    }
}
