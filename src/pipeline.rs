//! The editable project: an ordered pipeline of effect instances plus the
//! image transform. Everything here is serialisable so it can be saved as a
//! preset, a session, or kept in the undo history.

use crate::algorithms;
use crate::dither::{self, Controls, DitherParams};
use crate::effects::*;
use image::RgbaImage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DitherSettings {
    pub enabled: bool,
    pub category: String,
    pub style: String,
    pub scale: f32,
    pub luminance_threshold: f32,
    pub controls: Controls,
    pub palette_category: String,
    pub palette_id: String,
    pub colors: Vec<[u8; 3]>,
    pub color_depth: usize,
    pub ordered_cycling: bool,
    pub halftone: Halftone,
}

impl Default for DitherSettings {
    fn default() -> Self {
        DitherSettings {
            enabled: true,
            category: "all".into(),
            style: "none".into(),
            scale: 45.0,
            luminance_threshold: 50.0,
            controls: Controls::new(),
            palette_category: "Monochrome".into(),
            palette_id: "monochrome-grayscale".into(),
            colors: vec![[0, 0, 0], [255, 255, 255]],
            color_depth: 8,
            ordered_cycling: false,
            halftone: Halftone::default(),
        }
    }
}

impl DitherSettings {
    pub fn is_halftone(&self) -> bool {
        self.category == "halftone"
    }
    /// Palette after the colour-depth limit.
    pub fn active_palette(&self) -> Vec<[u8; 3]> {
        let n = self.color_depth.clamp(1, self.colors.len().max(1));
        self.colors.iter().take(n).cloned().collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "settings")]
pub enum EffectSettings {
    Adjustments(Adjustments),
    Dither(DitherSettings),
    PostProcessing(PostProcessing),
    Tint(Tint),
    EpsilonGlow(EpsilonGlow),
    JpegGlitch(JpegGlitch),
    Chromatic(Chromatic),
    Temporal(Temporal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Adjustments,
    Dither,
    PostProcessing,
    Tint,
    EpsilonGlow,
    JpegGlitch,
    Chromatic,
    Temporal,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Adjustments => "Adjustments",
            Kind::Dither => "Dither Style",
            Kind::PostProcessing => "Post Processing",
            Kind::Tint => "Tint",
            Kind::EpsilonGlow => "Epsilon Glow",
            Kind::JpegGlitch => "JPEG Glitch",
            Kind::Chromatic => "Chromatic",
            Kind::Temporal => "Temporal Variation",
        }
    }
    pub fn id_prefix(self) -> &'static str {
        match self {
            Kind::Adjustments => "adjustments",
            Kind::Dither => "dither",
            Kind::PostProcessing => "post-processing",
            Kind::Tint => "tint",
            Kind::EpsilonGlow => "epsilon-glow",
            Kind::JpegGlitch => "jpeg-glitch",
            Kind::Chromatic => "chromatic-effects",
            Kind::Temporal => "temporal-variation",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Kind::Adjustments => "Brightness, contrast, colour and softening before dithering",
            Kind::Dither => "Dither style, palette and halftone",
            Kind::PostProcessing => "Sharpen, blur, invert and hue after dithering",
            Kind::Tint => "Colour tinting with blend modes",
            Kind::EpsilonGlow => "Luminance-based glow with distance falloff and directional blur",
            Kind::JpegGlitch => "Digital block, channel and scanline corruption",
            Kind::Chromatic => "RGB channel displacement for chromatic aberration",
            Kind::Temporal => "Animated noise and wave patterns for video and animations",
        }
    }
    /// Effects the "Add Effect" picker offers.
    pub const ADDABLE: [Kind; 6] =
        [Kind::PostProcessing, Kind::Tint, Kind::EpsilonGlow, Kind::JpegGlitch, Kind::Chromatic, Kind::Temporal];
    pub fn default_settings(self) -> EffectSettings {
        match self {
            Kind::Adjustments => EffectSettings::Adjustments(Adjustments::default()),
            Kind::Dither => EffectSettings::Dither(DitherSettings::default()),
            Kind::PostProcessing => EffectSettings::PostProcessing(PostProcessing::default()),
            Kind::Tint => EffectSettings::Tint(Tint::default()),
            Kind::EpsilonGlow => EffectSettings::EpsilonGlow(EpsilonGlow::default()),
            Kind::JpegGlitch => EffectSettings::JpegGlitch(JpegGlitch { enabled: true, ..Default::default() }),
            Kind::Chromatic => EffectSettings::Chromatic(Chromatic::default()),
            Kind::Temporal => EffectSettings::Temporal(Temporal::default()),
        }
    }
}

