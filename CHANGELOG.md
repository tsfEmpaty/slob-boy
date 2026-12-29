# Changelog

All notable changes to Slob Boy are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [1.4.0] - 2026-12-29

### Added
- The app looks for a new version on GitHub once a day and offers to install it
  and restart. Settings → General → Look for updates turns this off, and
  Settings → About → Check for updates looks right away.

## [1.3.0] - 2026-12-29

### Added
- Settings → About has buttons for the source code on GitHub and for donations.
- After the third export the app asks once for a star on GitHub.

### Fixed
- The Settings window uses the height of the main window instead of staying small.

## [1.2.1] - 2026-12-29

### Changed
- Slobby is made of characters on the large app icons too; small sizes and the
  taskbar show a simple mark that stays sharp.

## [1.2.0] - 2026-12-28

### Added
- Slobby, the new mascot, lives in the controls panel instead of the dithered
  orb. He is made of ASCII characters that bend with his body, and moves at the
  refresh rate of the screen. He breathes, blinks, dances, watches the pointer,
  gets bored and falls asleep.
- He reacts to opened files, exports, errors and style changes, and to being
  poked, dragged or stroked. Better not poke him too often.
- Settings → General → Animate Slobby turns the motion off.

### Changed
- New app icon with Slobby, with separate drawings for small sizes.

### Fixed
- The window opens in the centre of the screen instead of a different place each
  time. On Windows it also stays clear of the taskbar.

## [1.1.0] - 2026-12-27

### Changed
- Rewritten dither engine: all processing styles were redone, with exact
  nearest-colour matching.
- Scale (DPI) now sets the size of a flat pixel block: 50 gives single pixels,
  lower values give larger blocks.
- Luminance Threshold no longer shifts brightness: most styles fill areas darker
  than it with the darkest palette colour, patterns use it as their weight.
- Projects and presets saved in 1.0.0 still open, but may look different
  because of the new engine.
- Previews at reduced quality scale the pattern to match the exported file.
- Randomize uses a sensible range for every slider.

### Fixed
- Typing a non-Latin letter in a colour field no longer closes the app.
- A render that finishes after the image was closed or replaced no longer
  brings the old picture back.
- Rotated images are fitted to the window again.
- Video playback ends and loops at the real end of the file.
- Very long, narrow images no longer freeze the Fractal style.
- A failed preset export shows an error, and an imported preset is selected.
- The WebP quality hint no longer claims that files are lossless.

### Removed
- The "Memory cache" setting, which had no effect, and the "Clear Cache"
  button. View → Refresh Viewport does the same.

## [1.0.0] - 2026-12-11

### Added
- First public release: 73 dither styles, grayscale and CMYK halftone,
  effects pipeline (adjustments, post processing, tint, glow, JPEG glitch,
  chromatic shift, temporal variation), library of 44 palettes, palette
  editor and import/export, presets, sessions, batch export, GIF and video
  support through FFmpeg, animation layers and five themes.
- Export to PNG, JPEG, WebP, SVG, CMYK screens, animated GIF and MP4.
- Installers for Windows, macOS and Linux.
- MIT License and third-party notices.
