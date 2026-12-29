//! Updates from the GitHub releases: finding a newer version, downloading the
//! file for this system, checking it and putting it in place of this copy.

use crate::app::{REPO_URL, VERSION};
use crate::util::{data_dir, fetch};
use eframe::egui;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/tsfEmpaty/slob-boy/releases/latest";
/// The app looks for updates by itself this often, in seconds.
pub const CHECK_EVERY: u64 = 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    /// The file for this system; without it the person updates by hand.
    file: Option<File>,
}

#[derive(Clone, Debug, PartialEq)]
struct File {
    url: String,
    sha256: String,
}

impl Release {
    pub fn installs_itself(&self) -> bool {
        self.file.is_some()
    }
    pub fn page(&self) -> String {
        format!("{REPO_URL}/releases/tag/v{}", self.version)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    /// This is the newest version.
    Current,
    CheckFailed(String),
    Available(Release),
    Downloading {
        received: u64,
        total: u64,
    },
    InstallFailed(Release, String),
    /// The new version starts as soon as this one closes.
    Restart,
}

pub type Shared = Arc<Mutex<State>>;

// ------------------------------------------------------------------ finding

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// `1.2.3` as numbers; anything else is not a release of this app.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// Reads the answer of GitHub; `None` when `current` is not older.
pub fn newer(json: &str, current: &str, file: Option<&str>) -> Result<Option<Release>, String> {
    let api: ApiRelease = serde_json::from_str(json).map_err(|e| format!("Unexpected answer from GitHub: {e}"))?;
    let version = api.tag_name.strip_prefix('v').unwrap_or(&api.tag_name).to_string();
    let found = numbers(&version).ok_or("Unexpected version on GitHub")?;
    if Some(found) <= numbers(current) {
        return Ok(None);
    }
    let from = format!("{REPO_URL}/releases/download/{}/", api.tag_name);
    let file = file.and_then(|suffix| {
        let name = format!("SlobBoy-{}-{suffix}", api.tag_name);
        let asset = api.assets.iter().find(|a| a.name == name && a.browser_download_url.starts_with(&from))?;
        let sha256 = asset.digest.as_ref()?.strip_prefix("sha256:")?.to_lowercase();
        Some(File { url: asset.browser_download_url.clone(), sha256 })
    });
    Ok(Some(Release { version, notes: plain(&api.body.unwrap_or_default()), file }))
}

/// Release notes without the Markdown and HTML that a label cannot show.
fn plain(notes: &str) -> String {
    let lines: Vec<String> = notes
        .lines()
        .filter(|l| !l.trim_start().starts_with('<'))
        .map(|l| l.trim_start_matches('#').trim().replace("**", "").replace('`', ""))
        .collect();
    lines.join("\n").trim().to_string()
}

fn find() -> Result<Option<Release>, String> {
    let json = ureq::get(LATEST)
        .header("User-Agent", "slob-boy")
        .config()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .call()
        .and_then(|r| r.into_body().read_to_string())
        .map_err(|e| format!("Could not reach GitHub: {e}"))?;
    newer(&json, VERSION, Copy::this().map(|c| c.file()))
}

/// Looks for a newer version in the background.
pub fn check(state: &Shared, ctx: &egui::Context) {
    *state.lock().unwrap() = State::Checking;
    let (state, ctx) = (state.clone(), ctx.clone());
    std::thread::spawn(move || {
        let next = match find() {
            Ok(Some(release)) => State::Available(release),
            Ok(None) => State::Current,
            Err(e) => State::CheckFailed(e),
        };
        *state.lock().unwrap() = next;
        ctx.request_repaint();
    });
}

// ------------------------------------------------------------------ installing

/// How this copy of the app was installed, which decides how to replace it.
#[derive(Debug)]
#[allow(dead_code)] // every system uses its own
enum Copy {
    /// The folder with the program and its uninstaller.
    Windows(PathBuf),
    /// The `.app` folder.
    Mac(PathBuf),
    AppImage(PathBuf),
    Deb,
}

impl Copy {
    /// `None` for builds from source and systems without an installer.
    fn this() -> Option<Copy> {
        let exe = std::env::current_exe().ok()?;
        #[cfg(all(windows, target_arch = "x86_64"))]
        {
            let dir = exe.parent()?;
            dir.join("uninstall.exe").exists().then(|| Copy::Windows(dir.to_path_buf()))
        }
        #[cfg(target_os = "macos")]
        {
            let app = exe.ancestors().nth(3)?;
            (app.extension()? == "app").then(|| Copy::Mac(app.to_path_buf()))
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            if let Some(image) = std::env::var_os("APPIMAGE") {
                return Some(Copy::AppImage(image.into()));
            }
            (exe == Path::new(DEB_EXE) && Path::new("/usr/bin/apt-get").exists()).then_some(Copy::Deb)
        }
        #[cfg(not(any(
            all(windows, target_arch = "x86_64"),
            target_os = "macos",
            all(target_os = "linux", target_arch = "x86_64")
        )))]
        {
            let _ = exe;
            None
        }
    }

    /// The end of the name of its file in a release.
    fn file(&self) -> &'static str {
        match self {
            Copy::Windows(_) => "Windows-Setup.exe",
            Copy::Mac(_) if cfg!(target_arch = "aarch64") => "macOS-AppleSilicon.dmg",
            Copy::Mac(_) => "macOS-Intel.dmg",
            Copy::AppImage(_) => "Linux-x86_64.AppImage",
            Copy::Deb => "Linux-amd64.deb",
        }
    }

    /// Puts the downloaded file in place of this copy and starts it.
    fn replace(&self, file: &Path) -> Result<(), String> {
        match self {
            Copy::Windows(dir) => run_setup(file, dir),
            Copy::Mac(app) => {
                replace_app(file, app)?;
                start(Command::new("open").arg("-n").arg(app))
            }
            Copy::AppImage(image) => {
                replace_file(file, image)?;
                start(Command::new(image).current_dir(image.parent().unwrap_or(Path::new("/"))))
            }
            Copy::Deb => {
                // asks for the password in a system window
                run(Command::new("pkexec").args(["/usr/bin/apt-get", "install", "-y"]).arg(file))?;
                start(&mut Command::new(DEB_EXE))
            }
        }
    }
}

