# Pixel Weave

[简体中文](README.md) · English

Pixel Weave is a Windows and macOS desktop app built with Rust and egui. Use the colors of one photo to recreate the shapes in another, or watch scattered pixels find their way back into place. The app processes images locally and saves the result as a PNG or the animation as an MP4.

## Run from source

### Windows

The repository contains the source code and icons. Install stable Rust 1.95 or later and Cargo. The build uses Windows SDK or MinGW-w64 headers to compile `src/media.c`, which calls the Windows video encoder.

- **MSVC** requires Visual Studio C++ Build Tools and the Windows SDK. Build in a developer shell where both `cl.exe` and `rc.exe` are available.
- **GNU** requires MinGW-w64 with `gcc` and `windres` on your `PATH`.

Open PowerShell in the repository root and run the English version.

```powershell
Set-Location .\源码
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'pixel-weave-target'
cargo run --release --locked --features english
```

For the Chinese version, run `cargo run --release --locked` in the same directory. Cargo selects the language at build time. Both versions share the same source code and output filename.

The commands above put build files in the temporary directory because some MinGW tools have trouble with non-ASCII paths. If your temporary directory contains non-ASCII characters, set `CARGO_TARGET_DIR` to a writable ASCII-only path.

To build without launching the app, run `cargo build --release --locked --features english`. The executable is at `$env:CARGO_TARGET_DIR\release\pixel-weave.exe`. Run `cargo test --release --locked --features english` to test the English build. Omit `--features english` from either command for Chinese.

### macOS

Install the Command Line Tools (`xcode-select --install`) and Rust 1.95 or later. From the repository root, run:

```sh
cd 源码
cargo run --release --locked --features english
```

Omit `--features english` for Chinese. From the repository root, run `scripts/package-macos.sh en` or `scripts/package-macos.sh zh` to create a ZIP containing a `.app` in `dist/`. The script builds for the host architecture by default; it also accepts `aarch64-apple-darwin` or `x86_64-apple-darwin` if the corresponding Rust target is installed. The app is ad-hoc signed. After downloading it, macOS may require permission to open it in Privacy & Security settings.

## Try it

Select **Shuffle**, drop a photo into the window, and press Space to play or pause. Drag the timeline to inspect a frame. Press and hold the preview to compare it with the target.

| Mode | How it works |
| --- | --- |
| Pair | Drop two images together. The first supplies the pixels and the second sets the pattern. Pixel Weave center-crops the target to match the source aspect ratio. Click **Swap** to reverse their roles. |
| Palette | Choose a target image and rearrange a palette laid out along a Hilbert curve. Pick a square canvas of 128, 512, 1024, or 4096 pixels per side. At 4096, the result uses each of the 16,777,216 possible 24-bit RGB colors exactly once. |
| Shuffle | Scatter the pixels of one image and return them to their original positions. The image keeps its aspect ratio, with a maximum of 4096 pixels on the longer side. |

Press `Ctrl+O` (`Cmd+O` on macOS) to choose a target image. In Pair mode, press `Ctrl+Shift+O` (`Cmd+Shift+O` on macOS) to choose the source.

Pixel Weave accepts PNG, JPG, JPEG, WebP, BMP, and GIF files. Each image can be up to 64 MiB and 64 million pixels, with a maximum of 32,768 pixels on either side. Transparent areas are composited over white.

## Save and export

- **Default save folder** applies to all PNG images and MP4 videos. If you previously set an MP4 folder, the app keeps it. Otherwise, click **Set folder** at the top or choose a folder when prompted on your first save. Click **Change** to update it. Both language versions share this setting across restarts.
- In **Save As**, you can change the file name or choose a different folder for a single file. Click **Open folder** after saving to find the file. If the default folder is unavailable, the app prompts you to select another one.
- **Save PNG** saves the final result. The left panel also lets you save the pixel grid, the initial Hilbert palette, or the shuffled image, depending on the mode.
- **Export MP4** tries Media Foundation on Windows or AVFoundation on macOS for H.264 encoding. If the system supports your frame size and rate, you can export without installing FFmpeg.
- If media components are missing or the encoder rejects a setting, such as a very narrow frame, Pixel Weave tries FFmpeg with `libx264` at the selected frame rate. To enable this fallback, add the folder containing `ffmpeg.exe` to your `PATH` and restart the app. On macOS, install FFmpeg via `brew install ffmpeg`; the app searches common Homebrew paths and `PATH`. Preview and PNG export work even if neither encoder is available.
- Odd frame dimensions are padded with one black column on the right or one black row at the bottom. Quality, file size and encoding time can vary by encoder. Leave room for a temporary video in the destination folder. The app replaces an existing video only after export succeeds.
- Choose a transition of 5, 8, 12, or 16 seconds and an export rate of 60 or 120 fps. The video holds the opening and closing frames for one extra second in total, so an 8-second transition produces a 9-second video.
