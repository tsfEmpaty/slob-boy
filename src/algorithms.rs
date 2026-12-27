//! Catalogue of dither styles: identity, category, feature flags and the
//! controls each style exposes (ranges and defaults match the original app).

#[derive(Clone, Copy, Debug)]
pub enum CtrlKind {
    Toggle,
    Slider,
    Dial,
    Dropdown(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug)]
pub enum CtrlDefault {
    Num(f64),
    Bool(bool),
    Text(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Ctrl {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: CtrlKind,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: CtrlDefault,
    /// Range used by the "randomize" button.
    pub shuffle: Option<(f64, f64)>,
    pub tip: &'static str,
}

/// One argument per catalogue column.
#[allow(clippy::too_many_arguments)]
const fn slider(
    id: &'static str,
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    def: f64,
    sh: (f64, f64),
    tip: &'static str,
) -> Ctrl {
    Ctrl { id, label, kind: CtrlKind::Slider, min, max, step, default: CtrlDefault::Num(def), shuffle: Some(sh), tip }
}
const fn dial(id: &'static str, label: &'static str, def: f64, tip: &'static str) -> Ctrl {
    Ctrl {
        id,
        label,
        kind: CtrlKind::Dial,
        min: 0.0,
        max: 360.0,
        step: 1.0,
        default: CtrlDefault::Num(def),
        shuffle: None,
        tip,
    }
}
const fn toggle(id: &'static str, label: &'static str, def: bool, tip: &'static str) -> Ctrl {
    Ctrl {
        id,
        label,
        kind: CtrlKind::Toggle,
        min: 0.0,
        max: 1.0,
        step: 1.0,
        default: CtrlDefault::Bool(def),
        shuffle: None,
        tip,
    }
}
const fn dropdown(
    id: &'static str,
    label: &'static str,
    opts: &'static [(&'static str, &'static str)],
    def: &'static str,
    tip: &'static str,
) -> Ctrl {
    Ctrl {
        id,
        label,
        kind: CtrlKind::Dropdown(opts),
        min: 0.0,
        max: 0.0,
        step: 1.0,
        default: CtrlDefault::Text(def),
        shuffle: None,
        tip,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Algo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub desc: &'static str,
    pub palettes: bool,
    pub depth: bool,
    pub dpi: bool,
    pub lum: bool,
    pub controls: &'static [Ctrl],
}

pub const CATEGORIES: &[(&str, &str)] = &[
    ("basic", "Basic"),
    ("error-diffusion", "Error Diffusion"),
    ("glitch-effects", "Glitch Effects"),
    ("ordered", "Ordered"),
    ("patterned", "Patterned"),
    ("polygon", "Polygon"),
    ("special-effects", "Special Effects"),
];

pub fn category_label(id: &str) -> String {
    if id == "all" {
        return "All".into();
    }
    if id == "halftone" {
        return "Halftone".into();
    }
    CATEGORIES.iter().find(|(c, _)| *c == id).map(|(_, l)| l.to_string()).unwrap_or_else(|| id.to_string())
}

const SERP_T: Ctrl = toggle(
    "serpentine",
    "Serpentine Scan",
    true,
    "Alternate scan direction on every row to reduce directional artifacts",
);
const SERP_F: Ctrl = toggle(
    "serpentine",
    "Serpentine Scan",
    false,
    "Alternate scan direction on every row to reduce directional artifacts",
);
const STRENGTH: Ctrl = slider(
    "errorStrength",
    "Error Strength",
    0.0,
    200.0,
    5.0,
    100.0,
    (50.0, 150.0),
    "Lower = more contrast, higher = more diffusion",
);
const LINE_SCALE_1_20: Ctrl =
    slider("lineScale", "Line Scale", 1.0, 20.0, 1.0, 1.0, (3.0, 12.0), "Contrast and line intensity");
const MATRIX: &[(&str, &str)] =
    &[("2x2", "2x2 (Coarse)"), ("4x4", "4x4 (Standard)"), ("8x8", "8x8 (Fine)"), ("16x16", "16x16 (Very Fine)")];
const ORB_COUNT: Ctrl = slider("orbCount", "Orb Count", 1.0, 50.0, 1.0, 8.0, (3.0, 20.0), "Number of soft white orbs");
const ORB_SIZE: Ctrl =
    slider("orbSize", "Orb Size", 10.0, 400.0, 10.0, 80.0, (30.0, 200.0), "Base radius of orbs in pixels");
const ORB_INT: Ctrl = slider(
    "orbIntensity",
    "Orb Intensity",
    0.0,
    100.0,
    5.0,
    60.0,
    (20.0, 80.0),
    "How strongly the orbs brighten toward white",
);
const ORB_RAND: Ctrl =
    slider("orbRandom", "Orb Random", 0.0, 100.0, 1.0, 0.0, (0.0, 100.0), "Randomizes orb placement");
const ORB_OFF: Ctrl =
    slider("orbOffset", "Orb Offset", -100.0, 100.0, 1.0, 0.0, (-50.0, 50.0), "Slides all orbs along the chosen axis");
const ORB_VERT: Ctrl =
    toggle("orbVertical", "Orb Direction", false, "Off = offset moves orbs left/right, on = up/down");

macro_rules! algo {
    ($id:expr, $name:expr, $cat:expr, $desc:expr, $pal:expr, $depth:expr, $dpi:expr, $lum:expr, [$($c:expr),* $(,)?]) => {
        Algo { id: $id, name: $name, category: $cat, desc: $desc, palettes: $pal, depth: $depth, dpi: $dpi, lum: $lum, controls: &[$($c),*] }
    };
}

pub static ALGOS: &[Algo] = &[
    // ---------------- basic
    algo!(
        "color-separation",
        "Color Separation",
        "basic",
        "Maps every pixel to the nearest palette colour, no dithering",
        true,
        true,
        false,
        false,
        []
    ),
    algo!(
        "none",
        "Original",
        "basic",
        "No dithering — the image passes through unchanged",
        false,
        false,
        true,
        false,
        []
    ),
    // ---------------- error diffusion
    algo!(
        "artifact-modulation",
        "Artifact Modulation",
        "error-diffusion",
        "Uniform-weight error diffusion with distinctive artifacts",
        true,
        true,
        true,
        true,
        [SERP_F, STRENGTH]
    ),
    algo!(
        "atkinson",
        "Atkinson",
        "error-diffusion",
        "High-contrast diffusion with classic Macintosh character",
        true,
        true,
        true,
        true,
        [
            SERP_F,
            slider(
                "errorReduction",
                "Error Reduction",
                0.5,
                2.0,
                0.1,
                1.0,
                (0.8, 1.5),
                "Higher values create more contrast; 1.0 keeps the classic 75% of the error"
            ),
        ]
    ),
    algo!(
        "burkes",
        "Burkes",
        "error-diffusion",
        "Wide horizontal error spread with balanced quality",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "cracked-diffuse",
        "Cracked Diffuse",
        "error-diffusion",
        "Directional diffusion forming horizontal and vertical crack lines",
        true,
        true,
        true,
        true,
        [slider(
            "cracked",
            "Cracked",
            0.0,
            100.0,
            1.0,
            100.0,
            (0.0, 75.0),
            "0 = non-crossing lines, 100 = full crack-like overlap"
        ),]
    ),
    algo!(
        "floyd-steinberg",
        "Floyd-Steinberg",
        "error-diffusion",
        "The classic error diffusion algorithm",
        true,
        true,
        true,
        true,
        [SERP_F]
    ),
    algo!(
        "fractal-diffuse",
        "Fractal Diffuse",
        "error-diffusion",
        "Error carried along a space-filling curve, free of directional banding",
        true,
        true,
        true,
        true,
        [slider(
            "strength",
            "Strength",
            0.0,
            100.0,
            1.0,
            75.0,
            (40.0, 90.0),
            "0 = no error propagation, 100 = full propagation"
        ),]
    ),
    algo!(
        "gaussian",
        "Gaussian",
        "error-diffusion",
        "Diffusion through a soft 5x5 kernel with a touch of noise",
        true,
        true,
        true,
        true,
        [
            slider(
                "distributionSpread",
                "Distribution Spread",
                1.0,
                20.0,
                1.0,
                1.0,
                (3.0, 12.0),
                "Higher values create more diffuse, organic patterns"
            ),
            STRENGTH,
        ]
    ),
    algo!(
        "jarvis-judice-ninke",
        "Jarvis-Judice-Ninke",
        "error-diffusion",
        "Smooth diffusion over a wide 12-neighbour kernel",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "ostromukhov",
        "Ostromukhov",
        "error-diffusion",
        "Variable-coefficient diffusion tuned per tone level",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "sierra-lite",
        "Sierra Lite",
        "error-diffusion",
        "Fast, compact three-neighbour diffusion",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "sierra",
        "Sierra",
        "error-diffusion",
        "Three-row diffusion with soft gradients",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "stevenson-arce",
        "Stevenson-Arce",
        "error-diffusion",
        "Hexagonal-grid diffusion with very even texture",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "stucki",
        "Stucki",
        "error-diffusion",
        "High-quality diffusion with low artifacts",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "two-row-sierra",
        "Two-Row Sierra",
        "error-diffusion",
        "Two-row Sierra kernel, a balance of speed and quality",
        true,
        true,
        true,
        true,
        [SERP_T, STRENGTH]
    ),
    algo!(
        "vortex-diffusion",
        "Vortex Diffusion",
        "error-diffusion",
        "Error flows along a spiral around the image centre",
        true,
        true,
        true,
        true,
        [
            slider(
                "twistStrength",
                "Twist Strength",
                -100.0,
                100.0,
                5.0,
                0.0,
                (-50.0, 50.0),
                "Controls the spiral tightness"
            ),
            slider("spiralFrequency", "Spiral Frequency", 1.0, 10.0, 1.0, 5.0, (3.0, 8.0), "Number of spiral arms"),
        ]
    ),
    // ---------------- glitch effects
    algo!(
        "artifact-modulation-glitch",
        "Artifact Modulation (Glitch)",
        "glitch-effects",
        "Line-reset uniform diffusion with scan artifacts",
        true,
        true,
        true,
        true,
        [slider("lineScale", "Line Scale", 1.0, 10.0, 1.0, 5.0, (3.0, 8.0), "Height of the glitch bands"),]
    ),
    algo!(
        "atkinson-line-modulation",
        "Atkinson Line Modulation",
        "glitch-effects",
        "Modulated Atkinson diffusion with scanning artifacts",
        true,
        true,
        true,
        false,
        [
            slider(
                "modulationStrength",
                "Modulation Strength",
                1.0,
                10.0,
                1.0,
                5.0,
                (3.0, 8.0),
                "Strength of the line modulation"
            ),
            slider(
                "horizontalBias",
                "Horizontal Bias",
                1.0,
                10.0,
                1.0,
                5.0,
                (3.0, 8.0),
                "Horizontal error diffusion emphasis"
            ),
        ]
    ),
    algo!(
        "atkinson-vhs",
        "Atkinson-VHS",
        "glitch-effects",
        "Atkinson with VHS-style tracking lines",
        true,
        true,
        true,
        true,
        [slider("lineCount", "Line Count", 1.0, 20.0, 1.0, 1.0, (3.0, 12.0), "Number of tracking bands"),]
    ),
    algo!(
        "contrast-aware-x",
        "Contrast Aware X",
        "glitch-effects",
        "Vertical 1D diffusion with local contrast adaptation",
        true,
        true,
        true,
        true,
        [LINE_SCALE_1_20]
    ),
    algo!(
        "contrast-aware-y",
        "Contrast Aware Y",
        "glitch-effects",
        "Horizontal 1D diffusion with local contrast adaptation",
        true,
        true,
        true,
        true,
        [LINE_SCALE_1_20]
    ),
    algo!(
        "glitch",
        "Glitch",
        "glitch-effects",
        "VHS / digital glitch with random corruption",
        true,
        true,
        true,
        true,
        [slider("glitchIntensity", "Glitch Intensity", 1.0, 20.0, 1.0, 1.0, (3.0, 12.0), "Amount of corruption"),]
    ),
    algo!(
        "modulated-diffuse-x",
        "Modulated Diffuse X",
        "glitch-effects",
        "Vertical 1D error diffusion with contrast",
        true,
        true,
        true,
        true,
        [LINE_SCALE_1_20]
    ),
    algo!(
        "modulated-diffuse-y",
        "Modulated Diffuse Y",
        "glitch-effects",
        "Horizontal 1D error diffusion with contrast",
        true,
        true,
        true,
        true,
        [LINE_SCALE_1_20]
    ),
    algo!(
        "ordered-modulation",
        "Ordered Modulation",
        "glitch-effects",
        "Ordered dithering modulated by scan lines",
        true,
        true,
        true,
        false,
        [slider("lineScale", "Line Scale", 1.0, 20.0, 1.0, 5.0, (3.0, 12.0), "Spacing of the modulation lines"),]
    ),
    algo!(
        "smooth-diffuse",
        "Smooth Diffuse",
        "glitch-effects",
        "Smoothed line diffusion",
        true,
        true,
        true,
        true,
        [
            slider("lineScale", "Line Scale", 1.0, 10.0, 1.0, 5.0, (3.0, 8.0), "Line spacing"),
            slider("smoothness", "Smoothness", 1.0, 10.0, 1.0, 5.0, (3.0, 8.0), "Error smoothing"),
        ]
    ),
    algo!(
        "stucki-diffusion-lines",
        "Stucki Diffusion Lines",
        "glitch-effects",
        "Stucki diffusion with horizontal line emphasis",
        true,
        true,
        true,
        true,
        [slider("lineEmphasis", "Line Emphasis", 1.0, 10.0, 1.0, 5.0, (3.0, 8.0), "Horizontal diffusion emphasis"),]
    ),
    algo!(
        "uniform-modulation-x",
        "Uniform Modulation X",
        "glitch-effects",
        "Vertical 1D diffusion with horizontal bleed and smoothing",
        true,
        true,
        true,
        true,
        [
            LINE_SCALE_1_20,
            toggle("smoothingFactor", "Smoothing Factor", false, "Enable bleed smoothing"),
            slider(
                "bleedFraction",
                "Bleed Fraction",
                0.0,
                100.0,
                1.0,
                0.0,
                (20.0, 80.0),
                "Horizontal bleed amount (0-100%)"
            ),
        ]
    ),
    algo!(
        "uniform-modulation-y",
        "Uniform Modulation Y",
        "glitch-effects",
        "Horizontal 1D diffusion with vertical bleed and smoothing",
        true,
        true,
        true,
        true,
        [
            LINE_SCALE_1_20,
            toggle("smoothingFactor", "Smoothing Factor", false, "Enable bleed smoothing"),
            slider(
                "bleedFraction",
                "Bleed Fraction",
                0.0,
                100.0,
                1.0,
                0.0,
                (20.0, 80.0),
                "Vertical bleed amount (0-100%)"
            ),
        ]
    ),
    algo!(
        "wave-modulation-x",
        "Wave Modulation X",
        "glitch-effects",
        "Sine-modulated vertical diffusion",
        true,
        true,
        true,
        true,
        [
            slider("frequency", "Frequency", 1.0, 30.0, 1.0, 5.0, (2.0, 15.0), "More cycles = tighter band spacing"),
            slider("amplitude", "Amplitude", 0.0, 100.0, 1.0, 50.0, (20.0, 80.0), "Wave strength"),
        ]
    ),
    algo!(
        "wave-modulation-y",
        "Wave Modulation Y",
        "glitch-effects",
        "Sine-modulated horizontal diffusion",
        true,
        true,
        true,
        true,
        [
            slider("frequency", "Frequency", 1.0, 30.0, 1.0, 5.0, (2.0, 15.0), "More cycles = tighter band spacing"),
            slider("amplitude", "Amplitude", 0.0, 100.0, 1.0, 50.0, (20.0, 80.0), "Wave strength"),
        ]
    ),
    algo!(
        "waveform-alt",
        "Waveform Alt",
        "glitch-effects",
        "Blended wave bands driven by brightness",
        true,
        true,
        true,
        true,
        [slider(
            "modulationBlend",
            "Modulation Blend",
            1.0,
            20.0,
            1.0,
            1.0,
            (3.0, 12.0),
            "Blend between waves and tone"
        ),]
    ),
    algo!(
        "waveform",
        "Waveform",
        "glitch-effects",
        "Content-aware frequency-modulated wave pattern",
        true,
        true,
        true,
        true,
        [slider("waveDensity", "Wave Density", 1.0, 20.0, 1.0, 1.0, (3.0, 12.0), "Base frequency of the waveform"),]
    ),
    // ---------------- ordered
    algo!(
        "bayer-matrix",
        "Bayer Matrix",
        "ordered",
        "Classic ordered dithering with selectable matrix size",
        true,
        true,
        true,
        true,
        [dropdown("matrixSize", "Matrix Size", MATRIX, "4x4", "Larger matrices produce finer, smoother patterns"),]
    ),
    algo!(
        "bayer-void",
        "Bayer-Void",
        "ordered",
        "Bayer pattern with a CRT-style horizontal warp",
        true,
        true,
        true,
        true,
        [slider(
            "warpIntensity",
            "Warp Intensity",
            1.0,
            200.0,
            1.0,
            10.0,
            (5.0, 100.0),
            "Intensity of the horizontal warp"
        ),]
    ),
    algo!(
        "bit-tone",
        "Bit Tone",
        "ordered",
        "Clustered ordered dots like early printers",
        true,
        true,
        true,
        true,
        [slider("dotSize", "Dot Size", 1.0, 20.0, 1.0, 1.0, (2.0, 8.0), "Larger values create coarser dot patterns"),]
    ),
    algo!(
        "mosaic",
        "Mosaic",
        "ordered",
        "Blocky mosaic with ordered shading",
        true,
        true,
        true,
        true,
        [slider("blockSize", "Block Size", 1.0, 50.0, 1.0, 10.0, (5.0, 25.0), "Size of each mosaic block"),]
    ),
    algo!(
        "random-ordered",
        "Random Ordered",
        "ordered",
        "Stochastic ordered dithering with random thresholds",
        true,
        true,
        true,
        true,
        []
    ),
    // ---------------- patterned
    algo!(
        "block-tone",
        "Block Tone",
        "patterned",
        "Classic halftone with circular dots",
        true,
        true,
        true,
        true,
        [slider(
            "dotSize",
            "Dot Size",
            4.0,
            30.0,
            1.0,
            4.0,
            (6.0, 15.0),
            "Larger values create bigger, more visible dots"
        ),]
    ),
    algo!(
        "camo",
        "Camo",
        "patterned",
        "Organic Voronoi cells like camouflage",
        true,
        true,
        true,
        true,
        [slider("density", "Density", 3.0, 100.0, 1.0, 30.0, (10.0, 60.0), "Cell density (more = smaller cells)"),]
    ),
    algo!(
        "checkers",
        "Checkers",
        "patterned",
        "Checkerboard blocks mixing neighbouring tones",
        true,
        true,
        true,
        true,
        [dropdown(
            "checkersSize",
            "Checkers Size",
            &[("small", "Small (2x2)"), ("medium", "Medium (6x6)"), ("large", "Large (10x10)")],
            "medium",
            "Larger blocks create more visible checkerboards"
        ),]
    ),
    algo!(
        "circle-grid",
        "Circle Grid",
        "patterned",
        "Flat solid-colour circles on a regular grid",
        true,
        true,
        true,
        false,
        []
    ),
    algo!(
        "crosshatch",
        "Crosshatch",
        "patterned",
        "Pen-style hatching that thickens in the shadows",
        true,
        true,
        true,
        true,
        [slider("lineSpacing", "Line Spacing", 1.0, 20.0, 1.0, 1.0, (2.0, 10.0), "Spacing between hatch lines"),]
    ),
    algo!(
        "diamond-grid",
        "Diamond Grid",
        "patterned",
        "Flat solid-colour diamonds on a regular grid",
        true,
        true,
        true,
        false,
        []
    ),
    algo!(
        "diamond",
        "Diamond",
        "patterned",
        "Manhattan-distance diamond pattern",
        true,
        true,
        true,
        true,
        [slider("period", "Period", 1.0, 20.0, 1.0, 8.0, (4.0, 12.0), "Size of the diamond pattern"),]
    ),
    algo!(
        "gridlock-traffic",
        "Gridlock/Traffic",
        "patterned",
        "Diagonal grid pattern with a traffic-map feel",
        true,
        true,
        true,
        true,
        []
    ),
    algo!(
        "heart-grid",
        "Heart Grid",
        "patterned",
        "Flat solid-colour hearts on a regular grid",
        true,
        true,
        true,
        false,
        []
    ),
    algo!(
        "pop-tone",
        "Pop Tone",
        "patterned",
        "Pop-art dots sized by brightness on a fixed grid",
        true,
        true,
        true,
        false,
        [
            slider("density", "Density", 0.0, 100.0, 1.0, 20.0, (0.0, 100.0), "Dot grid density"),
            slider("variation", "Variation", 0.0, 90.0, 1.0, 45.0, (0.0, 90.0), "Rotation angle of the dot grid"),
        ]
    ),
    algo!(
        "print-pattern",
        "Print Pattern",
        "patterned",
        "Offset-print style dot screen",
        true,
        true,
        true,
        true,
        [slider("dotScale", "Dot Scale", 3.0, 20.0, 1.0, 8.0, (5.0, 12.0), "Size of the halftone dot grid"),]
    ),
    algo!(
        "square-mosaic",
        "Square Mosaic",
        "patterned",
        "Flat squares separated by thin grout lines",
        true,
        true,
        true,
        false,
        []
    ),
    algo!(
        "stippling",
        "Stippling",
        "patterned",
        "Random ink stipples that gather in dark areas",
        true,
        true,
        true,
        true,
        [slider("dotDensity", "Dot Density", 1.0, 20.0, 1.0, 1.0, (3.0, 12.0), "Stipple dot density"),]
    ),
    // ---------------- polygon
    algo!(
        "hexa-poly",
        "Hexa-Poly",
        "polygon",
        "Honeycomb hexagon tessellation with flat colours",
        true,
        true,
        true,
        false,
        []
    ),
    algo!(
        "low-poly",
        "Low-Poly",
        "polygon",
        "Tessellated triangles for a low-poly illustration look",
        true,
        true,
        true,
        false,
        [dropdown(
            "triangleType",
            "Triangle Type",
            &[
                ("isosceles", "Isosceles"),
                ("pyramid", "Pyramid (Equilateral)"),
                ("sawtooth", "Sawtooth (45-45-90)"),
                ("half-equilateral", "Half-Equilateral (30-60-90)"),
                ("golden-triangle", "Golden Triangle (36-72-72)"),
                ("arrowhead", "Arrowhead (108-36-36)"),
            ],
            "isosceles",
            "Shape of the triangles in the tessellation"
        ),]
    ),
    algo!(
        "penta-poly",
        "Penta-Poly",
        "polygon",
        "Hexagons split into pentagons",
        true,
        true,
        true,
        false,
        [toggle(
            "vertical",
            "Vertical Split",
            false,
            "Split hexagons into left/right pentagons instead of upper/lower"
        ),]
    ),
    algo!("tri-poly", "Tri-Poly", "polygon", "Equilateral triangle tessellation", true, true, true, false, []),
    // ---------------- special effects
    algo!(
        "beehive",
        "Beehive",
        "special-effects",
        "Hexagonal cells with tone-sized hex dots",
        true,
        true,
        true,
        true,
        [slider("cellSize", "Cell Size", 2.0, 40.0, 1.0, 8.0, (4.0, 20.0), "Hex cell diameter in pixels"),]
    ),
    algo!(
        "diagonal",
        "Diagonal",
        "special-effects",
        "Edge-detection wireframe using a Sobel operator",
        true,
        true,
        true,
        true,
        [slider(
            "edgeSensitivity",
            "Edge Sensitivity",
            1.0,
            20.0,
            1.0,
            1.0,
            (2.0, 10.0),
            "How easily edges are detected"
        ),]
    ),
    algo!(
        "displace-contour",
        "Displace Contour",
        "special-effects",
        "Displaced contour lines like a topographic plate",
        true,
        true,
        true,
        true,
        [
            slider(
                "contourThreshold",
                "Contour Threshold",
                0.0,
                100.0,
                5.0,
                50.0,
                (20.0, 80.0),
                "Displacement amount for contours"
            ),
            slider("lineMode", "Line Mode", 1.0, 3.0, 1.0, 1.0, (1.0, 3.0), "Thickness multiplier for contour lines"),
            slider("smoothing", "Smoothing", 0.0, 5.0, 1.0, 0.0, (0.0, 3.0), "Smooths the source before tracing"),
            slider(
                "lineSpacing",
                "Line Spacing",
                1.0,
                5.0,
                1.0,
                1.0,
                (1.0, 3.0),
                "Vertical spacing between contour lines"
            ),
        ]
    ),
    algo!(
        "dotted-lines",
        "Dotted Lines",
        "special-effects",
        "Angled lines that break into dots in the highlights",
        true,
        true,
        true,
        true,
        [
            slider("lineDensity", "Line Density", 1.0, 30.0, 1.0, 10.0, (4.0, 20.0), "Number of lines"),
            slider("dotting", "Dotting", 0.0, 100.0, 1.0, 40.0, (10.0, 80.0), "How much the lines break into dots"),
            dial("lineAngle", "Line Angle", 45.0, "Angle of the lines"),
        ]
    ),
    algo!("noise", "Noise", "special-effects", "White-noise threshold dithering", true, true, true, true, []),
    algo!(
        "orb-diffuse-x",
        "Orb Diffuse X",
        "special-effects",
        "Soft orb overlay with vertical 1D diffusion",
        true,
        true,
        true,
        true,
        [LINE_SCALE_1_20, ORB_COUNT, ORB_SIZE, ORB_INT, ORB_RAND, ORB_OFF, ORB_VERT,]
    ),
    algo!(
        "orb-diffuse-y",
        "Orb Diffuse Y",
        "special-effects",
        "Soft orb overlay with horizontal 1D diffusion",
        true,
        true,
        true,
        true,
        [LINE_SCALE_1_20, ORB_COUNT, ORB_SIZE, ORB_INT, ORB_RAND, ORB_OFF, ORB_VERT,]
    ),
    algo!(
        "orb-diffuse",
        "Orb Diffuse",
        "special-effects",
        "Soft orb overlay with Floyd-Steinberg diffusion",
        true,
        true,
        true,
        true,
        [SERP_T, ORB_COUNT, ORB_SIZE, ORB_INT, ORB_RAND, ORB_OFF, ORB_VERT,]
    ),
    algo!(
        "orb-matrix",
        "Orb Matrix",
        "special-effects",
        "Soft orb overlay with Bayer dithering",
        true,
        true,
        true,
        true,
        [
            dropdown("matrixSize", "Matrix Size", MATRIX, "4x4", "Larger matrices produce finer patterns"),
            ORB_COUNT,
            ORB_SIZE,
            ORB_INT,
            ORB_RAND,
            ORB_OFF,
            ORB_VERT,
        ]
    ),
    algo!(
        "radial-burst",
        "Radial Burst",
        "special-effects",
        "Concentric circular waves from the centre",
        true,
        true,
        true,
        true,
        [slider("divisor", "Divisor", 1.0, 20.0, 1.0, 5.0, (3.0, 12.0), "Ring spacing"),]
    ),
    algo!(
        "radial-peaks",
        "Radial Peaks",
        "special-effects",
        "Concentric rings from detected bright cores",
        true,
        true,
        true,
        true,
        [
            slider("peakThreshold", "Peak Threshold", 0.0, 50.0, 1.0, 50.0, (10.0, 50.0), "How bright a core must be"),
            slider(
                "minPeakDistance",
                "Min Peak Distance",
                10.0,
                400.0,
                10.0,
                60.0,
                (30.0, 200.0),
                "Minimum pixel distance between peaks"
            ),
            slider("maxPeaks", "Max Peaks", 1.0, 50.0, 1.0, 20.0, (3.0, 30.0), "Maximum number of cores"),
            slider("divisor", "Divisor", 1.0, 20.0, 1.0, 5.0, (2.0, 14.0), "Ring spacing"),
            toggle("interference", "Interference", false, "Let ring systems interfere with each other"),
        ]
    ),
    algo!(
        "sine-distort",
        "Sine Distort",
        "special-effects",
        "Crossed sine waves forming moiré threshold fields",
        true,
        true,
        true,
        false,
        [
            slider("freqA", "Frequency A", 1.0, 30.0, 1.0, 8.0, (3.0, 20.0), "First wave frequency"),
            slider("freqB", "Frequency B", 1.0, 30.0, 1.0, 12.0, (3.0, 20.0), "Second wave frequency"),
            dial("angle", "Angle", 45.0, "Rotation of the wave field"),
        ]
    ),
    algo!(
        "sine-wave-modulation",
        "Sine Wave Modulation",
        "special-effects",
        "Threshold modulated by a sine wave",
        true,
        true,
        true,
        false,
        [
            slider("waveFrequency", "Wave Frequency", 1.0, 20.0, 1.0, 5.0, (3.0, 12.0), "Frequency of the wave"),
            slider("waveThreshold", "Wave Threshold", 1.0, 30.0, 1.0, 10.0, (5.0, 20.0), "Strength of the modulation"),
        ]
    ),
    algo!(
        "thresholder",
        "Thresholder",
        "special-effects",
        "Hard threshold with modulated bands",
        true,
        true,
        true,
        true,
        [slider("modulationFrequency", "Modulation Frequency", 1.0, 20.0, 1.0, 1.0, (3.0, 12.0), "Band frequency"),]
    ),
    algo!(
        "topography",
        "Topography",
        "special-effects",
        "Contour lines like a topographic map",
        true,
        true,
        true,
        true,
        [slider("warpIntensity", "Warp Intensity", 1.0, 20.0, 1.0, 1.0, (3.0, 10.0), "Contour density and warp"),]
    ),
    algo!(
        "vortex",
        "Vortex",
        "special-effects",
        "Swirl distortion with ordered shading",
        true,
        true,
        true,
        true,
        [slider("swirl", "Swirl", 1.0, 20.0, 1.0, 5.0, (3.0, 12.0), "Swirl strength"),]
    ),
    algo!(
        "wave",
        "Wave",
        "special-effects",
        "Wavy line threshold pattern",
        true,
        true,
        true,
        true,
        [slider("frequency", "Frequency", 1.0, 20.0, 1.0, 5.0, (3.0, 12.0), "Wave frequency"),]
    ),
];

pub fn find(id: &str) -> Option<&'static Algo> {
    ALGOS.iter().find(|a| a.id == id)
}

/// Styles of a category sorted by name; "all" returns every style sorted by name.
pub fn styles_in(category: &str) -> Vec<&'static Algo> {
    let mut v: Vec<&'static Algo> = ALGOS.iter().filter(|a| category == "all" || a.category == category).collect();
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}

pub fn default_controls(algo: &Algo) -> std::collections::BTreeMap<String, serde_json::Value> {
    algo.controls
        .iter()
        .map(|c| {
            let v = match c.default {
                CtrlDefault::Num(n) => serde_json::json!(n),
                CtrlDefault::Bool(b) => serde_json::json!(b),
                CtrlDefault::Text(t) => serde_json::json!(t),
            };
            (c.id.to_string(), v)
        })
        .collect()
}
