//! Small custom widgets: labelled sliders, toggle switches, dials, icons,
//! collapsible section headers and themed buttons.

use crate::theme::Theme;
use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Gear,
    Layers,
    Plus,
    Dither,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    Undo,
    Redo,
    Help,
    Shuffle,
    Lock,
    Unlock,
    Star,
    StarFilled,
    Trash,
    Up,
    Down,
    Close,
    Tint,
    Post,
    Glow,
    Jpeg,
    Chromatic,
    Temporal,
    Adjust,
    Play,
    Pause,
    Prev,
    Next,
    Copy,
    Eye,
    EyeOff,
    Minus,
    Reset,
}

pub fn paint_icon(p: &egui::Painter, r: Rect, icon: Icon, col: Color32) {
    let c = r.center();
    let s = r.width().min(r.height()) / 2.0;
    let st = Stroke::new((s * 0.16).max(1.3), col);
    let pt = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    match icon {
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 / 8.0 * PI * 2.0;
                let (sa, ca) = a.sin_cos();
                p.line_segment([pt(ca * 0.55, sa * 0.55), pt(ca * 0.95, sa * 0.95)], Stroke::new(s * 0.28, col));
            }
            p.circle_filled(c, s * 0.68, col);
            p.circle_filled(c, s * 0.28, Color32::TRANSPARENT);
            p.circle_stroke(c, s * 0.28, Stroke::new(s * 0.2, col));
        }
        Icon::Layers => {
            for (k, dy) in [(0, -0.45), (1, 0.0), (2, 0.45)] {
                let pts = vec![pt(-0.9, dy), pt(0.0, dy - 0.38), pt(0.9, dy), pt(0.0, dy + 0.38)];
                if k == 0 {
                    p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
                } else {
                    p.add(Shape::closed_line(pts, st));
                }
            }
        }
        Icon::Plus => {
            p.line_segment([pt(-0.7, 0.0), pt(0.7, 0.0)], st);
            p.line_segment([pt(0.0, -0.7), pt(0.0, 0.7)], st);
        }
        Icon::Minus => {
            p.line_segment([pt(-0.7, 0.0), pt(0.7, 0.0)], st);
        }
        Icon::Dither => {
            // a little 4x4 dithered square
            let cell = s * 2.0 / 4.0 * 0.9;
            let o = pt(-0.9, -0.9);
            for y in 0..4 {
                for x in 0..4 {
                    if (x + y) % 2 == 0 || (y == 3) || (x == 0 && y > 1) {
                        p.rect_filled(
                            Rect::from_min_size(
                                pos2(o.x + x as f32 * cell, o.y + y as f32 * cell),
                                vec2(cell * 0.86, cell * 0.86),
                            ),
                            0.0,
                            col,
                        );
                    }
                }
            }
        }
        Icon::ChevronLeft => {
            p.add(Shape::line(vec![pt(0.3, -0.6), pt(-0.3, 0.0), pt(0.3, 0.6)], st));
        }
        Icon::ChevronRight => {
            p.add(Shape::line(vec![pt(-0.3, -0.6), pt(0.3, 0.0), pt(-0.3, 0.6)], st));
        }
        Icon::ChevronDown => {
            p.add(Shape::line(vec![pt(-0.55, -0.25), pt(0.0, 0.3), pt(0.55, -0.25)], st));
        }
        Icon::Up => {
            p.add(Shape::line(vec![pt(-0.55, 0.25), pt(0.0, -0.3), pt(0.55, 0.25)], st));
        }
        Icon::Down => {
            p.add(Shape::line(vec![pt(-0.55, -0.25), pt(0.0, 0.3), pt(0.55, -0.25)], st));
        }
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = -PI * 0.5 + i as f32 / 12.0 * PI;
                pts.push(pt(flip * (0.05 + a.cos() * 0.6), 0.1 + a.sin() * 0.45));
            }
            p.add(Shape::line(pts, st));
            let tip = pt(flip * 0.05, -0.35);
            p.add(Shape::convex_polygon(
                vec![pt(flip * -0.45, -0.35), pt(flip * 0.1, -0.72), pt(flip * 0.1, 0.02)],
                col,
                Stroke::NONE,
            ));
            let _ = tip;
        }
        Icon::Help => {
            p.circle_stroke(c, s * 0.85, Stroke::new(s * 0.12, col));
            let galley = p.layout_no_wrap("?".into(), egui::FontId::proportional(s * 1.2), col);
            p.galley(c - galley.size() / 2.0, galley, col);
        }
        Icon::Shuffle => {
            p.add(Shape::line(vec![pt(-0.8, -0.45), pt(-0.3, -0.45), pt(0.3, 0.45), pt(0.8, 0.45)], st));
            p.add(Shape::line(vec![pt(-0.8, 0.45), pt(-0.3, 0.45), pt(0.3, -0.45), pt(0.8, -0.45)], st));
            p.add(Shape::line(vec![pt(0.55, -0.7), pt(0.8, -0.45), pt(0.55, -0.2)], st));
            p.add(Shape::line(vec![pt(0.55, 0.2), pt(0.8, 0.45), pt(0.55, 0.7)], st));
        }
        Icon::Lock | Icon::Unlock => {
            p.rect_filled(Rect::from_min_max(pt(-0.6, -0.05), pt(0.6, 0.8)), 2.0, col);
            let lift = if icon == Icon::Unlock { -0.25 } else { 0.0 };
            let mut pts = Vec::new();
            for i in 0..=10 {
                let a = PI + i as f32 / 10.0 * PI;
                pts.push(pt(a.cos() * 0.38, -0.05 + lift + a.sin() * 0.55));
            }
            p.add(Shape::line(pts, st));
        }
        Icon::Star | Icon::StarFilled => {
            let mut pts = Vec::new();
            for i in 0..10 {
                let a = -PI / 2.0 + i as f32 / 10.0 * PI * 2.0;
                let rr = if i % 2 == 0 { 0.9 } else { 0.4 };
                pts.push(pt(a.cos() * rr, a.sin() * rr + 0.05));
            }
            if icon == Icon::StarFilled {
                // fan from the centre so the concave shape fills correctly
                for i in 0..10 {
                    p.add(Shape::convex_polygon(vec![pt(0.0, 0.05), pts[i], pts[(i + 1) % 10]], col, Stroke::NONE));
                }
            } else {
                p.add(Shape::closed_line(pts, Stroke::new(st.width * 0.8, col)));
            }
        }
        Icon::Trash => {
            p.line_segment([pt(-0.7, -0.55), pt(0.7, -0.55)], st);
            p.line_segment([pt(-0.25, -0.75), pt(0.25, -0.75)], st);
            p.add(Shape::closed_line(vec![pt(-0.5, -0.4), pt(0.5, -0.4), pt(0.4, 0.8), pt(-0.4, 0.8)], st));
        }
        Icon::Close => {
            p.line_segment([pt(-0.6, -0.6), pt(0.6, 0.6)], st);
            p.line_segment([pt(0.6, -0.6), pt(-0.6, 0.6)], st);
        }
        Icon::Tint => {
            let mut pts = vec![pt(0.0, -0.9)];
            for i in 0..=12 {
                let a = -0.2 + i as f32 / 12.0 * (PI + 0.4);
                pts.push(pt(a.cos() * 0.6, 0.25 + a.sin() * 0.6));
            }
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Icon::Post => {
            for (y, x) in [(-0.55, 0.35), (0.0, -0.3), (0.55, 0.15)] {
                p.line_segment([pt(-0.8, y), pt(0.8, y)], Stroke::new(st.width * 0.8, col));
                p.circle_filled(pt(x, y), s * 0.2, col);
            }
        }
        Icon::Glow => {
            p.circle_filled(c, s * 0.38, col);
            for i in 0..8 {
                let a = i as f32 / 8.0 * PI * 2.0;
                p.line_segment([pt(a.cos() * 0.6, a.sin() * 0.6), pt(a.cos() * 0.9, a.sin() * 0.9)], st);
            }
        }
        Icon::Jpeg => {
            for (x, y) in [(-0.9, -0.85), (0.1, -0.85), (-0.5, -0.2), (0.5, -0.2), (-0.9, 0.45), (0.1, 0.45)] {
                p.rect_filled(Rect::from_min_size(pt(x, y), vec2(s * 0.75, s * 0.45)), 0.0, col);
            }
        }
        Icon::Chromatic => {
            p.circle_stroke(pt(-0.3, 0.0), s * 0.55, st);
            p.circle_stroke(pt(0.3, 0.0), s * 0.55, st);
        }
        Icon::Temporal => {
            let mut pts = Vec::new();
            for i in 0..=20 {
                let x = -0.9 + i as f32 / 20.0 * 1.8;
                pts.push(pt(x, (x * 4.0).sin() * 0.45));
            }
            p.add(Shape::line(pts, st));
        }
        Icon::Adjust => {
            p.circle_stroke(c, s * 0.8, st);
            let mut pts = vec![pt(0.0, -0.8)];
            for i in 0..=12 {
                let a = -PI / 2.0 + i as f32 / 12.0 * PI;
                pts.push(pt(a.cos() * 0.8, a.sin() * 0.8));
            }
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![pt(-0.45, -0.7), pt(0.7, 0.0), pt(-0.45, 0.7)], col, Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(pt(-0.55, -0.7), pt(-0.15, 0.7)), 1.0, col);
            p.rect_filled(Rect::from_min_max(pt(0.15, -0.7), pt(0.55, 0.7)), 1.0, col);
        }
        Icon::Prev => {
            p.rect_filled(Rect::from_min_max(pt(-0.7, -0.6), pt(-0.45, 0.6)), 0.0, col);
            p.add(Shape::convex_polygon(vec![pt(0.6, -0.6), pt(0.6, 0.6), pt(-0.35, 0.0)], col, Stroke::NONE));
        }
        Icon::Next => {
            p.rect_filled(Rect::from_min_max(pt(0.45, -0.6), pt(0.7, 0.6)), 0.0, col);
            p.add(Shape::convex_polygon(vec![pt(-0.6, -0.6), pt(0.35, 0.0), pt(-0.6, 0.6)], col, Stroke::NONE));
        }
        Icon::Copy => {
            p.rect_stroke(Rect::from_min_max(pt(-0.7, -0.4), pt(0.3, 0.8)), 2.0, st, StrokeKind::Middle);
            p.add(Shape::line(vec![pt(-0.3, -0.4), pt(-0.3, -0.8), pt(0.7, -0.8), pt(0.7, 0.4), pt(0.3, 0.4)], st));
        }
        Icon::Eye | Icon::EyeOff => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let a = i as f32 / 16.0 * PI;
                pts.push(pt(-0.9 + i as f32 / 16.0 * 1.8, -a.sin() * 0.5));
            }
            for i in (0..=16).rev() {
                let a = i as f32 / 16.0 * PI;
                pts.push(pt(-0.9 + i as f32 / 16.0 * 1.8, a.sin() * 0.5));
            }
            p.add(Shape::closed_line(pts, st));
            p.circle_filled(c, s * 0.22, col);
            if icon == Icon::EyeOff {
                p.line_segment([pt(-0.8, 0.8), pt(0.8, -0.8)], st);
            }
        }
        Icon::Reset => {
            let mut pts = Vec::new();
            for i in 0..=14 {
                let a = -PI * 0.2 + i as f32 / 14.0 * PI * 1.6;
                pts.push(pt(a.cos() * 0.65, a.sin() * 0.65));
            }
            p.add(Shape::line(pts, st));
            p.add(Shape::convex_polygon(vec![pt(0.35, -0.75), pt(0.85, -0.55), pt(0.45, -0.15)], col, Stroke::NONE));
        }
    }
}

