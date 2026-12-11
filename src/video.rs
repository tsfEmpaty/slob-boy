//! Video support through FFmpeg (the "video engine"): finding or downloading
//! it, probing files, reading frames, and encoding MP4 files.

use crate::util::data_dir;
use image::RgbaImage;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

/// Where a downloaded FFmpeg lives.
pub fn managed_path() -> PathBuf {
    data_dir().join("ffmpeg").join(exe_name())
}

fn works(p: &Path) -> bool {
    quiet(Command::new(p).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Find a working FFmpeg: the downloaded copy, then the system one.
pub fn find_ffmpeg() -> Option<PathBuf> {
    let m = managed_path();
    if m.exists() && works(&m) {
        return Some(m);
    }
    let mut candidates: Vec<PathBuf> = vec![PathBuf::from(exe_name())];
    if cfg!(target_os = "macos") {
        candidates.push("/opt/homebrew/bin/ffmpeg".into());
        candidates.push("/usr/local/bin/ffmpeg".into());
    }
    if cfg!(target_os = "linux") {
        candidates.push("/usr/bin/ffmpeg".into());
        candidates.push("/usr/local/bin/ffmpeg".into());
        candidates.push("/snap/bin/ffmpeg".into());
    }
    candidates.into_iter().find(|c| works(c))
}

pub fn download_url() -> Option<&'static str> {
    if cfg!(target_os = "windows") {
        Some("https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip")
    } else if cfg!(target_os = "macos") {
        Some("https://evermeet.cx/ffmpeg/getrelease/ffmpeg/zip")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
        )
    } else if cfg!(target_os = "linux") {
        Some("https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz")
    } else {
        None
    }
}

#[derive(Clone, Debug, Default)]
pub struct DownloadState {
    pub running: bool,
    pub done: bool,
    pub error: Option<String>,
    pub received: u64,
    pub total: u64,
}

/// Download and unpack FFmpeg in the background.
pub fn start_download(state: Arc<Mutex<DownloadState>>, ctx: eframe::egui::Context) {
    {
        let mut s = state.lock().unwrap();
        *s = DownloadState { running: true, ..Default::default() };
    }
    std::thread::spawn(move || {
        let res = download(&state, &ctx);
        let mut s = state.lock().unwrap();
        s.running = false;
        match res {
            Ok(()) => s.done = true,
            Err(e) => s.error = Some(e),
        }
        ctx.request_repaint();
    });
}

fn download(state: &Arc<Mutex<DownloadState>>, ctx: &eframe::egui::Context) -> Result<(), String> {
    let url = download_url()
        .ok_or("No FFmpeg download is available for this system. Install FFmpeg with your package manager.")?;
    let resp = ureq::get(url).call().map_err(|e| format!("Download failed: {e}"))?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    state.lock().unwrap().total = total;
    let mut body = resp.into_body();
    let mut reader = body.with_config().limit(u64::MAX).reader();
    let mut data = Vec::with_capacity(total as usize);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        state.lock().unwrap().received = data.len() as u64;
        ctx.request_repaint();
    }
    let dest = managed_path();
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    let want = exe_name();
    let bytes = if url.ends_with(".tar.xz") {
        let mut xz = Vec::new();
        lzma_rs::xz_decompress(&mut std::io::Cursor::new(&data), &mut xz)
            .map_err(|e| format!("Could not unpack: {e}"))?;
        let mut ar = tar::Archive::new(std::io::Cursor::new(xz));
        let mut found = None;
        for entry in ar.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path().map_err(|e| e.to_string())?.to_path_buf();
            if path.file_name().map(|n| n == want).unwrap_or(false) && path.to_string_lossy().contains("bin") {
                let mut v = Vec::new();
                entry.read_to_end(&mut v).map_err(|e| e.to_string())?;
                found = Some(v);
                break;
            }
        }
        found.ok_or("FFmpeg was not found in the download")?
    } else {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&data)).map_err(|e| format!("Could not unpack: {e}"))?;
        let mut found = None;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| e.to_string())?;
            let name = f.name().to_string();
            if name.rsplit('/').next() == Some(want) {
                let mut v = Vec::new();
                f.read_to_end(&mut v).map_err(|e| e.to_string())?;
                found = Some(v);
                break;
            }
        }
        found.ok_or("FFmpeg was not found in the download")?
    };
    std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("xattr").args(["-d", "com.apple.quarantine"]).arg(&dest).status();
    }
    if !works(&dest) {
        return Err("The downloaded FFmpeg does not run on this computer".into());
    }
    Ok(())
}

