#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Slob Boy — retro image and video dithering studio.

mod algorithms;
mod app;
mod dither;
mod effects;
mod glyphs;
mod jsnum;
mod mascot;
mod mascot_data;
mod media;
mod modals;
mod palette;
mod palettes_data;
mod pipeline;
mod raster;
mod settings;
mod theme;
mod timeline;
mod ui;
mod update;
mod util;
mod video;
mod widgets;
mod worker;

#[cfg(test)]
mod tests;

use eframe::egui;
use std::path::PathBuf;

fn app_icon() -> egui::IconData {
    // the system shrinks this for the title bar and the taskbar, where characters
    // would blur; only the macOS Dock shows it large
    #[cfg(target_os = "macos")]
    let bytes = include_bytes!("../assets/icon/icon.png");
    #[cfg(not(target_os = "macos"))]
    let bytes = include_bytes!("../assets/icon/64x64.png");
    match image::load_from_memory(bytes) {
        Ok(img) => {
            let img = img.to_rgba8();
            let (w, h) = img.dimensions();
            egui::IconData { rgba: img.into_raw(), width: w, height: h }
        }
        Err(_) => egui::IconData::default(),
    }
}

/// Centres the window between the screen edges and the taskbar, and shrinks it
/// when it is too big for that. `NativeOptions::centered` knows neither the
/// taskbar nor the title bar, so the bottom of the window could end up hidden.
#[cfg(windows)]
fn centre_window(cc: &eframe::CreationContext) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

    let mut area = RECT::default();
    // SAFETY: SPI_GETWORKAREA writes one RECT to the pointer it is given.
    let found = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) } != 0;
    let Some(window) = cc.winit_window().filter(|_| found) else { return };
    let Ok(mut at) = window.outer_position() else { return };
    let (outer, mut inner) = (window.outer_size(), window.inner_size());
    let (wide, high) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
    // a small gap shows that it is a window
    let over = (outer.width.saturating_sub(wide * 24 / 25), outer.height.saturating_sub(high * 24 / 25));
    if over != (0, 0) {
        inner.width = inner.width.saturating_sub(over.0);
        inner.height = inner.height.saturating_sub(over.1);
        let _ = window.request_inner_size(inner);
    }
    at.x = area.left + (wide - (outer.width - over.0)) as i32 / 2;
    at.y = area.top + (high - (outer.height - over.1)) as i32 / 2;
    window.set_outer_position(at);
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--update") {
        if let Err(e) = update::run_from_command_line() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let mut screenshot: Option<PathBuf> = None;
    let mut open: Option<PathBuf> = None;
    let mut style: Option<String> = None;
    let mut palette: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        }
        if args[i] == "--style" && i + 1 < args.len() {
            style = Some(args[i + 1].clone());
            i += 2;
            continue;
        }
        if args[i] == "--palette" && i + 1 < args.len() {
            palette = Some(args[i + 1].clone());
            i += 2;
            continue;
        }
        if !args[i].starts_with("--") {
            open = Some(PathBuf::from(&args[i]));
        }
        i += 1;
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(app::APP_NAME)
        .with_app_id("slob-boy")
        .with_inner_size([1400.0, 900.0])
        .with_min_inner_size([1000.0, 600.0])
        .with_drag_and_drop(true)
        .with_icon(app_icon());
    if screenshot.is_some() {
        // never steal focus from the person while a check runs
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, centered: true, dithering: false, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        app::APP_NAME,
        options,
        Box::new(move |cc| {
            #[cfg(windows)]
            if screenshot.is_none() {
                centre_window(cc);
            }
            let mut a = app::SlobApp::new(cc, screenshot);
            if let Some(p) = open {
                a.open_path(&cc.egui_ctx, &p);
            }
            if let Some(s) = style {
                a.apply_style_arg(&s);
            }
            if let Some(p) = palette {
                a.apply_palette_arg(&p);
            }
            Ok(Box::new(a))
        }),
    )
}