/// Square icon button. `active` draws the selected background.
pub fn icon_button(ui: &mut Ui, t: &Theme, icon: Icon, size: f32, active: bool, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let enabled = ui.is_enabled();
        if active {
            ui.painter().rect_filled(rect, CornerRadius::same(t.radius.saturating_add(2)), t.surface_active);
        } else if hovered && enabled {
            ui.painter().rect_filled(rect, CornerRadius::same(t.radius.saturating_add(2)), t.surface_hover);
        }
        let col = if !enabled {
            t.text_faint
        } else if icon == Icon::StarFilled {
            t.favorite
        } else if active {
            t.accent
        } else if hovered {
            t.text
        } else {
            t.text_dim
        };
        paint_icon(ui.painter(), rect.shrink(size * 0.27), icon, col);
    }
    if tip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tip)
    }
}

pub fn small_icon_button(ui: &mut Ui, t: &Theme, icon: Icon, tip: &str) -> Response {
    icon_button(ui, t, icon, 22.0, false, tip)
}

/// Full-width button in the controls panel.
pub fn wide_button(ui: &mut Ui, t: &Theme, text: &str, primary: bool, height: f32) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let (fill, stroke, col) = if primary {
            let fill = if resp.hovered() && enabled {
                t.surface_active.lerp_to_gamma(t.accent, 0.12)
            } else {
                t.surface_active
            };
            (fill, t.accent_dim.gamma_multiply(0.45), if enabled { t.accent } else { t.text_faint })
        } else {
            (
                if resp.hovered() && enabled { t.surface_hover } else { t.surface },
                t.border,
                if enabled { t.text } else { t.text_faint },
            )
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(t.radius.saturating_add(2)),
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        let font = egui::FontId::new(
            if primary { 16.0 } else { 13.5 },
            if t.mono { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional },
        );
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, col);
    }
    resp
}

