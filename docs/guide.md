# Slob Boy guide

[Back to Slob Boy](../README.md) · [Visual walkthrough](../demo/README.md) · [Latest release](https://github.com/tsfEmpaty/slob-boy/releases/latest)

## Download

Open **[Releases](https://github.com/tsfEmpaty/slob-boy/releases/latest)** and pick the file for your computer.

| System | File |
|---|---|
| Windows 10/11 (x64) | `SlobBoy-…-Windows-Setup.exe` |
| macOS (Apple silicon) | `SlobBoy-…-macOS-AppleSilicon.dmg` |
| macOS (Intel) | `SlobBoy-…-macOS-Intel.dmg` |
| Ubuntu / Debian (amd64) | `SlobBoy-…-Linux-amd64.deb` |
| Linux (x86-64) | `SlobBoy-…-Linux-x86_64.AppImage` |

### First launch

The Windows installer has no publisher signature. The macOS app has
an ad hoc signature, without an Apple Developer ID. Your operating system
may warn you when you open these files. If you cannot verify a download,
stop and use the [source build](#building-from-source) instead.

Check the SHA-256 digest against the value for the same file on the
[release page](https://github.com/tsfEmpaty/slob-boy/releases/latest).
A match confirms that the bytes match the download listed there. It
does not verify the publisher's identity. See [release checks](releases.md)
for details on signing and testing packages.

- **Windows** — Open the setup file and choose an installation folder.
- **macOS** — Open the disk image and drag Slob Boy into Applications.
- **Debian or Ubuntu** — Install the `.deb` with the system package manager.
- **AppImage** — Make the file executable in its properties before opening it.

### Updates

Once a day, when it starts, the app asks GitHub if there is a new version. If there
is one, choose **Update and restart**. The app downloads the file for your system,
compares its SHA-256 digest with the one on GitHub and replaces itself. The `.deb`
package asks for your password. You can also postpone the update or skip a version.

To check right away, open **Settings → About → Check for updates**. To turn the daily
check off, use **Settings → General → Look for updates**.

Version 1.3.0 and older cannot update themselves, so install the next version by hand.

## Features

* Import JPG, PNG, WebP, BMP, TIFF, animated GIF and video (MP4, MOV, WebM, MKV);
  drag & drop or paste from the clipboard
* 73 dither styles with per-style controls, Scale (DPI) and luminance threshold
* Halftone in grayscale or CMYK with screen angles, dot gain and black mix
* Palette library, color editor, color depth, ordered cycling, palette import
  (JSON, folder, ZIP) and export, "Source" palettes extracted from the image
* Effects pipeline with reorder, duplicate, toggle and reset
* Undo / redo, rotate and flip, zoom and pan, preview quality, live or debounced sliders
* Export PNG, JPEG, WebP, SVG (two-color), CMYK screens (SVG per ink),
  clipboard, animated GIF and MP4 (with the original audio)
* Batch export, presets, sessions, recent files, favorites and hidden styles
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

Install stable Rust and run the following command in the repository.

```bash
cargo run --release
```

On Linux install the windowing libraries first.

```bash
sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libgtk-3-dev
```

The command-line syntax is `slob-boy [file] [--style <id>] [--palette <name>] [--screenshot <out.png>]`.

To change the code, see [Contributing](../CONTRIBUTING.md).

## License

Slob Boy is free software released under the [MIT License](../LICENSE). Anyone
may use, copy, modify and redistribute it, including commercially. See
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) for the libraries and assets
it builds on.