const DEB_EXE: &str = "/usr/bin/slob-boy";

fn start(cmd: &mut Command) -> Result<(), String> {
    cmd.spawn().map(|_| ()).map_err(|e| format!("Could not start the new version: {e}"))
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let name = cmd.get_program().to_string_lossy().to_string();
    let out = cmd.output().map_err(|e| format!("{name}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&out.stderr);
    Err(format!("{name}: {}", text.lines().last().unwrap_or("did not finish")))
}

/// The installer shows only its progress, then opens the app again.
#[cfg(windows)]
fn run_setup(file: &Path, dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // NSIS wants /D last and without quotes, even when the path has spaces
    start(Command::new(file).raw_arg(format!("/P /R /D={}", dir.display())))
}
#[cfg(not(windows))]
fn run_setup(_: &Path, _: &Path) -> Result<(), String> {
    Err("Only for Windows".into())
}

/// Copies the app out of a disk image. The old one leaves only when the new one is ready.
fn replace_app(dmg: &Path, app: &Path) -> Result<(), String> {
    let mount = dmg.with_extension("mount");
    let fresh = app.with_extension("new");
    let old = app.with_extension("old");
    std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&fresh);
    let _ = std::fs::remove_dir_all(&old);
    run(Command::new("hdiutil").args(["attach", "-readonly", "-nobrowse", "-mountpoint"]).arg(&mount).arg(dmg))?;
    let copied = run(Command::new("ditto").arg(mount.join("Slob Boy.app")).arg(&fresh));
    let _ = run(Command::new("hdiutil").args(["detach", "-force"]).arg(&mount));
    let ready = copied
        .and_then(|()| run(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&fresh)))
        .and_then(|()| swap(&fresh, app, &old));
    if ready.is_err() {
        let _ = std::fs::remove_dir_all(&fresh);
    }
    let _ = std::fs::remove_dir_all(&old);
    ready
}

/// Moves `fresh` to `place`, and what was there to `old`; undone if it fails.
fn swap(fresh: &Path, place: &Path, old: &Path) -> Result<(), String> {
    std::fs::rename(place, old).map_err(|e| format!("Could not replace {}: {e}", place.display()))?;
    std::fs::rename(fresh, place).map_err(|e| {
        let _ = std::fs::rename(old, place);
        format!("Could not replace {}: {e}", place.display())
    })
}

/// Replaces a program file in one step, keeping its permissions.
fn replace_file(file: &Path, place: &Path) -> Result<(), String> {
    let fresh = place.with_extension("new");
    let res = std::fs::metadata(place)
        .and_then(|m| {
            std::fs::copy(file, &fresh)?;
            std::fs::set_permissions(&fresh, m.permissions())
        })
        .and_then(|()| std::fs::rename(&fresh, place));
    if res.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    res.map_err(|e| format!("Could not replace {}: {e}", place.display()))
}

fn downloads() -> PathBuf {
    data_dir().join("update")
}

/// Removes the file of a finished update.
pub fn clean() {
    let _ = std::fs::remove_dir_all(downloads());
}

fn download(file: &File, progress: impl FnMut(u64, u64)) -> Result<Vec<u8>, String> {
    let data = fetch(&file.url, progress)?;
    let got: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if got != file.sha256 {
        return Err("The downloaded file is damaged. Please try again.".into());
    }
    Ok(data)
}

