//! Slobby, the living ink splat in the controls panel, made of characters.
//!
//! There are no drawn frames: every character is a piece of his body, and the
//! body is bent like jelly (`Pose::warp`), so he moves as smoothly as the
//! screen allows. Faces morph into each other, and springs carry the motion.
//! `Mascot::update` decides what he does, `Mascot::paint` places the characters.

use crate::glyphs::{self, Glyphs, Shape};
use crate::jsnum::SinRng;
use crate::mascot_data::{self as art, Face, CELL, FACE_POINTS};
use crate::raster::{square, Layer, P};
use crate::theme::Theme;
use eframe::egui::{self, pos2, Color32, Mesh, Pos2, Response, Sense, TextureHandle, TextureId, TextureOptions, Ui};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::OnceLock;
use std::time::Duration;

const CREAM: Color32 = Color32::from_rgb(252, 245, 231);
const INK: Color32 = Color32::from_rgb(9, 11, 16);
const SLATE: Color32 = Color32::from_rgb(100, 107, 122);
const BLUE: Color32 = Color32::from_rgb(62, 108, 172);

/// Characters stand in a grid over the sheet, two to a square of his pattern.
const WIDE: f32 = CELL / 2.0;
const HIGH: f32 = WIDE * glyphs::TALL;
const GRID: [usize; 2] = [58, 33];
const GRID_AT: P = [511.0 - 24.0 * WIDE, 40.0];
/// From lit to shaded.
const RAMP: &[u8] = b"@@@88%%&#S*";
const NAME: &[u8] = b"SLOBBOY";
/// Faces are drawn a little larger than on the sheet, to stay clear in characters.
const FACE_SIZE: f32 = 1.08;
/// How strongly the body glows behind the characters.
const GLOW: f32 = 0.27;

/// The middle of the feet: he is squashed towards this point.
const FEET: P = [604.0, 1160.0];
const BELLY: P = [620.0, 750.0];
/// Sheet units across the height he is given.
const SHEET: f32 = 1130.0;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood {
    Smirk,
    Curious,
    Focus,
    Laugh,
    Alarm,
    Wink,
    Bored,
    Sleep,
    Baffled,
    Angry,
    Sad,
    Love,
    Squint,
}

impl Mood {
    fn face(self) -> &'static Face {
        match self {
            Mood::Smirk => &art::SMIRK,
            Mood::Curious => &art::CURIOUS,
            Mood::Focus => &art::FOCUS,
            Mood::Laugh => &art::LAUGH,
            Mood::Alarm => &art::ALARM,
            Mood::Wink => &art::WINK,
            Mood::Bored => &art::BORED,
            Mood::Sleep => &art::SLEEP,
            Mood::Baffled => &art::BAFFLED,
            Mood::Angry => &art::ANGRY,
            Mood::Sad => &art::SAD,
            Mood::Love => &art::LOVE,
            Mood::Squint => &art::SQUINT,
        }
    }
}

/// Something he does for a while.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Hop,
    Wave,
    Shake,
    Splat,
    /// His characters spell the name of the app.
    Spell,
    Melt,
    Yawn,
    Dance,
}

impl Act {
    fn seconds(self) -> f32 {
        match self {
            Act::Hop => 0.85,
            Act::Wave => 1.9,
            Act::Shake => 0.9,
            Act::Splat => 1.5,
            Act::Spell => 2.2,
            Act::Melt => 4.0,
            Act::Yawn => 1.9,
            Act::Dance => 3.2,
        }
    }
}

/// What happened in the app.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Loaded,
    Cleared,
    Exported,
    Failed,
    Restyled,
}

/// What he notices during one update. Positions are in sheet units.
#[derive(Clone, Copy, Default)]
struct Senses {
    pointer: Option<P>,
    /// How far the pointer moved across him, in points.
    stroked: f32,
    clicked: bool,
    /// Where he is held, and how far he is pulled from there.
    pulled: Option<(P, P)>,
    /// The person did something anywhere in the app.
    awake: bool,
    working: bool,
    file_above: bool,
}

