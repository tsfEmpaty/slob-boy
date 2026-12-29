# Third-party notices

Slob Boy itself is released under the [MIT License](LICENSE). It builds on
these projects and assets:

## Rust crates

All dependencies are listed in `Cargo.toml` / `Cargo.lock`. The main ones:

| Crate | Licence |
|---|---|
| eframe / egui | MIT OR Apache-2.0 |
| image (png, jpeg, webp, gif, bmp, tiff codecs) | MIT OR Apache-2.0 |
| webp / libwebp-sys (bundles Google's libwebp) | MIT OR Apache-2.0 / BSD-3-Clause (libwebp) |
| rfd | MIT |
| arboard | MIT OR Apache-2.0 |
| serde, serde_json | MIT OR Apache-2.0 |
| ureq | MIT OR Apache-2.0 |
| sha2 | MIT OR Apache-2.0 |
| zip | MIT |
| tar | MIT OR Apache-2.0 |
| lzma-rs | MIT |
| dirs | MIT OR Apache-2.0 |
| winit | Apache-2.0 |

To print the full list with licences: `cargo install cargo-about && cargo about generate`.

## Colour profiles

`assets/icc/AdobeCompat-v4.icc` and `assets/icc/ProPhoto-v4.icc` are the
compact ICC profiles from Clinton Ingram's *Compact-ICC-Profiles* project,
released under CC0 1.0 (public domain dedication).

## FFmpeg

FFmpeg is **not** bundled. When the user chooses to install it, Slob Boy
downloads an official static build (BtbN builds on Windows and Linux,
evermeet.cx on macOS) into the user's data folder. Those builds are licensed
under the GNU GPL; see <https://ffmpeg.org/legal.html>.

## Palettes

The "Retro Hardware" palettes list the documented colour sets of historic
computers and consoles. All other palettes were created for Slob Boy and are
covered by the MIT License.
