//! Dialog windows.

use crate::app::{BatchState, Modal, SettingsTab, SlobApp, APP_NAME, VERSION};
use crate::pipeline::Kind;
use crate::theme::{Theme, THEMES};
use crate::update::State;
use crate::widgets::{self, Icon};
use eframe::egui::{self, vec2, Align, CornerRadius, Layout, Margin, RichText, Sense, Stroke, StrokeKind};

fn frame(t: &Theme) -> egui::Frame {
    egui::Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CornerRadius::same(t.radius.saturating_add(6)))
        .inner_margin(Margin::same(20))
}

/// Header with title and close button; returns true when closed.
fn header(ui: &mut egui::Ui, t: &Theme, title: &str) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(18.0).color(t.text).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, t, Icon::Close, 26.0, false, "Close (ESC)").clicked() {
                close = true;
            }
        });
    });
    ui.add_space(8.0);
    close
}

fn shortcut_row(ui: &mut egui::Ui, t: &Theme, keys: &[&str], desc: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        ui.allocate_ui_with_layout(vec2(170.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    ui.label(RichText::new("+").size(11.0).color(t.text_faint));
                }
                widgets::kbd(ui, t, k);
            }
        });
        ui.label(RichText::new(desc).color(t.text_dim));
    });
}

impl SlobApp {
    pub fn draw_modals(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else { return };
        let t = self.t;
        let mut close = false;
        let id = egui::Id::unique("modal");
        match &mut modal {
            Modal::Help => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(540.0);
                    close = header(ui, &t, "Keyboard Shortcuts");
                    let c = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
                    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                        widgets::section_title(ui, &t, "General");
                        shortcut_row(ui, &t, &[c, "/"], "Toggle this help menu");
                        shortcut_row(ui, &t, &[c, "T"], "Toggle light/dark theme");
                        shortcut_row(ui, &t, &[c, "O"], "Import an image or video");
                        shortcut_row(ui, &t, &[c, "E"], "Export");
                        shortcut_row(ui, &t, &["ESC"], "Close dialogs");
                        shortcut_row(ui, &t, &["F11"], "Toggle fullscreen");
                        widgets::section_title(ui, &t, "Edit");
                        shortcut_row(ui, &t, &[c, "Z"], "Undo");
                        shortcut_row(ui, &t, &[c, "Y"], "Redo");
                        widgets::section_title(ui, &t, "Image Transform");
                        shortcut_row(ui, &t, &[c, "["], "Rotate left 90°");
                        shortcut_row(ui, &t, &[c, "]"], "Rotate right 90°");
                        shortcut_row(ui, &t, &[c, "Shift", "H"], "Flip horizontal");
                        shortcut_row(ui, &t, &[c, "Shift", "J"], "Flip vertical");
                        widgets::section_title(ui, &t, "Import / Export");
                        shortcut_row(ui, &t, &[c, "V"], "Paste image from clipboard");
                        shortcut_row(ui, &t, &[c, "C"], "Copy current image to clipboard");
                        shortcut_row(ui, &t, &["Drop file"], "Open a dropped image or video");
                        widgets::section_title(ui, &t, "Viewport");
                        shortcut_row(ui, &t, &["Scroll"], "Zoom in/out");
                        shortcut_row(ui, &t, &["Click", "Drag"], "Pan around image");
                        shortcut_row(ui, &t, &["+"], "Zoom in");
                        shortcut_row(ui, &t, &["-"], "Zoom out");
                        shortcut_row(ui, &t, &["0"], "Reset view to 100%");
                        widgets::section_title(ui, &t, "Video & Animation");
                        shortcut_row(ui, &t, &["Space"], "Play / pause");
                        shortcut_row(ui, &t, &["←", "→"], "Previous / next frame (Shift: 10 frames)");
                        widgets::section_title(ui, &t, "Controls");
                        shortcut_row(ui, &t, &["Scroll", "Slider"], "Adjust slider value (enable in Settings)");
                    });
                });
            }
            Modal::Settings(tab) => {
                let tab_val = *tab;
                let mut new_tab = tab_val;
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(640.0);
                    close = header(ui, &t, "Settings");
                    ui.horizontal(|ui| {
                        for (k, label) in [
                            (SettingsTab::About, "About"),
                            (SettingsTab::General, "General"),
                            (SettingsTab::Export, "Export"),
                            (SettingsTab::Library, "Library"),
                            (SettingsTab::Licenses, "Licenses"),
                        ] {
                            if ui.selectable_label(tab_val == k, label).clicked() {
                                new_tab = k;
                            }
                        }
                    });
                    ui.separator();
                    // the dialog keeps the height it opened with, so the list has to ask for its own
                    let height = ctx.content_rect().height() * 0.68;
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .min_scrolled_height(height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| match tab_val {
                            SettingsTab::About => self.settings_about(ui, ctx),
                            SettingsTab::General => self.settings_general(ui, ctx),
                            SettingsTab::Export => self.settings_export(ui),
                            SettingsTab::Library => self.settings_library(ui),
                            SettingsTab::Licenses => settings_licenses(ui, &t),
                        });
                });
                *tab = new_tab;
                if close {
                    self.settings.save();
                }
            }
            Modal::AddEffect => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(420.0);
                    close = header(ui, &t, "Add Effect");
                    for k in Kind::ADDABLE {
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                        let fill = if resp.hovered() { t.surface_hover } else { t.bg.lerp_to_gamma(t.surface, 0.5) };
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(t.radius + 2),
                            fill,
                            Stroke::new(1.0, t.border),
                            StrokeKind::Inside,
                        );
                        widgets::paint_icon(
                            ui.painter(),
                            egui::Rect::from_center_size(rect.left_center() + vec2(24.0, 0.0), vec2(20.0, 20.0)),
                            crate::ui::kind_icon(k),
                            t.accent,
                        );
                        ui.painter().text(
                            rect.left_top() + vec2(48.0, 9.0),
                            egui::Align2::LEFT_TOP,
                            k.label(),
                            egui::FontId::proportional(14.0),
                            t.text,
                        );
                        ui.painter().text(
                            rect.left_top() + vec2(48.0, 29.0),
                            egui::Align2::LEFT_TOP,
                            k.description(),
                            egui::FontId::proportional(11.0),
                            t.text_faint,
                        );
                        if resp.clicked() {
                            self.add_effect(k);
                            close = true;
                        }
                        ui.add_space(4.0);
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            }
            Modal::SavePreset { name, description, error } => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(420.0);
                    close = header(ui, &t, "Save Preset");
                    ui.label(RichText::new("Name *").color(t.text_dim));
                    ui.add(
                        egui::TextEdit::singleline(name).hint_text("e.g. Gameboy Glow").desired_width(f32::INFINITY),
                    );
                    ui.label(RichText::new("Description (optional)").color(t.text_dim));
                    ui.add(egui::TextEdit::multiline(description).desired_rows(3).desired_width(f32::INFINITY));
                    ui.label(
                        RichText::new("Saves the whole effect pipeline, the dither style and the palette.")
                            .size(12.0)
                            .color(t.text_faint),
                    );
                    if !error.is_empty() {
                        ui.colored_label(t.danger, error.as_str());
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if ui.button("Save Preset").clicked() {
                            if name.trim().is_empty() {
                                *error = "Please enter a name".into();
                            } else {
                                let (n, d) = (name.trim().to_string(), description.clone());
                                self.save_preset(&n, &d);
                                close = true;
                            }
                        }
                    });
                });
            }
            Modal::ExportPalette { name, category, error } => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(420.0);
                    close = header(ui, &t, "Export Palette");
                    ui.label(RichText::new("Palette name *").color(t.text_dim));
                    ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                    ui.label(RichText::new("Category *").color(t.text_dim));
                    ui.add(egui::TextEdit::singleline(category).desired_width(f32::INFINITY));
                    ui.label(RichText::new("Preview").color(t.text_dim));
                    let cols = self.project.dither().active_palette();
                    ui.horizontal_wrapped(|ui| {
                        for c in &cols {
                            widgets::swatch(ui, &t, *c, vec2(22.0, 22.0));
                        }
                    });
                    if !error.is_empty() {
                        ui.colored_label(t.danger, error.as_str());
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if ui.button("Export").clicked() {
                            if name.trim().is_empty() || category.trim().is_empty() {
                                *error = "Name and category are required".into();
                            } else {
                                let p = crate::palette::Palette {
                                    id: crate::palette::make_id(category, name),
                                    category: category.trim().into(),
                                    name: name.trim().into(),
                                    colors: cols.clone(),
                                    user: true,
                                };
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name(format!("{}.json", p.name))
                                    .add_filter("Palette", &["json"])
                                    .save_file()
                                {
                                    match std::fs::write(&path, crate::palette::palette_to_json(&p)) {
                                        Ok(()) => {
                                            let _ = self.palettes.save_user(p.clone());
                                            let d = self.project.dither_mut();
                                            d.palette_category = p.category.clone();
                                            d.palette_id = crate::palette::make_id(&p.category, &p.name);
                                            self.status = "Palette exported and added to your library".into();
                                            close = true;
                                        }
                                        Err(e) => *error = e.to_string(),
                                    }
                                }
                            }
                        }
                    });
                });
            }
            Modal::ImportPalette { recursive, result } => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(480.0);
                    close = header(ui, &t, "Import Palette");
                    ui.label(
                        RichText::new("Import a single palette or multiple palettes from a folder or ZIP file.")
                            .color(t.text_dim),
                    );
                    ui.add_space(8.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 46.0],
                            egui::Button::new("Individual Palette — one JSON file"),
                        )
                        .clicked()
                    {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Palette", &["json"]).pick_file() {
                            let res = std::fs::read_to_string(&p)
                                .map_err(|e| e.to_string())
                                .and_then(|txt| crate::palette::parse_palette_json(&txt, &crate::util::file_stem(&p)));
                            *result = Some(match res {
                                Ok(pal) => {
                                    let (cat, pid, cols) = (
                                        pal.category.clone(),
                                        crate::palette::make_id(&pal.category, &pal.name),
                                        pal.colors.clone(),
                                    );
                                    match self.palettes.save_user(pal) {
                                        Ok(()) => {
                                            let d = self.project.dither_mut();
                                            d.palette_category = cat;
                                            d.palette_id = pid;
                                            d.color_depth = cols.len();
                                            d.colors = cols;
                                            "Imported 1 palette and selected it.".into()
                                        }
                                        Err(e) => format!("Failed: {e}"),
                                    }
                                }
                                Err(e) => format!("Failed: {e}"),
                            });
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new("Bulk Import").color(t.text).strong());
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 8.0) / 2.0;
                        if ui.add_sized([w, 40.0], egui::Button::new("From Folder")).clicked() {
                            if let Some(dir) =
                                rfd::FileDialog::new().set_title("Select Folder Containing Palettes").pick_folder()
                            {
                                let rep = crate::palette::import_folder(&mut self.palettes, &dir, *recursive);
                                *result = Some(report_text(&rep));
                            }
                        }
                        if ui.add_sized([w, 40.0], egui::Button::new("From ZIP File")).clicked() {
                            if let Some(z) = rfd::FileDialog::new()
                                .set_title("Select ZIP File")
                                .add_filter("ZIP", &["zip"])
                                .pick_file()
                            {
                                let rep = crate::palette::import_zip(&mut self.palettes, &z, *recursive);
                                *result = Some(report_text(&rep));
                            }
                        }
                    });
                    ui.checkbox(recursive, "Include subfolders").on_hover_text(
                        "When on, imports JSON files from subfolders. When off, only the top level is scanned.",
                    );
                    if let Some(r) = result {
                        ui.add_space(6.0);
                        ui.label(RichText::new(r.as_str()).color(t.text_dim));
                    }
                    ui.add_space(8.0);
                    if ui.button("Done").clicked() {
                        close = true;
                    }
                });
            }
            Modal::Batch(b) => {
                let mut start: Option<BatchState> = None;
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(520.0);
                    close = header(ui, &t, "Batch Export");
                    ui.label(RichText::new("1. Select images").color(t.text).strong());
                    ui.label(
                        RichText::new("Every image is processed with the current pipeline, style and palette.")
                            .size(12.0)
                            .color(t.text_faint),
                    );
                    if ui.button("Select Files…").clicked() {
                        if let Some(files) =
                            rfd::FileDialog::new().add_filter("Images", crate::media::IMAGE_EXTS).pick_files()
                        {
                            b.files = files;
                        }
                    }
                    if !b.files.is_empty() {
                        ui.label(RichText::new(format!("{} files selected", b.files.len())).color(t.text_dim));
                        for f in b.files.iter().take(6) {
                            ui.label(
                                RichText::new(
                                    f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                                )
                                .size(12.0)
                                .color(t.text_faint),
                            );
                        }
                        if b.files.len() > 6 {
                            ui.label(
                                RichText::new(format!("…and {} more", b.files.len() - 6))
                                    .size(12.0)
                                    .color(t.text_faint),
                            );
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("2. Output folder").color(t.text).strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut b.out_dir)
                                .desired_width(380.0)
                                .hint_text("Choose a folder"),
                        );
                        if ui.button("Browse").clicked() {
                            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                b.out_dir = d.display().to_string();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new("3. Format").color(t.text).strong());
                    let opts = vec![
                        ("png".to_string(), "PNG".to_string()),
                        ("jpeg".to_string(), "JPEG".to_string()),
                        ("webp".to_string(), "WebP".to_string()),
                    ];
                    widgets::combo(ui, "bfmt", &mut b.format, &opts);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        let ok = !b.files.is_empty() && !b.out_dir.trim().is_empty() && self.task.is_none();
                        if ui.add_enabled(ok, egui::Button::new(format!("Export {} Files", b.files.len()))).clicked() {
                            start = Some(b.clone());
                            close = true;
                        }
                    });
                });
                if let Some(b) = start {
                    self.start_batch(b);
                }
            }
            Modal::CreateAnimation { duration, fps } => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(400.0);
                    close = header(ui, &t, "Create Animation");
                    ui.label(RichText::new("Duration (seconds)").color(t.text_dim));
                    let mut d = duration.to_string();
                    let dopts: Vec<(String, String)> =
                        [3, 5, 10, 15, 30, 60].iter().map(|s| (s.to_string(), format!("{s} seconds"))).collect();
                    if widgets::combo(ui, "anim_d", &mut d, &dopts) {
                        *duration = d.parse().unwrap_or(5);
                    }
                    ui.label(RichText::new("Frame Rate (FPS)").color(t.text_dim));
                    let mut f = fps.to_string();
                    let fopts = vec![
                        ("24".to_string(), "24 FPS (Film)".to_string()),
                        ("30".to_string(), "30 FPS (Standard)".to_string()),
                        ("60".to_string(), "60 FPS (Smooth)".to_string()),
                    ];
                    if widgets::combo(ui, "anim_f", &mut f, &fopts) {
                        *fps = f.parse().unwrap_or(30);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "This will create a {} second animation at {} FPS ({} total frames)",
                            duration,
                            fps,
                            *duration * *fps
                        ))
                        .color(t.text_faint),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if ui.button("Create").clicked() {
                            self.anim_frames = (*duration * *fps) as usize;
                            self.anim_fps = *fps as f32;
                            self.anim_mode = true;
                            self.frame = 0;
                            if !self.project.has_temporal() && self.timeline.layers.is_empty() {
                                self.status =
                                    "Animation created — add Temporal Variation or animation layers to make it move"
                                        .into();
                            }
                            close = true;
                        }
                    });
                });
            }
            Modal::SourcePalettes => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(380.0);
                    close = header(ui, &t, "Source Palettes");
                    ui.label(
                        RichText::new("Generate source palettes from the first frame of this video?").color(t.text_dim),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("No").clicked() {
                            close = true;
                        }
                        if ui.button("Yes").clicked() {
                            self.generate_source_palettes();
                            close = true;
                        }
                    });
                });
            }
            Modal::Ffmpeg { pending } => {
                let st = self.dl.lock().unwrap().clone();
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(440.0);
                    close = header(ui, &t, "Video Engine");
                    ui.label(RichText::new("FFmpeg").size(15.0).color(t.text).strong());
                    ui.label(RichText::new("Video import and MP4 export use FFmpeg, a free video tool. It is downloaded once (about 80-120 MB) and kept in the app's data folder.").color(t.text_dim));
                    if cfg!(target_os = "linux") {
                        ui.label(RichText::new("Tip: on Linux you can also install it with your package manager (for example: sudo apt install ffmpeg).").size(12.0).color(t.text_faint));
                    }
                    ui.add_space(8.0);
                    if st.running {
                        let frac = if st.total > 0 { st.received as f32 / st.total as f32 } else { 0.0 };
                        ui.add(egui::ProgressBar::new(frac).show_percentage());
                        ui.label(RichText::new(format!("{:.1} MB downloaded. Please keep {APP_NAME} open while this completes.", st.received as f32 / 1_048_576.0)).size(12.0).color(t.text_faint));
                    } else if st.done {
                        ui.label(RichText::new("FFmpeg installed successfully.").color(t.accent));
                    } else if let Some(e) = &st.error {
                        ui.colored_label(t.danger, format!("Installation failed: {e}"));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if st.done {
                            if ui.button("Done").clicked() {
                                self.ffmpeg = crate::video::find_ffmpeg();
                                close = true;
                                if let Some(p) = pending.take() {
                                    self.open_video(ctx, &p);
                                }
                            }
                        } else if st.running {
                            ui.add(egui::Spinner::new());
                        } else {
                            if ui.button("Not now").clicked() {
                                close = true;
                            }
                            let label = if st.error.is_some() { "Retry" } else { "Download FFmpeg" };
                            if ui.button(label).clicked() {
                                crate::video::start_download(self.dl.clone(), ctx.clone());
                            }
                        }
                    });
                });
            }
            Modal::ConfirmClear => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(360.0);
                    close = header(ui, &t, "Clear");
                    ui.label(
                        RichText::new("Remove the current media from the viewport? Your settings stay as they are.")
                            .color(t.text_dim),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if ui.button("Clear").clicked() {
                            self.clear();
                            close = true;
                        }
                    });
                });
            }
            Modal::ConfirmClose => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(360.0);
                    close = header(ui, &t, "Quit?");
                    ui.label(RichText::new("You have unsaved work. Quit anyway?").color(t.text_dim));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if ui.button("Quit").clicked() {
                            close = true;
                            self.confirm_close(ctx);
                        }
                    });
                });
            }
            Modal::Star => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(400.0);
                    close = header(ui, &t, "Enjoying Slob Boy?");
                    ui.vertical_centered(|ui| {
                        self.about_mascot.show(ui, &t, vec2(160.0, 130.0), self.settings.animate_mascot, false);
                    });
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "The app is free and open source. A star on GitHub costs nothing, helps other people \
                             find it and motivates us to build new features.",
                        )
                        .color(t.text_dim),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new("We only ask once.").size(12.0).color(t.text_faint));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Star on GitHub").clicked() {
                            self.open_repo(ctx);
                            close = true;
                        }
                        if ui.button("Not now").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Modal::Update => {
                let state = self.update.lock().unwrap().clone();
                let response = egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(420.0);
                    let title = match &state {
                        State::Available(_) => "Update available",
                        _ => "Updates",
                    };
                    close = header(ui, &t, title);
                    match &state {
                        State::Idle | State::Checking => {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new());
                                ui.label(RichText::new("Looking for a new version").color(t.text_dim));
                            });
                        }
                        State::Current => {
                            ui.label(
                                RichText::new(format!("{APP_NAME} {VERSION} is the newest version.")).color(t.text_dim),
                            );
                        }
                        State::CheckFailed(e) => {
                            ui.colored_label(t.danger, e);
                        }
                        State::Available(r) => {
                            ui.label(
                                RichText::new(format!("{APP_NAME} {} is out. You have {VERSION}.", r.version))
                                    .color(t.text),
                            );
                            ui.add_space(8.0);
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                ui.label(RichText::new(&r.notes).color(t.text_dim));
                            });
                            ui.add_space(8.0);
                            let hint = if !r.installs_itself() {
                                "This copy cannot update itself. Download the new version from its page."
                            } else if self.has_media() {
                                "The app will close and open again. Save your work first."
                            } else {
                                "The app will close and open again."
                            };
                            ui.label(RichText::new(hint).size(12.0).color(t.text_faint));
                        }
                        State::Downloading { received, total } => {
                            let part = if *total > 0 { *received as f32 / *total as f32 } else { 0.0 };
                            ui.add(egui::ProgressBar::new(part).show_percentage());
                            let text = if *total > 0 && received == total {
                                "Installing"
                            } else {
                                "Downloading. The app will close and open again."
                            };
                            ui.label(RichText::new(text).size(12.0).color(t.text_faint));
                        }
                        State::InstallFailed(_, e) => {
                            ui.colored_label(t.danger, format!("The update was not installed. {e}"));
                        }
                        State::Restart => {
                            ui.label(RichText::new("Starting the new version").color(t.text_dim));
                        }
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| match &state {
                        State::Available(r) | State::InstallFailed(r, _) => {
                            let retry = matches!(state, State::InstallFailed(..));
                            if r.installs_itself() {
                                let label = if retry { "Try again" } else { "Update and restart" };
                                let free = self.task.is_none();
                                if ui.add_enabled(free, egui::Button::new(label)).clicked() {
                                    self.settings.save();
                                    crate::update::install(&self.update, ctx, r.clone());
                                }
                            }
                            if ui.button("Open its page").clicked() {
                                ctx.open_url(egui::OpenUrl::new_tab(r.page()));
                            }
                            if ui.button("Later").clicked() {
                                close = true;
                            }
                            if !retry && ui.button("Skip this version").clicked() {
                                self.settings.skipped_version = r.version.clone();
                                self.settings.save();
                                close = true;
                            }
                        }
                        State::CheckFailed(_) => {
                            if ui.button("Try again").clicked() {
                                crate::update::check(&self.update, ctx);
                            }
                            if ui.button("Close").clicked() {
                                close = true;
                            }
                        }
                        State::Current => close |= ui.button("OK").clicked(),
                        _ => {}
                    });
                });
                // an update that has started is not left without its window
                close = (close || response.should_close()) && !self.is_updating();
            }
            Modal::Message { title, body } => {
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(420.0);
                    close = header(ui, &t, title);
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        ui.label(RichText::new(body.as_str()).color(t.text_dim));
                    });
                    ui.add_space(10.0);
                    if ui.button("OK").clicked() {
                        close = true;
                    }
                });
            }
            Modal::AnimLayer { index, draft } => {
                let n = self.frame_count();
                egui::Modal::new(id).frame(frame(&t)).show(ctx, |ui| {
                    ui.set_width(420.0);
                    close =
                        header(ui, &t, if index.is_some() { "Edit Animation Layer" } else { "Add Animation Layer" });
                    ui.label(RichText::new("Setting").color(t.text_dim));
                    let opts: Vec<(String, String)> =
                        crate::timeline::PROPS.iter().map(|p| (p.key.to_string(), p.label.to_string())).collect();
                    if widgets::combo(ui, "aprop", &mut draft.property, &opts) {
                        if let Some(v) = crate::timeline::get_prop(&self.project, &draft.property) {
                            draft.from = v;
                            draft.to = v;
                        }
                    }
                    let p = crate::timeline::prop(&draft.property);
                    let (lo, hi) = p.map(|p| (p.min, p.max)).unwrap_or((0.0, 100.0));
                    if crate::timeline::get_prop(&self.project, &draft.property).is_none() {
                        ui.colored_label(t.danger, "This effect is not in the pipeline yet — add it first.");
                    }
                    let mut s = draft.start as f32 + 1.0;
                    let mut e = draft.end as f32 + 1.0;
                    widgets::slider_row(ui, &t, "Start frame", &mut s, 1.0, n as f32, 1.0, "", false, None);
                    widgets::slider_row(ui, &t, "End frame", &mut e, 1.0, n as f32, 1.0, "", false, None);
                    draft.start = (s as usize).saturating_sub(1);
                    draft.end = (e as usize).saturating_sub(1).max(draft.start + 1);
                    widgets::slider_row(
                        ui,
                        &t,
                        "From value",
                        &mut draft.from,
                        lo,
                        hi,
                        if hi - lo <= 20.0 { 0.1 } else { 1.0 },
                        "",
                        false,
                        None,
                    );
                    widgets::slider_row(
                        ui,
                        &t,
                        "To value",
                        &mut draft.to,
                        lo,
                        hi,
                        if hi - lo <= 20.0 { 0.1 } else { 1.0 },
                        "",
                        false,
                        None,
                    );
                    ui.label(RichText::new("Easing").color(t.text_dim));
                    let eo = vec![
                        ("linear".to_string(), "Linear".to_string()),
                        ("ease-in".to_string(), "Ease In".to_string()),
                        ("ease-out".to_string(), "Ease Out".to_string()),
                    ];
                    widgets::combo(ui, "aease", &mut draft.easing, &eo);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if let Some(i) = *index {
                            if ui.button("Delete").clicked() {
                                if i < self.timeline.layers.len() {
                                    self.timeline.layers.remove(i);
                                }
                                close = true;
                            }
                        }
                        if ui.button("Save").clicked() {
                            match *index {
                                Some(i) if i < self.timeline.layers.len() => self.timeline.layers[i] = draft.clone(),
                                _ => self.timeline.layers.push(draft.clone()),
                            }
                            close = true;
                        }
                    });
                });
            }
        }
        if !close && self.modal.is_none() {
            self.modal = Some(modal);
        }
    }

    // ------------------------------------------------------------------ settings tabs

    fn settings_about(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = self.t;
        ui.vertical_centered(|ui| {
            ui.add_space(14.0);
            self.about_mascot.show(ui, &t, vec2(160.0, 130.0), self.settings.animate_mascot, false);
            ui.add_space(10.0);
            ui.label(RichText::new(APP_NAME).size(22.0).color(t.text).strong());
            ui.label(RichText::new("Retro image and video dithering").color(t.text_dim));
        });
        ui.add_space(10.0);
        widgets::section_title(ui, &t, "Support the project");
        ui.label(
            RichText::new("Slob Boy is free and open source. A star on GitHub helps other people find it.")
                .color(t.text_dim),
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Source code on GitHub").clicked() {
                self.open_repo(ctx);
            }
            if ui.button("Donate").clicked() {
                self.open_support(ctx);
            }
        });
        ui.add_space(10.0);
        egui::Grid::new("about").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
            ui.label(RichText::new("Version").color(t.text_faint));
            ui.horizontal(|ui| {
                ui.label(VERSION);
                if ui.button("Check for updates").clicked() {
                    self.check_updates(ctx);
                }
            });
            ui.end_row();
            ui.label(RichText::new("Dither styles").color(t.text_faint));
            ui.label(format!("{}", crate::algorithms::ALGOS.len()));
            ui.end_row();
            ui.label(RichText::new("Palettes").color(t.text_faint));
            ui.label(format!("{}", self.palettes.palettes.len()));
            ui.end_row();
            ui.label(RichText::new("Platform").color(t.text_faint));
            ui.label(format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH));
            ui.end_row();
            ui.label(RichText::new("Settings folder").color(t.text_faint));
            ui.label(crate::util::config_dir().display().to_string());
            ui.end_row();
        });
        ui.add_space(8.0);
        if ui.button("Open settings folder").clicked() {
            open_folder(&crate::util::config_dir());
        }
    }

    fn settings_general(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let t = self.t;
        widgets::section_title(ui, &t, "Themes");
        let mut pick: Option<&str> = None;
        ui.horizontal_wrapped(|ui| {
            for th in THEMES {
                let (rect, resp) = ui.allocate_exact_size(vec2(112.0, 78.0), Sense::click());
                let active = self.settings.theme == th.id;
                ui.painter().rect(
                    rect,
                    CornerRadius::same(8),
                    th.panel,
                    Stroke::new(if active { 2.0 } else { 1.0 }, if active { t.accent } else { t.border }),
                    StrokeKind::Inside,
                );
                for (i, c) in [th.bg, th.surface, th.accent, th.text].iter().enumerate() {
                    let r = egui::Rect::from_min_size(
                        rect.left_top() + vec2(10.0 + i as f32 * 22.0, 10.0),
                        vec2(18.0, 18.0),
                    );
                    ui.painter().rect(r, CornerRadius::same(4), *c, Stroke::new(1.0, th.border), StrokeKind::Inside);
                }
                ui.painter().text(
                    rect.left_top() + vec2(10.0, 38.0),
                    egui::Align2::LEFT_TOP,
                    th.name.trim_start_matches("Slob Boy "),
                    egui::FontId::proportional(12.5),
                    th.text,
                );
                ui.painter().text(
                    rect.left_top() + vec2(10.0, 56.0),
                    egui::Align2::LEFT_TOP,
                    if active {
                        "Active"
                    } else if th.dark {
                        "Dark"
                    } else {
                        "Light"
                    },
                    egui::FontId::proportional(10.5),
                    th.text_dim,
                );
                if resp.clicked() {
                    pick = Some(th.id);
                }
            }
        });
        if let Some(id) = pick {
            self.set_theme(ctx, id);
        }
        widgets::section_title(ui, &t, "Color Management");
        ui.label(RichText::new("Color Profile — colour space embedded in exported images.").color(t.text_dim));
        let opts = vec![
            ("sRGB".to_string(), "sRGB (Default)".to_string()),
            ("Adobe RGB".to_string(), "Adobe RGB (compatible)".to_string()),
            ("ProPhoto RGB".to_string(), "ProPhoto RGB".to_string()),
        ];
        widgets::combo(ui, "icc", &mut self.settings.color_profile, &opts);

        widgets::section_title(ui, &t, "Preview Settings");
        let q = vec![
            ("low".to_string(), "Low (50%)".to_string()),
            ("medium".to_string(), "Medium (75%)".to_string()),
            ("original".to_string(), "Original (100%)".to_string()),
        ];
        widgets::combo(ui, "pq", &mut self.settings.preview_quality, &q);
        ui.label(
            RichText::new("Lower preview quality renders the viewport faster. Final exports are always full quality.")
                .size(12.0)
                .color(t.text_faint),
        );

        widgets::section_title(ui, &t, "Video Engine");
        let ff = self.ffmpeg.clone();
        ui.label(
            RichText::new(match &ff {
                Some(p) => format!("FFmpeg Status: installed ({})", p.display()),
                None => "FFmpeg Status: not installed".to_string(),
            })
            .color(t.text_dim),
        );
        ui.horizontal(|ui| {
            if ff.is_none() && ui.button("Install FFmpeg").clicked() {
                self.modal = Some(Modal::Ffmpeg { pending: None });
            }
            if ff.as_ref().map(|p| *p == crate::video::managed_path()).unwrap_or(false)
                && ui.button("Uninstall").clicked()
            {
                crate::video::uninstall();
                self.ffmpeg = crate::video::find_ffmpeg();
            }
            if ui.button("Check again").clicked() {
                self.ffmpeg = crate::video::find_ffmpeg();
            }
        });

        widgets::section_title(ui, &t, "Slider Update Mode");
        widgets::toggle_row(
            ui,
            &t,
            "Debounced sliders",
            &mut self.settings.debounced_sliders,
            "Wait until slider interaction stops before updating the viewport",
        );
        widgets::toggle_row(
            ui,
            &t,
            "Scroll wheel adjusts sliders",
            &mut self.settings.scroll_wheel_sliders,
            "Use the scroll wheel to adjust sliders on hover",
        );
        widgets::toggle_row(
            ui,
            &t,
            "Animate Slobby",
            &mut self.settings.animate_mascot,
            "Let the mascot move and react; turn off for a still picture",
        );

        widgets::section_title(ui, &t, "Zoom Settings");
        widgets::toggle_row(
            ui,
            &t,
            "Scroll to zoom",
            &mut self.settings.scroll_zoom_enabled,
            "Enable or disable zooming with the scroll wheel",
        );
        let mut zi = self.settings.zoom_increment as f32;
        if widgets::slider_row(
            ui,
            &t,
            "Zoom Increment (%)",
            &mut zi,
            5.0,
            25.0,
            5.0,
            "How much to zoom per scroll wheel tick",
            false,
            None,
        ) {
            self.settings.zoom_increment = zi as u32;
        }
        let mut mn = self.settings.min_zoom as f32;
        if widgets::slider_row(
            ui,
            &t,
            "Minimum Zoom (%)",
            &mut mn,
            1.0,
            100.0,
            1.0,
            "Minimum allowed zoom level",
            false,
            None,
        ) {
            self.settings.min_zoom = mn as u32;
        }
        let mut mx = self.settings.max_zoom as f32;
        if widgets::slider_row(
            ui,
            &t,
            "Maximum Zoom (%)",
            &mut mx,
            100.0,
            6400.0,
            100.0,
            "Maximum allowed zoom level",
            false,
            None,
        ) {
            self.settings.max_zoom = mx as u32;
        }

        widgets::section_title(ui, &t, "History");
        let mut hl = self.settings.history_limit as f32;
        if widgets::slider_row(
            ui,
            &t,
            "History Limit",
            &mut hl,
            10.0,
            200.0,
            10.0,
            "Maximum number of undo/redo states to keep (default 50)",
            false,
            None,
        ) {
            self.settings.history_limit = hl as usize;
        }

        widgets::section_title(ui, &t, "Confirmations");
        widgets::toggle_row(
            ui,
            &t,
            "Warn before closing",
            &mut self.settings.confirm_on_close,
            "Warn before closing with unsaved work",
        );

        widgets::section_title(ui, &t, "Updates");
        widgets::toggle_row(
            ui,
            &t,
            "Look for updates",
            &mut self.settings.check_updates,
            "Ask GitHub once a day, when the app starts, if there is a new version",
        );

        widgets::section_title(ui, &t, "Reset Settings");
        ui.label(RichText::new("Reset all application settings to their default values. This clears preferences, favorites, hidden items and recent files.").size(12.0).color(t.text_faint));
        if ui.button(RichText::new("Reset all settings").color(t.danger)).clicked() {
            self.settings = crate::settings::AppSettings::default();
            self.settings.save();
            self.set_theme(ctx, "dark");
        }
    }

    fn settings_export(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        widgets::section_title(ui, &t, "Default Export Settings");
        let f = vec![
            ("png".to_string(), "PNG".to_string()),
            ("jpeg".to_string(), "JPEG".to_string()),
            ("webp".to_string(), "WebP".to_string()),
        ];
        widgets::combo(ui, "dfmt", &mut self.settings.default_format, &f);
        let mut jq = self.settings.jpeg_quality as f32;
        if widgets::slider_row(
            ui,
            &t,
            "JPEG Quality",
            &mut jq,
            1.0,
            100.0,
            1.0,
            "Quality for JPEG exports (1-100)",
            false,
            None,
        ) {
            self.settings.jpeg_quality = jq as u8;
        }
        let mut wq = self.settings.webp_quality as f32;
        if widgets::slider_row(
            ui,
            &t,
            "WebP Quality",
            &mut wq,
            1.0,
            100.0,
            1.0,
            "Quality for WebP exports (1-100)",
            false,
            None,
        ) {
            self.settings.webp_quality = wq as u8;
        }
        widgets::section_title(ui, &t, "Filename Settings");
        widgets::toggle_row(
            ui,
            &t,
            "Add suffix",
            &mut self.settings.auto_add_suffix,
            "Automatically append suffix to exported filenames",
        );
        ui.horizontal(|ui| {
            ui.label(RichText::new("Suffix").color(t.text_dim));
            ui.text_edit_singleline(&mut self.settings.filename_suffix);
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Template").color(t.text_dim));
            ui.text_edit_singleline(&mut self.settings.filename_template);
        });
        ui.label(RichText::new("Tokens: {name} {suffix} {ext} {date} {time}").size(12.0).color(t.text_faint));
        ui.label(RichText::new(format!("Preview: {}", self.settings.file_name("photo", "png"))).color(t.text_dim));
        widgets::section_title(ui, &t, "Default Folders");
        for (label, which) in [("Open from", 0), ("Save to", 1)] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(t.text_dim));
                let v = if which == 0 {
                    &mut self.settings.default_open_path
                } else {
                    &mut self.settings.default_save_path
                };
                ui.add(egui::TextEdit::singleline(v).desired_width(380.0).hint_text("System default"));
                if ui.button("Browse").on_hover_text("Browse for folder").clicked() {
                    if let Some(d) = rfd::FileDialog::new().pick_folder() {
                        *v = d.display().to_string();
                    }
                }
            });
        }
        widgets::section_title(ui, &t, "Recent Files");
        let mut mr = self.settings.max_recent_items as f32;
        if widgets::slider_row(
            ui,
            &t,
            "Remember",
            &mut mr,
            0.0,
            50.0,
            1.0,
            "Maximum number of recent files to remember (0-50)",
            false,
            None,
        ) {
            self.settings.max_recent_items = mr as usize;
            self.settings.recent.truncate(mr as usize);
        }
        ui.label(RichText::new(format!("Currently stored: {}", self.settings.recent.len())).color(t.text_faint));
        let mut remove = None;
        for (i, r) in self.settings.recent.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&r.path).size(12.0).color(t.text_dim));
                if widgets::small_icon_button(ui, &t, Icon::Close, "Remove from recent files").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.settings.recent.remove(i);
        }
        if !self.settings.recent.is_empty() && ui.button("Clear all recent files").clicked() {
            self.settings.recent.clear();
        }
    }

    fn settings_library(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        widgets::section_title(ui, &t, "Saved Presets");
        ui.label(
            RichText::new("Manage your saved presets. Export presets to share them, or import presets from others.")
                .size(12.0)
                .color(t.text_faint),
        );
        if ui.button("Import Preset").clicked() {
            self.import_preset();
        }
        if self.presets.is_empty() {
            ui.label(
                RichText::new("No Presets Saved — save your first one with \"Save Preset\" in the Presets section.")
                    .color(t.text_faint),
            );
        }
        let mut action: Option<(usize, &str)> = None;
        for (i, p) in self.presets.iter().enumerate() {
            egui::Frame::new()
                .fill(t.bg)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&p.name).color(t.text).strong());
                            if !p.description.is_empty() {
                                ui.label(RichText::new(&p.description).size(12.0).color(t.text_faint));
                            }
                            let d = p.project.dither();
                            let style = crate::algorithms::find(&d.style).map(|a| a.name).unwrap_or("Original");
                            ui.label(
                                RichText::new(format!(
                                    "{style} • {} colours • {} effects",
                                    d.active_palette().len(),
                                    p.project.pipeline.len()
                                ))
                                .size(11.0)
                                .color(t.text_faint),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::small_icon_button(ui, &t, Icon::Trash, "Delete preset").clicked() {
                                action = Some((i, "delete"));
                            }
                            if ui.small_button("Export").on_hover_text("Export preset to file").clicked() {
                                action = Some((i, "export"));
                            }
                            if ui.small_button("Load").on_hover_text("Load this preset").clicked() {
                                action = Some((i, "load"));
                            }
                        });
                    });
                });
        }
        match action {
            Some((i, "delete")) => {
                self.presets.remove(i);
                crate::settings::save_presets(&self.presets);
                self.selected_preset = None;
            }
            Some((i, "export")) => self.export_preset(i),
            Some((i, "load")) => self.load_preset(i),
            _ => {}
        }
        widgets::section_title(ui, &t, "Favorites & Hidden Styles");
        ui.label(
            RichText::new(
                "Starred styles appear in the ★ Favorites category. Hidden styles disappear from the style list.",
            )
            .size(12.0)
            .color(t.text_faint),
        );
        egui::ScrollArea::vertical().id_salt("lib_styles").max_height(220.0).show(ui, |ui| {
            for a in crate::algorithms::styles_in("all") {
                ui.horizontal(|ui| {
                    let fav = self.settings.favorite_styles.iter().any(|x| x == a.id);
                    let hid = self.settings.hidden_styles.iter().any(|x| x == a.id);
                    if widgets::icon_button(
                        ui,
                        &t,
                        if fav { Icon::StarFilled } else { Icon::Star },
                        20.0,
                        false,
                        "Favorite",
                    )
                    .clicked()
                    {
                        toggle(&mut self.settings.favorite_styles, a.id);
                    }
                    if a.category != "basic"
                        && widgets::icon_button(
                            ui,
                            &t,
                            if hid { Icon::EyeOff } else { Icon::Eye },
                            20.0,
                            false,
                            if hid { "Unhide" } else { "Hide" },
                        )
                        .clicked()
                    {
                        toggle(&mut self.settings.hidden_styles, a.id);
                    }
                    ui.label(RichText::new(a.name).color(if hid { t.text_faint } else { t.text_dim }));
                    ui.label(
                        RichText::new(crate::algorithms::category_label(a.category)).size(11.0).color(t.text_faint),
                    );
                });
            }
        });
        widgets::section_title(ui, &t, "Hidden Palettes");
        egui::ScrollArea::vertical().id_salt("lib_pals").max_height(200.0).show(ui, |ui| {
            let pals: Vec<(String, String, String)> = self
                .palettes
                .palettes
                .iter()
                .filter(|p| p.category != "Source")
                .map(|p| (p.id.clone(), p.name.clone(), p.category.clone()))
                .collect();
            for (id, name, cat) in pals {
                ui.horizontal(|ui| {
                    let hid = self.settings.hidden_palettes.contains(&id);
                    if widgets::icon_button(
                        ui,
                        &t,
                        if hid { Icon::EyeOff } else { Icon::Eye },
                        20.0,
                        false,
                        if hid { "Unhide" } else { "Hide" },
                    )
                    .clicked()
                    {
                        toggle(&mut self.settings.hidden_palettes, &id);
                    }
                    ui.label(RichText::new(&name).color(if hid { t.text_faint } else { t.text_dim }));
                    ui.label(RichText::new(&cat).size(11.0).color(t.text_faint));
                });
            }
        });
    }
}