#[derive(Clone, Copy, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    /// `rate` is the speed of the swing, `damp` 1 stops it without overshoot.
    fn pull(&mut self, to: f32, rate: f32, damp: f32, dt: f32) {
        self.v += ((to - self.x) * rate * rate - 2.0 * damp * rate * self.v) * dt;
        self.x += self.v * dt;
    }
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix_p(a: P, b: P, t: f32) -> P {
    [mix(a[0], b[0], t), mix(a[1], b[1], t)]
}
fn dist(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn turn(p: P, around: P, angle: f32) -> P {
    if angle == 0.0 {
        return p;
    }
    let (s, c) = angle.sin_cos();
    let (x, y) = (p[0] - around[0], p[1] - around[1]);
    [around[0] + x * c - y * s, around[1] + x * s + y * c]
}

// ------------------------------------------------------------------ body

/// How the body is bent right now.
#[derive(Clone, Copy, Default)]
struct Pose {
    time: f32,
    /// Height change: 0.2 is a fifth taller, negative is flatter and wider.
    squash: f32,
    lean: f32,
    tilt: f32,
    shift: P,
    hair: f32,
    arm: f32,
    melt: f32,
    jelly: f32,
    held: P,
    pull: P,
    gaze: P,
}

impl Pose {
    /// Moves a point of the resting body to where it is in this pose.
    fn warp(&self, p: P) -> P {
        let mut q = p;
        // the face slides with the gaze
        let w = ramp(430.0, 240.0, dist(p, [575.0, 680.0]));
        q[0] += self.gaze[0] * 18.0 * w;
        q[1] += self.gaze[1] * 11.0 * w;
        // cowlick and the nub beside it swing around their roots
        let root = [500.0, 400.0];
        let w = ramp(60.0, 380.0, dist(p, root)) * ramp(500.0, 430.0, p[1]) * ramp(565.0, 540.0, p[0]);
        q = turn(q, root, self.hair * w);
        let root = [590.0, 410.0];
        let w = ramp(20.0, 110.0, dist(p, root)) * ramp(425.0, 385.0, p[1]) * ramp(560.0, 585.0, p[0]);
        q = turn(q, root, -self.hair * 0.8 * w * ramp(760.0, 700.0, p[0]));
        // the left lobe rises to wave
        let root = [265.0, 900.0];
        let w = self.arm * ramp(300.0, 170.0, p[0]) * ramp(780.0, 850.0, p[1]) * ramp(1030.0, 985.0, p[1]);
        let reach = 1.0 + 0.8 * w;
        q = turn([root[0] + (q[0] - root[0]) * reach, root[1] + (q[1] - root[1]) * reach], root, w * 1.1);
        q[0] -= 75.0 * w;
        // ripples run along the edge, the face stays calm
        let (dx, dy) = (p[0] - BELLY[0], p[1] - BELLY[1]);
        let r = dx.hypot(dy).max(1.0);
        let a = dy.atan2(dx);
        let ripple = 8.0 * (3.0 * a + self.time * 1.9).sin() + 5.0 * (5.0 * a - self.time * 2.7).sin();
        let ripple = ripple * (1.0 + self.jelly) * ramp(200.0, 450.0, r) / r;
        q[0] += dx * ripple;
        q[1] += dy * ripple;
        // wherever he is held, the ink follows
        if self.pull[0].abs() + self.pull[1].abs() > 0.1 {
            let w = (-(dist(p, self.held) / 420.0).powi(2)).exp() + 0.12;
            q[0] += self.pull[0] * w;
            q[1] += self.pull[1] * w;
        }
        // drips
        if self.melt.abs() > 0.001 {
            let drip = |x: f32, width: f32, len: f32| (-((p[0] - x) / width).powi(4)).exp() * len;
            let len = drip(235.0, 75.0, 55.0) + drip(552.0, 62.0, 130.0) + drip(930.0, 95.0, 85.0);
            q[1] += self.melt * len * ramp(840.0, 1150.0, p[1]);
        }
        // weight
        let tall = 1.0 + self.squash;
        let wide = tall.powf(-0.6) * (1.0 + (-self.squash).max(0.0) * 0.45 * ramp(600.0, 1160.0, q[1]));
        let up = (FEET[1] - q[1]) * tall;
        q = [FEET[0] + (q[0] - FEET[0]) * wide + self.lean * up, FEET[1] - up];
        q = turn(q, FEET, self.tilt);
        [q[0] + self.shift[0], q[1] + self.shift[1]]
    }
}

/// One character of the resting body.
struct Cell {
    /// Column and row in the grid.
    at: [usize; 2],
    middle: P,
    corners: [usize; 4],
    cover: Shape,
    /// Pattern colour: `B` accent, `#` charcoal, `.` body.
    mark: char,
    noise: f32,
}

/// A corner that cells share.
struct Corner {
    at: P,
    drop: bool,
    /// How much of the body surrounds it, and which grid points tell.
    body: f32,
    around: [usize; 4],
}

/// The resting body, prepared once.
struct Rig {
    cells: Vec<Cell>,
    corners: Vec<Corner>,
}

/// A layer with one pixel for every compared part of every character.
fn grid_layer() -> Layer {
    Layer::new(GRID[0] * glyphs::COLS, GRID[1] * glyphs::ROWS)
}
fn to_grid(p: P) -> P {
    [(p[0] - GRID_AT[0]) / WIDE * glyphs::COLS as f32, (p[1] - GRID_AT[1]) / HIGH * glyphs::ROWS as f32]
}
fn cover_of(layer: &Layer, at: [usize; 2]) -> Shape {
    std::array::from_fn(|i| {
        let (x, y) = (at[0] * glyphs::COLS + i % glyphs::COLS, at[1] * glyphs::ROWS + i / glyphs::COLS);
        layer.cover[y * GRID[0] * glyphs::COLS + x]
    })
}

fn points(v: &[i16]) -> impl Iterator<Item = P> + '_ {
    v.as_chunks::<2>().0.iter().map(|p| [p[0] as f32 / 10.0, p[1] as f32 / 10.0])
}

fn rig() -> &'static Rig {
    static RIG: OnceLock<Rig> = OnceLock::new();
    RIG.get_or_init(|| {
        let [body, droplet] = [points(&art::BODY).collect(), points(&art::DROPLET).collect()].map(|p: Vec<P>| {
            let mut layer = grid_layer();
            layer.fill(&p.into_iter().map(to_grid).collect::<Vec<_>>());
            layer.finish();
            layer
        });
        let marks: Vec<_> = art::cells().collect();
        let mut rng = SinRng::new(3.0);
        let mut rig = Rig { cells: Vec::new(), corners: Vec::new() };
        let mut known = HashMap::new();
        for at in (0..GRID[1]).flat_map(|j| (0..GRID[0]).map(move |i| [i, j])) {
            let mut cover = cover_of(&body, at);
            let drop = cover.iter().all(|c| *c == 0.0);
            if drop {
                cover = cover_of(&droplet, at);
            }
            if cover.iter().all(|c| *c == 0.0) {
                continue;
            }
            let corners = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[i, j]| {
                let (i, j) = (at[0] + i, at[1] + j);
                *known.entry((i, j, drop)).or_insert_with(|| {
                    let at = [GRID_AT[0] + i as f32 * WIDE, GRID_AT[1] + j as f32 * HIGH];
                    let row = GRID[0] * glyphs::COLS;
                    let (x, y) =
                        ((i * glyphs::COLS).clamp(1, row - 1), (j * glyphs::ROWS).clamp(1, GRID[1] * glyphs::ROWS - 1));
                    let around = [y * row + x, y * row + x - 1, (y - 1) * row + x, (y - 1) * row + x - 1];
                    let from = if drop { &droplet } else { &body };
                    let body = around.iter().map(|k| from.cover[*k]).fold(1.0, f32::min);
                    rig.corners.push(Corner { at, drop, body, around });
                    rig.corners.len() - 1
                })
            });
            let middle = [GRID_AT[0] + (at[0] as f32 + 0.5) * WIDE, GRID_AT[1] + (at[1] as f32 + 0.5) * HIGH];
            let inside =
                |q: &[P; 4]| (q[0][0]..q[2][0]).contains(&middle[0]) && (q[0][1]..q[2][1]).contains(&middle[1]);
            let mark = marks.iter().find(|(q, _)| inside(q)).map_or('.', |(_, mark)| *mark);
            rig.cells.push(Cell { at, middle, corners, cover, mark, noise: rng.random() as f32 - 0.5 });
        }
        rig
    })
}

// ------------------------------------------------------------------ face

#[derive(Clone, Copy)]
struct Glint {
    at: P,
    side: f32,
    angle: f32,
}

/// A face on its way from one mood to another.
#[derive(Clone)]
struct Look {
    parts: [[P; FACE_POINTS]; 3],
    glints: [Glint; 2],
    teeth: Vec<[P; 4]>,
}

impl Look {
    fn new(eyes: Mood, mouth: Mood) -> Self {
        let part = |v: &[i16]| {
            let mut out = [[0.0; 2]; FACE_POINTS];
            out.iter_mut().zip(points(v)).for_each(|(o, p)| *o = p);
            out
        };
        let (e, m) = (eyes.face(), mouth.face());
        Look {
            parts: [part(&e.parts[0]), part(&e.parts[1]), part(&m.parts[2])],
            glints: e.glints.map(|g| Glint {
                at: [g[0] as f32 / 10.0, g[1] as f32 / 10.0],
                side: g[2] as f32 / 10.0,
                angle: (g[3] as f32 / 10.0).to_radians(),
            }),
            teeth: m
                .teeth
                .iter()
                .map(|t| std::array::from_fn(|i| [t[i * 2] as f32, t[i * 2 + 1] as f32].map(|v| v / 10.0)))
                .collect(),
        }
    }

