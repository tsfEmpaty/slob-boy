//! Colour themes (Default dark, Aero light, Hacker, Halloween, Chicago).

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub tabbar: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub on_accent: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub danger: Color32,
    pub favorite: Color32,
    pub mono: bool,
    pub radius: u8,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const THEMES: &[Theme] = &[
    Theme {
        id: "dark",
        name: "Slob Boy Default",
        dark: true,
        bg: rgb(0x0A, 0x0A, 0x0B),
        panel: rgb(0x0C, 0x0C, 0x0E),
        tabbar: rgb(0x0A, 0x0A, 0x0C),
        surface: rgb(0x12, 0x13, 0x16),
        surface_hover: rgb(0x17, 0x19, 0x1D),
        surface_active: rgb(0x1D, 0x22, 0x29),
        border: rgb(0x1A, 0x1D, 0x22),
        accent: rgb(0x8A, 0xAB, 0xCC),
        accent_dim: rgb(0x6E, 0x8F, 0xAD),
        on_accent: rgb(0x0A, 0x0A, 0x0B),
        text: rgb(0xC9, 0xD1, 0xDA),
        text_dim: rgb(0x80, 0x87, 0x91),
        text_faint: rgb(0x4E, 0x53, 0x5B),
        danger: rgb(0xE0, 0x6C, 0x6C),
        favorite: rgb(0xC8, 0x95, 0x38),
        mono: false,
        radius: 6,
    },
    Theme {
        id: "light",
        name: "Slob Boy Aero",
        dark: false,
        bg: rgb(0xEC, 0xEF, 0xF3),
        panel: rgb(0xF6, 0xF8, 0xFA),
        tabbar: rgb(0xF0, 0xF3, 0xF6),
        surface: rgb(0xFF, 0xFF, 0xFF),
        surface_hover: rgb(0xEA, 0xF1, 0xF4),
        surface_active: rgb(0xD9, 0xE8, 0xEE),
        border: rgb(0xD4, 0xDA, 0xE2),
        accent: rgb(0x4F, 0x8C, 0xA3),
        accent_dim: rgb(0x7C, 0xAE, 0xBF),
        on_accent: rgb(0xFF, 0xFF, 0xFF),
        text: rgb(0x22, 0x27, 0x2E),
        text_dim: rgb(0x5E, 0x66, 0x72),
        text_faint: rgb(0x99, 0xA1, 0xAC),
        danger: rgb(0xC0, 0x3A, 0x3A),
        favorite: rgb(0xD0, 0x9A, 0x20),
        mono: false,
        radius: 10,
    },
    Theme {
        id: "hacker",
        name: "Slob Boy Hacker",
        dark: true,
        bg: rgb(0x00, 0x00, 0x00),
        panel: rgb(0x02, 0x06, 0x03),
        tabbar: rgb(0x01, 0x04, 0x02),
        surface: rgb(0x04, 0x10, 0x06),
        surface_hover: rgb(0x07, 0x1C, 0x0B),
        surface_active: rgb(0x0A, 0x2A, 0x10),
        border: rgb(0x0B, 0x33, 0x14),
        accent: rgb(0x00, 0xFF, 0x41),
        accent_dim: rgb(0x00, 0xB3, 0x2D),
        on_accent: rgb(0x00, 0x00, 0x00),
        text: rgb(0x00, 0xE6, 0x3A),
        text_dim: rgb(0x00, 0x99, 0x27),
        text_faint: rgb(0x00, 0x55, 0x16),
        danger: rgb(0xFF, 0x40, 0x40),
        favorite: rgb(0xFF, 0xFF, 0x00),
        mono: true,
        radius: 1,
    },
    Theme {
        id: "halloween",
        name: "Slob Boy Halloween",
        dark: true,
        bg: rgb(0x14, 0x08, 0x08),
        panel: rgb(0x18, 0x0B, 0x0B),
        tabbar: rgb(0x12, 0x07, 0x07),
        surface: rgb(0x26, 0x14, 0x14),
        surface_hover: rgb(0x33, 0x1A, 0x16),
        surface_active: rgb(0x45, 0x22, 0x16),
        border: rgb(0x3A, 0x1D, 0x18),
        accent: rgb(0xFF, 0x70, 0x30),
        accent_dim: rgb(0xE0, 0x50, 0x20),
        on_accent: rgb(0x14, 0x08, 0x08),
        text: rgb(0xF2, 0xDC, 0xCC),
        text_dim: rgb(0xB0, 0x90, 0x80),
        text_faint: rgb(0x70, 0x55, 0x4A),
        danger: rgb(0xFF, 0x50, 0x50),
        favorite: rgb(0xFF, 0xB0, 0x30),
        mono: false,
        radius: 8,
    },
    Theme {
        id: "chicago",
        name: "Chicago",
        dark: false,
        bg: rgb(0x80, 0x80, 0x80),
        panel: rgb(0xC0, 0xC0, 0xC0),
        tabbar: rgb(0xC0, 0xC0, 0xC0),
        surface: rgb(0xDF, 0xDF, 0xDF),
        surface_hover: rgb(0xE8, 0xE8, 0xE8),
        surface_active: rgb(0xA8, 0xA8, 0xA8),
        border: rgb(0x40, 0x40, 0x40),
        accent: rgb(0x00, 0x00, 0x80),
        accent_dim: rgb(0x0A, 0x24, 0x6A),
        on_accent: rgb(0xFF, 0xFF, 0xFF),
        text: rgb(0x00, 0x00, 0x00),
        text_dim: rgb(0x30, 0x30, 0x30),
        text_faint: rgb(0x70, 0x70, 0x70),
        danger: rgb(0xAA, 0x00, 0x00),
        favorite: rgb(0xFF, 0xFF, 0x00),
        mono: false,
        radius: 0,
    },
];

