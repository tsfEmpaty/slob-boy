//! Application settings, presets, recent files and favourites, stored as JSON
//! in the user's configuration folder.

use crate::pipeline::Project;
use crate::util::{config_dir, now_unix};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Exports a person makes before the app asks for a star, so they know if they like it.
const EXPORTS_BEFORE_STAR: u32 = 3;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String,
    pub color_profile: String,
    pub preview_quality: String,
    pub debounced_sliders: bool,
    pub scroll_wheel_sliders: bool,
    pub scroll_zoom_enabled: bool,
    pub zoom_increment: u32,
    pub min_zoom: u32,
    pub max_zoom: u32,
    pub history_limit: usize,
    pub confirm_on_close: bool,
    pub default_format: String,
    pub jpeg_quality: u8,
    pub webp_quality: u8,
    pub auto_add_suffix: bool,
    pub filename_suffix: String,
    pub filename_template: String,
    pub default_open_path: String,
    pub default_save_path: String,
    pub max_recent_items: usize,
    pub recent: Vec<RecentFile>,
    pub favorite_styles: Vec<String>,
    pub hidden_styles: Vec<String>,
    pub favorite_palettes: Vec<String>,
    pub hidden_palettes: Vec<String>,
    pub sidebar_collapsed: bool,
    pub animate_mascot: bool,
    /// Finished exports, counted until the app has asked for a star.
    pub exports: u32,
    /// The app asks for a star on GitHub once, or never if its page was opened before.
    pub star_asked: bool,
    /// Look for a new version when the app starts, at most once a day.
    pub check_updates: bool,
    /// When GitHub last answered, in Unix seconds.
    pub updates_checked: u64,
    /// A version the person does not want to hear about again.
    pub skipped_version: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            theme: "dark".into(),
            color_profile: "sRGB".into(),
            preview_quality: "original".into(),
            debounced_sliders: false,
            scroll_wheel_sliders: false,
            scroll_zoom_enabled: true,
            zoom_increment: 10,
            min_zoom: 10,
            max_zoom: 3200,
            history_limit: 50,
            confirm_on_close: false,
            default_format: "png".into(),
            jpeg_quality: 92,
            webp_quality: 95,
            auto_add_suffix: true,
            filename_suffix: "-Slob_Boy".into(),
            filename_template: "{name}{suffix}.{ext}".into(),
            default_open_path: String::new(),
            default_save_path: String::new(),
            max_recent_items: 10,
            recent: Vec::new(),
            favorite_styles: Vec::new(),
            hidden_styles: Vec::new(),
            favorite_palettes: Vec::new(),
            hidden_palettes: Vec::new(),
            sidebar_collapsed: false,
            animate_mascot: true,
            exports: 0,
            star_asked: false,
            check_updates: true,
            updates_checked: 0,
            skipped_version: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RecentFile {
    pub path: String,
    pub opened: u64,
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

impl AppSettings {
    pub fn load() -> Self {
        std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(settings_path(), t);
        }
    }
    /// Counts a finished export; true when it is time to ask for a star.
    pub fn count_export(&mut self) -> bool {
        if self.star_asked {
            return false;
        }
        self.exports = self.exports.saturating_add(1);
        self.exports >= EXPORTS_BEFORE_STAR
    }
    pub fn update_check_due(&self, now: u64) -> bool {
        // a clock that was set back must not stop the checks
        self.check_updates && now.abs_diff(self.updates_checked) >= crate::update::CHECK_EVERY
    }
    pub fn preview_factor(&self) -> f32 {
        match self.preview_quality.as_str() {
            "low" => 0.5,
            "medium" => 0.75,
            _ => 1.0,
        }
    }
    pub fn add_recent(&mut self, path: &std::path::Path) {
        let p = path.display().to_string();
        self.recent.retain(|r| r.path != p);
        self.recent.insert(0, RecentFile { path: p, opened: now_unix() });
        self.recent.truncate(self.max_recent_items);
    }
    /// Build an export file name from the template.
    pub fn file_name(&self, stem: &str, ext: &str) -> String {
        let suffix = if self.auto_add_suffix { self.filename_suffix.as_str() } else { "" };
        let now = chrono_like_now();
        let name = self
            .filename_template
            .replace("{name}", stem)
            .replace("{suffix}", suffix)
            .replace("{ext}", ext)
            .replace("{date}", &now.0)
            .replace("{time}", &now.1);
        if name.trim().is_empty() || name.contains('{') {
            format!("{stem}{suffix}.{ext}")
        } else {
            name
        }
    }
}

/// (YYYY-MM-DD, HH-MM-SS) in UTC without extra dependencies.
fn chrono_like_now() -> (String, String) {
    let secs = now_unix() as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (format!("{y:04}-{m:02}-{d:02}"), format!("{:02}-{:02}-{:02}", rem / 3600, (rem / 60) % 60, rem % 60))
}

// ------------------------------------------------------------------ presets

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created: u64,
    pub project: Project,
}

fn presets_path() -> PathBuf {
    config_dir().join("presets.json")
}

pub fn load_presets() -> Vec<Preset> {
    std::fs::read_to_string(presets_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_presets(p: &[Preset]) {
    if let Ok(t) = serde_json::to_string_pretty(p) {
        let _ = std::fs::write(presets_path(), t);
    }
}

/// A saved session: the project plus the media it was made for.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub app: String,
    pub version: String,
    pub media_path: Option<String>,
    pub project: Project,
    #[serde(default)]
    pub animation: crate::timeline::Timeline,
}
