//! Animation layers: a setting moves from one value to another over a frame
//! range, with linear / ease-in / ease-out timing.

use crate::pipeline::{EffectSettings, Project};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Timeline {
    pub layers: Vec<AnimLayer>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AnimLayer {
    pub property: String,
    pub start: usize,
    pub end: usize,
    pub from: f32,
    pub to: f32,
    pub easing: String,
}

pub struct AnimProp {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
}

pub const PROPS: &[AnimProp] = &[
    AnimProp { key: "dither.scale", label: "Dither · Scale (DPI)", min: 1.0, max: 50.0 },
    AnimProp { key: "dither.luminanceThreshold", label: "Dither · Luminance Threshold", min: 0.0, max: 100.0 },
    AnimProp { key: "halftone.cellSize", label: "Halftone · Cell Size", min: 4.0, max: 50.0 },
    AnimProp { key: "halftone.angle", label: "Halftone · Screen Angle", min: 0.0, max: 360.0 },
    AnimProp { key: "adjustments.brightness", label: "Adjustments · Brightness", min: 0.0, max: 200.0 },
    AnimProp { key: "adjustments.contrast", label: "Adjustments · Contrast", min: 0.0, max: 200.0 },
    AnimProp { key: "adjustments.saturation", label: "Adjustments · Saturation", min: 0.0, max: 200.0 },
    AnimProp { key: "adjustments.midtones", label: "Adjustments · Midtones", min: 0.0, max: 100.0 },
    AnimProp { key: "adjustments.highlights", label: "Adjustments · Highlights", min: 0.0, max: 100.0 },
    AnimProp { key: "adjustments.hue", label: "Adjustments · Hue", min: 0.0, max: 360.0 },
    AnimProp { key: "adjustments.blur", label: "Adjustments · Blur", min: 0.0, max: 200.0 },
    AnimProp { key: "postProcessing.hue", label: "Post Processing · Hue", min: 0.0, max: 360.0 },
    AnimProp { key: "tint.opacity", label: "Tint · Opacity", min: 0.0, max: 100.0 },
    AnimProp { key: "epsilonGlow.intensity", label: "Epsilon Glow · Intensity", min: 0.0, max: 1000.0 },
    AnimProp { key: "epsilonGlow.radius", label: "Epsilon Glow · Radius", min: 1.0, max: 200.0 },
    AnimProp { key: "epsilonGlow.threshold", label: "Epsilon Glow · Threshold", min: 0.0, max: 100.0 },
    AnimProp { key: "chromaticEffects.maxDisplace", label: "Chromatic · Max Displace", min: 0.0, max: 20.0 },
    AnimProp { key: "temporalVariation.intensity", label: "Temporal · Intensity", min: 0.0, max: 10.0 },
    AnimProp { key: "temporalVariation.speed", label: "Temporal · Speed", min: 0.0, max: 10.0 },
];

pub fn prop(key: &str) -> Option<&'static AnimProp> {
    PROPS.iter().find(|p| p.key == key)
}

pub fn ease(t: f32, easing: &str) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        "ease-in" => t * t,
        "ease-out" => 1.0 - (1.0 - t) * (1.0 - t),
        _ => t,
    }
}

pub fn get_prop(p: &Project, key: &str) -> Option<f32> {
    let mut tmp = p.clone();
    let mut out = None;
    with_prop(&mut tmp, key, |v| out = Some(*v));
    out
}

pub fn set_prop(p: &mut Project, key: &str, value: f32) {
    with_prop(p, key, |v| *v = value);
}

fn with_prop(p: &mut Project, key: &str, mut f: impl FnMut(&mut f32)) {
    for e in p.pipeline.iter_mut() {
        let hit = match (&mut e.settings, key) {
            (EffectSettings::Dither(d), "dither.scale") => Some(&mut d.scale),
            (EffectSettings::Dither(d), "dither.luminanceThreshold") => Some(&mut d.luminance_threshold),
            (EffectSettings::Dither(d), "halftone.cellSize") => Some(&mut d.halftone.cell_size),
            (EffectSettings::Dither(d), "halftone.angle") => Some(&mut d.halftone.gray_angle),
            (EffectSettings::Adjustments(a), "adjustments.brightness") => Some(&mut a.brightness),
            (EffectSettings::Adjustments(a), "adjustments.contrast") => Some(&mut a.contrast),
            (EffectSettings::Adjustments(a), "adjustments.saturation") => Some(&mut a.saturation),
            (EffectSettings::Adjustments(a), "adjustments.midtones") => Some(&mut a.midtones),
            (EffectSettings::Adjustments(a), "adjustments.highlights") => Some(&mut a.highlights),
            (EffectSettings::Adjustments(a), "adjustments.hue") => Some(&mut a.hue),
            (EffectSettings::Adjustments(a), "adjustments.blur") => Some(&mut a.blur),
            (EffectSettings::PostProcessing(x), "postProcessing.hue") => Some(&mut x.hue),
            (EffectSettings::Tint(t), "tint.opacity") => Some(&mut t.opacity),
            (EffectSettings::EpsilonGlow(g), "epsilonGlow.intensity") => Some(&mut g.intensity),
            (EffectSettings::EpsilonGlow(g), "epsilonGlow.radius") => Some(&mut g.radius),
            (EffectSettings::EpsilonGlow(g), "epsilonGlow.threshold") => Some(&mut g.threshold),
            (EffectSettings::Chromatic(c), "chromaticEffects.maxDisplace") => Some(&mut c.max_displace),
            (EffectSettings::Temporal(t), "temporalVariation.intensity") => Some(&mut t.intensity),
            (EffectSettings::Temporal(t), "temporalVariation.speed") => Some(&mut t.speed),
            _ => None,
        };
        if let Some(v) = hit {
            f(v);
            return;
        }
    }
}

impl Timeline {
    /// The project as it looks on `frame` with every layer applied.
    pub fn project_at(&self, base: &Project, frame: usize) -> Project {
        if self.layers.is_empty() {
            return base.clone();
        }
        let mut p = base.clone();
        for l in &self.layers {
            if l.end <= l.start {
                continue;
            }
            let t = if frame <= l.start {
                0.0
            } else if frame >= l.end {
                1.0
            } else {
                (frame - l.start) as f32 / (l.end - l.start) as f32
            };
            let v = l.from + (l.to - l.from) * ease(t, &l.easing);
            set_prop(&mut p, &l.property, v);
        }
        p
    }
    pub fn animated_keys(&self) -> Vec<String> {
        self.layers.iter().map(|l| l.property.clone()).collect()
    }
}
