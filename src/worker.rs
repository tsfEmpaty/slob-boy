//! Background rendering so the window never freezes while effects run.

use crate::pipeline::{render_preview, Project};
use crate::video::{self, VideoInfo};
use image::RgbaImage;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub enum Source {
    Image(Arc<RgbaImage>),
    VideoFrame { ffmpeg: PathBuf, info: VideoInfo, index: usize, max_side: u32 },
}

pub struct Job {
    pub id: u64,
    pub source: Source,
    pub project: Project,
    pub time: f32,
    pub quality: f32,
    /// Width of the media at full size; video frames may be decoded smaller.
    pub full_width: u32,
}

pub struct JobResult {
    pub id: u64,
    pub image: Option<RgbaImage>,
    /// The unprocessed frame, when it was decoded for this job.
    pub raw: Option<Arc<RgbaImage>>,
    pub error: Option<String>,
    pub millis: u128,
}

pub struct Worker {
    tx: Sender<Job>,
    rx: Receiver<JobResult>,
    next: u64,
    /// Results of jobs before this one belong to media that is gone.
    oldest: u64,
    pub pending: u64,
    pub busy: bool,
}

impl Worker {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        let (tx, jrx) = channel::<Job>();
        let (rtx, rx) = channel::<JobResult>();
        std::thread::Builder::new()
            .name("render".into())
            .spawn(move || {
                let mut cache: Option<(PathBuf, usize, u32, Arc<RgbaImage>)> = None;
                while let Ok(mut job) = jrx.recv() {
                    // only the newest request matters
                    while let Ok(newer) = jrx.try_recv() {
                        job = newer;
                    }
                    let start = std::time::Instant::now();
                    let mut raw = None;
                    let src: Result<Arc<RgbaImage>, String> = match job.source {
                        Source::Image(img) => Ok(img),
                        Source::VideoFrame { ffmpeg, info, index, max_side } => if let Some((p, i, m, img)) = &cache {
                            if *p == info.path && *i == index && *m == max_side {
                                Ok(img.clone())
                            } else {
                                video::read_frame(&ffmpeg, &info, index, Some(max_side)).map(Arc::new)
                            }
                        } else {
                            video::read_frame(&ffmpeg, &info, index, Some(max_side)).map(Arc::new)
                        }
                        .inspect(|img| {
                            cache = Some((info.path.clone(), index, max_side, img.clone()));
                            raw = Some(img.clone());
                        }),
                    };
                    let res = match src {
                        Ok(img) => {
                            let reduction = img.width() as f32 / job.full_width.max(1) as f32;
                            let out = render_preview(&img, &job.project, job.time, job.quality, reduction);
                            JobResult {
                                id: job.id,
                                image: Some(out),
                                raw,
                                error: None,
                                millis: start.elapsed().as_millis(),
                            }
                        }
                        Err(e) => JobResult { id: job.id, image: None, raw, error: Some(e), millis: 0 },
                    };
                    if rtx.send(res).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .expect("render thread");
        Worker { tx, rx, next: 1, oldest: 1, pending: 0, busy: false }
    }

    pub fn submit(&mut self, source: Source, project: Project, time: f32, quality: f32, full_width: u32) {
        let id = self.next;
        self.next += 1;
        self.pending = id;
        self.busy = true;
        let _ = self.tx.send(Job { id, source, project, time, quality, full_width });
    }

    /// Ignore everything submitted so far, because the media was replaced or closed.
    pub fn discard(&mut self) {
        self.oldest = self.next;
        self.busy = false;
    }

    /// Newest finished result, if any.
    pub fn poll(&mut self) -> Option<JobResult> {
        let mut last = None;
        while let Ok(r) = self.rx.try_recv() {
            if r.id >= self.oldest {
                last = Some(r);
            }
        }
        if let Some(r) = &last {
            if r.id >= self.pending {
                self.busy = false;
            }
        }
        last
    }
}