impl EffectSettings {
    pub fn kind(&self) -> Kind {
        match self {
            EffectSettings::Adjustments(_) => Kind::Adjustments,
            EffectSettings::Dither(_) => Kind::Dither,
            EffectSettings::PostProcessing(_) => Kind::PostProcessing,
            EffectSettings::Tint(_) => Kind::Tint,
            EffectSettings::EpsilonGlow(_) => Kind::EpsilonGlow,
            EffectSettings::JpegGlitch(_) => Kind::JpegGlitch,
            EffectSettings::Chromatic(_) => Kind::Chromatic,
            EffectSettings::Temporal(_) => Kind::Temporal,
        }
    }
    pub fn enabled(&self) -> bool {
        match self {
            EffectSettings::Adjustments(s) => s.enabled,
            EffectSettings::Dither(s) => s.enabled,
            EffectSettings::PostProcessing(s) => s.enabled,
            EffectSettings::Tint(s) => s.enabled,
            EffectSettings::EpsilonGlow(s) => s.enabled,
            EffectSettings::JpegGlitch(s) => s.enabled,
            EffectSettings::Chromatic(s) => s.enabled,
            EffectSettings::Temporal(s) => s.enabled,
        }
    }
    pub fn enabled_mut(&mut self) -> &mut bool {
        match self {
            EffectSettings::Adjustments(s) => &mut s.enabled,
            EffectSettings::Dither(s) => &mut s.enabled,
            EffectSettings::PostProcessing(s) => &mut s.enabled,
            EffectSettings::Tint(s) => &mut s.enabled,
            EffectSettings::EpsilonGlow(s) => &mut s.enabled,
            EffectSettings::JpegGlitch(s) => &mut s.enabled,
            EffectSettings::Chromatic(s) => &mut s.enabled,
            EffectSettings::Temporal(s) => &mut s.enabled,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EffectInstance {
    pub id: String,
    pub label: String,
    pub settings: EffectSettings,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Transform {
    /// Quarter turns clockwise (0-3).
    pub rotation: u8,
    pub flip_h: bool,
    pub flip_v: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Project {
    pub pipeline: Vec<EffectInstance>,
    pub transform: Transform,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            pipeline: vec![
                EffectInstance {
                    id: "adjustments-1".into(),
                    label: "Adjustments".into(),
                    settings: EffectSettings::Adjustments(Adjustments::default()),
                },
                EffectInstance {
                    id: "dither-1".into(),
                    label: "Dither Style".into(),
                    settings: EffectSettings::Dither(DitherSettings::default()),
                },
            ],
            transform: Transform::default(),
        }
    }
}

impl Project {
    pub fn dither(&self) -> &DitherSettings {
        for e in &self.pipeline {
            if let EffectSettings::Dither(d) = &e.settings {
                return d;
            }
        }
        unreachable_dither()
    }
    pub fn dither_mut(&mut self) -> &mut DitherSettings {
        if !self.pipeline.iter().any(|e| matches!(e.settings, EffectSettings::Dither(_))) {
            self.pipeline.push(EffectInstance {
                id: "dither-1".into(),
                label: "Dither Style".into(),
                settings: EffectSettings::Dither(DitherSettings::default()),
            });
        }
        for e in self.pipeline.iter_mut() {
            if let EffectSettings::Dither(d) = &mut e.settings {
                return d;
            }
        }
        unreachable!()
    }
    pub fn adjustments_mut(&mut self) -> &mut Adjustments {
        if !self.pipeline.iter().any(|e| matches!(e.settings, EffectSettings::Adjustments(_))) {
            self.pipeline.insert(
                0,
                EffectInstance {
                    id: "adjustments-1".into(),
                    label: "Adjustments".into(),
                    settings: EffectSettings::Adjustments(Adjustments::default()),
                },
            );
        }
        for e in self.pipeline.iter_mut() {
            if let EffectSettings::Adjustments(a) = &mut e.settings {
                return a;
            }
        }
        unreachable!()
    }
    /// Add a new effect at the end of the pipeline; returns its id.
    /// Temporal Variation is a single effect pinned to the front, as in the original.
    pub fn add_effect(&mut self, kind: Kind) -> String {
        if kind == Kind::Temporal {
            if let Some(e) = self.pipeline.iter_mut().find(|e| e.settings.kind() == Kind::Temporal) {
                *e.settings.enabled_mut() = true;
                return e.id.clone();
            }
            let id = "temporal-variation-1".to_string();
            self.pipeline.insert(
                0,
                EffectInstance { id: id.clone(), label: kind.label().into(), settings: kind.default_settings() },
            );
            return id;
        }
        let n = self.pipeline.iter().filter(|e| e.settings.kind() == kind).count() + 1;
        let mut num = n;
        while self.pipeline.iter().any(|e| e.id == format!("{}-{}", kind.id_prefix(), num)) {
            num += 1;
        }
        let id = format!("{}-{}", kind.id_prefix(), num);
        let label = if num == 1 { kind.label().to_string() } else { format!("{} #{}", kind.label(), num) };
        self.pipeline.push(EffectInstance { id: id.clone(), label, settings: kind.default_settings() });
        id
    }
    pub fn duplicate(&mut self, id: &str) -> Option<String> {
        let pos = self.pipeline.iter().position(|e| e.id == id)?;
        let kind = self.pipeline[pos].settings.kind();
        if matches!(kind, Kind::Adjustments | Kind::Dither | Kind::Temporal) {
            return None;
        }
        let new_id = self.add_effect(kind);
        let settings = self.pipeline[pos].settings.clone();
        if let Some(e) = self.pipeline.iter_mut().find(|e| e.id == new_id) {
            e.settings = settings;
        }
        Some(new_id)
    }
    /// Move an effect one step; Temporal Variation stays first and nothing passes it.
    pub fn move_effect(&mut self, id: &str, up: bool) {
        let Some(i) = self.pipeline.iter().position(|e| e.id == id) else { return };
        let pinned = |e: &EffectInstance| e.settings.kind() == Kind::Temporal;
        if pinned(&self.pipeline[i]) {
            return;
        }
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|&j| j < self.pipeline.len()) };
        if let Some(j) = j {
            if !pinned(&self.pipeline[j]) {
                self.pipeline.swap(i, j);
            }
        }
    }

    pub fn has_temporal(&self) -> bool {
        self.pipeline.iter().any(|e| matches!(&e.settings, EffectSettings::Temporal(t) if t.enabled))
    }
}

fn unreachable_dither() -> &'static DitherSettings {
    static D: std::sync::OnceLock<DitherSettings> = std::sync::OnceLock::new();
    D.get_or_init(|| DitherSettings { enabled: false, ..Default::default() })
}

