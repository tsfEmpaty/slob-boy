//! Regenerates the app icon files in assets/icon/: `cargo run --example make_icon`.
//!
//! Large sizes show Slobby made of characters, as he is in the app. Characters
//! blur when small, so small sizes use a compact mark with bigger features and
//! three loose pixels.

#[allow(dead_code)]
#[path = "../src/glyphs.rs"]
mod glyphs;
#[allow(dead_code)]
#[path = "../src/mascot_data.rs"]
mod mascot_data;
#[allow(dead_code)]
#[path = "../src/raster.rs"]
mod raster;

use eframe::egui::{self, pos2, Color32, Mesh};
use glyphs::{Glyphs, Shape};
use image::{Rgba, RgbaImage};
use mascot_data as art;
use raster::{square, Layer, P};
use std::io::Write;

const TILE: [f32; 3] = [13.0, 15.0, 20.0];
const RIM: [f32; 3] = [42.0, 50.0, 60.0];
const CREAM: [f32; 3] = [252.0, 245.0, 231.0];
const INK: [f32; 3] = [9.0, 11.0, 16.0];
const SLATE: [f32; 3] = [100.0, 107.0, 122.0];
const BLUE: [f32; 3] = [134.0, 169.0, 208.0];
/// How strongly the body shines behind the characters.
const GLOW: f32 = 0.4;

