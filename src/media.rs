//! Loading media (still images, animated GIFs, videos) and saving results.

use crate::effects::Dots;
use crate::settings::AppSettings;
use crate::video::VideoInfo;
use image::{AnimationDecoder, ImageEncoder, RgbaImage};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"];
pub const VIDEO_EXTS: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv", "avi"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Gif,
    Video,
}

#[derive(Clone)]
pub struct Media {
    pub path: Option<PathBuf>,
    pub name: String,
    pub kind: MediaKind,
    /// First frame / still image.
    pub still: Arc<RgbaImage>,
    /// Frames of an animated GIF.
    pub frames: Vec<Arc<RgbaImage>>,
    pub delays_ms: Vec<u32>,
    pub video: Option<VideoInfo>,
}

impl Media {
    pub fn frame_count(&self, anim_frames: usize) -> usize {
        match self.kind {
            MediaKind::Gif => self.frames.len().max(1),
            MediaKind::Video => self.video.as_ref().map(|v| v.frame_count).unwrap_or(1),
            MediaKind::Image => anim_frames.max(1),
        }
    }
    pub fn fps(&self, anim_fps: f32) -> f32 {
        match self.kind {
            MediaKind::Gif => {
                let avg = self.delays_ms.iter().sum::<u32>() as f32 / self.delays_ms.len().max(1) as f32;
                if avg > 0.0 {
                    1000.0 / avg
                } else {
                    10.0
                }
            }
            MediaKind::Video => self.video.as_ref().map(|v| v.fps).unwrap_or(30.0),
            MediaKind::Image => anim_fps,
        }
    }
}

pub fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_video(p: &Path) -> bool {
    VIDEO_EXTS.contains(&ext_of(p).as_str())
}

pub fn load_image_file(path: &Path) -> Result<Media, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "image".into());
    if ext_of(path) == "gif" {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let dec = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
        let frames = dec.into_frames().collect_frames().map_err(|e| e.to_string())?;
        if frames.len() > 1 {
            let mut imgs = Vec::new();
            let mut delays = Vec::new();
            for f in frames {
                let (n, d) = f.delay().numer_denom_ms();
                delays.push(n.checked_div(d).map_or(100, |ms| ms.max(20)));
                imgs.push(Arc::new(f.into_buffer()));
            }
            return Ok(Media {
                path: Some(path.to_path_buf()),
                name,
                kind: MediaKind::Gif,
                still: imgs[0].clone(),
                frames: imgs,
                delays_ms: delays,
                video: None,
            });
        }
    }
    let img = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| format!("Could not open this image: {e}"))?;
    Ok(Media {
        path: Some(path.to_path_buf()),
        name,
        kind: MediaKind::Image,
        still: Arc::new(img.to_rgba8()),
        frames: vec![],
        delays_ms: vec![],
        video: None,
    })
}

pub fn from_image(img: RgbaImage, name: &str) -> Media {
    Media {
        path: None,
        name: name.into(),
        kind: MediaKind::Image,
        still: Arc::new(img),
        frames: vec![],
        delays_ms: vec![],
        video: None,
    }
}

pub fn from_video(info: VideoInfo, first: RgbaImage) -> Media {
    let name = info.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "video".into());
    Media {
        path: Some(info.path.clone()),
        name,
        kind: MediaKind::Video,
        still: Arc::new(first),
        frames: vec![],
        delays_ms: vec![],
        video: Some(info),
    }
}

// ------------------------------------------------------------------ clipboard

pub fn paste_image() -> Option<RgbaImage> {
    let mut cb = arboard::Clipboard::new().ok()?;
    let data = cb.get_image().ok()?;
    RgbaImage::from_raw(data.width as u32, data.height as u32, data.bytes.into_owned())
}

pub fn copy_image(img: &RgbaImage) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_image(arboard::ImageData {
        width: img.width() as usize,
        height: img.height() as usize,
        bytes: std::borrow::Cow::Borrowed(img.as_raw()),
    })
    .map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ saving

