//! Application state and behaviour (no drawing here; see ui.rs and modals.rs).

use crate::mascot::{Cue, Mascot};
use crate::media::{self, Media, MediaKind};
use crate::palette::{self, PaletteLibrary};
use crate::pipeline::{self, EffectSettings, Kind, Project};
use crate::settings::{self, AppSettings, Preset, Session};
use crate::theme::{self, Theme};
use crate::timeline::{AnimLayer, Timeline};
use crate::update;
use crate::video::{self, DownloadState, FrameStream};
use crate::worker::{Source, Worker};
use eframe::egui::{self, TextureHandle, TextureOptions};
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const APP_NAME: &str = "Slob Boy";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_URL: &str = "https://github.com/tsfEmpaty/slob-boy";
/// A page in the repository, so ways to donate can change without a new release.
const SUPPORT_URL: &str = "https://github.com/tsfEmpaty/slob-boy/blob/main/docs/support.md";

#[derive(Clone, Debug, PartialEq)]
pub enum Tab {
    Pipeline,
    Dither,
    Effect(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    About,
    General,
    Export,
    Library,
    Licenses,
}

#[derive(Clone, Debug, Default)]
pub struct BatchState {
    pub files: Vec<PathBuf>,
    pub out_dir: String,
    pub format: String,
}

pub enum Modal {
    Help,
    Settings(SettingsTab),
    AddEffect,
    SavePreset { name: String, description: String, error: String },
    ExportPalette { name: String, category: String, error: String },
    ImportPalette { recursive: bool, result: Option<String> },
    Batch(BatchState),
    CreateAnimation { duration: u32, fps: u32 },
    SourcePalettes,
    Ffmpeg { pending: Option<PathBuf> },
    ConfirmClear,
    ConfirmClose,
    Star,
    Update,
    Message { title: String, body: String },
    AnimLayer { index: Option<usize>, draft: AnimLayer },
}

#[derive(Default)]
pub struct TaskProgress {
    pub done: usize,
    pub total: usize,
    pub finished: bool,
    pub error: Option<String>,
    pub message: String,
    pub failed: Vec<(String, String)>,
    pub succeeded: usize,
    pub output: Option<PathBuf>,
}

pub struct Task {
    pub label: String,
    pub batch: bool,
    pub progress: Arc<Mutex<TaskProgress>>,
    pub cancel: Arc<AtomicBool>,
}

struct Player {
    rx: Receiver<(usize, RgbaImage)>,
    stop: Arc<AtomicBool>,
    started: Instant,
    start_frame: usize,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The parts of the app that Slobby reacts to.
#[derive(Clone, Default, PartialEq)]
struct MascotView {
    media: Option<u64>,
    exporting: bool,
    trouble: bool,
    style: String,
}

pub struct SlobApp {
    pub t: Theme,
    pub settings: AppSettings,
    pub palettes: PaletteLibrary,
    pub presets: Vec<Preset>,
    pub selected_preset: Option<usize>,
    pub project: Project,
    pub timeline: Timeline,
    undo: Vec<(Project, Timeline)>,
    redo: Vec<(Project, Timeline)>,
    history_base: (Project, Timeline),
    pub media: Option<Media>,
    media_version: u64,
    pub worker: Worker,
    last_submit: Option<(Project, usize, u64, u32, bool)>,
    pub tex: Option<TextureHandle>,
    pub processed: Option<Arc<RgbaImage>>,
    pub render_ms: u128,
    // viewport
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub fit_pending: bool,
    // ui
    pub tab: Tab,
    pub panel_open: bool,
    pub modal: Option<Modal>,
    pub status: String,
    pub locks: std::collections::HashSet<String>,
    pub style_search: String,
    // animation / video
    pub frame: usize,
    pub playing: bool,
    pub looped: bool,
    pub rendered_playback: bool,
    pub anim_mode: bool,
    pub anim_frames: usize,
    pub anim_fps: f32,
    player: Option<Player>,
    play_clock: Option<(Instant, usize)>,
    current_raw: Option<Arc<RgbaImage>>,
    // ffmpeg
    pub ffmpeg: Option<PathBuf>,
    pub dl: Arc<Mutex<DownloadState>>,
    pub update: update::Shared,
    /// A new version was found that the person has not heard about.
    update_news: bool,
    // tasks
    pub task: Option<Task>,
    // Slobby in the panel, his twin in About, and what the first one saw last
    pub mascot: Mascot,
    pub about_mascot: Mascot,
    mascot_saw: MascotView,
    // screenshot mode
    screenshot: Option<PathBuf>,
    frames_drawn: u32,
    shot_done: Arc<AtomicBool>,
    shot_requested: bool,
    allow_close: bool,
}

impl SlobApp {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>) -> Self {
        let settings = AppSettings::load();
        let t = theme::get(&settings.theme);
        theme::apply(&cc.egui_ctx, &t);
        let project = Project::default();
        let timeline = Timeline::default();
        let ffmpeg = if screenshot.is_some() { None } else { video::find_ffmpeg() };
        let update = update::Shared::default();
        if screenshot.is_none() {
            update::clean();
            if settings.update_check_due(crate::util::now_unix()) {
                update::check(&update, &cc.egui_ctx);
            }
        }
        SlobApp {
            t,
            panel_open: !settings.sidebar_collapsed || screenshot.is_some(),
            settings,
            palettes: PaletteLibrary::load(),
            presets: settings::load_presets(),
            selected_preset: None,
            history_base: (project.clone(), timeline.clone()),
            project,
            timeline,
            undo: Vec::new(),
            redo: Vec::new(),
            media: None,
            media_version: 0,
            worker: Worker::new(cc.egui_ctx.clone()),
            last_submit: None,
            tex: None,
            processed: None,
            render_ms: 0,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            fit_pending: false,
            tab: Tab::Dither,
            modal: None,
            status: String::new(),
            locks: Default::default(),
            style_search: String::new(),
            frame: 0,
            playing: false,
            looped: true,
            rendered_playback: false,
            anim_mode: false,
            anim_frames: 150,
            anim_fps: 30.0,
            player: None,
            play_clock: None,
            current_raw: None,
            ffmpeg,
            dl: Arc::new(Mutex::new(DownloadState::default())),
            update,
            update_news: false,
            task: None,
            mascot: Mascot::new(),
            about_mascot: Mascot::new(),
            mascot_saw: MascotView::default(),
            screenshot,
            frames_drawn: 0,
            shot_done: Arc::new(AtomicBool::new(false)),
            shot_requested: false,
            allow_close: false,
        }
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, id: &str) {
        self.settings.theme = id.to_string();
        self.t = theme::get(id);
        theme::apply(ctx, &self.t);
        self.settings.save();
    }