fn toggle(list: &mut Vec<String>, id: &str) {
    if let Some(i) = list.iter().position(|x| x == id) {
        list.remove(i);
    } else {
        list.push(id.to_string());
    }
}

fn report_text(r: &crate::palette::ImportReport) -> String {
    let mut s = format!("Imported {} palette(s).", r.imported);
    if !r.failed.is_empty() {
        s.push_str(&format!(" {} failed:", r.failed.len()));
        for (f, e) in r.failed.iter().take(8) {
            s.push_str(&format!("\n• {f}: {e}"));
        }
    }
    s
}

fn open_folder(p: &std::path::Path) {
    let cmd = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(cmd).arg(p).spawn();
}

fn settings_licenses(ui: &mut egui::Ui, t: &Theme) {
    ui.label(RichText::new("Third-party licenses").size(15.0).color(t.text).strong());
    ui.label(RichText::new(LICENSES).size(12.0).color(t.text_dim));
}

const LICENSES: &str = "Slob Boy is free software under the MIT License.\n\n\
It is built with these open-source projects:\n\n\
• egui / eframe — MIT OR Apache-2.0\n\
• image, png, jpeg-decoder, image-webp, gif — MIT OR Apache-2.0\n\
• webp (Google libwebp) — MIT OR Apache-2.0 / BSD-3-Clause\n\
• rfd (file dialogs) — MIT\n\
• arboard (clipboard) — MIT OR Apache-2.0\n\
• serde, serde_json — MIT OR Apache-2.0\n\
• ureq (downloads) — MIT OR Apache-2.0\n\
• zip, tar, lzma-rs — MIT\n\
• dirs — MIT OR Apache-2.0\n\
• Compact ICC colour profiles (Adobe RGB compatible, ProPhoto) by Clinton Ingram — CC0 1.0\n\n\
FFmpeg is not bundled. When you choose to install it, the app downloads an official static build \
(BtbN builds on Windows and Linux, evermeet.cx on macOS), which is licensed under the GPL.";