/// The compact mark, in tenths of a unit on a 500 x 540 sheet.
#[rustfmt::skip]
mod compact {
    pub const BODY: &[i16] = &[3324,4739,3258,4763,3173,4777,3077,4777,2981,4764,2926,4749,2862,4723,2804,4691,2700,4625,2653,4602,2610,4585,2557,4568,2507,4558,2445,4552,2385,4551,2339,4555,2289,4563,2234,4579,2183,4598,2096,4641,1924,4749,1855,4780,1795,4800,1713,4818,1624,4828,1536,4828,1458,4817,1371,4794,1330,4775,1299,4756,1271,4734,1247,4708,1227,4677,1217,4648,1211,4614,1211,4586,1216,4551,1226,4521,1251,4476,1322,4397,1333,4378,1341,4358,1344,4327,1339,4305,1324,4281,1302,4263,1275,4251,1251,4245,1215,4243,1180,4246,1099,4264,944,4319,865,4341,785,4352,696,4350,651,4344,611,4334,568,4317,528,4297,498,4277,467,4248,439,4216,420,4185,401,4144,390,4105,383,4063,383,4017,389,3974,402,3927,419,3884,441,3846,467,3812,500,3775,569,3714,628,3673,812,3556,885,3500,924,3459,950,3425,970,3385,984,3339,987,3305,982,3263,971,3224,950,3185,928,3157,903,3132,791,3044,739,2996,688,2927,660,2864,650,2825,644,2782,644,2737,649,2694,657,2652,670,2615,690,2565,714,2519,766,2441,830,2365,921,2276,1026,2191,1116,2131,1261,2046,1403,1979,1667,1872,1753,1828,1805,1790,1849,1744,1879,1694,1895,1640,1898,1596,1891,1554,1875,1510,1848,1467,1813,1432,1773,1402,1727,1378,1675,1360,1634,1351,1582,1344,1536,1343,1483,1348,1376,1371,1227,1422,1164,1439,1104,1449,1035,1450,997,1447,955,1439,881,1414,825,1380,769,1326,743,1292,722,1253,707,1208,698,1166,695,1124,698,1074,708,1023,722,977,743,929,769,884,798,843,835,800,875,760,924,719,970,685,1026,651,1107,612,1211,576,1309,555,1416,544,1526,548,1633,562,1736,589,1843,632,1940,684,2001,724,2086,789,2184,881,2247,948,2328,1047,2414,1171,2526,1349,2552,1373,2578,1382,2606,1379,2618,1373,2634,1359,2651,1336,2710,1235,2764,1159,2825,1090,2882,1047,2921,1025,2956,1011,2988,1002,3030,996,3063,995,3096,999,3129,1006,3166,1019,3199,1036,3232,1063,3260,1095,3282,1133,3294,1170,3299,1206,3298,1253,3289,1295,3275,1330,3256,1361,3230,1395,3203,1419,3168,1443,3136,1461,3005,1520,2974,1540,2952,1560,2930,1594,2922,1626,2925,1660,2930,1675,2942,1692,2965,1710,3001,1724,3036,1730,3085,1732,3160,1725,3361,1686,3456,1672,3585,1671,3673,1682,3721,1694,3766,1709,3814,1731,3858,1757,3897,1788,3927,1818,3959,1856,3982,1893,4010,1955,4026,2019,4030,2095,4023,2168,4007,2232,3980,2305,3951,2366,3880,2495,3838,2593,3826,2640,3822,2685,3824,2722,3834,2761,3854,2801,3881,2834,3913,2862,3953,2882,3991,2894,4026,2900,4184,2910,4263,2922,4338,2947,4371,2964,4406,2989,4438,3017,4466,3049,4490,3085,4506,3119,4517,3158,4524,3209,4524,3260,4518,3302,4498,3363,4466,3421,4421,3476,4366,3521,4310,3555,4255,3580,4061,3636,3974,3669,3935,3690,3899,3714,3867,3742,3843,3768,3817,3802,3796,3841,3780,3885,3763,3949,3757,4005,3755,4204,3748,4235,3731,4247,3705,4252,3487,4259,3463,4267,3446,4280,3428,4313,3423,4354,3430,4385,3458,4457,3469,4497,3471,4545,3465,4590,3447,4632,3412,4677,3375,4710];
    pub const FACE: [&[i16]; 3] = [
        &[2779,3196,2742,3182,2703,3162,2667,3139,2629,3106,2600,3075,2571,3034,2545,2990,2520,2935,2507,2898,2493,2842,2482,2774,2477,2715,2477,2655,2482,2596,2491,2536,2504,2478,2515,2440,2538,2383,2565,2330,2591,2286,2624,2239,2657,2202,2693,2168,2732,2137,2774,2109,2814,2089,2850,2075,2897,2063,2952,2056,3000,2056,3044,2061,3091,2074,3134,2091,3178,2117,3218,2147,3248,2177,3280,2215,3304,2251,3328,2297,3346,2339,3361,2384,3375,2450,3381,2495,3384,2545,3382,2605,3377,2663,3367,2723,3356,2771,3341,2816,3315,2880,3292,2927,3262,2977,3233,3018,3201,3056,3171,3086,3133,3118,3092,3147,3054,3169,3011,3186,2965,3200,2924,3208,2875,3210,2827,3207],
        &[2228,2653,2212,2717,2188,2792,2161,2856,2130,2915,2094,2969,2064,3009,2021,3057,1986,3091,1941,3126,1899,3154,1853,3178,1802,3197,1748,3213,1705,3220,1655,3223,1615,3222,1559,3216,1511,3204,1467,3188,1420,3165,1383,3142,1327,3098,1302,3073,1271,3034,1247,2998,1223,2952,1206,2909,1191,2863,1182,2823,1174,2763,1170,2696,1165,2681,1143,2651,1138,2625,1143,2599,1152,2587,1167,2582,1195,2580,1865,2577,2209,2566,2221,2569,2226,2573,2232,2587,2233,2605],
        &[1701,3585,1706,3560,1718,3543,1738,3534,1765,3531,1855,3532,1944,3528,2024,3518,2143,3498,2342,3457,2712,3377,2890,3335,3096,3281,3114,3280,3130,3285,3139,3296,3144,3311,3145,3361,3138,3423,3127,3472,3109,3524,3086,3572,3048,3633,3018,3673,2975,3720,2938,3754,2887,3792,2826,3831,2768,3863,2712,3887,2653,3908,2575,3931,2503,3948,2444,3958,2345,3968,2225,3969,2145,3960,2087,3948,2032,3933,1982,3914,1934,3891,1896,3869,1855,3840,1812,3803,1771,3754,1742,3713,1719,3666,1705,3620],
    ];
    pub const LIGHTS: [&[i16]; 3] = [&[3205,2515,2985,2515,2985,2305,3205,2305], &[1565,2895,1355,2895,1355,2695,1565,2695], &[2726,3649,2688,3439,2916,3397,2955,3608]];
}