pub fn uninstall() {
    let _ = std::fs::remove_file(managed_path());
}

// ------------------------------------------------------------------ probing

#[derive(Clone, Debug)]
pub struct VideoInfo {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    #[allow(dead_code)]
    pub duration: f32,
    pub frame_count: usize,
    pub has_audio: bool,
}

pub fn probe(ffmpeg: &Path, path: &Path) -> Result<VideoInfo, String> {
    let out =
        quiet(Command::new(ffmpeg).args(["-hide_banner", "-i"]).arg(path).stdout(Stdio::null()).stderr(Stdio::piped()))
            .output()
            .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stderr).to_string();
    let mut duration = 0.0f32;
    if let Some(i) = text.find("Duration: ") {
        let d = &text[i + 10..];
        let d = d.split(',').next().unwrap_or("");
        let parts: Vec<f32> = d.trim().split(':').filter_map(|p| p.parse().ok()).collect();
        if parts.len() == 3 {
            duration = parts[0] * 3600.0 + parts[1] * 60.0 + parts[2];
        }
    }
    let vline = text.lines().find(|l| l.contains("Stream") && l.contains("Video:")).ok_or("No video stream found")?;
    let mut width = 0;
    let mut height = 0;
    for tok in vline.split([',', ' ']) {
        let t = tok.trim();
        if let Some((a, b)) = t.split_once('x') {
            if let (Ok(w), Ok(h)) = (a.parse::<u32>(), b.parse::<u32>()) {
                if w > 0 && h > 0 {
                    width = w;
                    height = h;
                    break;
                }
            }
        }
    }
    let mut fps = 0.0f32;
    for part in vline.split(',') {
        let p = part.trim();
        if let Some(v) = p.strip_suffix(" fps") {
            fps = v.trim().parse().unwrap_or(0.0);
        } else if fps == 0.0 {
            if let Some(v) = p.strip_suffix(" tbr") {
                fps = v.trim().trim_end_matches('k').parse().unwrap_or(0.0);
            }
        }
    }
    if fps <= 0.0 {
        fps = 30.0;
    }
    // rotation metadata swaps the displayed size
    let rotated = text.contains("rotate          : 90")
        || text.contains("rotate          : -90")
        || text.contains("rotation of -90")
        || text.contains("rotation of 90");
    if rotated {
        std::mem::swap(&mut width, &mut height);
    }
    if width == 0 || height == 0 {
        return Err("Could not read the video size".into());
    }
    let has_audio = text.lines().any(|l| l.contains("Stream") && l.contains("Audio:"));
    let frame_count = ((duration * fps).round() as usize).max(1);
    Ok(VideoInfo { path: path.to_path_buf(), width, height, fps, duration, frame_count, has_audio })
}

fn scale_args(info: &VideoInfo, max_side: Option<u32>) -> (u32, u32, Vec<String>) {
    let (mut w, mut h) = (info.width, info.height);
    if let Some(m) = max_side {
        let s = (m as f32 / w.max(h) as f32).min(1.0);
        w = ((w as f32 * s) as u32).max(2) & !1;
        h = ((h as f32 * s) as u32).max(2) & !1;
    }
    (w, h, vec!["-vf".into(), format!("scale={w}:{h}")])
}