pub fn icc_profile(name: &str) -> Option<&'static [u8]> {
    match name {
        "Adobe RGB" => Some(include_bytes!("../assets/icc/AdobeCompat-v4.icc")),
        "ProPhoto RGB" => Some(include_bytes!("../assets/icc/ProPhoto-v4.icc")),
        _ => None,
    }
}

/// Flatten onto white, as the original does before writing a JPEG.
fn on_white(img: &RgbaImage) -> Vec<u8> {
    img.pixels()
        .flat_map(|p| {
            let a = p[3] as f64 / 255.0;
            let mix = |c: u8| crate::jsnum::clamped_u8(c as f64 * a + 255.0 * (1.0 - a));
            [mix(p[0]), mix(p[1]), mix(p[2])]
        })
        .collect()
}

/// Save one image. Like the original: JPEG on a white background at the JPEG
/// quality, lossy WebP at the WebP quality, and the colour profile embedded in
/// PNG files only (sRGB is not embedded).
pub fn save_image(img: &RgbaImage, path: &Path, format: &str, settings: &AppSettings) -> Result<(), String> {
    let (iw, ih) = img.dimensions();
    if format == "webp" {
        let data = webp::Encoder::from_rgba(img.as_raw(), iw, ih).encode(settings.webp_quality.clamp(1, 100) as f32);
        return std::fs::write(path, &*data).map_err(|e| format!("Could not save: {e}"));
    }
    let file = std::fs::File::create(path).map_err(|e| format!("Could not create the file: {e}"))?;
    let w = BufWriter::new(file);
    let res = match format {
        "jpeg" | "jpg" => image::codecs::jpeg::JpegEncoder::new_with_quality(w, settings.jpeg_quality.clamp(1, 100))
            .write_image(&on_white(img), iw, ih, image::ExtendedColorType::Rgb8),
        _ => {
            let mut enc = image::codecs::png::PngEncoder::new(w);
            if let Some(p) = icc_profile(&settings.color_profile) {
                let _ = enc.set_icc_profile(p.to_vec());
            }
            enc.write_image(img.as_raw(), iw, ih, image::ExtendedColorType::Rgba8)
        }
    };
    res.map_err(|e| format!("Could not save: {e}"))
}

/// Animated GIF from frames (delays in ms).
pub fn save_gif(frames: &[RgbaImage], delays_ms: &[u32], path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = image::codecs::gif::GifEncoder::new_with_speed(BufWriter::new(file), 10);
    enc.set_repeat(image::codecs::gif::Repeat::Infinite).map_err(|e| e.to_string())?;
    for (i, f) in frames.iter().enumerate() {
        let d = delays_ms.get(i).cloned().unwrap_or(100);
        let frame = image::Frame::from_parts(f.clone(), 0, 0, image::Delay::from_numer_denom_ms(d, 1));
        enc.encode_frame(frame).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn palette_luma(c: [u8; 3]) -> f64 {
    c[0] as f64 * 0.299 + c[1] as f64 * 0.587 + c[2] as f64 * 0.114
}

/// Vector version of a two-colour dither, built like the original: the lighter
/// palette colour fills the page, pixels darker than the midpoint of the two
/// colours become runs, and identical runs on consecutive rows merge into one
/// rectangle.
pub fn to_svg(img: &RgbaImage, first: [u8; 3], second: [u8; 3]) -> String {
    let (w, h) = img.dimensions();
    let (y, g) = (palette_luma(first), palette_luma(second));
    let threshold = (y + g) / 2.0;
    let (light, dark) = if y >= g { (first, second) } else { (second, first) };
    let (light, dark) = (crate::util::hex(light), crate::util::hex(dark));
    let mut out = vec![
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" version=\"1.1\">"),
        format!("<rect width=\"100%\" height=\"100%\" fill=\"{light}\"/>"),
    ];
    let rect = |r: &[u32; 4]| {
        format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{dark}\"/>", r[0], r[1], r[2], r[3])
    };
    let is_dark = |x: u32, row: u32| {
        let p = img.get_pixel(x, row);
        p[0] as f64 * 0.299 + p[1] as f64 * 0.587 + p[2] as f64 * 0.114 < threshold
    };
    // open rectangles: [x, y, width, height]
    let mut open: Vec<[u32; 4]> = Vec::new();
    for row in 0..h {
        let mut runs = Vec::new();
        let mut x = 0;
        while x < w {
            if is_dark(x, row) {
                let start = x;
                while x < w && is_dark(x, row) {
                    x += 1;
                }
                runs.push((start, x - start));
            } else {
                x += 1;
            }
        }
        let mut next = Vec::with_capacity(runs.len());
        for (start, width) in runs {
            if let Some(i) = open.iter().position(|r| r[0] == start && r[2] == width) {
                let mut r = open.remove(i);
                r[3] += 1;
                next.push(r);
            } else {
                next.push([start, row, width, 1]);
            }
        }
        out.extend(open.iter().map(rect));
        open = next;
    }
    out.extend(open.iter().map(rect));
    out.push("</svg>".into());
    out.join("\n")
}

