# Slob Boy

Retro image and video dithering studio for Windows, macOS and Linux.

Turn photos, GIFs and videos into dithered pixel art with **73 dither styles**
(error diffusion, ordered, patterned, polygon, glitch and special effects),
grayscale and CMYK **halftone**, **44 palettes**, palettes generated from your
own image, and an effects pipeline (adjustments, post processing, tint,
glow, JPEG glitch, chromatic shift, temporal variation).

## Download

Go to **[Releases](../../releases/latest)** and pick the file for your computer:

| System | File |
|---|---|
| Windows 10/11 | `SlobBoy-…-Windows-Setup.exe` |
| macOS (M1/M2/M3/M4) | `SlobBoy-…-macOS-AppleSilicon.dmg` |
| macOS (Intel) | `SlobBoy-…-macOS-Intel.dmg` |
| Ubuntu / Debian | `SlobBoy-…-Linux-amd64.deb` |
| Any Linux | `SlobBoy-…-Linux-x86_64.AppImage` |

**First launch notes** (the app is not code-signed yet):

* **Windows:** if SmartScreen appears, click *More info → Run anyway*.
* **macOS:** open the `.dmg` and drag Slob Boy to *Applications*. The first
  time you open it, macOS says it cannot verify the app: go to
  *System Settings → Privacy & Security*, scroll down and click *Open Anyway*.
  If macOS says the app is damaged, run
  `xattr -cr "/Applications/Slob Boy.app"` in Terminal instead.
* **Linux AppImage:** make it executable (`chmod +x SlobBoy-*.AppImage`) and run it.

## Features

* Import JPG, PNG, WebP, BMP, TIFF, animated GIF and video (MP4, MOV, WebM, MKV);
  drag & drop or paste from the clipboard
* 73 dither styles with per-style controls, Scale (DPI) and luminance threshold
* Halftone in grayscale or CMYK with screen angles, dot gain and black mix
* Palette library, colour editor, colour depth, ordered cycling, palette import
  (JSON, folder, ZIP) and export, "Source" palettes extracted from the image
* Effects pipeline with reorder, duplicate, toggle and reset
* Undo / redo, rotate and flip, zoom and pan, preview quality, live or debounced sliders
* Export PNG, JPEG, WebP, SVG (two-colour), CMYK screens (SVG per ink),
  clipboard, animated GIF and MP4 (with the original audio)
* Batch export, presets, sessions, recent files, favourites and hidden styles
* Convert a still image into an animation and animate settings over time
* Five themes (Default, Aero, Hacker, Halloween, Chicago)

Video uses FFmpeg. The app finds an installed FFmpeg, or downloads it for you
the first time you open a video (Settings → General → Video Engine).

## Keyboard shortcuts

`Ctrl` is `⌘` on macOS.

| Keys | Action |
|---|---|
| Ctrl + / | Help |
| Ctrl + O / Ctrl + E | Import / Export |
| Ctrl + Z / Ctrl + Y | Undo / Redo |
| Ctrl + [ / Ctrl + ] | Rotate left / right |
| Ctrl + Shift + H / J | Flip horizontal / vertical |
| Ctrl + C / Ctrl + V | Copy result / paste image |
| Ctrl + T | Light / dark theme |
| + / - / 0 | Zoom in / out / 100 % |
| Space, ← → | Play, step frames |
| F11 | Fullscreen |

## Building from source

Requires Rust (stable).

```bash
cargo run --release
```

On Linux install the windowing libraries first:

```bash
sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libgtk-3-dev
```

Command-line options: `slob-boy [file] [--style <id>] [--palette <name>] [--screenshot <out.png>]`.

## Making a release

Push a version tag and GitHub Actions builds every installer and publishes
the release:

```bash
git tag v1.0.0
git push origin v1.0.0
```

## License

Slob Boy is free software released under the [MIT License](LICENSE): anyone
may use, copy, modify and redistribute it, including commercially. See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the libraries and assets
it builds on.
