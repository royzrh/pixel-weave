# Pixel Weave

<img src="源码/assets/pixel-weave.png" alt="Pixel Weave" width="64">

A cross-platform desktop tool for pixel rearrangement and animation, built with Rust and egui. It supports Windows and macOS and processes images locally.

[简体中文](README.md) | English

## Features

| Mode | Description |
| --- | --- |
| Pair | Rearrange the source image's pixels to recreate a target pattern. The target is center-cropped to the source aspect ratio; the images can be swapped. |
| Palette | Rearrange colors laid out along a Hilbert curve. Supports square canvases of 128, 512, 1024 and 4096 pixels per side. At 4096, each of the 16,777,216 possible 24-bit RGB colors appears exactly once. |
| Shuffle | Scatter and restore image pixels while preserving the aspect ratio, with a maximum long edge of 4096 pixels. |

- Animation preview, timeline control and target-image comparison.
- PNG still-image and H.264 MP4 animation export.
- Chinese and English interfaces selected at build time.

## Installation and platform support

| Platform | Build environment | Video encoder |
| --- | --- | --- |
| Windows | MSVC or MinGW-w64 | Media Foundation |
| macOS | Apple Silicon (verified); Intel (source build, pending runtime verification) | AVFoundation |

A prebuilt Apple Silicon version for macOS 12 or later is available from the [macOS release](https://github.com/royzrh/pixel-weave/releases/tag/v1.0.1-macos). Extract the ZIP and open the app. The app is ad-hoc signed; macOS may require first-launch approval in Privacy & Security settings.

The macOS release embeds MiSans Regular by Xiaomi. Source builds use installed MiSans when available. Set `PIXEL_WEAVE_MISANS_FONT` to the original `MiSans-Regular.ttf` file to embed it in a source build. [Official MiSans download](https://hyperos.mi.com/font/en/download/)

## Quick start

1. Select **Shuffle** and drop a photo into the window, or select another mode and import the required images.
2. Press Space to play or pause the animation.
3. Drag the timeline to inspect an intermediate frame. Hold the preview to compare it with the target.
4. Save a PNG or export the animation as an MP4.

| Action | Windows | macOS |
| --- | --- | --- |
| Open target image | Ctrl+O | Cmd+O |
| Open source image | Ctrl+Shift+O | Cmd+Shift+O |
| Play/pause | Space | Space |

### Input and output specifications

| Item | Specification |
| --- | --- |
| Input formats | PNG, JPG, JPEG, WebP, BMP, GIF |
| Input limits | 64 MiB, 64 million pixels, 32,768 pixels per side |
| Transparency | Composited over white |
| Still images | PNG (final result, pixel grid, initial Hilbert palette or shuffled image) |
| Animation | H.264 MP4, 60 or 120 fps |
| Transition duration | 5, 8, 12 or 16 seconds, plus one second of opening and closing still frames combined |

## Build from source

### Prerequisites

- Stable Rust 1.95 or later, including Cargo.
- Windows MSVC: Visual Studio C++ Build Tools and Windows SDK, with `cl.exe` and `rc.exe` available in a developer shell.
- Windows GNU: MinGW-w64, with `gcc` and `windres` on `PATH`.
- macOS: Xcode Command Line Tools (install with `xcode-select --install`).

### Windows

Open PowerShell in the repository root:

```powershell
Set-Location .\源码
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'pixel-weave-target'
cargo build --release --locked
cargo run --release --locked
```

The executable is at `$env:CARGO_TARGET_DIR\release\pixel-weave.exe`. An ASCII-only build directory avoids path compatibility problems with some MinGW tools.

### macOS

From the repository root:

```sh
cd 源码
cargo build --release --locked
cargo run --release --locked
```

The executable is at `源码/target/release/pixel-weave`. To create distributable app bundles, run the following from the repository root:

```sh
./scripts/package-macos.sh zh
./scripts/package-macos.sh en
```

The script defaults to the host architecture and accepts `aarch64-apple-darwin` or `x86_64-apple-darwin` as a second argument if the corresponding Rust target is installed. ZIP packages are generated in `dist/`.

### Language and tests

From the `源码/` directory:

```sh
cargo build --release --locked --features english
cargo test --release --locked
cargo test --release --locked --features english
```

Chinese is the default interface. Enable the `english` feature for English. Both versions share the same source code and executable name.

## Export and settings

The default save folder applies to PNG images and MP4 videos and is shared by both language versions. Set it from the top bar or when prompted on the first save; an existing MP4 folder preference is retained. Use **Save As** to override the filename or destination for a single export. If the default folder becomes unavailable, the app prompts for a new location. Click **Open folder** to locate a completed export.

The native platform encoder is used first. If system media components or the requested frame size or rate are unsupported, the app tries FFmpeg with `libx264`.

- Windows: add the folder containing `ffmpeg.exe` to `PATH` and restart the app.
- macOS: install FFmpeg with `brew install ffmpeg`; the app searches common Homebrew paths and `PATH`.

Odd video dimensions are padded by one black column on the right or one black row at the bottom. Exports use a temporary file and replace an existing video after successful encoding; leave free space in the destination. Preview and PNG export remain available if both video encoders are unavailable.

## Project structure

```text
.
├── README.md
├── README.en.md
├── scripts/
│   └── package-macos.sh
└── 源码/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── build.rs
    ├── assets/
    └── src/
        ├── main.rs, ui.rs          # Application state and UI
        ├── engine.rs, inputs.rs    # Image pipeline and input validation
        ├── pixels.rs, scale.rs     # Pixel permutation and resampling
        ├── film.rs, motion.rs      # Pixel matching and motion paths
        ├── export.rs, media.rs     # Export and encoder interface
        ├── media.c                # Windows Media Foundation
        ├── media_macos.m          # macOS AVFoundation
        └── settings.rs            # Save-folder preferences
```

Core image operations use `image` and `rayon`, the interface uses `eframe/egui`, and file dialogs use `rfd`. Preview and export share animation paths and timeline coordinates.

## Contributing

Issues and pull requests are welcome. Include your operating system, build architecture, steps to reproduce and relevant errors when reporting a problem. Run the relevant tests after making code changes.