fn points(v: &[i16]) -> Vec<P> {
    let v: Vec<P> = v.as_chunks::<2>().0.iter().map(|p| [p[0] as f32 / 10.0, p[1] as f32 / 10.0]).collect();
    // one winding everywhere
    let area: f32 = (0..v.len()).map(|i| (v[i], v[(i + 1) % v.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    if area < 0.0 {
        v.into_iter().rev().collect()
    } else {
        v
    }
}

struct Canvas {
    size: usize,
    px: Vec<[f32; 4]>,
    origin: P,
    scale: f32,
}

impl Canvas {
    fn cover(&self, polygons: &[Vec<P>]) -> Vec<f32> {
        let mut layer = Layer::new(self.size, self.size);
        for p in polygons {
            let at = |p: &P| [self.origin[0] + p[0] * self.scale, self.origin[1] + p[1] * self.scale];
            layer.fill(&p.iter().map(at).collect::<Vec<_>>());
        }
        layer.finish();
        layer.cover
    }
    /// Lays a colour over the icon, chosen pixel by pixel.
    fn paint(&mut self, cover: &[f32], colour: impl Fn(usize) -> [f32; 3]) {
        for (i, (px, a)) in self.px.iter_mut().zip(cover).enumerate() {
            let alpha = a + px[3] * (1.0 - a);
            if alpha > 0.0 {
                let c = colour(i);
                for k in 0..3 {
                    px[k] = (c[k] * a + px[k] * px[3] * (1.0 - a)) / alpha;
                }
            }
            px[3] = alpha;
        }
    }
    fn paint_inside(&mut self, polygons: &[Vec<P>], c: [f32; 3], inside: &[f32]) -> Vec<f32> {
        let mut cover = self.cover(polygons);
        cover.iter_mut().zip(inside).for_each(|(a, b)| *a = a.min(*b));
        self.paint(&cover, |_| c);
        cover
    }
    /// Fills `shape` with characters `wide` pixels wide.
    fn write(&mut self, shape: &[f32], wide: usize, colour: impl Fn(P) -> [f32; 3]) {
        let mut baked = None;
        let ctx = egui::Context::default();
        ctx.run_ui(Default::default(), |ui| baked = Some(Glyphs::bake(ui.ctx(), wide as f32))).textures_delta.clear();
        let (atlas, glyphs) = baked.unwrap();
        let high = (wide as f32 * glyphs::TALL).round() as usize;
        let start = [wide, high].map(|n| self.size / 2 % n);
        let mut text = vec![0.0; shape.len()];
        let mut colours = vec![CREAM; shape.len()];
        for (left, top) in (start[1]..self.size - high)
            .step_by(high)
            .flat_map(|y| (start[0]..self.size - wide).step_by(wide).map(move |x| (x, y)))
        {
            let mut cover: Shape = [0.0; glyphs::COLS * glyphs::ROWS];
            let mut count = cover;
            for (x, y) in (0..high).flat_map(|y| (0..wide).map(move |x| (x, y))) {
                let part = y * glyphs::ROWS / high * glyphs::COLS + x * glyphs::COLS / wide;
                cover[part] += shape[(top + y) * self.size + left + x];
                count[part] += 1.0;
            }
            cover.iter_mut().zip(count).for_each(|(c, n)| *c /= n);
            if cover.iter().sum::<f32>() < 0.06 * cover.len() as f32 {
                continue;
            }
            let middle = [left as f32 + wide as f32 / 2.0, top as f32 + high as f32 / 2.0];
            let middle: P = std::array::from_fn(|k| (middle[k] - self.origin[k]) / self.scale);
            let glyph = if cover.iter().all(|c| *c > 0.93) {
                // from lit to shaded, a little uneven
                let far = (middle[0] - 400.0).hypot(middle[1] - 520.0) / 1000.0;
                let uneven = ((left * 7 + top * 13) % 11) as f32 / 11.0 - 0.5;
                let ramp = b"@@@88%%&#S*";
                ramp[((far + uneven * 0.18).max(0.0) * 1.25 * ramp.len() as f32).min(ramp.len() as f32 - 1.0) as usize]
            } else {
                glyphs.nearest(&cover)
            };
            let mut quad = Mesh::default();
            glyphs.put(&mut quad, glyph, [pos2(0.0, 0.0); 4], Color32::WHITE);
            let [aw, ah] = atlas.resolution();
            let uv = quad.vertices[0].uv;
            let from = [(uv.x * aw as f32).round() as usize, (uv.y * ah as f32).round() as usize];
            for (x, y) in (0..high).flat_map(|y| (0..wide).map(move |x| (x, y))) {
                let i = (top + y) * self.size + left + x;
                text[i] = atlas.pixels()[(from[1] + y) * aw + from[0] + x].a() as f32 / 255.0;
                colours[i] = colour(middle);
            }
        }
        self.paint(&text, |i| colours[i]);
    }
    /// Places `middle` of a sheet in the middle of the icon, `size` units to `share` of it.
    fn frame(&mut self, middle: P, size: f32, share: f32) {
        self.scale = self.size as f32 * share / size;
        self.origin = middle.map(|m| self.size as f32 / 2.0 - m * self.scale);
    }
}

fn rounded_square(size: f32, margin: f32, r: f32) -> Vec<P> {
    let (lo, hi) = (margin + r, size - margin - r);
    let corners = [(hi, hi, 0.0), (lo, hi, 0.25), (lo, lo, 0.5), (hi, lo, 0.75)];
    let arc = |(x, y, from): (f32, f32, f32)| {
        (0..=32).map(move |i| {
            let a = (from + i as f32 / 128.0) * std::f32::consts::TAU;
            [x + a.cos() * r, y + a.sin() * r]
        })
    };
    corners.into_iter().flat_map(arc).collect()
}

/// 16 x 16 needs every pixel placed by hand.
const TINY: [&str; 16] = [
    "                ",
    "  ooooo         ",
    " ooooooo        ",
    " oo   ooo oo    ",
    "       ooooo    ",
    " o   ooooooooo  ",
    "    oooooo  oo  ",
    "   ooooo   oooo ",
    "   o   oo   ooo ",
    "   oo  oo  oooo ",
    "  oooooooooooo  ",
    " oooo      ooo  ",
    " oooooo   oobb  ",
    "  ooooooooo b b ",
    " oooo oo oo  b  ",
    "                ",
];

/// Without a width for the characters he is drawn as the compact mark.
fn draw(size: u32, wide: Option<usize>) -> RgbaImage {
    let s = size as f32;
    let mut c =
        Canvas { size: size as usize, px: vec![[0.0; 4]; (size * size) as usize], origin: [0.0; 2], scale: 1.0 };
    let margin = if wide.is_none() { 0.0 } else { s * 0.04 };
    c.paint(&c.cover(&[rounded_square(s, margin, s * 0.21)]), |_| RIM);
    let rim = if size == 16 { 0.0 } else { (s / 128.0).max(0.6) };
    let tile = c.cover(&[rounded_square(s, margin + rim, s * 0.21 - rim)]);
    c.paint(&tile, |_| TILE);
    if size == 16 {
        for (px, mark) in c.px.iter_mut().zip(TINY.iter().flat_map(|row| row.chars())) {
            match mark {
                'o' => *px = [CREAM[0], CREAM[1], CREAM[2], 1.0],
                'b' => *px = [BLUE[0], BLUE[1], BLUE[2], 1.0],
                _ => {}
            }
        }
    } else if let Some(wide) = wide {
        c.frame([630.0, 640.0], 1070.0, 0.8);
        let body = c.cover(&[points(&art::BODY), points(&art::DROPLET)]);
        let face = c.cover(&art::SMIRK.parts.each_ref().map(|p| points(p)));
        let mut lights: Vec<Vec<P>> = art::SMIRK.teeth.iter().map(|t| points(t)).collect();
        for g in art::SMIRK.glints.map(|g| g.map(|v| v as f32 / 10.0)) {
            lights.push(square([g[0], g[1]], g[2], g[3].to_radians()).to_vec());
        }
        let lights = c.cover(&lights);
        let skin: Vec<f32> = body.iter().zip(&face).map(|(b, f)| b * (1.0 - f)).collect();
        let marks: Vec<_> = art::cells().collect();
        let colour = |p: P| {
            let inside = |q: &[P; 4]| (q[0][0]..q[2][0]).contains(&p[0]) && (q[0][1]..q[2][1]).contains(&p[1]);
            match marks.iter().find(|(q, _)| inside(q)) {
                Some((_, 'B')) => BLUE,
                Some(_) => SLATE,
                None => CREAM,
            }
        };
        // the glow behind the characters keeps the outline sharp at every size
        let (origin, scale, n) = (c.origin, c.scale, c.size);
        let glow: Vec<f32> = skin.iter().map(|a| a * GLOW).collect();
        c.paint(&glow, |i| colour([((i % n) as f32 - origin[0]) / scale, ((i / n) as f32 - origin[1]) / scale]));
        c.write(&skin, wide, colour);
        c.paint(&lights, |_| CREAM);
        c.paint(&c.cover(&art::LOOSE.map(|p| square(p, 42.0, 0.0).to_vec())), |_| BLUE);
    } else {
        c.frame([245.0, 270.0], 440.0, 0.92);
        let droplet = square([66.0, 176.0], 34.0, 0.0).to_vec();
        let body = c.paint_inside(&[points(compact::BODY), droplet], CREAM, &tile);
        let face = c.paint_inside(&compact::FACE.map(points), INK, &body);
        c.paint_inside(&compact::LIGHTS.map(points), CREAM, &face);
        let pixels = [[353.6, 407.0], [421.5, 406.5], [389.5, 460.5]].map(|p| square(p, 36.0, 0.0).to_vec());
        c.paint_inside(&pixels, BLUE, &tile);
    }
    RgbaImage::from_fn(size, size, |x, y| {
        let [r, g, b, a] = c.px[(y * size + x) as usize];
        Rgba([r, g, b, a * 255.0].map(|v| v.round() as u8))
    })
}

fn icon(size: u32) -> RgbaImage {
    match size {
        512 => draw(512, Some(12)),
        256 => draw(256, Some(7)),
        // fewer and larger characters, smoothed
        128 => image::imageops::thumbnail(&draw(512, Some(24)), 128, 128),
        _ => draw(size, None),
    }
}

fn png_bytes(img: &RgbaImage) -> Vec<u8> {
    let mut v = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png).unwrap();
    v
}

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("icon");
    std::fs::create_dir_all(&dir).unwrap();
    icon(512).save(dir.join("icon.png")).unwrap();
    for n in [32u32, 64, 128, 256] {
        icon(n).save(dir.join(format!("{n}x{n}.png"))).unwrap();
    }
    let sizes = [16u32, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&n| png_bytes(&icon(n))).collect();
    let mut ico = Vec::new();
    ico.write_all(&0u16.to_le_bytes()).unwrap();
    ico.write_all(&1u16.to_le_bytes()).unwrap();
    ico.write_all(&(sizes.len() as u16).to_le_bytes()).unwrap();
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (i, &n) in sizes.iter().enumerate() {
        let b = if n >= 256 { 0u8 } else { n as u8 };
        ico.extend_from_slice(&[b, b, 0, 0]);
        ico.write_all(&1u16.to_le_bytes()).unwrap();
        ico.write_all(&32u16.to_le_bytes()).unwrap();
        ico.write_all(&(pngs[i].len() as u32).to_le_bytes()).unwrap();
        ico.write_all(&offset.to_le_bytes()).unwrap();
        offset += pngs[i].len() as u32;
    }
    for p in &pngs {
        ico.extend_from_slice(p);
    }
    std::fs::write(dir.join("icon.ico"), ico).unwrap();
    println!("icons written to {}", dir.display());
}