/// Collapsible section header with optional randomize button. Returns (open, shuffle_clicked).
pub fn group_header(ui: &mut Ui, t: &Theme, id: &str, title: &str, shuffle: bool) -> (bool, bool) {
    let key = egui::Id::unique(("group", id));
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(key, true));
    let mut shuffled = false;
    ui.horizontal(|ui| {
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width() - if shuffle { 28.0 } else { 0.0 }, 26.0), Sense::click());
        if resp.clicked() {
            open = !open;
        }
        let chev = Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), vec2(12.0, 12.0));
        paint_icon(ui.painter(), chev, if open { Icon::ChevronDown } else { Icon::ChevronRight }, t.text_dim);
        ui.painter().text(
            pos2(rect.left() + 20.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            title,
            egui::FontId::new(13.0, if t.mono { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional }),
            if resp.hovered() { t.text } else { t.text_dim },
        );
        if shuffle && icon_button(ui, t, Icon::Shuffle, 24.0, false, "Randomize").clicked() {
            shuffled = true;
        }
    });
    ui.data_mut(|d| d.insert_persisted(key, open));
    (open, shuffled)
}

pub fn section_title(ui: &mut Ui, t: &Theme, title: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(title.to_uppercase()).size(11.0).color(t.text_faint).strong());
    ui.add_space(2.0);
}

