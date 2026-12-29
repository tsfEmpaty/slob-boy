# Orbit · Slob Boy demo

[Slob Boy](../README.md) · [Watch the film with sound (YouTube, 4K60, 42 seconds)](https://youtu.be/Jko3VKla9Tg) · [Download the kit (ZIP, 2 MB)](orbit-kit.zip?raw=true) · [Style and palette gallery](gallery/README.md)

![One ringed planet rendered with eleven Slob Boy presets alongside the original](gallery/presets.webp)

## Try a preset

Unzip the [Orbit kit](orbit-kit.zip?raw=true) and open `index.html` to compare
the full-size renders offline. Pick a look and drag across the image. With
the divider focused, use the arrow keys for fine adjustments or Home and End
to see either image in full.

You can apply the same presets to your own images in **Slob Boy**.

1. Drop [orbit.png](orbit.png) or your own image into Slob Boy.
2. Open **View → Settings → Library → Import Preset**. Choose one JSON file
   from the kit’s `presets` folder. Importing a matching name replaces the saved preset.
3. Click **Load** beside the imported preset. Close Settings to edit the result.
4. Try **Scale (DPI)** at 50 for single pixels, then at 48 for three-pixel
   blocks. Press **0** to inspect the pattern at actual size.

![Floyd-Steinberg with Synth Dusk at Scale 48 and Luminance Threshold 5](ui/studio.webp)

<details>
<summary>Preset library and individual JSON files</summary>

![Settings showing the Import Preset button and Load controls](ui/library.webp)

| Preset | What to look for |
| --- | --- |
| [Orbital Dusk](presets/dusk.json) | Floyd-Steinberg spreads six sunset colors across the sky. |
| [Pocket Planet](presets/handheld.json) | A 4×4 Bayer matrix breaks the gradients into a green grid. |
| [Ink Study](presets/ink.json) | Atkinson draws the rings in two colors, ready for SVG. |
| [Neon Transit](presets/neon.json) | Floyd-Steinberg with Neon Arcade, before extra effects. |
| [Lost Signal](presets/signal.json) | The same palette with adjustments and six more effects. |
| [Newsprint](presets/mono.json) | Grayscale dots on a 45° screen. |
| [Four Plates](presets/press.json) | CMYK dots with a separate screen angle for each ink. |
| [Local Color](presets/source.json) | Stucki with seven colors extracted from Orbit. |
| [Violet Hours](presets/violet.json) | A Bayer matrix in Lavender Fog. |
| [Facets](presets/facets.json) | Tri-Poly with the Twilight Lake palette. |
| [Echo](presets/echo.json) | Atkinson-VHS scanlines in Riso Blue. |

</details>

## Meet Slobby

![Slobby rearranges his ASCII characters when the style changes](slobby.gif)

Watch the top of the controls panel when you open a file, switch styles or
finish an export. Click Slobby to get a reaction. Drag him to stretch him,
then let go and watch him spring back.

![A cursor clicks Slobby, stretches him, pokes him until he flattens, then pets him](slobby-play.gif)

Poke him repeatedly and he’ll get angry, shake and splat. Move the pointer
back and forth over him to make up. For a still mascot, turn off
**Animate Slobby** under **View → Settings → General**.

## Sample a palette

Open **Color Palette → Category → Source**. Compare **Essence** and
**Complete** around the edge of the planet. The extra colors preserve more
of the glow. [See all 44 built-in palettes](gallery/README.md#palettes).

![Orbit alongside five palettes of 3, 4, 7, 13 and 15 colors sampled from the image](gallery/source.webp)

To reuse the seven-color sample on other images, choose **Import Palette →
Individual Palette** and select [lakeside.json](lakeside.json). It appears
under **Orbit → Lakeside**. Edit the hex values, reorder colors, adjust
**Color Depth** or use **Export Palette** to save a variation.

## Stack effects

Load **Neon Transit**, then **Lost Signal**. The second preset adds contrast,
Temporal Variation, Post Processing, Tint, Chromatic, JPEG Glitch and Epsilon
Glow. Open **Active Effects** and switch off Chromatic to see the color
channels line up again. Try moving the glow above the glitch. Temporal
Variation always runs first and moves during playback.

![Active Effects with the eight stages of Lost Signal in processing order](ui/pipeline.webp)

| Add an effect with **+** | Tune the channel offsets |
| --- | --- |
| [![Add Effect picker](ui/effects.webp)](ui/effects.webp) | [![Chromatic controls](ui/chromatic.webp)](ui/chromatic.webp) |

## Animate a still

1. Open [orbit.png](orbit.png). Choose **File → Convert to Animation**
   and set **3 seconds** at **24 FPS**.
2. Choose **File → Import session** and open [orbit-session.json](orbit-session.json).
   The session keeps the current image and supplies two animation layers.
3. Press **Space** to play, or **←** and **→** to step through the 72 frames.
   Scale goes from **34 to 49** and Hue from **160 to 0** with **Ease Out**.
4. Select **MP4** or **GIF** beside **Export Video**. For another pass,
   open the [MP4 sample](exports/orbit.mp4?raw=true) and load **Pocket Planet**.

![Timeline showing a Scale layer and a Hue layer on frame 47 of 72](ui/timeline.webp)

| Edit a layer | Apply a second style to video |
| --- | --- |
| [![Start and end values and easing](ui/layer.webp)](ui/layer.webp) | [![Orbit MP4 open with Bayer Matrix](ui/video.webp)](ui/video.webp) |

| From the still · Orbital Dusk | From the MP4 · Pocket Planet |
| --- | --- |
| ![The pixel blocks shrink as the hue changes](exports/orbit.gif) | ![A second pass through Bayer Matrix using the Game Handheld palette](exports/handheld.gif) |

Both GIF previews use every third frame at half resolution. The
[MP4](exports/orbit.mp4?raw=true) keeps all 72 frames at 1080 × 720.
Video uses FFmpeg. Check **Settings → General → Video Engine** if prompted.

## Export for print and web

| Output | How to make it |
| --- | --- |
| [Two-color SVG](exports/ink.svg) | Load **Ink Study** and select **SVG**. Keep only Adjustments and Dither enabled. |
| Four SVG screens | Load **Four Plates** and select **Screens**. The kit’s `screens` folder contains the four black masks. Each filename identifies its ink. |
| PNG, JPEG or WebP | Pick a format beside **Export Image**. Set JPEG and WebP quality under **Settings → Export**. |
| Clipboard | Use **Ctrl+C** to copy the result and **Ctrl+V** to paste an image. On macOS use **⌘**. |
| Multiple images | Choose **File → Batch Export**, select images, an output folder and a format. Slob Boy applies the current pipeline to every image. |

![CMYK halftone controls and composite in the Aero theme](ui/aero.webp)

| Batch export | Quality and filename settings |
| --- | --- |
| [![Batch Export with two images selected](ui/batch.webp)](ui/batch.webp) | [![Default export quality, suffix and filename template](ui/export.webp)](ui/export.webp) |

## Themes

Choose a theme in **View → Settings → General**. **Ctrl+T** switches
between dark and light. Open a screenshot for a closer look.

| Default | Aero |
| --- | --- |
| [![Default with Orbital Dusk](ui/studio.webp)](ui/studio.webp) | [![Aero with Four Plates](ui/aero.webp)](ui/aero.webp) |
| **Hacker** | **Halloween** |
| [![Hacker with Pocket Planet](ui/hacker.webp)](ui/hacker.webp) | [![Halloween with Orbital Dusk](ui/halloween.webp)](ui/halloween.webp) |
| **Chicago** | **Keyboard shortcuts** |
| [![Chicago with Echo](ui/chicago.webp)](ui/chicago.webp) | [![Help window opened with Ctrl and slash](ui/help.webp)](ui/help.webp) |

The original Orbit artwork and presets are covered by the
[project license](../LICENSE). The film combines Slob Boy screenshots,
animated interface details and Orbit renders. Slobby’s reactions come
from the app’s own animation code.

Music by Musinova, *Riding the Night* (edited for length). The music is
excluded from the project license.