fn install_now(release: &Release, progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let copy = Copy::this().ok_or("This copy cannot update itself")?;
    let data = download(release.file.as_ref().ok_or("There is no file for this system")?, progress)?;
    let path = downloads().join(copy.file());
    std::fs::create_dir_all(downloads()).and_then(|()| std::fs::write(&path, data)).map_err(|e| e.to_string())?;
    copy.replace(&path)
}

/// Downloads and installs a release in the background.
pub fn install(state: &Shared, ctx: &egui::Context, release: Release) {
    *state.lock().unwrap() = State::Downloading { received: 0, total: 0 };
    let (state, ctx) = (state.clone(), ctx.clone());
    std::thread::spawn(move || {
        let done = install_now(&release, |received, total| {
            *state.lock().unwrap() = State::Downloading { received, total };
            ctx.request_repaint();
        });
        *state.lock().unwrap() = match done {
            Ok(()) => State::Restart,
            Err(e) => State::InstallFailed(release, e),
        };
        ctx.request_repaint();
    });
}

/// `--update` on the command line: updates without opening the window.
pub fn run_from_command_line() -> Result<(), String> {
    match find()? {
        Some(release) => install_now(&release, |_, _| {}),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str, digest: &str) -> String {
        format!(
            r####"{{"tag_name":"{tag}","body":"<p>x</p>\n### Added\n- **New** `thing`","assets":[
            {{"name":"SlobBoy-{tag}-Windows-Setup.exe","browser_download_url":"{url}","digest":{digest}}}]}}"####
        )
    }

    #[test]
    fn only_newer_releases_are_offered() {
        let url = format!("{REPO_URL}/releases/download/v1.10.0/SlobBoy-v1.10.0-Windows-Setup.exe");
        let json = answer("v1.10.0", &url, r#""sha256:AB""#);
        let setup = Some("Windows-Setup.exe");
        let found = newer(&json, "1.9.9", setup).unwrap().unwrap();
        assert_eq!((found.version.as_str(), found.notes.as_str()), ("1.10.0", "Added\n- New thing"));
        assert_eq!(found.file, Some(File { url: url.clone(), sha256: "ab".into() }));
        for current in ["1.10.0", "1.10.1", "2.0.0"] {
            assert_eq!(newer(&json, current, setup), Ok(None));
        }
        // no file for this system, no checksum, or a file from another place
        assert!(!newer(&json, "1.0.0", Some("macOS-Intel.dmg")).unwrap().unwrap().installs_itself());
        assert!(!newer(&json, "1.0.0", None).unwrap().unwrap().installs_itself());
        for (url, digest) in [(url.as_str(), "null"), ("https://example.com/a.exe", r#""sha256:AB""#)] {
            let release = newer(&answer("v1.10.0", url, digest), "1.0.0", setup).unwrap().unwrap();
            assert!(!release.installs_itself());
        }
        for bad in ["", "{}", &answer("nightly", &url, "null")] {
            assert!(newer(bad, "1.0.0", setup).is_err());
        }
    }

    #[test]
    fn files_are_replaced_or_left_alone() {
        let dir = std::env::temp_dir().join(format!("slob-boy-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (new, place) = (dir.join("download"), dir.join("app.AppImage"));
        std::fs::write(&place, "old").unwrap();
        assert!(replace_file(&new, &place).is_err());
        assert_eq!(std::fs::read_to_string(&place).unwrap(), "old");
        std::fs::write(&new, "new").unwrap();
        replace_file(&new, &place).unwrap();
        assert_eq!(std::fs::read_to_string(&place).unwrap(), "new");
        // a swap that fails halfway puts the old one back
        assert!(swap(&dir.join("missing"), &place, &dir.join("aside")).is_err());
        assert_eq!(std::fs::read_to_string(&place).unwrap(), "new");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Downloads the real installer of the latest release: `cargo test latest_release -- --ignored`.
    #[test]
    #[ignore]
    fn latest_release_downloads() {
        let json = ureq::get(LATEST).header("User-Agent", "slob-boy").call().unwrap();
        let json = json.into_body().read_to_string().unwrap();
        for file in [
            "Windows-Setup.exe",
            "macOS-AppleSilicon.dmg",
            "macOS-Intel.dmg",
            "Linux-x86_64.AppImage",
            "Linux-amd64.deb",
        ] {
            assert!(newer(&json, "0.0.1", Some(file)).unwrap().unwrap().installs_itself(), "{file}");
        }
        let mut file = newer(&json, "0.0.1", Some("Windows-Setup.exe")).unwrap().unwrap().file.unwrap();
        assert!(download(&file, |_, _| {}).unwrap().starts_with(b"MZ"));
        file.sha256 = "0".repeat(64);
        assert!(download(&file, |_, _| {}).is_err());
    }
}
