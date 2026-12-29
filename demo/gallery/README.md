# Style and palette gallery

[Back to the Orbit demo](../README.md) · [Palettes](#palettes) · [Render settings](#render-settings)

Every tile uses the same [Orbit artwork](../orbit.png). Open a sheet at its
original size to inspect the individual pixels. The first 73 entries follow
the app’s style list, including **Original** at 02. Entries 74 and 75 show
the separate grayscale and CMYK halftone modes.

## Styles

### 01–15 · Basic and error diffusion

Compare the dark side of the planet in Atkinson, Floyd-Steinberg and Stucki.
The two ink colors stay fixed while the distribution of dots changes.

![Color Separation and Original followed by thirteen error diffusion styles](styles-1.webp)

### 16–30 · Diffusion and glitch

Look at the horizon in Modulated Diffuse X and Y. Switching axes changes
the direction of the streaks.

![Two-Row Sierra through Uniform Modulation Y](styles-2.webp)

### 31–45 · Waveforms, ordered dithering and patterns

Compare Bayer Matrix and Random Ordered in the sky between the moon and the rings.

![Wave Modulation X through Diamond Grid, including all five ordered styles](styles-3.webp)

### 46–60 · Patterns, polygons and special effects

The four polygon styles share the Synth Dusk palette. Look at the edges of
the rings to spot the different cell shapes.

![Diamond through Dotted Lines, including the four polygon styles](styles-4.webp)

### 61–75 · Special effects and halftone

Compare the last two tiles with the [print exports](../README.md#export-for-print-and-web).

![Noise through Wave, followed by grayscale and CMYK halftone](styles-5.webp)

## Palettes

All 44 built-in palettes use **Floyd-Steinberg**, Scale **50**, Luminance
Threshold **5** and the full palette depth. The strip under each render
shows the available colors in library order.

### 01–24 · Monochrome, Retro Hardware and Neon

![Grayscale through Aurora, including Game Handheld, CGA and Neon Arcade](palettes-1.webp)

### 25–44 · Arcade Night, Nature, Soft and Duotone

![Arcade Night through Bubblegum Ink, including the Nature, Soft and Duotone sets](palettes-2.webp)

### Source · Colors sampled from Orbit

![Original, Essence, Core, Balanced, Detailed and Complete](source.webp)

These five palettes come from the full-size artwork. [Import the seven-color sample](../README.md#sample-a-palette)
or open another image to generate a new set.

## Render settings

The comparison tiles use a 324 × 216 copy of Orbit, with the default controls
for each style. The table lists the shared settings where the style supports
them. Full-size results have more room for fine patterns.

| Entries | Palette | Scale (DPI) | Luminance Threshold |
| --- | --- | ---: | ---: |
| 01 | Synth Dusk | — | — |
| 02 | Original image | — | — |
| 03–17 | Ink and Paper | 50 | 8 |
| 18–34 | Gray 4 | 50 | 28 |
| 35–52 except 43, 45 and 48 | Gray 4 | 50 | 80 |
| 43, 45 and 48 | Gray 4 | 44 | — |
| 53–56 | Synth Dusk | 48 | — |
| 57–73 | Gray 4 | 50 | 65 |

The two halftones were rendered at 1080 × 720 with **Cell Size 9** and
**Dot Gain 0.05**, then scaled to fit the sheet. Use [Newsprint](../presets/mono.json)
or [Four Plates](../presets/press.json) to inspect the dots at actual size.
