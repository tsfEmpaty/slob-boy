//! Palette library: built-in palettes, palettes saved by the user, palettes
//! generated from the loaded media ("Source"), plus JSON import/export.

use crate::palettes_data::BUILTIN;
use crate::util::{config_dir, hex, luma, parse_hex, Rng};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub id: String,
    pub category: String,
    pub name: String,
    pub colors: Vec<Rgb>,
    pub user: bool,
}

pub fn make_id(category: &str, name: &str) -> String {
    let norm = |s: &str| s.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
    format!("{}-{}", norm(category), norm(name))
}

/// The palette file format shared with the original app.
#[derive(Serialize, Deserialize)]
struct PaletteFile {
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    color_count: Option<usize>,
    colors: Vec<PaletteColor>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum PaletteColor {
    Rgb {
        r: u8,
        g: u8,
        b: u8,
        #[serde(default)]
        percentage: Option<f64>,
    },
    Hex(String),
}

pub fn parse_palette_json(text: &str, fallback_name: &str) -> Result<Palette, String> {
    let f: PaletteFile = serde_json::from_str(text).map_err(|e| format!("Not a palette file: {e}"))?;
    let mut colors = Vec::new();
    for c in f.colors {
        match c {
            PaletteColor::Rgb { r, g, b, .. } => colors.push([r, g, b]),
            PaletteColor::Hex(h) => colors.push(parse_hex(&h).ok_or_else(|| format!("Bad colour {h}"))?),
        }
    }
    if colors.is_empty() {
        return Err("The palette has no colours".into());
    }
    colors.truncate(255);
    let category = f.category.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Uncategorized".into());
    let name = f.name.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| fallback_name.to_string());
    Ok(Palette { id: make_id(&category, &name), category, name, colors, user: true })
}

pub fn palette_to_json(p: &Palette) -> String {
    let n = p.colors.len().max(1) as f64;
    let f = PaletteFile {
        category: Some(p.category.clone()),
        name: Some(p.name.clone()),
        color_count: Some(p.colors.len()),
        colors: p
            .colors
            .iter()
            .map(|c| PaletteColor::Rgb { r: c[0], g: c[1], b: c[2], percentage: Some(100.0 / n) })
            .collect(),
    };
    serde_json::to_string_pretty(&f).unwrap_or_default()
}

pub struct PaletteLibrary {
    pub palettes: Vec<Palette>,
}

fn user_palette_dir() -> PathBuf {
    let d = config_dir().join("palettes");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl PaletteLibrary {
    pub fn load() -> Self {
        let mut palettes: Vec<Palette> = BUILTIN
            .iter()
            .map(|(cat, name, cols)| Palette {
                id: make_id(cat, name),
                category: cat.to_string(),
                name: name.to_string(),
                colors: cols.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect(),
                user: false,
            })
            .collect();
        if let Ok(rd) = std::fs::read_dir(user_palette_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().map(|x| x.eq_ignore_ascii_case("json")).unwrap_or(false) {
                    if let Ok(t) = std::fs::read_to_string(&p) {
                        if let Ok(pal) = parse_palette_json(&t, &crate::util::file_stem(&p)) {
                            if !palettes.iter().any(|q| q.id == pal.id) {
                                palettes.push(pal);
                            }
                        }
                    }
                }
            }
        }
        PaletteLibrary { palettes }
    }

    /// Monochrome, Source (when present), a divider, then the rest alphabetically.
    pub fn categories(&self) -> Vec<String> {
        let mut cats: Vec<String> = Vec::new();
        for p in &self.palettes {
            if !cats.contains(&p.category) {
                cats.push(p.category.clone());
            }
        }
        cats.sort();
        let mut out = vec!["Monochrome".to_string()];
        if cats.iter().any(|c| c == "Source") {
            out.push("Source".into());
        }
        out.push("---".into());
        for c in cats {
            if c != "Monochrome" && c != "Source" {
                out.push(c);
            }
        }
        out
    }

    pub fn in_category(&self, cat: &str) -> Vec<&Palette> {
        let mut v: Vec<&Palette> = self.palettes.iter().filter(|p| p.category == cat).collect();
        if cat != "Source" {
            v.sort_by_key(|a| a.name.to_lowercase());
        }
        v
    }

    pub fn get(&self, id: &str) -> Option<&Palette> {
        self.palettes.iter().find(|p| p.id == id)
    }

    pub fn set_source(&mut self, list: Vec<Palette>) {
        self.palettes.retain(|p| p.category != "Source");
        self.palettes.extend(list);
    }

    /// Save a palette into the user library (replacing one with the same id).
    pub fn save_user(&mut self, mut p: Palette) -> Result<(), String> {
        p.user = true;
        p.id = make_id(&p.category, &p.name);
        let safe: String =
            p.id.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let path = user_palette_dir().join(format!("{safe}.json"));
        std::fs::write(&path, palette_to_json(&p)).map_err(|e| e.to_string())?;
        self.palettes.retain(|q| q.id != p.id || !q.user);
        if !self.palettes.iter().any(|q| q.id == p.id) {
            self.palettes.push(p);
        }
        Ok(())
    }
}

/// Result of a bulk import.
#[derive(Default)]
pub struct ImportReport {
    pub imported: usize,
    pub failed: Vec<(String, String)>,
}