pub fn apply_transform(img: &RgbaImage, t: &Transform) -> RgbaImage {
    let mut out = match t.rotation % 4 {
        1 => image::imageops::rotate90(img),
        2 => image::imageops::rotate180(img),
        3 => image::imageops::rotate270(img),
        _ => img.clone(),
    };
    if t.flip_h {
        out = image::imageops::flip_horizontal(&out);
    }
    if t.flip_v {
        out = image::imageops::flip_vertical(&out);
    }
    out
}

/// Run one effect instance on an image. `reduction` is the image size relative to the full-size source.
fn apply_effect(img: &mut RgbaImage, e: &EffectSettings, time: f32, reduction: f32) {
    match e {
        EffectSettings::Adjustments(a) if a.enabled => apply_adjustments(img, a),
        EffectSettings::Dither(d) if d.enabled => {
            if d.is_halftone() {
                apply_halftone(img, &d.halftone);
            } else if algorithms::find(&d.style).is_some() && d.style != "none" {
                let pal = d.active_palette();
                let params = DitherParams {
                    style: &d.style,
                    palette: &pal,
                    ordered_cycling: d.ordered_cycling,
                    scale: d.scale,
                    luminance_threshold: d.luminance_threshold,
                    controls: &d.controls,
                    reduction,
                };
                *img = dither::process(img, &params);
            }
        }
        EffectSettings::PostProcessing(p) if p.enabled => apply_post(img, p),
        EffectSettings::Tint(t) if t.enabled => apply_tint(img, t),
        EffectSettings::EpsilonGlow(g) if g.enabled => apply_glow(img, g),
        EffectSettings::JpegGlitch(g) if g.enabled => apply_jpeg_glitch(img, g),
        EffectSettings::Chromatic(c) if c.enabled => apply_chromatic(img, c),
        EffectSettings::Temporal(t) if t.enabled => apply_temporal(img, t, time),
        _ => {}
    }
}

/// Render the whole pipeline on a full-size image.
pub fn render(src: &RgbaImage, proj: &Project, time: f32) -> RgbaImage {
    render_preview(src, proj, time, 1.0, 1.0)
}

/// Render for the screen. `quality` < 1 renders smaller and scales back up;
/// `reduction` tells how much smaller than the original `src` already is.
pub fn render_preview(src: &RgbaImage, proj: &Project, time: f32, quality: f32, reduction: f32) -> RgbaImage {
    let base = apply_transform(src, &proj.transform);
    let (w, h) = base.dimensions();
    let mut reduction = reduction;
    let mut img = if quality < 0.999 && w > 8 && h > 8 {
        reduction *= quality;
        let nw = ((w as f32 * quality) as u32).max(1);
        let nh = ((h as f32 * quality) as u32).max(1);
        image::imageops::resize(&base, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        base
    };
    // Temporal Variation always runs first, then the rest in pipeline order.
    let temporal_first = proj
        .pipeline
        .iter()
        .filter(|e| e.settings.kind() == Kind::Temporal)
        .chain(proj.pipeline.iter().filter(|e| e.settings.kind() != Kind::Temporal));
    for e in temporal_first {
        apply_effect(&mut img, &e.settings, time, reduction);
    }
    if img.dimensions() != (w, h) {
        // the original scales reduced previews back up with smoothing
        img = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
    }
    img
}