fn fmt_num(v: f32, step: f32) -> String {
    if step < 1.0 {
        let decimals = if step >= 0.1 { 1 } else { 2 };
        format!("{v:.decimals$}")
    } else {
        format!("{}", v.round() as i64)
    }
}

pub struct SliderOut {
    pub changed: bool,
    pub released: bool,
}

/// Label + value on one row, slider underneath (as in the original's control rows).
#[allow(clippy::too_many_arguments)] // mirrors the original control's props one to one
pub fn slider_row(
    ui: &mut Ui,
    t: &Theme,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    tip: &str,
    scroll_adjust: bool,
    locked: Option<&mut bool>,
) -> SliderOut {
    let mut out = SliderOut { changed: false, released: false };
    ui.horizontal(|ui| {
        let resp = ui.label(egui::RichText::new(label).color(t.text_dim));
        if !tip.is_empty() {
            resp.on_hover_text(tip);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(lock) = locked {
                let r = icon_button(
                    ui,
                    t,
                    if *lock { Icon::Lock } else { Icon::Unlock },
                    18.0,
                    *lock,
                    if *lock { "Locked: randomize keeps this value" } else { "Lock this value when randomizing" },
                );
                if r.clicked() {
                    *lock = !*lock;
                }
            }
            let mut v = *value;
            let dv = ui.add(
                egui::DragValue::new(&mut v)
                    .range(min..=max)
                    .speed(((max - min) / 300.0).max(step * 0.2))
                    .custom_formatter(|n, _| fmt_num(n as f32, step)),
            );
            if dv.changed() {
                *value = v;
                out.changed = true;
            }
            if dv.drag_stopped() || dv.lost_focus() {
                out.released = true;
            }
        });
    });
    let w = ui.available_width();
    ui.spacing_mut().slider_width = w;
    let mut v = *value;
    let resp = ui.add(egui::Slider::new(&mut v, min..=max).step_by(step as f64).show_value(false));
    if resp.changed() {
        *value = v;
        out.changed = true;
    }
    if resp.drag_stopped() || (resp.clicked() && !resp.dragged()) {
        out.released = true;
    }
    if scroll_adjust && resp.hovered() {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.5 {
            let nv = (*value + step.max((max - min) / 100.0) * dy.signum()).clamp(min, max);
            if nv != *value {
                *value = (nv / step).round() * step;
                out.changed = true;
                out.released = true;
            }
        }
    }
    ui.add_space(2.0);
    out
}