/// JavaScript prints `Math.round(v * 100) / 100` with the shortest form ("12.5", "3").
fn js_num2(v: f64) -> String {
    let r = crate::jsnum::js_round(v * 100.0) / 100.0;
    if r == 0.0 {
        "0".into()
    } else {
        format!("{r}")
    }
}

/// One SVG per ink screen: white page, black circles.
pub fn dots_svg(dots: &[(f64, f64, f64)], w: u32, h: u32) -> String {
    let mut out = vec![
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" version=\"1.1\">"),
        "<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>".to_string(),
    ];
    for (x, y, r) in dots {
        out.push(format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#000000\"/>",
            js_num2(*x),
            js_num2(*y),
            js_num2(*r)
        ));
    }
    out.push("</svg>".into());
    out.join("\n")
}

/// The screens folder: one SVG per ink, the composite PNG and a copy of the original file.
pub fn write_screens(
    dir: &Path,
    stem: &str,
    dots: &Dots,
    composite: &RgbaImage,
    original: Option<&Path>,
    source: &RgbaImage,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (name, list) in [("cyan", &dots.c), ("magenta", &dots.m), ("yellow", &dots.y), ("black", &dots.k)] {
        std::fs::write(dir.join(format!("{stem}_{name}.svg")), dots_svg(list, dots.width, dots.height))
            .map_err(|e| e.to_string())?;
    }
    composite.save(dir.join(format!("{stem}_composite.png"))).map_err(|e| e.to_string())?;
    match original {
        Some(p) if p.exists() => {
            let ext = p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "png".into());
            std::fs::copy(p, dir.join(format!("{stem}_original.{ext}"))).map(|_| ()).map_err(|e| e.to_string())
        }
        _ => source.save(dir.join(format!("{stem}_original.png"))).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_merges_identical_runs() {
        // 3x2 image, a dark 2-pixel run on both rows → one rect 2x2
        let mut img = RgbaImage::from_pixel(3, 2, image::Rgba([255, 255, 255, 255]));
        for y in 0..2 {
            for x in 0..2 {
                img.put_pixel(x, y, image::Rgba([0, 0, 0, 255]));
            }
        }
        let svg = to_svg(&img, [0, 0, 0], [255, 255, 255]);
        assert!(svg.contains("<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>"));
        assert!(svg.contains("<rect x=\"0\" y=\"0\" width=\"2\" height=\"2\" fill=\"#000000\"/>"));
        assert_eq!(svg.matches("<rect x=").count(), 1);
    }

    #[test]
    fn js_number_formatting() {
        assert_eq!(js_num2(3.0), "3");
        assert_eq!(js_num2(12.346), "12.35");
        assert_eq!(js_num2(12.5), "12.5");
    }
}
