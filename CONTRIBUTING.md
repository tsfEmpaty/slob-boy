# Contributing to Slob Boy

Thanks for helping out. Bug reports, palettes, dither styles, fixes and better
docs are all welcome, and you don't need to know the whole codebase to start.

## Pick something to work on

- Issues labeled [good first issue](https://github.com/tsfEmpaty/slob-boy/labels/good%20first%20issue)
  are small and self-contained. [help wanted](https://github.com/tsfEmpaty/slob-boy/labels/help%20wanted)
  marks larger ones.
- Leave a comment on the issue so that two people don't do the same work.
- For a small fix, a typo or a new palette, open a pull request right away.
- For a new feature or a change to how something looks or behaves,
  [open an issue](https://github.com/tsfEmpaty/slob-boy/issues/new/choose) first, so we
  can agree on it before you spend time on the code.

## Set up

You need [stable Rust](https://rustup.rs) and a C compiler: the Visual Studio
Build Tools on Windows, `xcode-select --install` on macOS. On Debian or Ubuntu,
install these packages:

```bash
sudo apt-get install build-essential cmake libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libgtk-3-dev
```

Fork the repository, clone your fork and start the app:

```bash
cargo run -- demo/orbit.png
```

## Find your way around

| File | What it does |
| --- | --- |
| `src/app.rs` | State of the app and everything it can do, without drawing |
| `src/ui.rs`, `src/modals.rs`, `src/widgets.rs` | Main window, dialogs and custom controls |
| `src/pipeline.rs` | The project: the ordered list of effects and how it is rendered |
| `src/worker.rs` | Rendering in the background |
| `src/algorithms.rs` | List of dither styles with their names and controls |
| `src/dither.rs`, `src/dither_styles.rs` | Dither engine and the code of each style |
| `src/effects.rs` | Other effects and halftone |
| `src/palettes_data.rs`, `src/palette.rs` | Built-in palettes, import and sampling from an image |
| `src/media.rs`, `src/video.rs` | Opening and saving images, GIFs and videos |
| `src/timeline.rs` | Animation layers |
| `src/settings.rs`, `src/theme.rs` | Saved settings, presets and color themes |
| `src/mascot.rs`, `src/mascot_data.rs` | Slobby |

### Add a palette

Add a line with a category, a name and the colors to
[`src/palettes_data.rs`](src/palettes_data.rs). List the colors from dark to light.

### Add a dither style

1. Describe it in `ALGOS` in [`src/algorithms.rs`](src/algorithms.rs): id, name, category and controls.
2. Add the same id to `run` in [`src/dither_styles.rs`](src/dither_styles.rs).
   Read `dither.rs` first: it already handles blocks, palettes and the dark mask.
3. Draw every style into `shots/styles.png` and look at yours:

```bash
cargo test contact_sheet -- --ignored
```

The tests run every style in the list, so a new one is covered automatically.

### Keep saved files working

Presets and sessions store style ids, palette ids and setting names. A palette
id is made from its category and name. Don't rename existing ones, and give new
settings a default value so that older files still open.

## Before you open a pull request

Run the same checks as CI:

```bash
cargo fmt --all --check
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
cargo test
```

Then:

- Keep one topic per pull request.
- Add a test when you fix a bug or change how something is calculated.
- Add a line under `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md) if users
  will notice the change. Create that section at the top if it's missing.
- Attach a screenshot or a GIF if the change is visible.
- Write `Closes #12` in the description, with your issue number. GitHub closes
  the issue when the pull request is merged.

CI builds and tests every pull request on Windows, macOS and Linux. On your first
one, a maintainer has to approve the run, so it may not start right away.
macOS machines are sometimes scarce; those jobs restart on their own.

Leave the version number, tags and releases to the maintainer.

## Commit messages

Use `<emoji> <type>: <text>`, in English, starting with a lowercase letter:

| Prefix | Use it for |
| --- | --- |
| `✨ feat:` | a new feature, style or palette |
| `🐛 fix:` | a bug fix |
| `📝 docs:` | documentation |
| `♻️ refactor:` | code changes without a change in behavior |
| `✅ test:` | tests |
| `👷 ci:` | GitHub Actions |

For example, `🐛 fix: keep transparency when exporting webp`.

## Be kind

Assume good intentions, criticize the code and not the person, and help
newcomers. Harassment and insults get removed.

## License

By contributing, you agree that your work is released under the
[MIT License](LICENSE). Only add code, images and color sets that you made or
that allow this, and list third-party work in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