/// Pill toggle switch with a label on the left.
pub fn toggle_row(ui: &mut Ui, t: &Theme, label: &str, value: &mut bool, tip: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let l = ui.label(egui::RichText::new(label).color(t.text_dim));
        if !tip.is_empty() {
            l.on_hover_text(tip);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if toggle_switch(ui, t, value).clicked() {
                changed = true;
            }
        });
    });
    changed
}

pub fn toggle_switch(ui: &mut Ui, t: &Theme, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let k = ui.ctx().animate_bool_responsive(resp.id, *on);
    let fill = if *on { t.accent.gamma_multiply(0.85) } else { t.surface_active };
    ui.painter().rect(rect, CornerRadius::same(10), fill, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, k);
    ui.painter().circle_filled(pos2(x, rect.center().y), 7.0, if *on { t.on_accent } else { t.text_dim });
    resp
}

/// Rotary dial (0-360) with drag-to-turn and a numeric field.
pub fn dial_row(ui: &mut Ui, t: &Theme, label: &str, value: &mut f32, min: f32, max: f32, tip: &str) -> SliderOut {
    let mut out = SliderOut { changed: false, released: false };
    ui.horizontal(|ui| {
        let size = 58.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
        let c = rect.center();
        let rad = size / 2.0 - 4.0;
        ui.painter().circle_stroke(c, rad, Stroke::new(2.0, t.border));
        for i in 0..12 {
            let a = i as f32 / 12.0 * PI * 2.0;
            let (s, co) = a.sin_cos();
            ui.painter().line_segment(
                [pos2(c.x + co * (rad - 4.0), c.y + s * (rad - 4.0)), pos2(c.x + co * rad, c.y + s * rad)],
                Stroke::new(1.0, t.text_faint),
            );
        }
        let frac = (*value - min) / (max - min).max(1e-6);
        let a = frac * PI * 2.0 - PI / 2.0;
        let tip_pos = pos2(c.x + a.cos() * (rad - 8.0), c.y + a.sin() * (rad - 8.0));
        ui.painter().line_segment([c, tip_pos], Stroke::new(2.0, t.accent));
        ui.painter().circle_filled(tip_pos, 4.0, t.accent);
        ui.painter().circle_filled(c, 3.0, t.text_dim);
        if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let v = p - c;
                let mut ang = v.y.atan2(v.x) + PI / 2.0;
                if ang < 0.0 {
                    ang += PI * 2.0;
                }
                *value = (min + ang / (PI * 2.0) * (max - min)).round().clamp(min, max);
                out.changed = true;
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            out.released = true;
        }
        ui.vertical(|ui| {
            let l = ui.label(egui::RichText::new(label).color(t.text_dim));
            if !tip.is_empty() {
                l.on_hover_text(tip);
            }
            let mut v = *value;
            let dv = ui.add(egui::DragValue::new(&mut v).range(min..=max).suffix("°"));
            if dv.changed() {
                *value = v;
                out.changed = true;
            }
            if dv.drag_stopped() || dv.lost_focus() {
                out.released = true;
            }
        });
    });
    out
}