    fn towards(&self, to: &Look, t: f32) -> Look {
        let mut out = to.clone();
        for (k, part) in out.parts.iter_mut().enumerate() {
            for (i, p) in part.iter_mut().enumerate() {
                *p = mix_p(self.parts[k][i], *p, t);
            }
        }
        for (k, g) in out.glints.iter_mut().enumerate() {
            let from = self.glints[k];
            // a closed eye has no glint: grow or shrink it on the spot
            let a = if from.side > 0.0 { from.at } else { g.at };
            let b = if g.side > 0.0 { g.at } else { a };
            *g = Glint { at: mix_p(a, b, t), side: mix(from.side, g.side, t), angle: mix(from.angle, g.angle, t) };
        }
        if self.teeth.len() == to.teeth.len() {
            for (k, tooth) in out.teeth.iter_mut().enumerate() {
                for (i, p) in tooth.iter_mut().enumerate() {
                    *p = mix_p(self.teeth[k][i], *p, t);
                }
            }
        } else {
            let (teeth, size) = if t < 0.5 { (&self.teeth, 1.0 - 2.0 * t) } else { (&to.teeth, 2.0 * t - 1.0) };
            out.teeth = teeth.iter().map(|q| q.map(|p| mix_p(centre(q), p, size))).collect();
        }
        out
    }
}

fn centre(v: &[P]) -> P {
    let (lo, hi) = v.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
        ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
    });
    mix_p(lo, hi, 0.5)
}

// ------------------------------------------------------------------ mind

struct Bit {
    text: &'static str,
    at: P,
    v: P,
    weight: f32,
    /// Height in sheet units.
    size: f32,
    age: f32,
    life: f32,
}

pub struct Mascot {
    rng: SinRng,
    time: f32,
    // face
    from: Look,
    mood: (Mood, Mood),
    morph: f32,
    feeling: Option<(Mood, f32)>,
    blink_in: f32,
    blink: f32,
    gaze: [Spring; 2],
    glance: P,
    glance_for: f32,
    pointer_for: f32,
    // body
    act: Option<(Act, f32)>,
    next: Vec<Act>,
    act_in: f32,
    squash: Spring,
    lean: Spring,
    tilt: Spring,
    hair: Spring,
    arm: Spring,
    melt: Spring,
    pull: [Spring; 2],
    held: P,
    was_held: bool,
    bits: Vec<Bit>,
    bit_in: f32,
    // temper
    temper: f32,
    stroked: f32,
    quiet: f32,
    asleep: bool,
    // screen
    last_time: f64,
    /// Smoothed seconds between frames: uneven steps would show as jerks.
    pace: f32,
    pointer: Option<Pos2>,
    /// Ink and light parts of the face, on the grid.
    face: [Layer; 2],
    /// What each cell last showed, and for which coverage.
    shown: Vec<(Shape, u8)>,
    /// Character cell width they were made for.
    glyphs: Option<(f32, Glyphs, TextureHandle)>,
}