/// Decode one frame (by index) at an optional reduced size.
pub fn read_frame(ffmpeg: &Path, info: &VideoInfo, index: usize, max_side: Option<u32>) -> Result<RgbaImage, String> {
    let t = index as f32 / info.fps.max(1.0);
    let (w, h, vf) = scale_args(info, max_side);
    let out = quiet(
        Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-ss", &format!("{t:.4}"), "-i"])
            .arg(&info.path)
            .args(["-frames:v", "1"])
            .args(&vf)
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .output()
    .map_err(|e| e.to_string())?;
    let need = (w * h * 4) as usize;
    if out.stdout.len() < need {
        return Err("Could not read this frame".into());
    }
    RgbaImage::from_raw(w, h, out.stdout[..need].to_vec()).ok_or_else(|| "Bad frame".into())
}

/// Sequential frame reader (for playback and export).
pub struct FrameStream {
    child: Child,
    pub width: u32,
    pub height: u32,
}

impl FrameStream {
    pub fn open(ffmpeg: &Path, info: &VideoInfo, start_frame: usize, max_side: Option<u32>) -> Result<Self, String> {
        let t = start_frame as f32 / info.fps.max(1.0);
        let (w, h, vf) = scale_args(info, max_side);
        let child = quiet(
            Command::new(ffmpeg)
                .args(["-hide_banner", "-loglevel", "error", "-ss", &format!("{t:.4}"), "-i"])
                .arg(&info.path)
                .args(&vf)
                .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null()),
        )
        .spawn()
        .map_err(|e| e.to_string())?;
        Ok(FrameStream { child, width: w, height: h })
    }
    pub fn next_frame(&mut self) -> Option<RgbaImage> {
        let need = (self.width * self.height * 4) as usize;
        let mut buf = vec![0u8; need];
        let out = self.child.stdout.as_mut()?;
        out.read_exact(&mut buf).ok()?;
        RgbaImage::from_raw(self.width, self.height, buf)
    }
}

impl Drop for FrameStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The original's default video export quality (0-100).
const EXPORT_QUALITY: f64 = 95.0;

/// MP4 encoder fed with RGBA frames.
pub struct Encoder {
    child: Child,
    width: u32,
    height: u32,
}

impl Encoder {
    pub fn start(
        ffmpeg: &Path,
        out: &Path,
        width: u32,
        height: u32,
        fps: f32,
        audio_from: Option<&Path>,
    ) -> Result<Self, String> {
        let mut cmd = Command::new(ffmpeg);
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{width}x{height}"),
            "-r",
            &format!("{fps}"),
            "-i",
            "-",
        ]);
        if let Some(a) = audio_from {
            cmd.arg("-i").arg(a).args(["-map", "0:v:0", "-map", "1:a:0?", "-c:a", "aac", "-b:a", "192k", "-shortest"]);
        }
        // Same encoder settings as the original: export quality 95 → CRF round(51 − 95/100·28) = 24.
        let crf = crate::jsnum::js_round(51.0 - EXPORT_QUALITY / 100.0 * 28.0) as i64;
        cmd.args([
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2",
            "-c:v",
            "libx264",
            "-crf",
            &crf.to_string(),
            "-preset",
            "medium",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "frag_keyframe+empty_moov+default_base_moof",
        ]);
        if audio_from.is_some() {
            cmd.args(["-max_muxing_queue_size", "9999"]);
        }
        cmd.arg(out);
        let child = quiet(cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()))
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(Encoder { child, width, height })
    }
    pub fn push(&mut self, img: &RgbaImage) -> Result<(), String> {
        let frame = if img.dimensions() != (self.width, self.height) {
            image::imageops::resize(img, self.width, self.height, image::imageops::FilterType::Nearest)
        } else {
            img.clone()
        };
        self.child
            .stdin
            .as_mut()
            .ok_or("Encoder closed")?
            .write_all(frame.as_raw())
            .map_err(|e| format!("Encoding failed: {e}"))
    }
    pub fn finish(mut self) -> Result<(), String> {
        drop(self.child.stdin.take());
        let out = self.child.wait_with_output().map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "FFmpeg reported an error: {}",
                String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("unknown")
            ))
        }
    }
}