    // ------------------------------------------------------------------ media

    pub fn has_media(&self) -> bool {
        self.media.is_some()
    }

    pub fn is_animated(&self) -> bool {
        match &self.media {
            Some(m) => m.kind != MediaKind::Image || self.anim_mode,
            None => false,
        }
    }

    pub fn frame_count(&self) -> usize {
        self.media.as_ref().map(|m| m.frame_count(self.anim_frames)).unwrap_or(1)
    }

    pub fn fps(&self) -> f32 {
        self.media.as_ref().map(|m| m.fps(self.anim_fps)).unwrap_or(30.0)
    }

    pub fn open_dialog(&mut self, ctx: &egui::Context) {
        let mut d = rfd::FileDialog::new()
            .add_filter("Images and videos", &[media::IMAGE_EXTS, media::VIDEO_EXTS].concat())
            .add_filter("Images", media::IMAGE_EXTS)
            .add_filter("Videos", media::VIDEO_EXTS);
        if !self.settings.default_open_path.is_empty() {
            d = d.set_directory(&self.settings.default_open_path);
        }
        if let Some(p) = d.pick_file() {
            self.open_path(ctx, &p);
        }
    }

    pub fn open_path(&mut self, ctx: &egui::Context, p: &Path) {
        if media::is_video(p) {
            self.open_video(ctx, p);
            return;
        }
        match media::load_image_file(p) {
            Ok(m) => {
                self.settings.add_recent(p);
                self.settings.save();
                self.set_media(m, true);
            }
            Err(e) => self.modal = Some(Modal::Message { title: "Could not open file".into(), body: e }),
        }
    }

    pub fn open_video(&mut self, ctx: &egui::Context, p: &Path) {
        let Some(ff) = self.ffmpeg.clone().or_else(video::find_ffmpeg) else {
            self.modal = Some(Modal::Ffmpeg { pending: Some(p.to_path_buf()) });
            return;
        };
        self.ffmpeg = Some(ff.clone());
        let res = video::probe(&ff, p)
            .and_then(|info| video::read_frame(&ff, &info, 0, Some(self.preview_side())).map(|f| (info, f)));
        match res {
            Ok((info, first)) => {
                self.settings.add_recent(p);
                self.settings.save();
                self.set_media(media::from_video(info, first), false);
                self.modal = Some(Modal::SourcePalettes);
            }
            Err(e) => self.modal = Some(Modal::Message { title: "Could not open video".into(), body: e }),
        }
        ctx.request_repaint();
    }

    pub fn preview_side(&self) -> u32 {
        (1600.0 * self.settings.preview_factor()) as u32
    }

    pub fn set_media(&mut self, m: Media, source_palettes: bool) {
        self.stop_playback();
        if source_palettes {
            self.palettes.set_source(palette::source_palettes(&m.still));
        }
        self.current_raw = Some(m.still.clone());
        self.media = Some(m);
        self.media_version += 1;
        self.worker.discard();
        self.frame = 0;
        self.anim_mode = false;
        self.fit_pending = true;
        self.tex = None;
        self.processed = None;
        self.status = String::new();
    }

    pub fn generate_source_palettes(&mut self) {
        if let Some(m) = &self.media {
            let img = self.current_raw.clone().unwrap_or_else(|| m.still.clone());
            self.palettes.set_source(palette::source_palettes(&img));
        }
    }

    pub fn paste(&mut self, ctx: &egui::Context) {
        if let Some(img) = media::paste_image() {
            let m = media::from_image(img, "pasted-image.png");
            self.set_media(m, true);
            self.status = "Pasted image from clipboard".into();
        } else {
            self.status = "Clipboard has no image".into();
        }
        ctx.request_repaint();
    }