impl Mascot {
    pub fn new() -> Self {
        let seed = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.subsec_millis());
        Mascot {
            rng: SinRng::new(seed as f64 + 1.0),
            time: 0.0,
            from: Look::new(Mood::Smirk, Mood::Smirk),
            mood: (Mood::Smirk, Mood::Smirk),
            morph: 1.0,
            feeling: None,
            blink_in: 2.0,
            blink: 0.0,
            gaze: Default::default(),
            glance: [0.0; 2],
            glance_for: 1.5,
            pointer_for: 0.0,
            act: None,
            next: Vec::new(),
            act_in: 5.0,
            squash: Spring::default(),
            lean: Spring::default(),
            tilt: Spring::default(),
            hair: Spring::default(),
            arm: Spring::default(),
            melt: Spring::default(),
            pull: Default::default(),
            held: BELLY,
            was_held: false,
            bits: Vec::new(),
            bit_in: 0.0,
            temper: 0.0,
            stroked: 0.0,
            quiet: 0.0,
            asleep: false,
            last_time: 0.0,
            pace: 1.0 / 60.0,
            pointer: None,
            face: [grid_layer(), grid_layer()],
            shown: vec![([-1.0; glyphs::COLS * glyphs::ROWS], b' '); rig().cells.len()],
            glyphs: None,
        }
    }

    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        mix(lo, hi, self.rng.random() as f32)
    }
    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.rng.randint(0, from.len() as i64) as usize]
    }
    fn feel(&mut self, mood: Mood, seconds: f32) {
        self.feeling = Some((mood, seconds));
    }
    fn start(&mut self, act: Act) {
        self.act = Some((act, 0.0));
    }

    pub fn react(&mut self, cue: Cue) {
        self.quiet = 0.0;
        self.asleep = false;
        match cue {
            Cue::Loaded => {
                self.feel(Mood::Laugh, 1.8);
                self.start(Act::Hop);
            }
            Cue::Cleared => self.feel(Mood::Curious, 1.6),
            Cue::Exported => {
                self.feel(Mood::Laugh, 2.6);
                self.start(Act::Hop);
                self.next = vec![Act::Hop];
                self.burst(14, 700.0);
            }
            Cue::Failed => {
                self.feel(Mood::Sad, 4.0);
                self.act = None;
                self.next.clear();
            }
            // he shows what the app does, on himself
            Cue::Restyled => {
                if self.act.is_none() {
                    self.start(Act::Spell);
                }
            }
        }
    }

    fn poke(&mut self) {
        self.squash.v -= 5.0;
        self.hair.v += self.pick(&[-9.0, 9.0]);
        self.temper += 1.0;
        if self.temper > 8.5 {
            self.temper = 0.0;
            self.feel(Mood::Baffled, 4.2);
            self.start(Act::Splat);
            self.next = vec![Act::Shake];
            self.burst(26, 1100.0);
        } else if self.temper > 5.0 {
            self.feel(Mood::Angry, 2.8);
            self.start(Act::Shake);
        } else if self.temper > 3.0 {
            self.feel(Mood::Bored, 2.2);
        } else {
            let mood = self.pick(&[Mood::Laugh, Mood::Wink, Mood::Squint, Mood::Curious]);
            self.feel(mood, 1.3);
        }
    }

    /// Throws characters off his flank.
    fn burst(&mut self, count: usize, speed: f32) {
        for _ in 0..count {
            let angle = self.between(-PI, 0.0);
            let force = self.between(0.4, 1.0) * speed;
            let at = [self.between(350.0, 950.0), self.between(650.0, 950.0)];
            let life = self.between(0.7, 1.4);
            let size = self.between(55.0, 95.0);
            let text = self.pick(&["#", "%", "&", "*", "+", "@"]);
            self.bits.push(Bit {
                text,
                at,
                v: [angle.cos() * force, angle.sin() * force],
                weight: 1500.0,
                size,
                age: 0.0,
                life,
            });
        }
    }
    fn float(&mut self, text: &'static str, at: P, size: f32) {
        let v = [self.between(-30.0, 70.0), -170.0];
        self.bits.push(Bit { text, at, v, weight: 0.0, size, age: 0.0, life: 1.7 });
    }

    fn update(&mut self, dt: f32, s: &Senses) {
        self.time += dt;
        self.think(dt, s);
        self.set_face(dt, s);
        self.move_body(dt, s);
        for b in &mut self.bits {
            b.age += dt;
            b.v[1] += b.weight * dt;
            b.at = [b.at[0] + b.v[0] * dt, b.at[1] + b.v[1] * dt];
        }
        self.bits.retain(|b| b.age < b.life);
    }

    fn think(&mut self, dt: f32, s: &Senses) {
        self.temper = (self.temper - dt * 0.55).max(0.0);
        self.stroked = (self.stroked - dt * 160.0).max(0.0);
        self.quiet = if s.awake || s.working || s.file_above { 0.0 } else { self.quiet + dt };
        if self.asleep && self.quiet == 0.0 {
            self.asleep = false;
            self.feel(Mood::Alarm, 0.9);
            self.start(Act::Hop);
        }
        if self.quiet > 75.0 && self.act.is_none() {
            self.asleep = true;
        }
        if let Some((_, left)) = &mut self.feeling {
            *left -= dt;
            if *left <= 0.0 {
                self.feeling = None;
            }
        }
        if let Some((act, t)) = &mut self.act {
            *t += dt;
            if *t >= act.seconds() {
                self.act = self.next.pop().map(|a| (a, 0.0));
            }
        }

        if s.clicked {
            self.poke();
        }
        self.stroked += s.stroked;
        if self.stroked > 750.0 {
            // stroking him makes up for the poking
            self.stroked = 300.0;
            self.temper = 0.0;
            self.feel(Mood::Love, 2.4);
        }
        if let Some((held, by)) = s.pulled {
            self.held = held;
            let d = by[0].hypot(by[1]);
            let far = 270.0 * (d / 270.0).tanh() / d.max(1.0);
            for (spring, by) in self.pull.iter_mut().zip(by) {
                spring.pull(by * far, 30.0, 0.9, dt);
            }
            self.feel(if d > 260.0 { Mood::Alarm } else { Mood::Curious }, 0.2);
        } else {
            if self.was_held {
                let far = self.pull[0].x.hypot(self.pull[1].x);
                self.feel(if far > 190.0 { Mood::Baffled } else { Mood::Laugh }, 1.6);
            }
            for spring in &mut self.pull {
                spring.pull(0.0, 19.0, 0.16, dt);
            }
        }
        self.was_held = s.pulled.is_some();

        // left alone, he finds something to do
        let free = self.act.is_none() && self.feeling.is_none() && !self.asleep && !s.working && s.pulled.is_none();
        if free {
            self.act_in -= dt;
            if self.act_in <= 0.0 {
                self.act_in = self.between(4.0, 9.0);
                if self.quiet > 40.0 {
                    let act = self.pick(&[Act::Yawn, Act::Melt]);
                    self.start(act);
                } else {
                    match self.rng.randint(0, 11) {
                        0 | 1 => self.start(Act::Hop),
                        2 => self.start(Act::Wave),
                        3 => self.start(Act::Spell),
                        4 => self.start(Act::Melt),
                        5 => self.start(Act::Yawn),
                        6 => self.feel(Mood::Wink, 0.9),
                        7 => self.feel(Mood::Curious, 2.0),
                        8 | 9 => self.start(Act::Dance),
                        _ => self.hair.v += 12.0,
                    }
                }
            }
        }

        self.bit_in -= dt;
        if self.bit_in <= 0.0 {
            self.bit_in = 0.38;
            if self.asleep {
                self.bit_in = 1.5;
                self.float("Z", [820.0, 440.0], 105.0);
            } else if matches!(self.feeling, Some((Mood::Love, _))) {
                let at = [[800.0, 130.0, 1020.0][self.bits.len() % 3], self.between(400.0, 560.0)];
                self.float("<3", at, 95.0);
            } else if matches!(self.feeling, Some((Mood::Sad, _))) {
                self.bit_in = 1.1;
                self.bits.push(Bit {
                    text: "o",
                    at: [790.0, 740.0],
                    v: [25.0, 30.0],
                    weight: 420.0,
                    size: 80.0,
                    age: 0.0,
                    life: 1.2,
                });
            } else if s.working {
                // hard at work, characters fly
                self.bit_in = 0.16;
                let at = [1040.0, self.between(800.0, 1050.0)];
                let v = [self.between(150.0, 330.0), self.between(-140.0, 20.0)];
                let text = self.pick(&["#", "%", "0", "1", "/", "+"]);
                self.bits.push(Bit { text, at, v, weight: 0.0, size: 70.0, age: 0.0, life: 0.8 });
            }
        }
    }

    fn set_face(&mut self, dt: f32, s: &Senses) {
        let mood = match (self.act, self.feeling) {
            (Some((Act::Splat, _)), _) => (Mood::Squint, Mood::Alarm),
            (_, Some((mood, _))) => (mood, mood),
            _ if s.file_above => (Mood::Curious, Mood::Alarm),
            (Some((Act::Yawn, _)), _) => (Mood::Sleep, Mood::Alarm),
            (Some((Act::Dance, _)), _) => (Mood::Laugh, Mood::Laugh),
            (Some((Act::Wave, _)), _) => (Mood::Smirk, Mood::Laugh),
            (Some((Act::Melt, _)), _) => (Mood::Bored, Mood::Bored),
            _ if s.working => (Mood::Focus, Mood::Focus),
            _ if self.asleep => (Mood::Sleep, Mood::Sleep),
            _ if self.quiet > 40.0 => (Mood::Bored, Mood::Bored),
            _ => (Mood::Smirk, Mood::Smirk),
        };
        if mood != self.mood {
            self.from = self.look();
            self.mood = mood;
            self.morph = 0.0;
        }
        self.morph = (self.morph + dt / 0.16).min(1.0);

        self.blink_in -= dt;
        if self.blink_in <= 0.0 {
            self.blink = 0.17;
            // now and then he blinks twice
            self.blink_in = if self.rng.random() < 0.2 { 0.28 } else { self.between(1.8, 5.5) };
        }
        self.blink = (self.blink - dt).max(0.0);

        self.glance_for -= dt;
        if self.glance_for <= 0.0 {
            self.glance_for = self.between(0.8, 3.2);
            self.glance =
                if self.rng.random() < 0.4 { [0.0; 2] } else { [self.between(-1.0, 1.0), self.between(-0.7, 0.7)] };
        }
        self.pointer_for = (self.pointer_for - dt).max(0.0);
        let to = match s.pointer {
            _ if self.asleep => [0.0; 2],
            Some(p) if self.pointer_for > 0.0 => {
                let (x, y) = (p[0] - 560.0, p[1] - 680.0);
                let far = 1.0 / x.hypot(y).max(700.0);
                [x * far, y * far]
            }
            _ => self.glance,
        };
        for (spring, to) in self.gaze.iter_mut().zip(to) {
            spring.pull(to, 16.0, 0.9, dt);
        }
    }

    fn move_body(&mut self, dt: f32, s: &Senses) {
        let (mut squash, mut lean, mut tilt, mut arm, mut melt) = (0.0, self.gaze[0].x * 0.05, 0.0, 0.0, 0.0);
        lean += 0.025 * (self.time * 0.8).sin();
        if self.asleep {
            squash = -0.16 + 0.05 * (self.time * 1.3).sin();
            melt = 0.45;
        } else if s.working {
            squash = 0.05 * (self.time * 9.0).sin();
            lean = -0.08;
        } else if s.file_above {
            squash = 0.14;
        }
        if let Some((act, t)) = self.act {
            let u = t / act.seconds();
            match act {
                Act::Hop => {
                    squash = match u {
                        u if u < 0.22 => -0.2,
                        u if u < 0.62 => 0.11,
                        u if u < 0.8 => -0.17,
                        _ => 0.0,
                    }
                }
                Act::Wave => {
                    arm = ramp(0.0, 0.15, u) * ramp(1.0, 0.85, u) * (0.88 + 0.16 * (t * 13.0).sin());
                    tilt = 0.05;
                }
                Act::Shake => {
                    tilt = 0.09 * (t * 42.0).sin() * (1.0 - u);
                    squash = -0.12;
                }
                Act::Splat => squash = if u < 0.75 { -0.39 } else { 0.08 },
                Act::Melt => {
                    melt = ramp(0.0, 0.5, u) * ramp(1.0, 0.85, u);
                    squash = -0.14 * melt;
                }
                Act::Yawn => squash = 0.16 * (u * PI).sin(),
                Act::Dance => {
                    let k = ramp(0.0, 0.1, u) * ramp(1.0, 0.9, u);
                    lean = 0.26 * k * (t * 7.9).sin();
                    squash = 0.11 * k * (t * 15.8).cos();
                    arm = 0.4 * k * (0.5 + 0.5 * (t * 7.9).sin());
                }
                Act::Spell => {}
            }
        }
        let hair = -self.lean.v * 0.35 - self.tilt.v * 0.12 - self.squash.v * 0.09 + 0.12 * (self.time * 1.1).sin();
        self.squash.pull(squash, 21.0, 0.36, dt);
        self.lean.pull(lean, 9.0, 0.6, dt);
        self.tilt.pull(tilt, 38.0, 0.5, dt);
        self.hair.pull(hair, 11.0, 0.22, dt);
        self.arm.pull(arm, 24.0, 0.55, dt);
        self.melt.pull(melt, 7.0, 0.8, dt);
        self.squash.x = self.squash.x.clamp(-0.5, 0.25);
        self.hair.x = self.hair.x.clamp(-0.6, 0.6);
    }

    fn lift(&self) -> f32 {
        match self.act {
            Some((Act::Hop, t)) => {
                let u = ((t / Act::Hop.seconds() - 0.22) / 0.42).clamp(0.0, 1.0);
                -4.0 * u * (1.0 - u) * 72.0
            }
            _ => 0.0,
        }
    }

    fn pose(&self) -> Pose {
        Pose {
            time: self.time,
            squash: self.squash.x + 0.022 * (self.time * 1.9).sin(),
            lean: self.lean.x,
            tilt: self.tilt.x,
            shift: [0.0, self.lift()],
            hair: self.hair.x,
            arm: self.arm.x,
            melt: self.melt.x,
            jelly: (self.squash.v.abs() * 0.25 + self.pull[0].v.hypot(self.pull[1].v) * 0.0006).min(2.0),
            held: self.held,
            pull: self.pull.map(|s| s.x),
            gaze: self.gaze.map(|s| s.x),
        }
    }

    fn look(&self) -> Look {
        let t = self.morph * self.morph * (3.0 - 2.0 * self.morph);
        self.from.towards(&Look::new(self.mood.0, self.mood.1), t)
    }

    /// Draws the face on the grid and returns the glints, which move freely.
    fn draw_face(&mut self) -> [[P; 4]; 2] {
        let look = self.look();
        let shut = (self.blink / 0.17 * PI).sin().max(0.0);
        let mids = look.parts.each_ref().map(|part| centre(part));
        let near = |k: usize, p: P, open: f32| {
            let mid: P = mids[k];
            [mid[0] + (p[0] - mid[0]) * FACE_SIZE, mid[1] + (p[1] - mid[1]) * FACE_SIZE * open]
        };
        let open = [0, 1, 2].map(|k| if k < 2 && look.glints[k].side > 20.0 { 1.0 - 0.9 * shut } else { 1.0 });
        let [ink, light] = &mut self.face;
        ink.clear();
        light.clear();
        for (k, part) in look.parts.iter().enumerate() {
            ink.fill(&part.map(|p| to_grid(near(k, p, open[k]))));
        }
        for tooth in &look.teeth {
            light.fill(&tooth.map(|p| to_grid(near(2, p, 1.0))));
        }
        ink.finish();
        light.finish();
        // thin lines would get lost between characters
        ink.thicken();
        let gaze = self.gaze.map(|s| s.x);
        [0, 1].map(|k| {
            let g = look.glints[k];
            let at = near(k, [g.at[0] + gaze[0] * 20.0, g.at[1] + gaze[1] * 14.0], open[k]);
            // as wide as the glint, and as high as a character has to be for that
            square([0.0; 2], g.side * open[k], g.angle).map(|p| [at[0] + p[0], at[1] + p[1] * 1.9])
        })
    }

    // ---------------------------------------------------------- characters

    /// Places his characters; `origin` is where the sheet starts on screen.
    fn paint(&mut self, t: &Theme, glyphs: &Glyphs, tex: TextureId, origin: Pos2, scale: f32) -> Mesh {
        let rig = rig();
        let pose = self.pose();
        let place = |p: P| pos2(origin.x + p[0] * scale, origin.y + p[1] * scale);
        let bob = 9.0 * (self.time * 1.6).sin() + self.squash.v * 6.0;
        let glints = self.draw_face();
        let corner = |c: &Corner| {
            let hidden = c.around.iter().map(|k| self.face[0].cover[*k]).sum::<f32>() / 4.0;
            (place(pose.warp([c.at[0], c.at[1] + if c.drop { bob } else { 0.0 }])), c.body * (1.0 - hidden) * GLOW)
        };
        let corners: Vec<(Pos2, f32)> = rig.corners.iter().map(corner).collect();
        // light themes get him in ink with a light face
        let (skin, spark) = if t.dark { (CREAM, t.accent) } else { (INK, BLUE) };
        let spell = match self.act {
            Some((Act::Spell, at)) => Some(at / Act::Spell.seconds() * 2.0),
            _ => None,
        };

        let mut mesh = Mesh::with_texture(tex);
        mesh.reserve_vertices(rig.cells.len() * 9);
        mesh.reserve_triangles(rig.cells.len() * 5);
        let tone = |cell: &Cell| match cell.mark {
            'B' => spark,
            '#' => SLATE,
            _ => skin,
        };
        for cell in &rig.cells {
            let c = cell.corners.map(|i| corners[i]);
            glyphs.glow(&mut mesh, c.map(|c| c.0), c.map(|c| tone(cell).gamma_multiply(c.1)));
        }
        for (cell, shown) in rig.cells.iter().zip(&mut self.shown) {
            let [ink, light] = self.face.each_ref().map(|l| cover_of(l, cell.at));
            let cover: Shape = std::array::from_fn(|k| cell.cover[k] * (1.0 - ink[k]) + light[k].min(ink[k]));
            let mean = cover.iter().sum::<f32>() / cover.len() as f32;
            if mean < 0.06 {
                continue;
            }
            let [x, y] = cell.middle;
            let lit = 1.0 - (dist(cell.middle, [400.0, 520.0]) / 1000.0).min(1.0);
            let mut color = tone(cell);
            let glyph = if cover.iter().any(|c| *c < 0.93) {
                // a character stays until its place has really changed
                if cover.iter().zip(&shown.0).map(|(a, b)| (a - b).abs()).sum::<f32>() > 0.25 {
                    *shown = (cover, glyphs.nearest(&cover));
                }
                shown.1
            } else {
                // light wanders over him
                let wave = 0.07 * (self.time * 1.3 - x * 0.006 - y * 0.009).sin();
                let dark = (1.0 - lit - wave + cell.noise * 0.18) * 1.25;
                RAMP[((dark.max(0.0) * RAMP.len() as f32) as usize).min(RAMP.len() - 1)]
            };
            let glyph = match spell {
                // the name runs across him from corner to corner
                Some(front) if mean > 0.9 => {
                    let d = (x + y) / 2400.0;
                    if (d - front).abs() < 0.05 || (d - front + 1.0).abs() < 0.05 {
                        color = spark;
                    }
                    let on = d < front && d > front - 1.0;
                    if on {
                        NAME[(cell.at[0] + cell.at[1] * 3) % NAME.len()]
                    } else {
                        glyph
                    }
                }
                _ => glyph,
            };
            let strength = (0.4 + mean).min(1.0) * (0.8 + 0.2 * lit);
            glyphs.put(&mut mesh, glyph, cell.corners.map(|i| corners[i].0), color.gamma_multiply(strength));
        }

        for glint in glints {
            glyphs.put(&mut mesh, b'@', glint.map(|p| place(pose.warp(p))), skin);
        }
        // two characters keep breaking off
        for (c, phase) in art::LOOSE.into_iter().zip([0.0, 2.1]) {
            let drift = |phase: f32| (self.time * 0.7 + phase).sin() * CELL * 0.5;
            let at = [c[0] + drift(phase), c[1] - drift(phase + 1.0)];
            let quad = [[-0.5, -1.0], [0.5, -1.0], [0.5, 1.0], [-0.5, 1.0]]
                .map(|d| [at[0] + d[0] * 30.0, at[1] + d[1] * 30.0]);
            glyphs.put(&mut mesh, b'#', quad.map(|p| place(pose.warp(p))), spark);
        }
        for b in &self.bits {
            let age = b.age / b.life;
            let wide = b.size / 2.0;
            let left = b.at[0] - wide * b.text.len() as f32 / 2.0;
            for (i, c) in b.text.bytes().enumerate() {
                let (x, y) = (left + i as f32 * wide, b.at[1] - b.size / 2.0);
                let quad = [[x, y], [x + wide, y], [x + wide, y + b.size], [x, y + b.size]];
                let color = spark.gamma_multiply(ramp(0.0, 0.1, age) * ramp(1.0, 0.7, age));
                glyphs.put(&mut mesh, c, quad.map(place), color);
            }
        }
        mesh
    }

    // -------------------------------------------------------------- screen

    /// Shows him in `size` points. Without `alive` he sits still.
    pub fn show(&mut self, ui: &mut Ui, t: &Theme, size: egui::Vec2, alive: bool, working: bool) -> Response {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Slobby"));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let scale = rect.height() / SHEET;
        let origin = pos2(rect.center().x - FEET[0] * scale, rect.bottom() - 1180.0 * scale);
        let to_sheet = |p: Pos2| {
            let v = (p - origin) / scale;
            [v.x, v.y]
        };

        let now = ui.input(|i| i.time);
        let passed = (now - self.last_time) as f32;
        if alive && passed > 0.0 {
            self.last_time = now;
            let even = passed > self.pace * 0.5 && passed < self.pace * 2.0;
            // after a pause he simply goes on
            self.pace = if even { mix(self.pace, passed, 0.1) } else { passed.clamp(0.001, 0.1) };
            let pointer = ui.input(|i| i.pointer.latest_pos());
            let moved = match (pointer, self.pointer) {
                (Some(a), Some(b)) => (a - b).length(),
                _ => 0.0,
            };
            self.pointer = pointer;
            if moved > 0.0 {
                self.pointer_for = 4.0;
            }
            let held = ui.input(|i| i.pointer.press_origin()).filter(|_| resp.dragged());
            let mut senses = Senses {
                pointer: pointer.map(to_sheet),
                stroked: if resp.hovered() && !resp.is_pointer_button_down_on() { moved } else { 0.0 },
                clicked: resp.clicked(),
                pulled: held.zip(pointer).map(|(a, b)| {
                    let by = (b - a) / scale;
                    (to_sheet(a), [by.x, by.y])
                }),
                awake: moved > 0.0 || ui.input(|i| !i.events.is_empty()),
                working,
                file_above: ui.input(|i| !i.raw.hovered_files.is_empty()),
            };
            // springs need small steps
            let steps = (self.pace * 240.0).ceil();
            for _ in 0..steps as usize {
                self.update(self.pace / steps, &senses);
                senses.clicked = false;
                senses.stroked = 0.0;
            }
        }

        // twice the size on screen, so that characters stay crisp when stretched
        let width = WIDE * scale * 2.0;
        let made_for = width * ui.ctx().pixels_per_point();
        let ready = self.glyphs.take().filter(|g| g.0 == made_for).unwrap_or_else(|| {
            let (image, glyphs) = Glyphs::bake(ui.ctx(), width);
            (made_for, glyphs, ui.ctx().load_texture("slobby", image, TextureOptions::LINEAR))
        });
        let mesh = self.paint(t, &ready.1, ready.2.id(), origin, scale);
        ui.painter().add(mesh);
        self.glyphs = Some(ready);

        if alive {
            // as smooth as the screen allows, calmer when nobody looks
            if self.asleep || !ui.input(|i| i.focused) {
                ui.ctx().request_repaint_after(Duration::from_millis(33));
            } else {
                ui.ctx().request_repaint();
            }
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    const DT: f32 = 1.0 / 60.0;
    const CANVAS: [usize; 2] = [284, 240];
    const SCALE: f32 = 170.0 / SHEET;

    fn mascot() -> Mascot {
        let mut m = Mascot::new();
        m.rng = SinRng::new(7.0);
        m
    }
    fn run(m: &mut Mascot, seconds: f32, s: Senses) {
        for _ in 0..(seconds / DT) as usize {
            m.update(DT, &s);
        }
    }
    fn glyphs() -> (egui::ColorImage, Glyphs) {
        let mut out = None;
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| out = Some(Glyphs::bake(ui.ctx(), WIDE * SCALE * 4.0)))
            .textures_delta
            .clear();
        out.unwrap()
    }
    fn paint(m: &mut Mascot, t: &Theme, g: &Glyphs, zoom: f32) -> Mesh {
        let k = zoom * SCALE;
        m.paint(t, g, TextureId::default(), pos2(142.0 * zoom - FEET[0] * k, 208.0 * zoom - 1180.0 * k), k)
    }

    #[test]
    fn poking_ends_in_a_splat_and_he_forgives() {
        let mut m = mascot();
        let poke = Senses { clicked: true, awake: true, ..Default::default() };
        let mut seen = Vec::new();
        for _ in 0..12 {
            m.update(DT, &poke);
            seen.push(m.feeling.unwrap().0);
            if m.act.is_some_and(|a| a.0 == Act::Splat) {
                break;
            }
            run(&mut m, 0.15, Senses::default());
        }
        assert_ne!(seen[0], Mood::Angry);
        assert!(seen.contains(&Mood::Bored) && seen.contains(&Mood::Angry), "{seen:?}");
        assert_eq!(seen.last(), Some(&Mood::Baffled));
        run(&mut m, 5.0, Senses::default());
        assert_ne!(m.mood.0, Mood::Angry);
        // single pokes with pauses never anger him
        for _ in 0..10 {
            m.update(DT, &poke);
            assert_ne!(m.feeling.unwrap().0, Mood::Angry);
            run(&mut m, 2.5, Senses::default());
        }
    }

    #[test]
    fn jumps_and_splats_fit_the_canvas() {
        for act in [Act::Hop, Act::Splat, Act::Wave, Act::Melt, Act::Yawn, Act::Dance] {
            let mut m = mascot();
            m.start(act);
            for _ in 0..(act.seconds() / DT) as usize {
                m.update(DT, &Senses::default());
                let pose = m.pose();
                for p in rig().corners.iter().map(|c| pose.warp(c.at)) {
                    let (x, y) = (142.0 + (p[0] - FEET[0]) * SCALE, 208.0 + (p[1] - 1180.0) * SCALE);
                    // the panel is 400 points wide, which is 316 at this scale
                    assert!((-16.0..300.0).contains(&x) && (0.0..240.0).contains(&y), "{act:?} reaches {x} {y}");
                }
            }
        }
    }

    #[test]
    fn frames_leave_nothing_behind() {
        let (_, g) = glyphs();
        let t = &crate::theme::THEMES[0];
        let mut m = mascot();
        let first = paint(&mut m, t, &g, 1.0).vertices;
        for _ in 0..30 {
            paint(&mut m, t, &g, 1.0);
        }
        assert!(paint(&mut m, t, &g, 1.0).vertices == first);
    }

    #[test]
    fn falls_asleep_alone_and_wakes_up() {
        let mut m = mascot();
        run(&mut m, 85.0, Senses::default());
        assert!(m.asleep);
        m.update(DT, &Senses { awake: true, ..Default::default() });
        assert!(!m.asleep);
        assert_eq!(m.mood.0, Mood::Alarm);
    }

    #[test]
    fn hears_the_pointer_through_egui() {
        let ctx = egui::Context::default();
        let mut m = mascot();
        let t = crate::theme::THEMES[0];
        let mut clock = 1.0;
        let mut frame = |m: &mut Mascot, events: Vec<egui::Event>| {
            clock += 0.02;
            let input = egui::RawInput { time: Some(clock), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                m.show(ui, &t, vec2(200.0, 170.0), true, false);
            });
            out.textures_delta.clear();
        };
        let to = |x: f32, y: f32| egui::Event::PointerMoved(pos2(x, y));
        let button = |x: f32, y: f32, pressed: bool| egui::Event::PointerButton {
            pos: pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut m, vec![]);
        frame(&mut m, vec![to(100.0, 100.0)]);
        frame(&mut m, vec![button(100.0, 100.0, true)]);
        frame(&mut m, vec![button(100.0, 100.0, false)]);
        assert!(m.temper > 0.9, "a click is a poke");
        frame(&mut m, vec![button(100.0, 100.0, true)]);
        for i in 0..20 {
            frame(&mut m, vec![to(100.0 + i as f32 * 5.0, 100.0)]);
        }
        assert!(m.was_held && m.pull[0].x > 60.0, "dragging stretches him");
        frame(&mut m, vec![button(195.0, 100.0, false)]);
        for _ in 0..200 {
            frame(&mut m, vec![]);
        }
        assert!(!m.was_held && m.pull[0].x.abs() < 10.0, "he springs back");
        assert!(m.temper < 1.0, "dragging is not a poke");
    }

    #[test]
    fn stroking_wins_him_over() {
        let mut m = mascot();
        run(&mut m, 1.5, Senses { stroked: 14.0, awake: true, ..Default::default() });
        assert_eq!(m.mood.0, Mood::Love);
    }

    #[test]
    fn stays_whole_through_anything() {
        let mut m = mascot();
        let (_, g) = glyphs();
        let calm = paint(&mut m, &crate::theme::THEMES[0], &g, 1.0).vertices.len();
        for i in 0..1500 {
            let mut s = Senses { awake: true, ..Default::default() };
            match m.rng.randint(0, 9) {
                0 | 1 => s.clicked = true,
                2 => s.pulled = Some(([700.0, 400.0], [3000.0, -2000.0])),
                3 => s.working = true,
                4 => s.file_above = true,
                5 => {
                    let cue = m.pick(&[Cue::Loaded, Cue::Cleared, Cue::Exported, Cue::Failed, Cue::Restyled]);
                    m.react(cue);
                }
                _ => {}
            }
            run(&mut m, 0.1, s);
            if i % 10 == 0 {
                let mesh = paint(&mut m, &crate::theme::THEMES[0], &g, 1.0);
                let now = mesh.vertices.len();
                assert!(now > calm * 3 / 4 && now < calm * 3 / 2, "{now} of {calm} corners at step {i}");
                assert!(mesh.vertices.iter().all(|v| v.pos.x.abs() < 900.0 && v.pos.y.abs() < 1500.0), "step {i}");
            }
        }
    }

    /// Draws moods and motions into shots/slobby.png: `cargo test slobby_sheet -- --ignored`.
    #[test]
    #[ignore = "writes a picture for review"]
    fn slobby_sheet() {
        use Mood::*;
        let mut shots: Vec<(usize, Mascot)> = Vec::new();
        for mood in [Smirk, Curious, Focus, Laugh, Alarm, Wink, Bored, Sleep, Baffled, Angry, Sad, Love, Squint] {
            let mut m = mascot();
            m.feel(mood, 9.0);
            run(&mut m, 1.4, Senses::default());
            shots.push((0, m));
        }
        let mut film = |theme: usize, start: &dyn Fn(&mut Mascot), s: Senses, times: &[f32]| {
            for at in times {
                let mut m = mascot();
                start(&mut m);
                run(&mut m, *at, s);
                shots.push((theme, m));
            }
        };
        let calm = Senses::default();
        film(0, &|m| m.start(Act::Hop), calm, &[0.15, 0.3, 0.45, 0.6, 0.75]);
        film(0, &|m| m.start(Act::Wave), calm, &[0.2, 0.6, 1.0]);
        film(0, &|m| m.start(Act::Melt), calm, &[1.0, 2.6]);
        film(0, &|m| m.start(Act::Yawn), calm, &[0.9]);
        film(0, &|m| m.start(Act::Spell), calm, &[0.6, 1.1]);
        film(0, &|m| m.start(Act::Dance), calm, &[0.6, 1.0]);
        film(
            0,
            &|m| {
                m.temper = 9.0;
                m.poke();
            },
            calm,
            &[0.1, 0.35, 0.9, 1.4],
        );
        for by in [[500.0, -300.0], [-400.0, 200.0]] {
            film(0, &|_| {}, Senses { pulled: Some(([700.0, 500.0], by)), ..calm }, &[0.6]);
        }
        film(0, &|m| m.asleep = true, calm, &[4.0]);
        film(0, &|_| {}, Senses { working: true, ..calm }, &[2.0]);
        film(0, &|_| {}, Senses { file_above: true, ..calm }, &[1.0]);
        for theme in 1..5 {
            film(theme, &|_| {}, calm, &[1.0]);
        }
        let (atlas, g) = glyphs();
        let (cols, [w, h]) = (7, CANVAS.map(|v| v as u32 * 2));
        let mut sheet = image::RgbaImage::new(cols * w, (shots.len() as u32).div_ceil(cols) * h);
        for (i, (theme, m)) in shots.iter_mut().enumerate() {
            let t = &crate::theme::THEMES[*theme];
            let corner = [i as u32 % cols * w, i as u32 / cols * h];
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                let p = t.panel;
                sheet.put_pixel(corner[0] + x, corner[1] + y, image::Rgba([p.r(), p.g(), p.b(), 255]));
            }
            draw(&paint(m, t, &g, 2.0), &atlas, &mut sheet, corner, [w, h]);
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shots");
        std::fs::create_dir_all(&dir).unwrap();
        sheet.save(dir.join("slobby.png")).unwrap();
        let start = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(paint(&mut shots[0].1, &crate::theme::THEMES[0], &g, 1.0));
        }
        println!("{:.3} ms per frame", start.elapsed().as_secs_f64() * 5.0);
    }

    /// What the graphics card does with the mesh.
    fn draw(mesh: &Mesh, atlas: &egui::ColorImage, out: &mut image::RgbaImage, corner: [u32; 2], size: [u32; 2]) {
        let [aw, ah] = atlas.resolution();
        let texel = |x: f32, y: f32| {
            let (x, y) = ((x * aw as f32 - 0.5).max(0.0), (y * ah as f32 - 0.5).max(0.0));
            let at = |i: usize, j: usize| {
                atlas.pixels()[(y as usize + j).min(ah - 1) * aw + (x as usize + i).min(aw - 1)].a() as f32 / 255.0
            };
            mix(mix(at(0, 0), at(1, 0), x.fract()), mix(at(0, 1), at(1, 1), x.fract()), y.fract())
        };
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            let area = (b.pos - a.pos).rot90().dot(c.pos - a.pos);
            let bounds = egui::Rect::from_points(&[a.pos, b.pos, c.pos]);
            for y in bounds.top().max(0.0) as u32..(bounds.bottom().max(0.0).ceil() as u32).min(size[1]) {
                for x in bounds.left().max(0.0) as u32..(bounds.right().max(0.0).ceil() as u32).min(size[0]) {
                    let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let v = (p - a.pos).rot90().dot(c.pos - a.pos) / area;
                    let w = (b.pos - a.pos).rot90().dot(p - a.pos) / area;
                    if v < 0.0 || w <= 0.0 || v + w > 1.0 {
                        continue;
                    }
                    let uv = a.uv + (b.uv - a.uv) * v + (c.uv - a.uv) * w;
                    let k = texel(uv.x, uv.y);
                    let under = 1.0 - a.color.a() as f32 / 255.0 * k;
                    let px = out.get_pixel_mut(corner[0] + x, corner[1] + y);
                    for (o, c) in px.0.iter_mut().zip([a.color.r(), a.color.g(), a.color.b()]) {
                        *o = (*o as f32 * under + c as f32 * k).min(255.0) as u8;
                    }
                }
            }
        }
    }
}