/// Combo box over (value, label) pairs; "---" values become separators. Returns true when changed.
pub fn combo(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    options: &[(String, String)],
) -> bool {
    let mut changed = false;
    let current = options.iter().find(|(v, _)| v == value).map(|(_, l)| l.clone()).unwrap_or_else(|| value.clone());
    let width = ui.available_width();
    egui::ComboBox::from_id_salt(id).width(width).selected_text(current).height(360.0).show_ui(ui, |ui| {
        for (v, l) in options {
            if v.starts_with("---") {
                ui.separator();
                continue;
            }
            if ui.selectable_label(value == v, l).clicked() {
                *value = v.clone();
                changed = true;
            }
        }
    });
    changed
}

/// Thin keyboard-key badge like the "Ctrl" / "/" hints.
pub fn kbd(ui: &mut Ui, t: &Theme, text: &str) {
    let font = egui::FontId::monospace(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, t.text_dim);
    let size = galley.size() + vec2(10.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(4), t.surface, Stroke::new(1.0, t.border), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, t.text_dim);
}

/// Colour swatch button; returns the response.
pub fn swatch(ui: &mut Ui, t: &Theme, col: [u8; 3], size: egui::Vec2, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    ui.painter().rect(
        rect,
        CornerRadius::same(3),
        Color32::from_rgb(col[0], col[1], col[2]),
        Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { t.accent } else { t.border }),
        StrokeKind::Inside,
    );
    resp
}

/// Procedural brand mark: a dithered orb (Bayer pattern) that slowly breathes.
pub fn brand_mark(ui: &mut Ui, t: &Theme, size: egui::Vec2, time: f64) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(rect);
    let cell = 5.0;
    let cols = (rect.width() / cell) as i32;
    let rows = (rect.height() / cell) as i32;
    let bayer = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    let c = rect.center();
    let rmax = rect.height().min(rect.width()) * 0.46;
    let light = pos2(c.x - rmax * 0.35, c.y - rmax * 0.4 + (time as f32 * 0.8).sin() * rmax * 0.08);
    let ink = if t.dark { Color32::from_rgb(235, 238, 242) } else { t.text };
    for yy in 0..rows {
        for xx in 0..cols {
            let pos = pos2(rect.left() + xx as f32 * cell + cell / 2.0, rect.top() + yy as f32 * cell + cell / 2.0);
            let d = (pos - c).length();
            if d > rmax {
                continue;
            }
            let shade = 1.0 - ((pos - light).length() / (rmax * 1.6)).clamp(0.0, 1.0);
            let th = (bayer[((yy & 3) * 4 + (xx & 3)) as usize] + 0.5) / 16.0;
            if shade > th {
                p.rect_filled(Rect::from_center_size(pos, vec2(cell - 1.0, cell - 1.0)), 0.0, ink);
            }
        }
    }
    resp
}
