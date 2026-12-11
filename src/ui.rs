//! Main window: menu bar, viewport, status bar, tab bar, controls panel and timeline.

use crate::algorithms::{self, CtrlKind};
use crate::app::{Modal, SettingsTab, SlobApp, Tab, APP_NAME};
use crate::media::MediaKind;
use crate::pipeline::{EffectSettings, Kind};
use crate::widgets::{self, Icon};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Key, Layout, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind,
};

pub fn kind_icon(k: Kind) -> Icon {
    match k {
        Kind::Adjustments => Icon::Adjust,
        Kind::Dither => Icon::Dither,
        Kind::PostProcessing => Icon::Post,
        Kind::Tint => Icon::Tint,
        Kind::EpsilonGlow => Icon::Glow,
        Kind::JpegGlitch => Icon::Jpeg,
        Kind::Chromatic => Icon::Chromatic,
        Kind::Temporal => Icon::Temporal,
    }
}

fn ctrl_key(ctx: &egui::Context) -> egui::Modifiers {
    ctx.input(|i| i.modifiers)
}

impl SlobApp {
    // ------------------------------------------------------------------ shortcuts

    pub fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.modal.is_some() {
            self.modal = None;
            return;
        }
        if ctx.egui_wants_keyboard_input() || self.modal.is_some() {
            return;
        }
        let m = ctrl_key(ctx);
        let cmd = m.command;
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if cmd && pressed(Key::Slash) {
            self.modal = Some(Modal::Help);
        }
        if cmd && !m.shift && pressed(Key::T) {
            let next = if self.t.dark { "light" } else { "dark" };
            self.set_theme(ctx, next);
        }
        if pressed(Key::F11) || (m.ctrl && m.mac_cmd && pressed(Key::F)) {
            let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
        }
        if cmd && !m.shift && pressed(Key::Z) {
            self.undo();
        }
        if (cmd && pressed(Key::Y)) || (cmd && m.shift && pressed(Key::Z)) {
            self.redo();
        }
        if cmd && pressed(Key::OpenBracket) {
            self.rotate(false);
        }
        if cmd && pressed(Key::CloseBracket) {
            self.rotate(true);
        }
        if cmd && m.shift && pressed(Key::H) {
            self.flip(true);
        }
        if cmd && m.shift && pressed(Key::J) {
            self.flip(false);
        }
        if cmd && pressed(Key::O) {
            self.open_dialog(ctx);
        }
        if cmd && !m.shift && pressed(Key::E) && self.has_media() {
            let f = self.settings.default_format.clone();
            self.export_with_default(&f);
        }
        // clipboard (egui turns Ctrl+C / Ctrl+V into events)
        let (copy, paste) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
            )
        });
        if copy && self.has_media() {
            self.copy();
        }
        if paste {
            self.paste(ctx);
        }
        if self.has_media() && !cmd {
            if pressed(Key::Plus) || pressed(Key::Equals) {
                self.zoom_by(1.0 + self.settings.zoom_increment as f32 / 100.0, None);
            }
            if pressed(Key::Minus) {
                self.zoom_by(1.0 / (1.0 + self.settings.zoom_increment as f32 / 100.0), None);
            }
            if pressed(Key::Num0) {
                self.zoom = 1.0;
                self.pan = egui::Vec2::ZERO;
            }
            if self.is_animated() {
                if pressed(Key::Space) {
                    self.toggle_play();
                }
                if pressed(Key::ArrowRight) {
                    let f = (self.frame + if m.shift { 10 } else { 1 }).min(self.frame_count() - 1);
                    self.seek(f);
                }
                if pressed(Key::ArrowLeft) {
                    let f = self.frame.saturating_sub(if m.shift { 10 } else { 1 });
                    self.seek(f);
                }
            }
        }
    }

    pub fn export_with_default(&mut self, fmt: &str) {
        let formats = self.export_formats();
        let f = if formats.iter().any(|(v, _)| v == fmt) { fmt.to_string() } else { formats[0].0.clone() };
        self.export(&f);
    }

    pub fn zoom_by(&mut self, factor: f32, _around: Option<egui::Pos2>) {
        let min = self.settings.min_zoom as f32 / 100.0;
        let max = self.settings.max_zoom as f32 / 100.0;
        let nz = (self.zoom * factor).clamp(min, max);
        let k = nz / self.zoom;
        self.pan *= k;
        self.zoom = nz;
    }

    // ------------------------------------------------------------------ layout

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        if self.panel_open {
            egui::Panel::right("controls")
                .exact_size(400.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(t.panel).inner_margin(Margin {
                    left: 18,
                    right: 18,
                    top: 14,
                    bottom: 8,
                }))
                .show(ui, |ui| self.controls_panel(ui));
        }
        egui::Panel::right("tabbar")
            .exact_size(62.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(t.tabbar)
                    .stroke(Stroke::new(1.0, t.border))
                    .inner_margin(Margin::symmetric(9, 12)),
            )
            .show(ui, |ui| self.tab_bar(ui));
        egui::Panel::top("menubar")
            .exact_size(48.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(t.bg).stroke(Stroke::new(1.0, t.border)).inner_margin(Margin {
                left: 22,
                right: 12,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("statusbar")
            .exact_size(34.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(t.bg).stroke(Stroke::new(1.0, t.border)).inner_margin(Margin {
                left: 16,
                right: 16,
                top: 0,
                bottom: 0,
            }))
            .show(ui, |ui| self.status_bar(ui));
        if self.is_animated() {
            egui::Panel::bottom("timeline")
                .default_size(150.0)
                .size_range(44.0..=360.0)
                .resizable(true)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(t.panel)
                        .stroke(Stroke::new(1.0, t.border))
                        .inner_margin(Margin::symmetric(12, 8)),
                )
                .show(ui, |ui| self.timeline_panel(ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| self.viewport(ui));
    }

    // ------------------------------------------------------------------ menu bar

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let t = self.t;
        let has = self.has_media();
        let shortcut = |s: &str| if cfg!(target_os = "macos") { s.replace("Ctrl+", "⌘") } else { s.to_string() };
        ui.style_mut().spacing.button_padding = vec2(12.0, 6.0);
        ui.style_mut().text_styles.insert(
            egui::TextStyle::Button,
            FontId::new(15.0, if t.mono { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional }),
        );
        egui::MenuBar::new().ui(ui, |ui| {
            ui.set_min_height(48.0);
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.menu_button("File", |ui| {
                ui.style_mut().text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
                if ui.add(egui::Button::new("Import…").shortcut_text(shortcut("Ctrl+O"))).clicked() {
                    ui.close();
                    self.open_dialog(&ctx);
                }
                let recent = self.settings.recent.clone();
                ui.add_enabled_ui(!recent.is_empty(), |ui| {
                    ui.menu_button("Open Recent", |ui| {
                        for r in &recent {
                            let name = std::path::Path::new(&r.path)
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            if ui.button(name).on_hover_text(&r.path).clicked() {
                                ui.close();
                                self.open_path(&ctx, std::path::Path::new(&r.path));
                            }
                        }
                        ui.separator();
                        if ui.button("Clear Recent").clicked() {
                            self.settings.recent.clear();
                            self.settings.save();
                            ui.close();
                        }
                    });
                });
                ui.separator();
                if ui.add_enabled(has, egui::Button::new("Export…").shortcut_text(shortcut("Ctrl+E"))).clicked() {
                    ui.close();
                    let f = self.settings.default_format.clone();
                    self.export_with_default(&f);
                }
                if ui.button("Batch Export…").clicked() {
                    ui.close();
                    self.modal = Some(Modal::Batch(crate::app::BatchState {
                        format: self.settings.default_format.clone(),
                        out_dir: self.settings.default_save_path.clone(),
                        ..Default::default()
                    }));
                }
                let can_anim = matches!(self.media.as_ref().map(|m| m.kind), Some(MediaKind::Image)) && !self.anim_mode;
                if ui.add_enabled(can_anim, egui::Button::new("Convert to Animation…")).clicked() {
                    ui.close();
                    self.modal = Some(Modal::CreateAnimation { duration: 5, fps: 30 });
                }
                ui.separator();
                if ui.button("Import session…").clicked() {
                    ui.close();
                    self.import_session(&ctx);
                }
                if ui.button("Export session…").clicked() {
                    ui.close();
                    self.export_session();
                }
                ui.separator();
                if ui.add_enabled(has, egui::Button::new("Clear")).clicked() {
                    ui.close();
                    self.modal = Some(Modal::ConfirmClear);
                }
            });
            ui.menu_button("Edit", |ui| {
                ui.style_mut().text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
                if ui
                    .add_enabled(self.can_undo(), egui::Button::new("Undo").shortcut_text(shortcut("Ctrl+Z")))
                    .clicked()
                {
                    self.undo();
                    ui.close();
                }
                if ui
                    .add_enabled(self.can_redo(), egui::Button::new("Redo").shortcut_text(shortcut("Ctrl+Y")))
                    .clicked()
                {
                    self.redo();
                    ui.close();
                }
                ui.separator();
                if ui.add_enabled(has, egui::Button::new("Copy Image").shortcut_text(shortcut("Ctrl+C"))).clicked() {
                    self.copy();
                    ui.close();
                }
                if ui.add(egui::Button::new("Paste").shortcut_text(shortcut("Ctrl+V"))).clicked() {
                    self.paste(&ctx);
                    ui.close();
                }
                ui.separator();
                if ui.add_enabled(has, egui::Button::new("Rotate Left 90°").shortcut_text(shortcut("Ctrl+["))).clicked()
                {
                    self.rotate(false);
                    ui.close();
                }
                if ui
                    .add_enabled(has, egui::Button::new("Rotate Right 90°").shortcut_text(shortcut("Ctrl+]")))
                    .clicked()
                {
                    self.rotate(true);
                    ui.close();
                }
                if ui
                    .add_enabled(has, egui::Button::new("Flip Horizontal").shortcut_text(shortcut("Ctrl+Shift+H")))
                    .clicked()
                {
                    self.flip(true);
                    ui.close();
                }
                if ui
                    .add_enabled(has, egui::Button::new("Flip Vertical").shortcut_text(shortcut("Ctrl+Shift+J")))
                    .clicked()
                {
                    self.flip(false);
                    ui.close();
                }
                ui.separator();
                if ui.button("Reset All Effects").clicked() {
                    self.reset_project();
                    ui.close();
                }
            });
            ui.menu_button("View", |ui| {
                ui.style_mut().text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
                if ui.add_enabled(has, egui::Button::new("Zoom In").shortcut_text("+")).clicked() {
                    self.zoom_by(1.25, None);
                    ui.close();
                }
                if ui.add_enabled(has, egui::Button::new("Zoom Out").shortcut_text("-")).clicked() {
                    self.zoom_by(0.8, None);
                    ui.close();
                }
                if ui.add_enabled(has, egui::Button::new("Actual Size").shortcut_text("0")).clicked() {
                    self.zoom = 1.0;
                    self.pan = egui::Vec2::ZERO;
                    ui.close();
                }
                if ui.add_enabled(has, egui::Button::new("Fit to Window")).clicked() {
                    self.fit_pending = true;
                    ui.close();
                }
                ui.separator();
                if ui.add(egui::Button::new("Toggle Light/Dark").shortcut_text(shortcut("Ctrl+T"))).clicked() {
                    let next = if self.t.dark { "light" } else { "dark" };
                    self.set_theme(&ctx, next);
                    ui.close();
                }
                if ui.add(egui::Button::new("Toggle Fullscreen").shortcut_text("F11")).clicked() {
                    let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
                    ui.close();
                }
                if ui.button(if self.panel_open { "Hide Controls" } else { "Show Controls" }).clicked() {
                    self.panel_open = !self.panel_open;
                    ui.close();
                }
                ui.separator();
                if ui.button("Settings…").clicked() {
                    self.modal = Some(Modal::Settings(SettingsTab::General));
                    ui.close();
                }
                if ui.button("Center window").clicked() {
                    if let Some(cmd) = egui::ViewportCommand::center_on_screen(&ctx) {
                        ctx.send_viewport_cmd(cmd);
                    }
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                ui.style_mut().text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
                if ui.add(egui::Button::new("Help").shortcut_text(shortcut("Ctrl+/"))).clicked() {
                    self.modal = Some(Modal::Help);
                    ui.close();
                }
                if ui.button("Refresh Viewport").clicked() {
                    self.tex = None;
                    self.force_rerender();
                    ui.close();
                }
                if ui.button("About").clicked() {
                    self.modal = Some(Modal::Settings(SettingsTab::About));
                    ui.close();
                }
            });
        });
    }

    pub fn force_rerender(&mut self) {
        // changing nothing but forgetting the last request makes the worker run again
        self.reset_submit();
    }

    // ------------------------------------------------------------------ viewport

    fn viewport(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, t.bg);
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();

        let Some(tex) = self.tex.clone() else {
            if self.has_media() {
                // first render still running
                let c = rect.center();
                painter.text(c, Align2::CENTER_CENTER, "Processing…", FontId::proportional(15.0), t.text_dim);
                ctx.request_repaint();
                return;
            }
            let c = rect.center();
            painter.text(
                pos2(c.x, c.y - 6.0),
                Align2::CENTER_CENTER,
                format!("Import to begin using {APP_NAME}"),
                FontId::new(19.0, if t.mono { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional }),
                t.text_dim,
            );
            let badges = ["JPG", "PNG", "MP4"];
            let bw = 50.0;
            let total = bw * 3.0 + 10.0 * 2.0;
            for (i, b) in badges.iter().enumerate() {
                let r =
                    Rect::from_min_size(pos2(c.x - total / 2.0 + i as f32 * (bw + 10.0), c.y + 30.0), vec2(bw, 28.0));
                painter.rect_filled(r, CornerRadius::same(t.radius), t.surface);
                painter.text(r.center(), Align2::CENTER_CENTER, *b, FontId::proportional(12.5), t.text_dim);
            }
            if resp.clicked() {
                self.open_dialog(&ctx);
            }
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            return;
        };

        let img_px = tex.resolution_vec2();
        let avail = rect.shrink(24.0);
        if self.fit_pending {
            let z = (avail.width() * ppp / img_px.x).min(avail.height() * ppp / img_px.y).min(1.0);
            self.zoom = z.max(0.01);
            self.pan = egui::Vec2::ZERO;
            self.fit_pending = false;
        }
        // pan & zoom
        if resp.dragged() {
            self.pan += resp.drag_delta();
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if resp.hovered() && self.settings.scroll_zoom_enabled {
            let (scroll, pinch) = ctx.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let mut factor = pinch;
            if scroll.abs() > 0.1 {
                let step = 1.0 + self.settings.zoom_increment as f32 / 100.0;
                factor *= step.powf(scroll / 50.0);
            }
            if (factor - 1.0).abs() > 1e-4 {
                if let Some(mp) = resp.hover_pos() {
                    let before = self.zoom;
                    self.zoom_by(factor, None);
                    let k = self.zoom / before;
                    // keep the point under the cursor still
                    let center = rect.center() + self.pan / k;
                    let off = mp - center;
                    self.pan = (center - rect.center()) * k - off * (k - 1.0);
                }
            }
        }
        let size = img_px * self.zoom / ppp;
        let center = rect.center() + self.pan;
        let img_rect = Rect::from_center_size(center, size);
        // checkerboard for transparency
        painter.rect_filled(img_rect, 0.0, Color32::from_gray(if t.dark { 24 } else { 220 }));
        painter.image(tex.id(), img_rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        if self.is_processing() && !self.playing {
            let r = Rect::from_min_size(rect.right_top() + vec2(-120.0, 12.0), vec2(108.0, 24.0));
            painter.rect_filled(r, CornerRadius::same(12), t.surface.gamma_multiply(0.92));
            painter.text(r.center(), Align2::CENTER_CENTER, "Rendering…", FontId::proportional(12.0), t.text_dim);
            ctx.request_repaint();
        }
        if let Some(task) = &self.task {
            let p = task.progress.lock().unwrap();
            let r = Rect::from_center_size(rect.center(), vec2(360.0, 92.0));
            painter.rect(
                r,
                CornerRadius::same(t.radius + 4),
                t.surface,
                Stroke::new(1.0, t.border),
                StrokeKind::Inside,
            );
            painter.text(
                r.center_top() + vec2(0.0, 22.0),
                Align2::CENTER_CENTER,
                &task.label,
                FontId::proportional(15.0),
                t.text,
            );
            let frac = if p.total > 0 { p.done as f32 / p.total as f32 } else { 0.0 };
            let bar = Rect::from_min_size(r.left_top() + vec2(20.0, 44.0), vec2(320.0, 6.0));
            painter.rect_filled(bar, CornerRadius::same(3), t.surface_active);
            painter.rect_filled(Rect::from_min_size(bar.min, vec2(320.0 * frac, 6.0)), CornerRadius::same(3), t.accent);
            painter.text(
                r.center_bottom() - vec2(0.0, 22.0),
                Align2::CENTER_CENTER,
                format!("{} · {}/{}", p.message, p.done, p.total),
                FontId::proportional(12.0),
                t.text_dim,
            );
        }
    }

    // ------------------------------------------------------------------ status bar

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let ctx = ui.ctx().clone();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if self.is_processing() || self.task.is_some() {
                ui.add(egui::Spinner::new().size(12.0).color(t.accent));
            }
            let text = if !self.status.is_empty() {
                self.status.clone()
            } else if self.is_processing() {
                "Processing...".into()
            } else {
                "Ready".into()
            };
            ui.label(RichText::new(text).size(14.0).color(t.text_dim));
            if self.has_media() {
                ui.add(egui::Separator::default().vertical().spacing(10.0));
                if widgets::icon_button(ui, &t, Icon::Minus, 22.0, false, "Zoom Out (-)").clicked() {
                    self.zoom_by(0.8, None);
                }
                if ui
                    .add(
                        egui::Label::new(
                            RichText::new(format!("{}%", (self.zoom * 100.0).round())).size(12.5).color(t.text_dim),
                        )
                        .sense(Sense::click()),
                    )
                    .on_hover_text("Reset zoom (0)")
                    .clicked()
                {
                    self.zoom = 1.0;
                    self.pan = egui::Vec2::ZERO;
                }
                if widgets::icon_button(ui, &t, Icon::Plus, 22.0, false, "Zoom In (+)").clicked() {
                    self.zoom_by(1.25, None);
                }
                if widgets::icon_button(ui, &t, Icon::Reset, 22.0, false, "Fit to window").clicked() {
                    self.fit_pending = true;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let r = widgets::icon_button(ui, &t, Icon::Redo, 28.0, false, "Redo (Ctrl+Y)");
                ui.painter().rect_stroke(
                    r.rect,
                    CornerRadius::same(t.radius),
                    Stroke::new(1.0, t.border),
                    StrokeKind::Inside,
                );
                if self.can_redo() && r.clicked() {
                    self.redo();
                }
                let r = widgets::icon_button(ui, &t, Icon::Undo, 28.0, false, "Undo (Ctrl+Z)");
                ui.painter().rect_stroke(
                    r.rect,
                    CornerRadius::same(t.radius),
                    Stroke::new(1.0, t.border),
                    StrokeKind::Inside,
                );
                if self.can_undo() && r.clicked() {
                    self.undo();
                }
                ui.add(egui::Separator::default().vertical().spacing(10.0));
                if let Some(m) = &self.media {
                    ui.label(RichText::new(&m.name).size(12.0).color(t.text_faint));
                }
                let exporting = self.task.is_some();
                if self.is_animated() {
                    if status_btn(
                        ui,
                        &t,
                        if self.rendered_playback { "RENDERED" } else { "QUICK" },
                        if self.rendered_playback { "Switch to quick playback" } else { "Switch to rendered playback" },
                        exporting,
                    ) {
                        self.rendered_playback = !self.rendered_playback;
                    }
                    if status_btn(
                        ui,
                        &t,
                        if self.looped { "LOOPED" } else { "STANDARD" },
                        if self.looped { "Switch to standard playback" } else { "Switch to looped playback" },
                        exporting,
                    ) {
                        self.looped = !self.looped;
                    }
                    ui.label(RichText::new("VIDEO:").size(11.0).color(t.text_faint));
                    ui.add(egui::Separator::default().vertical().spacing(8.0));
                }
                if matches!(self.media.as_ref().map(|m| m.kind), Some(MediaKind::Image))
                    && status_btn(
                        ui,
                        &t,
                        if self.anim_mode { "ANIMATED" } else { "STILL" },
                        if self.anim_mode { "Switch to still image mode" } else { "Switch to animated image mode" },
                        exporting,
                    )
                {
                    if self.anim_mode {
                        self.anim_mode = false;
                        self.stop_playback();
                        self.frame = 0;
                    } else {
                        self.modal = Some(Modal::CreateAnimation { duration: 5, fps: 30 });
                    }
                }
                let deb = self.settings.debounced_sliders;
                if status_btn(
                    ui,
                    &t,
                    if deb { "DEBOUNCE" } else { "LIVE" },
                    if deb {
                        "Debounced: viewport updates after you stop adjusting"
                    } else {
                        "Live: viewport updates as you drag"
                    },
                    exporting,
                ) {
                    self.settings.debounced_sliders = !deb;
                    self.settings.save();
                }
                let q = match self.settings.preview_quality.as_str() {
                    "low" => "LOW",
                    "medium" => "MED",
                    _ => "FULL",
                };
                if status_btn(ui, &t, q, &format!("Preview quality: {}", self.settings.preview_quality), exporting) {
                    self.settings.preview_quality = match self.settings.preview_quality.as_str() {
                        "low" => "medium",
                        "medium" => "original",
                        _ => "low",
                    }
                    .into();
                    self.settings.save();
                }
                ui.label(RichText::new("VIEWPORT:").size(11.0).color(t.text_faint));
            });
        });
        let _ = ctx;
    }

    // ------------------------------------------------------------------ tab bar

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let has = self.has_media();
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.add_space(6.0);
            if widgets::icon_button(ui, &t, Icon::Gear, 42.0, false, "Open settings").clicked() {
                self.modal = Some(Modal::Settings(SettingsTab::General));
            }
            ui.add_space(4.0);
            ui.add_enabled_ui(has, |ui| {
                if widgets::icon_button(
                    ui,
                    &t,
                    Icon::Layers,
                    42.0,
                    self.tab == Tab::Pipeline && self.panel_open,
                    "Active effects",
                )
                .clicked()
                {
                    self.tab = Tab::Pipeline;
                    self.panel_open = true;
                }
                ui.add_space(6.0);
                let r = widgets::icon_button(ui, &t, Icon::Plus, 42.0, false, "Add effect");
                ui.painter().rect_stroke(
                    r.rect,
                    CornerRadius::same(t.radius + 2),
                    Stroke::new(1.0, t.border),
                    StrokeKind::Inside,
                );
                if r.clicked() {
                    self.modal = Some(Modal::AddEffect);
                }
            });
            ui.add_space(6.0);
            let tabs: Vec<(String, Kind, String, bool)> = self
                .project
                .pipeline
                .iter()
                .filter(|e| e.settings.kind() != Kind::Adjustments)
                .map(|e| (e.id.clone(), e.settings.kind(), e.label.clone(), e.settings.enabled()))
                .collect();
            for (id, kind, label, enabled) in tabs {
                let active = self.panel_open
                    && match &self.tab {
                        Tab::Dither => kind == Kind::Dither,
                        Tab::Effect(x) => *x == id,
                        _ => false,
                    };
                let r = widgets::icon_button(ui, &t, kind_icon(kind), 42.0, active, &label);
                if !enabled {
                    ui.painter().line_segment(
                        [r.rect.left_bottom() + vec2(10.0, -10.0), r.rect.right_top() + vec2(-10.0, 10.0)],
                        Stroke::new(1.5, t.text_faint),
                    );
                }
                if r.clicked() {
                    self.tab = if kind == Kind::Dither { Tab::Dither } else { Tab::Effect(id.clone()) };
                    self.panel_open = true;
                }
            }
            let rest = ui.available_height();
            if rest > 50.0 {
                ui.add_space(rest - 48.0);
            }
            if widgets::icon_button(
                ui,
                &t,
                if self.panel_open { Icon::ChevronRight } else { Icon::ChevronLeft },
                36.0,
                false,
                if self.panel_open { "Collapse controls" } else { "Expand controls" },
            )
            .clicked()
            {
                self.panel_open = !self.panel_open;
                self.settings.sidebar_collapsed = !self.panel_open;
                self.settings.save();
            }
        });
    }

    // ------------------------------------------------------------------ controls panel

    fn controls_panel(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let help_w = 210.0;
                ui.add_space(((ui.available_width() - help_w) / 2.0).max(0.0));
                let r = ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let h = widgets::icon_button(ui, &t, Icon::Help, 18.0, false, "Show keyboard shortcuts");
                    ui.label(RichText::new("Press").size(13.0).color(t.text_faint));
                    if cfg!(target_os = "macos") {
                        widgets::kbd(ui, &t, "⌘");
                    } else {
                        widgets::kbd(ui, &t, "Ctrl");
                        ui.label(RichText::new("+").size(11.0).color(t.text_faint));
                    }
                    widgets::kbd(ui, &t, "/");
                    ui.label(RichText::new("for help").size(13.0).color(t.text_faint));
                    h
                });
                if r.inner.clicked() {
                    self.modal = Some(Modal::Help);
                }
            });
            ui.add_space(16.0);
            let time = ui.input(|i| i.time);
            widgets::brand_mark(ui, &t, vec2(200.0, 170.0), time);
            if !self.has_media() {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            ui.add_space(26.0);
            if widgets::wide_button(ui, &t, "Import", true, 52.0).clicked() {
                self.open_dialog(&ctx);
            }
            if self.has_media() {
                ui.add_space(8.0);
                self.export_group(ui);
            }
        });
        ui.add_space(10.0);
        if !self.has_media() {
            ui.add_space(110.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Load media to access controls").size(17.0).color(t.text_faint));
            });
            return;
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match self.tab.clone() {
                Tab::Pipeline => self.pipeline_tab(ui),
                Tab::Dither => self.dither_tab(ui),
                Tab::Effect(id) => self.effect_tab(ui, &id),
            }
            ui.add_space(24.0);
        });
    }

    fn export_group(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let formats = self.export_formats();
        let key = egui::Id::unique("export_format");
        let mut fmt: String =
            ui.data_mut(|d| d.get_persisted::<String>(key)).unwrap_or_else(|| self.settings.default_format.clone());
        if !formats.iter().any(|(v, _)| *v == fmt) {
            fmt = formats[0].0.clone();
        }
        ui.horizontal(|ui| {
            let w = ui.available_width();
            let label = if fmt == "clipboard" {
                "Copy to Clipboard".to_string()
            } else if self.is_animated() {
                "Export Video".to_string()
            } else {
                "Export Image".to_string()
            };
            let busy = self.task.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                ui.allocate_ui(vec2(w - 108.0, 40.0), |ui| {
                    if widgets::wide_button(ui, &t, &label, false, 40.0)
                        .on_hover_text(format!("Export as {}", fmt.to_uppercase()))
                        .clicked()
                    {
                        self.export(&fmt);
                    }
                });
            });
            ui.allocate_ui(vec2(100.0, 40.0), |ui| {
                ui.set_min_height(40.0);
                ui.centered_and_justified(|ui| {
                    widgets::combo(ui, "fmt", &mut fmt, &formats);
                });
            });
        });
        if let Some(task) = &self.task {
            if ui.small_button("Cancel export").clicked() {
                task.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        ui.data_mut(|d| d.insert_persisted(key, fmt));
    }

    // ------------------------------------------------------------------ pipeline tab

    fn pipeline_tab(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Active Effects").size(15.0).color(t.text));
            ui.label(RichText::new(format!("{}", self.project.pipeline.len())).size(12.0).color(t.text_faint));
        });
        ui.label(
            RichText::new("Effects run from top to bottom. Use the arrows to change the order.")
                .size(12.0)
                .color(t.text_faint),
        );
        ui.add_space(6.0);
        let items: Vec<(String, String, Kind, bool)> = self
            .project
            .pipeline
            .iter()
            .map(|e| (e.id.clone(), e.label.clone(), e.settings.kind(), e.settings.enabled()))
            .collect();
        let n = items.len();
        let mut action: Option<(String, &str)> = None;
        for (i, (id, label, kind, enabled)) in items.iter().enumerate() {
            egui::Frame::new()
                .fill(t.surface)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(CornerRadius::same(t.radius + 2))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}", i + 1)).size(11.0).color(t.text_faint));
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        widgets::paint_icon(
                            ui.painter(),
                            r,
                            kind_icon(*kind),
                            if *enabled { t.accent } else { t.text_faint },
                        );
                        if ui
                            .add(
                                egui::Label::new(RichText::new(label).color(if *enabled {
                                    t.text
                                } else {
                                    t.text_faint
                                }))
                                .sense(Sense::click()),
                            )
                            .clicked()
                        {
                            action = Some((id.clone(), "open"));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if !matches!(kind, Kind::Adjustments | Kind::Dither)
                                && widgets::small_icon_button(ui, &t, Icon::Trash, "Remove effect").clicked()
                            {
                                action = Some((id.clone(), "remove"));
                            }
                            ui.add_enabled_ui(i + 1 < n, |ui| {
                                if widgets::small_icon_button(ui, &t, Icon::Down, "Move down (later in pipeline)")
                                    .clicked()
                                {
                                    action = Some((id.clone(), "down"));
                                }
                            });
                            ui.add_enabled_ui(i > 0, |ui| {
                                if widgets::small_icon_button(ui, &t, Icon::Up, "Move up (earlier in pipeline)")
                                    .clicked()
                                {
                                    action = Some((id.clone(), "up"));
                                }
                            });
                            let mut en = *enabled;
                            if widgets::toggle_switch(ui, &t, &mut en).clicked() {
                                action = Some((id.clone(), "toggle"));
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }
        if let Some((id, a)) = action {
            match a {
                "up" => self.move_effect(&id, true),
                "down" => self.move_effect(&id, false),
                "remove" => self.remove_effect(&id),
                "toggle" => {
                    if let Some(e) = self.project.pipeline.iter_mut().find(|e| e.id == id) {
                        let en = e.settings.enabled_mut();
                        *en = !*en;
                    }
                }
                _ => {
                    let kind = self.project.pipeline.iter().find(|e| e.id == id).map(|e| e.settings.kind());
                    self.tab = match kind {
                        Some(Kind::Dither) | Some(Kind::Adjustments) => Tab::Dither,
                        _ => Tab::Effect(id),
                    };
                }
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Add Effect").clicked() {
                self.modal = Some(Modal::AddEffect);
            }
            if ui
                .button("Reset to Default")
                .on_hover_text("Reset pipeline order and all effect settings to defaults")
                .clicked()
            {
                self.reset_project();
            }
        });
    }

    // ------------------------------------------------------------------ effect tabs

    fn effect_tab(&mut self, ui: &mut egui::Ui, id: &str) {
        let t = self.t;
        let scroll = self.settings.scroll_wheel_sliders;
        let animated = self.timeline.animated_keys();
        let Some(pos) = self.project.pipeline.iter().position(|e| e.id == id) else {
            self.tab = Tab::Dither;
            return;
        };
        let label = self.project.pipeline[pos].label.clone();
        let kind = self.project.pipeline[pos].settings.kind();
        let mut remove = false;
        let mut duplicate = false;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            widgets::paint_icon(ui.painter(), r, kind_icon(kind), t.accent);
            ui.label(RichText::new(&label).size(16.0).color(t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::small_icon_button(ui, &t, Icon::Trash, "Remove effect").clicked() {
                    remove = true;
                }
                if widgets::small_icon_button(ui, &t, Icon::Copy, "Duplicate effect").clicked() {
                    duplicate = true;
                }
                let en = self.project.pipeline[pos].settings.enabled_mut();
                widgets::toggle_switch(ui, &t, en).on_hover_text(format!("Toggle {label}"));
            });
        });
        ui.label(RichText::new(kind.description()).size(12.0).color(t.text_faint));
        ui.add_space(8.0);
        let locked = |k: &str| animated.iter().any(|a| a == k);
        let e = &mut self.project.pipeline[pos].settings;
        let enabled = e.enabled();
        ui.add_enabled_ui(enabled, |ui| match e {
            EffectSettings::PostProcessing(p) => {
                widgets::toggle_row(ui, &t, "Invert", &mut p.invert, "Toggle colour inversion");
                widgets::slider_row(ui, &t, "Sharpen", &mut p.sharpen, 0.0, 100.0, 1.0, "Sharpen amount", scroll, None);
                widgets::slider_row(ui, &t, "Blur", &mut p.blur, 0.0, 200.0, 1.0, "Blur amount", scroll, None);
                ui.add_enabled_ui(!locked("postProcessing.hue"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Hue",
                        &mut p.hue,
                        0.0,
                        360.0,
                        1.0,
                        "Hue shift (0-360 degrees)",
                        scroll,
                        None,
                    )
                });
                if ui.button("Reset to Default").clicked() {
                    *p = crate::effects::PostProcessing::default();
                }
            }
            EffectSettings::Tint(tn) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Color").color(t.text_dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut hex = crate::util::hex(tn.color);
                        if ui.add(egui::TextEdit::singleline(&mut hex).desired_width(80.0)).changed() {
                            if let Some(c) = crate::util::parse_hex(&hex) {
                                tn.color = c;
                            }
                        }
                        ui.color_edit_button_srgb(&mut tn.color).on_hover_text("Choose tint colour");
                    });
                });
                ui.label(RichText::new("Blend Mode").color(t.text_dim));
                let opts: Vec<(String, String)> =
                    crate::effects::BLEND_MODES.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                widgets::combo(ui, "blend", &mut tn.blend_mode, &opts);
                ui.add_space(4.0);
                ui.add_enabled_ui(!locked("tint.opacity"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Opacity",
                        &mut tn.opacity,
                        0.0,
                        100.0,
                        1.0,
                        "Tint opacity (0-100%)",
                        scroll,
                        None,
                    )
                });
                if ui.button("Reset to Default").clicked() {
                    *tn = crate::effects::Tint::default();
                }
            }
            EffectSettings::EpsilonGlow(g) => {
                ui.add_enabled_ui(!locked("epsilonGlow.threshold"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Threshold",
                        &mut g.threshold,
                        0.0,
                        100.0,
                        1.0,
                        "Brightness above which pixels glow",
                        scroll,
                        None,
                    )
                });
                widgets::slider_row(
                    ui,
                    &t,
                    "Threshold Smoothing",
                    &mut g.threshold_smoothing,
                    0.0,
                    100.0,
                    1.0,
                    "Threshold smoothing (0-100)",
                    scroll,
                    None,
                );
                ui.add_enabled_ui(!locked("epsilonGlow.radius"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Radius",
                        &mut g.radius,
                        1.0,
                        200.0,
                        1.0,
                        "Radius (1-200)",
                        scroll,
                        None,
                    )
                });
                widgets::toggle_row(
                    ui,
                    &t,
                    "Radius Compensation",
                    &mut g.radius_compensation,
                    "Normalize glow so radius only controls spread, not brightness",
                );
                ui.add_enabled_ui(!locked("epsilonGlow.intensity"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Intensity",
                        &mut g.intensity,
                        0.0,
                        1000.0,
                        1.0,
                        "Glow strength",
                        scroll,
                        None,
                    )
                });
                widgets::slider_row(
                    ui,
                    &t,
                    "Aspect Ratio",
                    &mut g.aspect_ratio,
                    25.0,
                    400.0,
                    1.0,
                    "Aspect ratio (25-400)",
                    scroll,
                    None,
                );
                widgets::dial_row(ui, &t, "Direction", &mut g.direction, 0.0, 360.0, "Direction (0-360 degrees)");
                widgets::slider_row(
                    ui,
                    &t,
                    "Falloff n",
                    &mut g.falloff,
                    10.0,
                    50.0,
                    1.0,
                    "Falloff n (10-50)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Epsilon",
                    &mut g.epsilon,
                    0.0,
                    100.0,
                    1.0,
                    "Epsilon (0-100)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Distance Scale",
                    &mut g.distance_scale,
                    1.0,
                    500.0,
                    1.0,
                    "Distance scale (1-500)",
                    scroll,
                    None,
                );
                if ui.button("Reset to Default").clicked() {
                    *g = crate::effects::EpsilonGlow::default();
                }
            }
            EffectSettings::JpegGlitch(g) => {
                widgets::slider_row(
                    ui,
                    &t,
                    "Block Shift (0-20px)",
                    &mut g.block_shift,
                    0.0,
                    20.0,
                    1.0,
                    "Block shift (0-20px)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Channel Swap (0-100%)",
                    &mut g.channel_swap,
                    0.0,
                    100.0,
                    1.0,
                    "Channel swap (0-100%)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Scanline Offset (0-100)",
                    &mut g.scanline_offset,
                    0.0,
                    100.0,
                    1.0,
                    "Scanline offset (0-100)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Block Scramble (0-20)",
                    &mut g.block_scramble,
                    0.0,
                    20.0,
                    1.0,
                    "Block scramble (0-20)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Interlace Corruption (0-100%)",
                    &mut g.interlace_corruption,
                    0.0,
                    100.0,
                    1.0,
                    "Interlace corruption (0-100%)",
                    scroll,
                    None,
                );
                if ui.button("Reset to Default").clicked() {
                    *g = crate::effects::JpegGlitch { enabled: true, ..Default::default() };
                }
            }
            EffectSettings::Chromatic(c) => {
                ui.add_enabled_ui(!locked("chromaticEffects.maxDisplace"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Max Displace",
                        &mut c.max_displace,
                        0.0,
                        20.0,
                        1.0,
                        "Maximum displacement (0-20px)",
                        scroll,
                        None,
                    )
                });
                widgets::slider_row(
                    ui,
                    &t,
                    "Red Channel",
                    &mut c.red,
                    0.0,
                    100.0,
                    1.0,
                    "Red channel displacement (50 = no shift, 0 = left, 100 = right)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Green Channel",
                    &mut c.green,
                    0.0,
                    100.0,
                    1.0,
                    "Green channel displacement (50 = no shift, 0 = left, 100 = right)",
                    scroll,
                    None,
                );
                widgets::slider_row(
                    ui,
                    &t,
                    "Blue Channel",
                    &mut c.blue,
                    0.0,
                    100.0,
                    1.0,
                    "Blue channel displacement (50 = no shift, 0 = left, 100 = right)",
                    scroll,
                    None,
                );
                if ui.button("Reset to Default").clicked() {
                    *c = crate::effects::Chromatic::default();
                }
            }
            EffectSettings::Temporal(tv) => {
                ui.label(RichText::new("Pattern").color(t.text_dim));
                let opts: Vec<(String, String)> =
                    crate::effects::TEMPORAL_PATTERNS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                widgets::combo(ui, "temporal", &mut tv.pattern, &opts);
                ui.add_space(4.0);
                ui.add_enabled_ui(!locked("temporalVariation.intensity"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Intensity",
                        &mut tv.intensity,
                        0.0,
                        10.0,
                        0.1,
                        "Strength of the variation",
                        scroll,
                        None,
                    )
                });
                ui.add_enabled_ui(!locked("temporalVariation.speed"), |ui| {
                    widgets::slider_row(ui, &t, "Speed", &mut tv.speed, 0.0, 10.0, 0.1, "Animation speed", scroll, None)
                });
                ui.label(
                    RichText::new("Temporal variation moves over time, so it shows on videos, GIFs and animations.")
                        .size(12.0)
                        .color(t.text_faint),
                );
                if ui.button("Reset to Default").clicked() {
                    *tv = crate::effects::Temporal::default();
                }
            }
            _ => {}
        });
        if duplicate {
            if let Some(nid) = self.project.duplicate(id) {
                self.tab = Tab::Effect(nid);
            }
        }
        if remove {
            self.remove_effect(id);
        }
    }

    // ------------------------------------------------------------------ dither tab

    fn dither_tab(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let scroll = self.settings.scroll_wheel_sliders;
        let animated = self.timeline.animated_keys();
        let locked_anim = |k: &str| animated.iter().any(|a| a == k);

        // ---------------- Style
        widgets::section_title(ui, &t, "Style");
        let mut cats: Vec<(String, String)> = vec![("all".into(), "All".into())];
        if !self.settings.favorite_styles.is_empty() {
            cats.push(("favorites".into(), "★ Favorites".into()));
        }
        cats.push(("---a".into(), String::new()));
        for (c, l) in algorithms::CATEGORIES {
            cats.push((c.to_string(), l.to_string()));
            if *c == "basic" {
                cats.push(("---b".into(), String::new()));
            }
        }
        cats.push(("---c".into(), String::new()));
        cats.push(("halftone".into(), "Halftone".into()));
        let fav = self.settings.favorite_styles.clone();
        let hidden = self.settings.hidden_styles.clone();
        {
            let d = self.project.dither_mut();
            ui.label(RichText::new("Category").color(t.text_dim));
            if widgets::combo(ui, "dcat", &mut d.category, &cats)
                && d.category != "halftone"
                && d.category != "all"
                && d.category != "favorites"
            {
                if let Some(first) = algorithms::styles_in(&d.category).first() {
                    d.style = first.id.to_string();
                    d.controls = algorithms::default_controls(first);
                }
            }
            ui.add_space(4.0);
            if d.is_halftone() {
                ui.label(RichText::new("Mode").color(t.text_dim));
                let opts =
                    vec![("grayscale".to_string(), "Grayscale".to_string()), ("cmyk".to_string(), "CMYK".to_string())];
                widgets::combo(ui, "htmode", &mut d.halftone.mode, &opts);
            } else {
                ui.label(RichText::new("Style").color(t.text_dim));
                let list: Vec<&algorithms::Algo> = if d.category == "favorites" {
                    algorithms::styles_in("all").into_iter().filter(|a| fav.iter().any(|f| f == a.id)).collect()
                } else {
                    algorithms::styles_in(&d.category)
                        .into_iter()
                        .filter(|a| !hidden.iter().any(|h| h == a.id) || a.id == d.style)
                        .collect()
                };
                let mut sel = d.style.clone();
                let current = algorithms::find(&sel).map(|a| a.name).unwrap_or("Original");
                let mut changed = false;
                let mut toggle_fav: Option<String> = None;
                ui.horizontal(|ui| {
                    let w = ui.available_width() - 56.0;
                    egui::ComboBox::from_id_salt("dstyle").width(w).height(420.0).selected_text(current).show_ui(
                        ui,
                        |ui| {
                            if d.category == "all" {
                                ui.add(egui::TextEdit::singleline(&mut self.style_search).hint_text("Search styles…"));
                            }
                            let q = self.style_search.to_lowercase();
                            for a in &list {
                                if !q.is_empty() && !a.name.to_lowercase().contains(&q) {
                                    continue;
                                }
                                ui.horizontal(|ui| {
                                    let is_fav = fav.iter().any(|f| f == a.id);
                                    if widgets::icon_button(
                                        ui,
                                        &t,
                                        if is_fav { Icon::StarFilled } else { Icon::Star },
                                        18.0,
                                        false,
                                        if is_fav { "Unfavorite this style" } else { "Favorite this style" },
                                    )
                                    .clicked()
                                    {
                                        toggle_fav = Some(a.id.to_string());
                                    }
                                    if ui.selectable_label(sel == a.id, a.name).on_hover_text(a.desc).clicked() {
                                        sel = a.id.to_string();
                                        changed = true;
                                    }
                                });
                            }
                        },
                    );
                    // previous / next arrows like the original's dropdown arrows
                    let idx = list.iter().position(|a| a.id == sel);
                    if widgets::small_icon_button(ui, &t, Icon::Up, "Previous style").clicked() {
                        if let Some(i) = idx {
                            sel = list[(i + list.len() - 1) % list.len()].id.to_string();
                            changed = true;
                        }
                    }
                    if widgets::small_icon_button(ui, &t, Icon::Down, "Next style").clicked() && !list.is_empty() {
                        sel = list[idx.map(|i| (i + 1) % list.len()).unwrap_or(0)].id.to_string();
                        changed = true;
                    }
                });
                if changed && sel != d.style {
                    d.style = sel.clone();
                    d.controls = algorithms::find(&sel).map(algorithms::default_controls).unwrap_or_default();
                }
                if let Some(f) = toggle_fav {
                    if let Some(i) = self.settings.favorite_styles.iter().position(|x| *x == f) {
                        self.settings.favorite_styles.remove(i);
                    } else {
                        self.settings.favorite_styles.push(f);
                    }
                    self.settings.save();
                }
                if let Some(a) = algorithms::find(&self.project.dither().style) {
                    ui.label(RichText::new(a.desc).size(12.0).color(t.text_faint));
                }
            }
        }
        ui.add_space(8.0);

        let is_halftone = self.project.dither().is_halftone();
        if is_halftone {
            self.halftone_section(ui, scroll);
        } else {
            self.dither_settings_section(ui, scroll, &locked_anim);
            self.palette_section(ui);
        }
        self.adjustments_section(ui, scroll, &locked_anim);
        self.presets_section(ui);
    }

    fn halftone_section(&mut self, ui: &mut egui::Ui, scroll: bool) {
        let t = self.t;
        let (open, shuffle) = widgets::group_header(ui, &t, "halftone", "Halftone Settings", true);
        let locks = self.locks.clone();
        let h = &mut self.project.dither_mut().halftone;
        if shuffle {
            let mut rng = crate::util::Rng::new(crate::util::now_unix() ^ 0x55);
            let mut r = |lo: f32, hi: f32| lo + rng.f32() * (hi - lo);
            if !locks.contains("halftone-cellSize") {
                h.cell_size = r(4.0, 50.0).round();
            }
            if !locks.contains("halftone-dotGain") {
                h.dot_gain = (r(0.0, 1.0) * 100.0).round() / 100.0;
            }
            h.gray_angle = r(0.0, 360.0).round();
            h.cyan_angle = r(0.0, 360.0).round();
            h.magenta_angle = r(0.0, 360.0).round();
            h.yellow_angle = r(0.0, 360.0).round();
            h.black_angle = r(0.0, 360.0).round();
            h.gcr = (r(0.0, 1.0) * 100.0).round() / 100.0;
        }
        if !open {
            return;
        }
        widgets::slider_row(
            ui,
            &t,
            "Cell Size",
            &mut h.cell_size,
            4.0,
            50.0,
            1.0,
            "Grid cell spacing in pixels",
            scroll,
            None,
        );
        let mut gain = h.dot_gain * 100.0;
        if widgets::slider_row(
            ui,
            &t,
            "Dot Gain",
            &mut gain,
            0.0,
            100.0,
            1.0,
            "Midtone darkening intensity",
            scroll,
            None,
        )
        .changed
        {
            h.dot_gain = gain / 100.0;
        }
        if h.mode == "cmyk" {
            let mut gcr = h.gcr * 100.0;
            if widgets::slider_row(
                ui,
                &t,
                "Black Mix",
                &mut gcr,
                0.0,
                100.0,
                1.0,
                "0% = darks built from CMY, 100% = darks built from black ink",
                scroll,
                None,
            )
            .changed
            {
                h.gcr = gcr / 100.0;
            }
            widgets::toggle_row(
                ui,
                &t,
                "Phase Offsets",
                &mut h.use_phase_offsets,
                "Use phase offsets to reduce moiré patterns",
            );
            widgets::dial_row(ui, &t, "Cyan Angle", &mut h.cyan_angle, 0.0, 360.0, "Cyan channel screen angle");
            widgets::dial_row(
                ui,
                &t,
                "Magenta Angle",
                &mut h.magenta_angle,
                0.0,
                360.0,
                "Magenta channel screen angle",
            );
            widgets::dial_row(ui, &t, "Yellow Angle", &mut h.yellow_angle, 0.0, 360.0, "Yellow channel screen angle");
            widgets::dial_row(ui, &t, "Black Angle", &mut h.black_angle, 0.0, 360.0, "Black channel screen angle");
        } else {
            widgets::dial_row(ui, &t, "Screen Angle", &mut h.gray_angle, 0.0, 360.0, "Screen angle for dot grid");
        }
        ui.add_space(6.0);
    }

    fn dither_settings_section(&mut self, ui: &mut egui::Ui, scroll: bool, locked_anim: &dyn Fn(&str) -> bool) {
        let t = self.t;
        let (open, shuffle) = widgets::group_header(ui, &t, "dsettings", "Dither Settings", true);
        let mut locks = std::mem::take(&mut self.locks);
        let d = self.project.dither_mut();
        let algo = algorithms::find(&d.style);
        if shuffle {
            let mut rng = crate::util::Rng::new(crate::util::now_unix() ^ 0xA5);
            if !locks.contains("ditherSettings-scale") {
                d.scale = (1.0 + rng.f32() * 49.0).round();
            }
            if !locks.contains("ditherSettings-luminanceThreshold") {
                d.luminance_threshold = (rng.f32() * 100.0).round();
            }
            if let Some(a) = algo {
                for c in a.controls {
                    if locks.contains(&format!("dither-control-{}", c.id)) {
                        continue;
                    }
                    let v = match c.kind {
                        CtrlKind::Toggle => serde_json::json!(rng.f32() > 0.5),
                        CtrlKind::Dropdown(opts) => serde_json::json!(opts[rng.range(0, opts.len() as i64) as usize].0),
                        _ => {
                            let (lo, hi) = c.shuffle.unwrap_or((c.min, c.max));
                            let v = lo + rng.f32() as f64 * (hi - lo);
                            serde_json::json!(((v / c.step).round() * c.step * 1000.0).round() / 1000.0)
                        }
                    };
                    d.controls.insert(c.id.to_string(), v);
                }
            }
        }
        if open {
            let dpi = algo.map(|a| a.dpi).unwrap_or(true);
            let lum = algo.map(|a| a.lum).unwrap_or(true);
            let mut l1 = locks.contains("ditherSettings-scale");
            ui.add_enabled_ui(dpi && !locked_anim("dither.scale"), |ui| {
                widgets::slider_row(
                    ui,
                    &t,
                    "Scale (DPI)",
                    &mut d.scale,
                    1.0,
                    50.0,
                    1.0,
                    "Scale (DPI): lower values make bigger pixels",
                    scroll,
                    Some(&mut l1),
                );
            });
            set_lock(&mut locks, "ditherSettings-scale", l1);
            if lum {
                let mut l2 = locks.contains("ditherSettings-luminanceThreshold");
                ui.add_enabled_ui(!locked_anim("dither.luminanceThreshold"), |ui| {
                    widgets::slider_row(
                        ui,
                        &t,
                        "Luminance Threshold",
                        &mut d.luminance_threshold,
                        0.0,
                        100.0,
                        1.0,
                        "Luminance Threshold: higher values make the result darker",
                        scroll,
                        Some(&mut l2),
                    );
                });
                set_lock(&mut locks, "ditherSettings-luminanceThreshold", l2);
            }
            if let Some(a) = algo {
                for c in a.controls {
                    let lock_id = format!("dither-control-{}", c.id);
                    match c.kind {
                        CtrlKind::Toggle => {
                            let mut v = d
                                .controls
                                .get(c.id)
                                .and_then(|v| v.as_bool())
                                .unwrap_or(matches!(c.default, algorithms::CtrlDefault::Bool(true)));
                            if widgets::toggle_row(ui, &t, c.label, &mut v, c.tip) {
                                d.controls.insert(c.id.into(), serde_json::json!(v));
                            }
                        }
                        CtrlKind::Slider => {
                            let def = if let algorithms::CtrlDefault::Num(n) = c.default { n } else { 0.0 };
                            let mut v = d.controls.get(c.id).and_then(|v| v.as_f64()).unwrap_or(def) as f32;
                            let mut lk = locks.contains(&lock_id);
                            if widgets::slider_row(
                                ui,
                                &t,
                                c.label,
                                &mut v,
                                c.min as f32,
                                c.max as f32,
                                c.step as f32,
                                c.tip,
                                scroll,
                                Some(&mut lk),
                            )
                            .changed
                            {
                                d.controls.insert(c.id.into(), serde_json::json!(v));
                            }
                            set_lock(&mut locks, &lock_id, lk);
                        }
                        CtrlKind::Dial => {
                            let def = if let algorithms::CtrlDefault::Num(n) = c.default { n } else { 0.0 };
                            let mut v = d.controls.get(c.id).and_then(|v| v.as_f64()).unwrap_or(def) as f32;
                            if widgets::dial_row(ui, &t, c.label, &mut v, c.min as f32, c.max as f32, c.tip).changed {
                                d.controls.insert(c.id.into(), serde_json::json!(v));
                            }
                        }
                        CtrlKind::Dropdown(opts) => {
                            let def = if let algorithms::CtrlDefault::Text(s) = c.default { s } else { "" };
                            let mut v = d.controls.get(c.id).and_then(|v| v.as_str()).unwrap_or(def).to_string();
                            ui.label(RichText::new(c.label).color(t.text_dim)).on_hover_text(c.tip);
                            let o: Vec<(String, String)> =
                                opts.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                            if widgets::combo(ui, ("dctrl", c.id), &mut v, &o) {
                                d.controls.insert(c.id.into(), serde_json::json!(v));
                            }
                            ui.add_space(4.0);
                        }
                    }
                }
            }
        }
        self.locks = locks;
        ui.add_space(6.0);
    }

    fn palette_section(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let (open, shuffle) = widgets::group_header(ui, &t, "palette", "Color Palette", true);
        let algo = algorithms::find(&self.project.dither().style);
        let supports = algo.map(|a| a.palettes || a.id == "color-separation").unwrap_or(true);
        let locks = self.locks.clone();
        if shuffle {
            let mut rng = crate::util::Rng::new(crate::util::now_unix() ^ 0x77);
            let d = self.project.dither_mut();
            for (i, c) in d.colors.iter_mut().enumerate() {
                if !locks.contains(&format!("palette-color-{i}")) {
                    *c = [rng.range(0, 256) as u8, rng.range(0, 256) as u8, rng.range(0, 256) as u8];
                }
            }
            d.palette_id = "custom".into();
        }
        if !open {
            return;
        }
        if !supports {
            ui.label(RichText::new("This style keeps the original colours.").size(12.0).color(t.text_faint));
            ui.add_space(6.0);
            return;
        }
        let cats = self.palettes.categories();
        let cat_opts: Vec<(String, String)> = cats.iter().map(|c| (c.clone(), c.clone())).collect();
        let hidden = self.settings.hidden_palettes.clone();
        let fav = self.settings.favorite_palettes.clone();
        let d_cat = self.project.dither().palette_category.clone();
        let mut cat = d_cat.clone();
        ui.label(RichText::new("Category").color(t.text_dim));
        if widgets::combo(ui, "pcat", &mut cat, &cat_opts) && cat != d_cat {
            if let Some(p) = self.palettes.in_category(&cat).into_iter().find(|p| !hidden.contains(&p.id)) {
                let p = p.clone();
                let d = self.project.dither_mut();
                d.palette_category = cat.clone();
                d.palette_id = p.id.clone();
                d.color_depth = p.colors.len();
                d.colors = p.colors;
            } else {
                self.project.dither_mut().palette_category = cat.clone();
            }
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Palette").color(t.text_dim));
        let list: Vec<crate::palette::Palette> = self
            .palettes
            .in_category(&self.project.dither().palette_category)
            .into_iter()
            .filter(|p| !hidden.contains(&p.id) || p.id == self.project.dither().palette_id)
            .cloned()
            .collect();
        let cur_id = self.project.dither().palette_id.clone();
        let cur_name = list.iter().find(|p| p.id == cur_id).map(|p| p.name.clone()).unwrap_or_else(|| "Custom".into());
        let mut picked: Option<crate::palette::Palette> = None;
        let mut toggle_fav: Option<String> = None;
        let w = ui.available_width();
        egui::ComboBox::from_id_salt("palette").width(w).height(420.0).selected_text(cur_name).show_ui(ui, |ui| {
            for p in &list {
                ui.horizontal(|ui| {
                    let is_fav = fav.contains(&p.id);
                    if widgets::icon_button(
                        ui,
                        &t,
                        if is_fav { Icon::StarFilled } else { Icon::Star },
                        18.0,
                        false,
                        "Favorite",
                    )
                    .clicked()
                    {
                        toggle_fav = Some(p.id.clone());
                    }
                    let r = ui.selectable_label(p.id == cur_id, &p.name);
                    for c in p.colors.iter().take(16) {
                        let (sr, _) = ui.allocate_exact_size(vec2(9.0, 14.0), Sense::hover());
                        ui.painter().rect_filled(sr, 1.0, Color32::from_rgb(c[0], c[1], c[2]));
                    }
                    if r.clicked() {
                        picked = Some(p.clone());
                    }
                });
            }
        });
        if let Some(f) = toggle_fav {
            if let Some(i) = self.settings.favorite_palettes.iter().position(|x| *x == f) {
                self.settings.favorite_palettes.remove(i);
            } else {
                self.settings.favorite_palettes.push(f);
            }
            self.settings.save();
        }
        if let Some(p) = picked {
            let d = self.project.dither_mut();
            d.palette_id = p.id;
            d.color_depth = p.colors.len();
            d.colors = p.colors;
        }
        ui.add_space(6.0);
        // colour editor
        ui.horizontal(|ui| {
            ui.label(RichText::new("Colors").color(t.text_dim));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::small_icon_button(ui, &t, Icon::Plus, "Add colour").clicked() {
                    let d = self.project.dither_mut();
                    if d.colors.len() < 64 {
                        d.colors.push([128, 128, 128]);
                        d.color_depth = d.colors.len();
                        d.palette_id = "custom".into();
                    }
                }
            });
        });
        let mut locks = std::mem::take(&mut self.locks);
        let mut remove: Option<usize> = None;
        let mut swap: Option<(usize, usize)> = None;
        {
            let d = self.project.dither_mut();
            let n = d.colors.len();
            let depth = d.color_depth.min(n);
            let mut edited = false;
            for (i, color) in d.colors.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let dim = i >= depth;
                    let mut c = *color;
                    if ui.color_edit_button_srgb(&mut c).changed() {
                        *color = c;
                        edited = true;
                    }
                    let mut hex = crate::util::hex(*color);
                    let r = ui.add(egui::TextEdit::singleline(&mut hex).desired_width(76.0).text_color(if dim {
                        t.text_faint
                    } else {
                        t.text
                    }));
                    if r.changed() {
                        if let Some(c) = crate::util::parse_hex(&hex) {
                            *color = c;
                            edited = true;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if n > 1 && widgets::small_icon_button(ui, &t, Icon::Close, "Remove colour").clicked() {
                            remove = Some(i);
                        }
                        let key = format!("palette-color-{i}");
                        let lk = locks.contains(&key);
                        if widgets::icon_button(
                            ui,
                            &t,
                            if lk { Icon::Lock } else { Icon::Unlock },
                            18.0,
                            lk,
                            "Lock colour when randomizing",
                        )
                        .clicked()
                        {
                            set_lock(&mut locks, &key, !lk);
                        }
                        if i + 1 < n && widgets::small_icon_button(ui, &t, Icon::Down, "Move down").clicked() {
                            swap = Some((i, i + 1));
                        }
                        if i > 0 && widgets::small_icon_button(ui, &t, Icon::Up, "Move up").clicked() {
                            swap = Some((i, i - 1));
                        }
                    });
                });
            }
            if let Some(i) = remove {
                d.colors.remove(i);
                d.color_depth = d.color_depth.min(d.colors.len());
                edited = true;
            }
            if let Some((a, b)) = swap {
                d.colors.swap(a, b);
                edited = true;
            }
            if edited {
                d.palette_id = "custom".into();
            }
        }
        self.locks = locks;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 8.0) / 2.0;
            if ui
                .add_sized([w, 26.0], egui::Button::new("Import Palette"))
                .on_hover_text("Import palette(s) from JSON file, folder, or ZIP")
                .clicked()
            {
                self.modal = Some(Modal::ImportPalette { recursive: true, result: None });
            }
            if ui
                .add_sized([w, 26.0], egui::Button::new("Export Palette"))
                .on_hover_text("Export current palette as JSON file")
                .clicked()
            {
                let d = self.project.dither();
                let name =
                    self.palettes.get(&d.palette_id).map(|p| p.name.clone()).unwrap_or_else(|| "My Palette".into());
                self.modal = Some(Modal::ExportPalette { name, category: "Custom".into(), error: String::new() });
            }
        });
        ui.add_space(4.0);
        let d = self.project.dither_mut();
        widgets::toggle_row(
            ui,
            &t,
            "Ordered Cycling",
            &mut d.ordered_cycling,
            "Use colours in sequence (by brightness band) rather than by distance",
        );
        let algo_depth = algo.map(|a| a.depth).unwrap_or(true);
        let max = d.colors.len().max(2);
        let mut depth = d.color_depth.clamp(2, max) as f32;
        ui.add_enabled_ui(algo_depth && d.colors.len() > 1, |ui| {
            if widgets::slider_row(
                ui,
                &t,
                "Color Depth",
                &mut depth,
                2.0,
                max as f32,
                1.0,
                "How many colours of the palette are used",
                false,
                None,
            )
            .changed
            {
                d.color_depth = depth as usize;
            }
        });
        ui.add_space(6.0);
    }

    fn adjustments_section(&mut self, ui: &mut egui::Ui, scroll: bool, locked_anim: &dyn Fn(&str) -> bool) {
        let t = self.t;
        let (open, shuffle) = widgets::group_header(ui, &t, "adjust", "Adjustments", true);
        let mut locks = std::mem::take(&mut self.locks);
        let a = self.project.adjustments_mut();
        if shuffle {
            let mut rng = crate::util::Rng::new(crate::util::now_unix() ^ 0x33);
            let mut r = |k: &str, lo: f32, hi: f32, v: &mut f32| {
                if !locks.contains(&format!("adjustments-{k}")) {
                    *v = (lo + rng.f32() * (hi - lo)).round();
                }
            };
            r("brightness", 0.0, 200.0, &mut a.brightness);
            r("contrast", 0.0, 200.0, &mut a.contrast);
            r("saturation", 0.0, 200.0, &mut a.saturation);
            r("midtones", 0.0, 100.0, &mut a.midtones);
            r("highlights", 0.0, 100.0, &mut a.highlights);
            r("hue", 0.0, 360.0, &mut a.hue);
            r("blur", 0.0, 200.0, &mut a.blur);
            r("denoise", 0.0, 100.0, &mut a.denoise);
        }
        if open {
            let rows: [(&str, &str, f32, f32, &str); 8] = [
                ("brightness", "Brightness", 0.0, 200.0, "Brightness (100 = unchanged)"),
                ("contrast", "Contrast", 0.0, 200.0, "Contrast (100 = unchanged)"),
                ("saturation", "Saturation", 0.0, 200.0, "Saturation (100 = unchanged)"),
                ("midtones", "Midtones", 0.0, 100.0, "Midtones (50 = unchanged)"),
                ("highlights", "Highlights", 0.0, 100.0, "Highlights (50 = unchanged)"),
                ("hue", "Hue", 0.0, 360.0, "Hue adjustment (0-360 degrees)"),
                ("blur", "Blur", 0.0, 200.0, "Blur amount"),
                ("denoise", "Denoise", 0.0, 100.0, "Edge-preserving noise reduction"),
            ];
            for (k, label, lo, hi, tip) in rows {
                let v: &mut f32 = match k {
                    "brightness" => &mut a.brightness,
                    "contrast" => &mut a.contrast,
                    "saturation" => &mut a.saturation,
                    "midtones" => &mut a.midtones,
                    "highlights" => &mut a.highlights,
                    "hue" => &mut a.hue,
                    "blur" => &mut a.blur,
                    _ => &mut a.denoise,
                };
                let key = format!("adjustments-{k}");
                let mut lk = locks.contains(&key);
                ui.add_enabled_ui(!locked_anim(&format!("adjustments.{k}")), |ui| {
                    widgets::slider_row(ui, &t, label, v, lo, hi, 1.0, tip, scroll, Some(&mut lk));
                });
                set_lock(&mut locks, &key, lk);
            }
        }
        self.locks = locks;
        ui.add_space(6.0);
    }

    fn presets_section(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let (open, _) = widgets::group_header(ui, &t, "presets", "Presets", false);
        if !open {
            return;
        }
        let names: Vec<(String, String)> =
            self.presets.iter().enumerate().map(|(i, p)| (i.to_string(), p.name.clone())).collect();
        let mut sel = self.selected_preset.map(|i| i.to_string()).unwrap_or_default();
        if names.is_empty() {
            ui.label(RichText::new("No presets saved yet.").size(12.0).color(t.text_faint));
        } else if widgets::combo(ui, "preset", &mut sel, &names) {
            self.selected_preset = sel.parse().ok();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 8.0) / 2.0;
            if ui
                .add_enabled(self.selected_preset.is_some(), egui::Button::new("Load").min_size(vec2(w, 26.0)))
                .on_hover_text("Load selected preset")
                .clicked()
            {
                if let Some(i) = self.selected_preset {
                    self.load_preset(i);
                }
            }
            if ui
                .add(egui::Button::new("Save Preset").min_size(vec2(w, 26.0)))
                .on_hover_text("Save current settings as preset")
                .clicked()
            {
                self.modal =
                    Some(Modal::SavePreset { name: String::new(), description: String::new(), error: String::new() });
            }
        });
        if ui
            .add(egui::Button::new("Reset to Default").min_size(vec2(ui.available_width(), 26.0)))
            .on_hover_text("Reset all controls to default values")
            .clicked()
        {
            self.reset_project();
        }
    }

    // ------------------------------------------------------------------ timeline

    fn timeline_panel(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let n = self.frame_count().max(1);
        let fps = self.fps();
        ui.horizontal(|ui| {
            if widgets::icon_button(ui, &t, Icon::Prev, 26.0, false, "Skip back 10 frames (Shift+←)").clicked() {
                self.seek(self.frame.saturating_sub(10));
            }
            if widgets::icon_button(ui, &t, Icon::ChevronLeft, 26.0, false, "Previous frame (←)").clicked() {
                self.seek(self.frame.saturating_sub(1));
            }
            if widgets::icon_button(
                ui,
                &t,
                if self.playing { Icon::Pause } else { Icon::Play },
                30.0,
                self.playing,
                "Play / pause (Space)",
            )
            .clicked()
            {
                self.toggle_play();
            }
            if widgets::icon_button(ui, &t, Icon::ChevronRight, 26.0, false, "Next frame (→)").clicked() {
                self.seek((self.frame + 1).min(n - 1));
            }
            if widgets::icon_button(ui, &t, Icon::Next, 26.0, false, "Skip forward 10 frames (Shift+→)").clicked() {
                self.seek((self.frame + 10).min(n - 1));
            }
            ui.label(RichText::new(format!("{} / {}", self.frame + 1, n)).monospace().color(t.text));
            ui.label(
                RichText::new(format!("{:.2}s · {:.0} fps", self.frame as f32 / fps.max(1.0), fps))
                    .size(12.0)
                    .color(t.text_faint),
            );
            if self.looped {
                ui.label(RichText::new("(loops)").size(12.0).color(t.text_faint));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, &t, Icon::Plus, 26.0, false, "Add animation layer").clicked() {
                    let end = n.saturating_sub(1).max(1);
                    let from = crate::timeline::get_prop(&self.project, "dither.scale").unwrap_or(45.0);
                    self.modal = Some(Modal::AnimLayer {
                        index: None,
                        draft: crate::timeline::AnimLayer {
                            property: "dither.scale".into(),
                            start: 0,
                            end,
                            from,
                            to: (from / 3.0).max(1.0),
                            easing: "linear".into(),
                        },
                    });
                }
                let (txt, col) =
                    if self.is_processing() { ("Rendering", t.accent) } else { ("Playback ready", t.text_faint) };
                ui.label(RichText::new(txt).size(12.0).color(col));
                if self.anim_mode && ui.small_button("Still image").clicked() {
                    self.anim_mode = false;
                    self.stop_playback();
                    self.frame = 0;
                }
            });
        });
        // ruler + playhead
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(4), t.surface);
        let x_of = |f: usize| rect.left() + (f as f32 / (n.max(2) - 1) as f32) * rect.width();
        let ticks = 10.min(n);
        for k in 0..=ticks {
            let f = k * (n - 1) / ticks.max(1);
            let x = x_of(f);
            p.line_segment([pos2(x, rect.bottom() - 8.0), pos2(x, rect.bottom())], Stroke::new(1.0, t.text_faint));
            p.text(
                pos2(x + 3.0, rect.top() + 2.0),
                Align2::LEFT_TOP,
                format!("{}", f + 1),
                FontId::proportional(10.0),
                t.text_faint,
            );
        }
        let px = x_of(self.frame);
        p.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(2.0, t.accent));
        if resp.dragged() || resp.clicked() {
            if let Some(mp) = resp.interact_pointer_pos() {
                let f = (((mp.x - rect.left()) / rect.width()) * (n - 1) as f32).round().clamp(0.0, (n - 1) as f32)
                    as usize;
                if f != self.frame {
                    self.seek(f);
                }
            }
        }
        ui.add_space(4.0);
        // animation layers
        let mut edit: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt("lanes").show(ui, |ui| {
            if self.timeline.layers.is_empty() {
                ui.label(
                    RichText::new("No animation layers. Use + to animate a setting over time.")
                        .size(12.0)
                        .color(t.text_faint),
                );
            }
            for (i, l) in self.timeline.layers.iter().enumerate() {
                let (lane, lr) = ui.allocate_exact_size(vec2(w, 22.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(lane, CornerRadius::same(4), t.bg);
                let (a, b) = (x_of(l.start.min(n - 1)), x_of(l.end.min(n - 1)));
                let bar = Rect::from_min_max(pos2(a, lane.top() + 2.0), pos2(b.max(a + 4.0), lane.bottom() - 2.0));
                p.rect_filled(bar, CornerRadius::same(4), t.accent.gamma_multiply(0.35));
                p.rect_stroke(bar, CornerRadius::same(4), Stroke::new(1.0, t.accent), StrokeKind::Inside);
                let label = crate::timeline::prop(&l.property).map(|p| p.label).unwrap_or("?");
                p.text(
                    pos2(bar.left() + 6.0, bar.center().y),
                    Align2::LEFT_CENTER,
                    format!("{label}: {:.0} → {:.0}", l.from, l.to),
                    FontId::proportional(11.0),
                    t.text,
                );
                if lr.clicked() {
                    edit = Some(i);
                }
            }
        });
        if let Some(i) = edit {
            self.modal = Some(Modal::AnimLayer { index: Some(i), draft: self.timeline.layers[i].clone() });
        }
    }
}

fn set_lock(locks: &mut std::collections::HashSet<String>, key: &str, on: bool) {
    if on {
        locks.insert(key.to_string());
    } else {
        locks.remove(key);
    }
}

fn status_btn(ui: &mut egui::Ui, t: &crate::theme::Theme, text: &str, tip: &str, disabled: bool) -> bool {
    let font = FontId::new(11.5, egui::FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, t.text_dim);
    let size = vec2(galley.size().x.max(48.0) + 24.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered() && !disabled;
    ui.painter().rect(
        rect,
        CornerRadius::same(t.radius),
        if hovered { t.surface_hover } else { t.surface.gamma_multiply(0.6) },
        Stroke::new(1.0, t.border),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, if hovered { t.text } else { t.text_dim });
    let resp = resp.on_hover_text(tip);
    resp.clicked() && !disabled
}