    pub fn copy(&mut self) {
        if let Some(img) = &self.processed {
            self.status = match media::copy_image(img) {
                Ok(()) => "Copied image to clipboard".into(),
                Err(e) => format!("Copy failed: {e}"),
            };
        }
    }

    pub fn clear(&mut self) {
        self.stop_playback();
        self.media = None;
        self.tex = None;
        self.processed = None;
        self.current_raw = None;
        self.palettes.set_source(vec![]);
        self.media_version += 1;
        self.worker.discard();
        self.anim_mode = false;
        self.status = String::new();
    }

    /// `--style <id>` on the command line (or "halftone").
    pub fn apply_style_arg(&mut self, id: &str) {
        let d = self.project.dither_mut();
        if id == "halftone" {
            d.category = "halftone".into();
        } else if let Some(a) = crate::algorithms::find(id) {
            d.category = "all".into();
            d.style = a.id.to_string();
            d.controls = crate::algorithms::default_controls(a);
        }
        self.history_base = (self.project.clone(), self.timeline.clone());
    }

    /// `--palette <name>` on the command line.
    pub fn apply_palette_arg(&mut self, name: &str) {
        if let Some(p) =
            self.palettes.palettes.iter().find(|p| p.name.eq_ignore_ascii_case(name) || p.id == name).cloned()
        {
            let d = self.project.dither_mut();
            d.palette_category = p.category;
            d.palette_id = p.id;
            d.color_depth = p.colors.len();
            d.colors = p.colors;
        }
        self.history_base = (self.project.clone(), self.timeline.clone());
    }