pub fn get(id: &str) -> Theme {
    *THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

pub fn apply(ctx: &egui::Context, t: &Theme) {
    let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r = CornerRadius::same(t.radius);
    v.panel_fill = t.panel;
    v.window_fill = t.surface;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.window_corner_radius = CornerRadius::same(t.radius.saturating_add(4));
    v.extreme_bg_color = t.bg;
    v.faint_bg_color = t.surface;
    v.hyperlink_color = t.accent;
    v.selection.bg_fill = t.accent.gamma_multiply(if t.dark { 0.35 } else { 0.25 });
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.override_text_color = Some(t.text);
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(if t.dark { 110 } else { 30 }),
    };
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 12],
        blur: 36,
        spread: 0,
        color: Color32::from_black_alpha(if t.dark { 140 } else { 40 }),
    };
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = t.surface;
    w.noninteractive.weak_bg_fill = t.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, t.text_dim);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = t.surface;
    w.inactive.weak_bg_fill = t.surface;
    w.inactive.bg_stroke = Stroke::new(1.0, t.border);
    w.inactive.fg_stroke = Stroke::new(1.0, t.text);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = t.surface_hover;
    w.hovered.weak_bg_fill = t.surface_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, t.accent_dim);
    w.hovered.fg_stroke = Stroke::new(1.0, t.text);
    w.hovered.corner_radius = r;
    w.active.bg_fill = t.surface_active;
    w.active.weak_bg_fill = t.surface_active;
    w.active.bg_stroke = Stroke::new(1.0, t.accent);
    w.active.fg_stroke = Stroke::new(1.0, t.text);
    w.active.corner_radius = r;
    w.open.bg_fill = t.surface_active;
    w.open.weak_bg_fill = t.surface_active;
    w.open.bg_stroke = Stroke::new(1.0, t.accent_dim);
    w.open.fg_stroke = Stroke::new(1.0, t.text);
    w.open.corner_radius = r;
    v.slider_trailing_fill = true;

    let mut style = egui::Style { visuals: v, ..Default::default() };
    let fam = if t.mono { FontFamily::Monospace } else { FontFamily::Proportional };
    style.text_styles = [
        (TextStyle::Heading, FontId::new(17.0, fam.clone())),
        (TextStyle::Body, FontId::new(13.5, fam.clone())),
        (TextStyle::Button, FontId::new(13.5, fam.clone())),
        (TextStyle::Small, FontId::new(11.0, fam.clone())),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.slider_width = 200.0;
    style.spacing.interact_size.y = 24.0;
    style.spacing.scroll = egui::style::ScrollStyle::thin();
    // Same style whatever the OS prefers: the theme decides.
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}