pub fn import_folder(lib: &mut PaletteLibrary, dir: &Path, recursive: bool) -> ImportReport {
    let mut rep = ImportReport::default();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if recursive {
                    stack.push(p);
                }
                continue;
            }
            if !p.extension().map(|x| x.eq_ignore_ascii_case("json")).unwrap_or(false) {
                continue;
            }
            let name = crate::util::file_stem(&p);
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| parse_palette_json(&t, &name)) {
                Ok(pal) => match lib.save_user(pal) {
                    Ok(()) => rep.imported += 1,
                    Err(e) => rep.failed.push((p.display().to_string(), e)),
                },
                Err(e) => rep.failed.push((p.display().to_string(), e)),
            }
        }
    }
    rep
}

pub fn import_zip(lib: &mut PaletteLibrary, zip_path: &Path, recursive: bool) -> ImportReport {
    let mut rep = ImportReport::default();
    let file = match std::fs::File::open(zip_path) {
        Ok(f) => f,
        Err(e) => {
            rep.failed.push((zip_path.display().to_string(), e.to_string()));
            return rep;
        }
    };
    let mut z = match zip::ZipArchive::new(file) {
        Ok(z) => z,
        Err(e) => {
            rep.failed.push((zip_path.display().to_string(), e.to_string()));
            return rep;
        }
    };
    for i in 0..z.len() {
        let Ok(mut f) = z.by_index(i) else { continue };
        if f.is_dir() {
            continue;
        }
        let name = f.name().to_string();
        if !name.to_lowercase().ends_with(".json") || name.contains("__MACOSX") {
            continue;
        }
        if !recursive && name.trim_start_matches('/').contains('/') {
            continue;
        }
        let mut text = String::new();
        if f.read_to_string(&mut text).is_err() {
            rep.failed.push((name, "Could not read".into()));
            continue;
        }
        let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        match parse_palette_json(&text, &stem).and_then(|p| lib.save_user(p)) {
            Ok(()) => rep.imported += 1,
            Err(e) => rep.failed.push((name, e)),
        }
    }
    rep
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// k-means colour extraction (image shrunk to 200 px, every 5th pixel sampled,
/// 10 iterations), sorted dark to light, near-duplicates (< 40) removed.
pub fn extract_colors(img: &RgbaImage, k: usize, seed: u64) -> Vec<Rgb> {
    let (w, h) = img.dimensions();
    let scale = (200.0 / w.max(h) as f32).min(1.0);
    let (sw, sh) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
    let small = image::imageops::resize(img, sw, sh, image::imageops::FilterType::Triangle);
    let samples: Vec<[f32; 3]> = small.pixels().step_by(5).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    if samples.is_empty() {
        return vec![[0, 0, 0], [255, 255, 255]];
    }
    let mut cents: Vec<[f32; 3]> = Vec::new();
    if samples.len() <= k {
        cents = samples.clone();
    } else {
        let mut rng = Rng::new(seed);
        let mut used = std::collections::HashSet::new();
        while cents.len() < k {
            let i = rng.range(0, samples.len() as i64) as usize;
            if used.insert(i) {
                cents.push(samples[i]);
            }
        }
        for _ in 0..10 {
            let mut sums = vec![[0f32; 4]; k];
            for s in &samples {
                let mut best = 0;
                let mut bd = f32::MAX;
                for (j, c) in cents.iter().enumerate() {
                    let d = dist(*s, *c);
                    if d < bd {
                        bd = d;
                        best = j;
                    }
                }
                let a = &mut sums[best];
                a[0] += s[0];
                a[1] += s[1];
                a[2] += s[2];
                a[3] += 1.0;
            }
            let mut stable = true;
            for j in 0..k {
                if sums[j][3] == 0.0 {
                    continue;
                }
                let n = [
                    (sums[j][0] / sums[j][3]).round(),
                    (sums[j][1] / sums[j][3]).round(),
                    (sums[j][2] / sums[j][3]).round(),
                ];
                if dist(n, cents[j]) > 1.0 {
                    stable = false;
                }
                cents[j] = n;
            }
            if stable {
                break;
            }
        }
    }
    cents.sort_by(|a, b| luma(a[0], a[1], a[2]).partial_cmp(&luma(b[0], b[1], b[2])).unwrap());
    let mut out: Vec<Rgb> = Vec::new();
    for c in cents {
        let rgb = [c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8, c[2].clamp(0.0, 255.0) as u8];
        let f = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
        if out.iter().all(|o| dist([o[0] as f32, o[1] as f32, o[2] as f32], f) >= 40.0) {
            out.push(rgb);
        }
    }
    out
}

/// The five "Source" palettes generated from an image.
pub fn source_palettes(img: &RgbaImage) -> Vec<Palette> {
    let defs = [
        (3, "Essence", "source-essence"),
        (4, "Core", "source-core"),
        (8, "Balanced", "source-balanced"),
        (16, "Detailed", "source-detailed"),
        (32, "Complete", "source-complete"),
    ];
    let mut out: Vec<Palette> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (k, name, id) in defs {
        let colors = extract_colors(img, k, 7 + k as u64);
        let mut key: Vec<String> = colors.iter().map(|c| hex(*c)).collect();
        key.sort();
        if seen.insert(key.join(",")) {
            out.push(Palette { id: id.into(), category: "Source".into(), name: name.into(), colors, user: false });
        }
    }
    out
}