    // ------------------------------------------------------------------ history

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push((self.project.clone(), self.timeline.clone()));
            self.project = prev.0.clone();
            self.timeline = prev.1.clone();
            self.history_base = prev;
            self.status = "Undo".into();
        }
    }
    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push((self.project.clone(), self.timeline.clone()));
            self.project = next.0.clone();
            self.timeline = next.1.clone();
            self.history_base = next;
            self.status = "Redo".into();
        }
    }
    fn commit_history(&mut self, pointer_down: bool) {
        if pointer_down {
            return;
        }
        if self.history_base.0 != self.project || self.history_base.1 != self.timeline {
            let base = std::mem::replace(&mut self.history_base, (self.project.clone(), self.timeline.clone()));
            self.undo.push(base);
            let lim = self.settings.history_limit.max(1);
            if self.undo.len() > lim {
                let extra = self.undo.len() - lim;
                self.undo.drain(0..extra);
            }
            self.redo.clear();
        }
    }

    pub fn reset_project(&mut self) {
        let keep_palette = self.project.dither().clone();
        self.project = Project::default();
        let d = self.project.dither_mut();
        d.colors = keep_palette.colors;
        d.palette_id = keep_palette.palette_id;
        d.palette_category = keep_palette.palette_category;
        d.color_depth = keep_palette.color_depth;
        self.tab = Tab::Dither;
    }

    // ------------------------------------------------------------------ transforms

    pub fn rotate(&mut self, clockwise: bool) {
        let t = &mut self.project.transform;
        t.rotation = if clockwise { (t.rotation + 1) % 4 } else { (t.rotation + 3) % 4 };
    }
    pub fn flip(&mut self, horizontal: bool) {
        let t = &mut self.project.transform;
        if horizontal {
            t.flip_h = !t.flip_h;
        } else {
            t.flip_v = !t.flip_v;
        }
    }

    // ------------------------------------------------------------------ effects

    pub fn add_effect(&mut self, kind: Kind) {
        let id = self.project.add_effect(kind);
        self.tab = Tab::Effect(id);
    }

    pub fn remove_effect(&mut self, id: &str) {
        self.project.pipeline.retain(|e| e.id != id || matches!(e.settings.kind(), Kind::Adjustments | Kind::Dither));
        if self.tab == Tab::Effect(id.to_string()) {
            self.tab = Tab::Dither;
        }
    }

    pub fn move_effect(&mut self, id: &str, up: bool) {
        self.project.move_effect(id, up);
    }

    // ------------------------------------------------------------------ rendering

    fn source_for_frame(&self) -> Option<Source> {
        let m = self.media.as_ref()?;
        Some(match m.kind {
            MediaKind::Gif => Source::Image(m.frames.get(self.frame).cloned().unwrap_or_else(|| m.still.clone())),
            MediaKind::Image => Source::Image(m.still.clone()),
            MediaKind::Video => {
                if self.playing {
                    Source::Image(self.current_raw.clone().unwrap_or_else(|| m.still.clone()))
                } else {
                    match (&self.ffmpeg, &m.video) {
                        (Some(ff), Some(info)) => Source::VideoFrame {
                            ffmpeg: ff.clone(),
                            info: info.clone(),
                            index: self.frame,
                            max_side: self.preview_side(),
                        },
                        _ => Source::Image(m.still.clone()),
                    }
                }
            }
        })
    }

    pub fn project_now(&self) -> Project {
        if self.is_animated() {
            self.timeline.project_at(&self.project, self.frame)
        } else {
            self.project.clone()
        }
    }

    fn drive_render(&mut self, ctx: &egui::Context, pointer_down: bool) {
        if let Some(r) = self.worker.poll() {
            if let Some(raw) = r.raw {
                self.current_raw = Some(raw);
            }
            if let Some(img) = r.image {
                self.render_ms = r.millis;
                let ci = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                let old = self.tex.as_ref().map(|t| t.resolution());
                if old.is_some_and(|[w, h]| w != h && ci.resolution() == [h, w]) {
                    self.fit_pending = true; // turned by 90 degrees
                }
                match &mut self.tex {
                    Some(t) if t.resolution() == ci.resolution() => t.set(ci, TextureOptions::NEAREST),
                    _ => self.tex = Some(ctx.load_texture("processed", ci, TextureOptions::NEAREST)),
                }
                self.processed = Some(Arc::new(img));
            }
            if let Some(e) = r.error {
                self.status = e;
            }
        }
        if self.media.is_none() {
            return;
        }
        if self.settings.debounced_sliders && pointer_down {
            return;
        }
        let proj = self.project_now();
        let q = (self.settings.preview_factor() * 100.0) as u32;
        let key = (proj.clone(), self.frame, self.media_version, q, self.playing);
        if self.last_submit.as_ref() == Some(&key) {
            return;
        }
        if self.playing && self.worker.busy {
            return; // drop frames while busy
        }
        if let (Some(src), Some(media)) = (self.source_for_frame(), &self.media) {
            let time = self.frame as f32 / self.fps().max(1.0);
            let quality = if media.kind == MediaKind::Video { 1.0 } else { self.settings.preview_factor() };
            let full_width = media.video.as_ref().map_or(media.still.width(), |v| v.width);
            self.worker.submit(src, proj, time, quality, full_width);
            self.last_submit = Some(key);
        }
    }

    pub fn is_processing(&self) -> bool {
        self.worker.busy
    }

    /// Forget the last render request so the current state is rendered again.
    pub fn reset_submit(&mut self) {
        self.last_submit = None;
    }

    // ------------------------------------------------------------------ playback

    pub fn toggle_play(&mut self) {
        if self.playing {
            self.stop_playback();
        } else {
            self.start_playback();
        }
    }

    pub fn start_playback(&mut self) {
        let n = self.frame_count();
        if n <= 1 {
            return;
        }
        if self.frame + 1 >= n {
            self.frame = 0;
        }
        self.playing = true;
        self.play_clock = Some((Instant::now(), self.frame));
        if let Some(m) = &self.media {
            if let (MediaKind::Video, Some(ff), Some(info)) = (m.kind, self.ffmpeg.clone(), m.video.clone()) {
                let (tx, rx) = sync_channel::<(usize, RgbaImage)>(2);
                let stop = Arc::new(AtomicBool::new(false));
                let stop2 = stop.clone();
                let start = self.frame;
                let side = self.preview_side().min(1280);
                std::thread::spawn(move || {
                    let Ok(mut s) = FrameStream::open(&ff, &info, start, Some(side)) else { return };
                    let mut i = start;
                    while !stop2.load(Ordering::Relaxed) {
                        match s.next_frame() {
                            Some(f) => {
                                if tx.send((i, f)).is_err() {
                                    break;
                                }
                                i += 1;
                            }
                            None => break,
                        }
                    }
                });
                self.player = Some(Player { rx, stop, started: Instant::now(), start_frame: start });
            }
        }
    }

    pub fn stop_playback(&mut self) {
        self.playing = false;
        self.player = None;
        self.play_clock = None;
    }

    pub fn seek(&mut self, frame: usize) {
        let was = self.playing;
        self.stop_playback();
        self.frame = frame.min(self.frame_count().saturating_sub(1));
        if was {
            self.start_playback();
        }
    }

    fn drive_playback(&mut self, ctx: &egui::Context) {
        if !self.playing {
            return;
        }
        let n = self.frame_count();
        let fps = self.fps().max(1.0);
        if let Some(pl) = &self.player {
            // video: frames arrive from the decoder thread
            let due = pl.start_frame + (pl.started.elapsed().as_secs_f32() * fps) as usize;
            let wait_for_render = self.rendered_playback && self.worker.busy;
            if !wait_for_render {
                let start_frame = pl.start_frame;
                let mut got = None;
                let mut ended = false;
                loop {
                    match pl.rx.try_recv() {
                        Ok((i, f)) => {
                            got = Some((i, f));
                            if i >= due || self.rendered_playback {
                                break;
                            }
                        }
                        Err(e) => {
                            ended = e == TryRecvError::Disconnected;
                            break;
                        }
                    }
                }
                if let Some((i, f)) = got {
                    self.frame = i.min(n - 1);
                    self.current_raw = Some(Arc::new(f));
                    self.last_submit = None;
                } else if ended {
                    // without progress a restart would only spin on a decoder that fails
                    if self.looped && self.frame != start_frame {
                        self.seek(0);
                    } else {
                        self.stop_playback();
                    }
                }
            }
        } else if let Some((t0, f0)) = self.play_clock {
            if !(self.rendered_playback && self.worker.busy) {
                let next = f0 + (t0.elapsed().as_secs_f32() * fps) as usize;
                if next >= n {
                    if self.looped {
                        self.frame = 0;
                        self.play_clock = Some((Instant::now(), 0));
                    } else {
                        self.frame = n - 1;
                        self.stop_playback();
                    }
                } else {
                    self.frame = next;
                }
            } else {
                self.play_clock = Some((Instant::now(), self.frame));
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(8));
    }

    // ------------------------------------------------------------------ export

    fn export_stem(&self) -> String {
        self.media.as_ref().and_then(|m| m.path.as_ref().map(|p| crate::util::file_stem(p))).unwrap_or_else(|| {
            self.media.as_ref().map(|m| m.name.trim_end_matches(".png").to_string()).unwrap_or_else(|| "image".into())
        })
    }

    fn save_dialog(&self, file_name: &str, filter: &str, exts: &[&str]) -> Option<PathBuf> {
        let mut d = rfd::FileDialog::new().set_file_name(file_name).add_filter(filter, exts);
        if !self.settings.default_save_path.is_empty() {
            d = d.set_directory(&self.settings.default_save_path);
        }
        d.save_file()
    }

    pub fn svg_available(&self) -> bool {
        if self.is_animated() {
            return false;
        }
        let d = self.project.dither();
        if !d.enabled || d.style == "none" || d.is_halftone() || d.active_palette().len() > 2 {
            return false;
        }
        !self
            .project
            .pipeline
            .iter()
            .any(|e| !matches!(e.settings.kind(), Kind::Adjustments | Kind::Dither) && e.settings.enabled())
    }

    pub fn screens_available(&self) -> bool {
        let d = self.project.dither();
        !self.is_animated() && d.enabled && d.is_halftone() && d.halftone.mode == "cmyk"
    }

    pub fn export_formats(&self) -> Vec<(String, String)> {
        if self.is_animated() {
            return vec![("mp4".into(), "MP4".into()), ("gif".into(), "GIF".into())];
        }
        let mut v: Vec<(String, String)> =
            vec![("png".into(), "PNG".into()), ("jpeg".into(), "JPEG".into()), ("webp".into(), "WebP".into())];
        if self.svg_available() {
            v.push(("svg".into(), "SVG".into()));
        }
        if self.screens_available() {
            v.push(("screens".into(), "Screens".into()));
        }
        v.push(("clipboard".into(), "Clipboard".into()));
        v
    }

    pub fn export(&mut self, format: &str) {
        if self.media.is_none() || self.task.is_some() {
            return;
        }
        if self.is_animated() {
            self.export_animation(format);
            return;
        }
        let m = self.media.as_ref().unwrap();
        let src = m.still.clone();
        let proj = self.project.clone();
        if format == "clipboard" {
            let img = pipeline::render(&src, &proj, 0.0);
            self.status = match media::copy_image(&img) {
                Ok(()) => "Copied to clipboard".into(),
                Err(e) => format!("Copy failed: {e}"),
            };
            return;
        }
        let stem = self.export_stem();
        let settings = self.settings.clone();
        let target: PathBuf = if format == "screens" {
            let mut d = rfd::FileDialog::new().set_title("Select Output Location for Screens");
            if !settings.default_save_path.is_empty() {
                d = d.set_directory(&settings.default_save_path);
            }
            let Some(dir) = d.pick_folder() else { return };
            let suffix = if settings.auto_add_suffix { settings.filename_suffix.clone() } else { String::new() };
            dir.join(format!("{stem}{suffix}_screens"))
        } else {
            let ext = if format == "jpeg" { "jpg" } else { format };
            let name = settings.file_name(&stem, ext);
            let (filter, exts): (&str, Vec<&str>) = match format {
                "jpeg" => ("JPEG image", vec!["jpg", "jpeg"]),
                "webp" => ("WebP image", vec!["webp"]),
                "svg" => ("SVG image", vec!["svg"]),
                _ => ("PNG image", vec!["png"]),
            };
            let Some(p) = self.save_dialog(&name, filter, &exts) else { return };
            p
        };
        let fmt = format.to_string();
        let original_path = self.media.as_ref().and_then(|m| m.path.clone());
        let progress =
            Arc::new(Mutex::new(TaskProgress { total: 1, message: "Exporting image".into(), ..Default::default() }));
        let pr = progress.clone();
        std::thread::spawn(move || {
            let res: Result<(), String> = {
                let img = pipeline::render(&src, &proj, 0.0);
                match fmt.as_str() {
                    "svg" => {
                        let pal = proj.dither().active_palette();
                        let first = pal.first().copied().unwrap_or([0, 0, 0]);
                        let second = pal.get(1).copied().unwrap_or([255, 255, 255]);
                        std::fs::write(&target, media::to_svg(&img, first, second)).map_err(|e| e.to_string())
                    }
                    "screens" => {
                        // like the original, dot geometry comes from the source with only Adjustments applied
                        let source = pipeline::apply_transform(&src, &proj.transform);
                        let mut adjusted = source.clone();
                        for e in &proj.pipeline {
                            if let EffectSettings::Adjustments(a) = &e.settings {
                                if a.enabled {
                                    crate::effects::apply_adjustments(&mut adjusted, a);
                                }
                            }
                        }
                        let dots = crate::effects::halftone_dots(&adjusted, &proj.dither().halftone);
                        media::write_screens(&target, &stem, &dots, &img, original_path.as_deref(), &source)
                    }
                    other => media::save_image(&img, &target, other, &settings),
                }
            };
            let mut p = pr.lock().unwrap();
            p.done = 1;
            p.finished = true;
            p.output = Some(target);
            if let Err(e) = res {
                p.error = Some(e);
            }
        });
        self.task =
            Some(Task { label: "Exporting".into(), batch: false, progress, cancel: Arc::new(AtomicBool::new(false)) });
    }

    fn export_animation(&mut self, format: &str) {
        let Some(m) = self.media.clone() else { return };
        let stem = self.export_stem();
        let ext = if format == "gif" { "gif" } else { "mp4" };
        if ext == "mp4" && self.ffmpeg.is_none() {
            self.ffmpeg = video::find_ffmpeg();
            if self.ffmpeg.is_none() {
                self.modal = Some(Modal::Ffmpeg { pending: None });
                return;
            }
        }
        let name = self.settings.file_name(&stem, ext);
        let Some(target) = self.save_dialog(&name, if ext == "gif" { "GIF animation" } else { "MP4 video" }, &[ext])
        else {
            return;
        };
        let proj = self.project.clone();
        let tl = self.timeline.clone();
        let n = self.frame_count();
        let fps = self.fps();
        let ff = self.ffmpeg.clone();
        let progress =
            Arc::new(Mutex::new(TaskProgress { total: n, message: "Rendering frames".into(), ..Default::default() }));
        let cancel = Arc::new(AtomicBool::new(false));
        let (pr, cn) = (progress.clone(), cancel.clone());
        std::thread::spawn(move || {
            let res: Result<(), String> = (|| {
                let mut stream = match (&m.kind, &ff, &m.video) {
                    (MediaKind::Video, Some(ff), Some(info)) => Some(FrameStream::open(ff, info, 0, None)?),
                    _ => None,
                };
                let frame_src = |i: usize, stream: &mut Option<FrameStream>| -> Option<RgbaImage> {
                    match m.kind {
                        MediaKind::Video => stream.as_mut().and_then(|s| s.next_frame()),
                        MediaKind::Gif => m.frames.get(i).map(|f| (**f).clone()),
                        MediaKind::Image => Some((*m.still).clone()),
                    }
                };
                if ext == "gif" {
                    let mut frames = Vec::new();
                    let mut delays = Vec::new();
                    for i in 0..n {
                        if cn.load(Ordering::Relaxed) {
                            return Err("Export cancelled".into());
                        }
                        let Some(f) = frame_src(i, &mut stream) else { break };
                        let p = tl.project_at(&proj, i);
                        frames.push(pipeline::render(&f, &p, i as f32 / fps.max(1.0)));
                        delays.push(match m.kind {
                            MediaKind::Gif => m.delays_ms.get(i).cloned().unwrap_or(100),
                            _ => (1000.0 / fps.max(1.0)).round() as u32,
                        });
                        pr.lock().unwrap().done = i + 1;
                    }
                    pr.lock().unwrap().message = "Writing GIF".into();
                    media::save_gif(&frames, &delays, &target)
                } else {
                    let ff = ff.clone().ok_or("FFmpeg is not installed")?;
                    let mut enc: Option<video::Encoder> = None;
                    for i in 0..n {
                        if cn.load(Ordering::Relaxed) {
                            return Err("Export cancelled".into());
                        }
                        let Some(f) = frame_src(i, &mut stream) else { break };
                        let p = tl.project_at(&proj, i);
                        let out = pipeline::render(&f, &p, i as f32 / fps.max(1.0));
                        if enc.is_none() {
                            let has_audio = m.video.as_ref().map(|v| v.has_audio).unwrap_or(false);
                            let audio = if m.kind == MediaKind::Video && has_audio { m.path.as_deref() } else { None };
                            enc = Some(video::Encoder::start(&ff, &target, out.width(), out.height(), fps, audio)?);
                        }
                        enc.as_mut().unwrap().push(&out)?;
                        pr.lock().unwrap().done = i + 1;
                    }
                    pr.lock().unwrap().message = "Finishing video".into();
                    enc.ok_or("No frames were rendered")?.finish()
                }
            })();
            let mut p = pr.lock().unwrap();
            p.finished = true;
            p.output = Some(target);
            if let Err(e) = res {
                p.error = Some(e);
            }
        });
        self.task = Some(Task {
            label: if ext == "gif" { "Exporting GIF".into() } else { "Exporting video".into() },
            batch: false,
            progress,
            cancel,
        });
    }

    pub fn start_batch(&mut self, b: BatchState) {
        let proj = self.project.clone();
        let settings = self.settings.clone();
        let n = b.files.len();
        let progress =
            Arc::new(Mutex::new(TaskProgress { total: n, message: "Processing".into(), ..Default::default() }));
        let cancel = Arc::new(AtomicBool::new(false));
        let (pr, cn) = (progress.clone(), cancel.clone());
        std::thread::spawn(move || {
            let out_dir = PathBuf::from(&b.out_dir);
            let _ = std::fs::create_dir_all(&out_dir);
            for (i, f) in b.files.iter().enumerate() {
                if cn.load(Ordering::Relaxed) {
                    pr.lock().unwrap().error = Some("Batch cancelled".into());
                    break;
                }
                pr.lock().unwrap().message = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let res = media::load_image_file(f).and_then(|m| {
                    let img = pipeline::render(&m.still, &proj, 0.0);
                    let ext = if b.format == "jpeg" { "jpg" } else { b.format.as_str() };
                    let name = settings.file_name(&crate::util::file_stem(f), ext);
                    media::save_image(&img, &out_dir.join(name), &b.format, &settings)
                });
                let mut p = pr.lock().unwrap();
                p.done = i + 1;
                match res {
                    Ok(()) => p.succeeded += 1,
                    Err(e) => p.failed.push((f.display().to_string(), e)),
                }
            }
            let mut p = pr.lock().unwrap();
            p.finished = true;
            p.output = Some(out_dir);
        });
        self.task = Some(Task { label: "Batch Export".into(), batch: true, progress, cancel });
    }

    // ------------------------------------------------------------------ sessions & presets

    pub fn export_session(&mut self) {
        let s = Session {
            app: APP_NAME.into(),
            version: VERSION.into(),
            media_path: self.media.as_ref().and_then(|m| m.path.as_ref().map(|p| p.display().to_string())),
            project: self.project.clone(),
            animation: self.timeline.clone(),
        };
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(format!("{}-session.json", self.export_stem()))
            .add_filter("Session", &["json"])
            .save_file()
        {
            match serde_json::to_string_pretty(&s)
                .map_err(|e| e.to_string())
                .and_then(|t| std::fs::write(&p, t).map_err(|e| e.to_string()))
            {
                Ok(()) => self.status = "Session saved".into(),
                Err(e) => self.modal = Some(Modal::Message { title: "Could not save session".into(), body: e }),
            }
        }
    }

    pub fn import_session(&mut self, ctx: &egui::Context) {
        let Some(p) = rfd::FileDialog::new().add_filter("Session", &["json"]).pick_file() else { return };
        let res: Result<Session, String> = std::fs::read_to_string(&p)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str(&t).map_err(|e| format!("Not a session file: {e}")));
        match res {
            Ok(s) => {
                if let Some(mp) = &s.media_path {
                    let path = PathBuf::from(mp);
                    if path.exists() {
                        self.open_path(ctx, &path);
                    }
                }
                self.project = s.project;
                self.timeline = s.animation;
                self.status = "Session loaded".into();
            }
            Err(e) => self.modal = Some(Modal::Message { title: "Could not load session".into(), body: e }),
        }
    }

    pub fn save_preset(&mut self, name: &str, description: &str) {
        self.presets.retain(|p| p.name != name);
        self.presets.push(Preset {
            name: name.to_string(),
            description: description.to_string(),
            created: crate::util::now_unix(),
            project: self.project.clone(),
        });
        settings::save_presets(&self.presets);
        self.selected_preset = self.presets.iter().position(|p| p.name == name);
        self.status = format!("Saved preset \"{name}\"");
    }

    pub fn load_preset(&mut self, i: usize) {
        if let Some(p) = self.presets.get(i) {
            let transform = self.project.transform;
            self.project = p.project.clone();
            self.project.transform = transform;
            self.status = format!("Loaded preset \"{}\"", p.name);
        }
    }

    pub fn import_preset(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("Preset", &["json"]).pick_file() else { return };
        let res: Result<Preset, String> = std::fs::read_to_string(&p)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str(&t).map_err(|e| format!("Not a preset file: {e}")));
        match res {
            Ok(pr) => {
                let name = pr.name.clone();
                self.presets.retain(|q| q.name != name);
                self.presets.push(pr);
                settings::save_presets(&self.presets);
                self.selected_preset = Some(self.presets.len() - 1);
                self.status = format!("Imported preset \"{name}\"");
            }
            Err(e) => self.modal = Some(Modal::Message { title: "Could not import preset".into(), body: e }),
        }
    }

    pub fn export_preset(&mut self, i: usize) {
        let Some(pr) = self.presets.get(i).cloned() else { return };
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(format!("{}.json", pr.name))
            .add_filter("Preset", &["json"])
            .save_file()
        {
            match serde_json::to_string_pretty(&pr)
                .map_err(|e| e.to_string())
                .and_then(|t| std::fs::write(&p, t).map_err(|e| e.to_string()))
            {
                Ok(()) => self.status = "Preset exported".into(),
                Err(e) => self.modal = Some(Modal::Message { title: "Could not export preset".into(), body: e }),
            }
        }
    }

    // ------------------------------------------------------------------ frame loop

    fn handle_tasks(&mut self) {
        let mut finished = None;
        if let Some(task) = &self.task {
            let p = task.progress.lock().unwrap();
            if p.finished {
                finished =
                    Some((task.batch, p.error.clone(), p.output.clone(), p.succeeded, p.failed.clone(), p.total));
            }
        }
        if let Some((batch, err, out, ok, failed, total)) = finished {
            self.task = None;
            if batch {
                let mut body = format!("{ok} of {total} files exported.");
                if let Some(o) = &out {
                    body.push_str(&format!("\nSaved to {}", o.display()));
                }
                if !failed.is_empty() {
                    body.push_str("\n\nFailed:");
                    for (f, e) in failed.iter().take(20) {
                        body.push_str(&format!("\n• {f}: {e}"));
                    }
                }
                if let Some(e) = err {
                    body.push_str(&format!("\n\n{e}"));
                }
                self.modal = Some(Modal::Message { title: "Batch Complete".into(), body });
            } else if let Some(e) = err {
                self.modal = Some(Modal::Message { title: "Export failed".into(), body: e });
            } else {
                self.status = format!("Exported {}", out.map(|o| o.display().to_string()).unwrap_or_default());
                if self.settings.count_export() && self.modal.is_none() {
                    self.settings.star_asked = true;
                    self.modal = Some(Modal::Star);
                }
                self.settings.save();
            }
        }
    }

    /// Opens the source code on GitHub, where people can also leave a star.
    pub fn open_repo(&mut self, ctx: &egui::Context) {
        self.settings.star_asked = true;
        self.settings.save();
        ctx.open_url(egui::OpenUrl::new_tab(REPO_URL));
    }

    pub fn open_support(&self, ctx: &egui::Context) {
        ctx.open_url(egui::OpenUrl::new_tab(SUPPORT_URL));
    }

    /// Tells about a new version when nothing else is going on, and restarts after an update.
    fn handle_update(&mut self, ctx: &egui::Context) {
        let state = self.update.lock().unwrap().clone();
        let answered = matches!(state, update::State::Current | update::State::Available(_));
        if answered && self.settings.update_check_due(crate::util::now_unix()) {
            self.settings.updates_checked = crate::util::now_unix();
            self.settings.save();
            if let update::State::Available(r) = &state {
                // a check by hand already shows its answer
                let shown = matches!(self.modal, Some(Modal::Update));
                self.update_news = !shown && r.version != self.settings.skipped_version;
            }
        }
        if self.update_news && self.modal.is_none() && self.task.is_none() && !self.playing {
            self.update_news = false;
            self.modal = Some(Modal::Update);
        }
        if state == update::State::Restart {
            self.confirm_close(ctx);
        }
    }

    /// The new version is on its way: its window stays until the restart.
    pub fn is_updating(&self) -> bool {
        matches!(*self.update.lock().unwrap(), update::State::Downloading { .. } | update::State::Restart)
    }

    pub fn check_updates(&mut self, ctx: &egui::Context) {
        update::check(&self.update, ctx);
        self.modal = Some(Modal::Update);
    }

    fn handle_drops(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
        });
        if let Some(p) = files.first() {
            self.open_path(ctx, p);
        }
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.settings.confirm_on_close
            && self.media.is_some()
            && self.screenshot.is_none()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.modal = Some(Modal::ConfirmClose);
        }
    }

    pub fn confirm_close(&mut self, ctx: &egui::Context) {
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        self.frames_drawn += 1;
        ctx.request_repaint();
        if self.frames_drawn >= 120 && !self.shot_requested {
            self.shot_requested = true;
            let done = self.shot_done.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.resolution();
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in img.pixels().iter() {
                    buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
                }
                if let Some(rgba) = RgbaImage::from_raw(w as u32, h as u32, buf) {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    if let Err(e) = rgba.save(&path) {
                        eprintln!("screenshot failed: {e}");
                    }
                }
                done.store(true, Ordering::SeqCst);
            });
        }
        if self.shot_done.load(Ordering::SeqCst) {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.frames_drawn > 1200 {
            std::process::exit(1);
        }
    }

    /// Lets Slobby react to what changed since the last frame.
    fn tell_mascot(&mut self) {
        let d = self.project.dither();
        let now = MascotView {
            media: self.media.as_ref().map(|_| self.media_version),
            exporting: self.task.is_some(),
            trouble: matches!(&self.modal, Some(Modal::Message { title, .. }) if title != "Batch Complete"),
            style: if d.category == "halftone" { d.category.clone() } else { d.style.clone() },
        };
        let was = std::mem::replace(&mut self.mascot_saw, now.clone());
        let cue = if now.trouble && !was.trouble {
            Cue::Failed
        } else if was.exporting && !now.exporting {
            Cue::Exported
        } else if now.media != was.media {
            if now.media.is_some() {
                Cue::Loaded
            } else {
                Cue::Cleared
            }
        } else if now.style != was.style && !was.style.is_empty() {
            Cue::Restyled
        } else {
            return;
        };
        self.mascot.react(cue);
    }

    pub fn frame_logic(&mut self, ctx: &egui::Context) {
        self.handle_close(ctx);
        self.handle_drops(ctx);
        self.handle_tasks();
        self.handle_update(ctx);
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        self.drive_playback(ctx);
        self.drive_render(ctx, pointer_down);
        self.commit_history(pointer_down);
        self.tell_mascot();
        if self.task.is_some() || self.worker.busy || self.dl.lock().map(|d| d.running).unwrap_or(false) {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.handle_screenshot(ctx);
    }
}

impl eframe::App for SlobApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frame_logic(&ctx);
        self.shortcuts(&ctx);
        self.draw(ui);
        self.draw_modals(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.t.bg.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        self.settings.save();
    }
}
