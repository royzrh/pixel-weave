# 像素重排 · Pixel Weave

简体中文 · [English](README.en.md)

像素重排是一款用 Rust 和 egui 编写的 Windows 和 macOS 桌面工具。你可以用一张照片的颜色拼出另一张照片的轮廓，也可以看着打乱的像素逐个回到原位。图片在本机处理，结果可保存为 PNG，动画可导出为 MP4。

## 从源码运行

### Windows

仓库提供源码和图标资源。请安装 Rust 1.95 或更新的稳定工具链及 Cargo。构建时会用 Windows SDK 或 MinGW-w64 的头文件编译 `src/media.c`，用于调用系统视频编码器。

- **MSVC** 需要 Visual Studio C++ 生成工具和 Windows SDK。请在能运行 `cl.exe` 和 `rc.exe` 的开发者终端中构建。
- **GNU** 需要 MinGW-w64。请确保终端能找到 `gcc` 和 `windres`。

在仓库根目录打开 PowerShell，运行中文版。

```powershell
Set-Location .\源码
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'pixel-weave-target'
cargo run --release --locked
```

在同一目录运行 `cargo run --release --locked --features english` 即可启动英文版。语言在编译时选择。两版共用源码和输出文件名。

上面的命令将构建产物放在临时目录，避免部分 MinGW 工具无法处理中文路径。如果临时目录也含中文，请将 `CARGO_TARGET_DIR` 设为可写的纯英文路径。

只编译可运行 `cargo build --release --locked`，程序位于 `$env:CARGO_TARGET_DIR\release\pixel-weave.exe`。运行 `cargo test --release --locked` 可执行测试。这两条命令也可加上 `--features english`。

### macOS

安装 Command Line Tools（`xcode-select --install`）和 Rust 1.95 或更新版本。在仓库根目录运行：

```sh
cd 源码
cargo run --release --locked
```

加上 `--features english` 可运行英文版。回到仓库根目录执行 `scripts/package-macos.sh zh` 或 `scripts/package-macos.sh en`，即可在 `dist/` 中生成包含 `.app` 的 ZIP。脚本默认编译本机架构，也可指定 `aarch64-apple-darwin` 或 `x86_64-apple-darwin`（需安装对应 Rust target）。打包应用使用临时签名，首次从网络下载后可能需要在系统设置的“隐私与安全性”中允许打开。

## 试一试

选择「打乱还原」，拖入一张照片，按空格播放或暂停。拖动进度条查看中间帧，在预览区按住鼠标可对照目标图。

| 模式 | 操作与效果 |
| --- | --- |
| 双图转换 | 同时拖入两张图。第一张提供像素，第二张决定图案。目标图会居中裁切以适配来源图的比例。点击「对调」可以交换两张图。 |
| 彩色拼图 | 导入一张目标图，把沿希尔伯特曲线排列的色块拼成图案。正方形画布边长可选 128、512、1024 或 4096 像素。4096 档将全部 16,777,216 种 24 位 RGB 颜色各用一次。 |
| 打乱还原 | 打乱一张图片的像素，再按原位置还原。保留宽高比，长边最多 4096 像素。 |

按 `Ctrl+O`（macOS 为 `Cmd+O`）选择目标图。在双图转换模式下，按 `Ctrl+Shift+O`（macOS 为 `Cmd+Shift+O`）选择来源图。

支持 PNG、JPG、JPEG、WebP、BMP 和 GIF。每张图片最大 64 MiB，最多 6400 万像素，单边不超过 32768 像素。透明区域会与白色背景合成。

## 保存与导出

- **默认保存位置** 适用于所有 PNG 图片和 MP4 视频。首次使用时留空。点击顶部「设置」选择文件夹，也可以在第一次保存时按提示设置。之后点击「更改」即可修改。中英文版共用此设置，重启后仍然有效。之前设置过的 MP4 目录会自动沿用。
- 在「另存为」窗口可以修改文件名或临时换一个文件夹，默认位置保持不变。保存成功后点击「打开文件夹」即可查看文件。若默认文件夹已不可用，下次保存会提示重新选择。
- **保存 PNG** 保存最终结果。左侧面板还可保存当前模式的像素底图、希尔伯特起始图或打乱图。
- **导出 MP4** 在 Windows 上优先使用 Media Foundation 的 H.264 编码器，在 macOS 上优先使用 AVFoundation。系统支持所选尺寸和帧率时，无需安装 FFmpeg。
- 如果系统缺少媒体组件，或编码器不支持所选规格（例如极窄画面），程序会尝试使用带 `libx264` 的 FFmpeg，保留所选帧率。需要备用编码器时，将 `ffmpeg.exe` 所在目录加入 `PATH`，然后重启程序。macOS 可通过 `brew install ffmpeg` 安装备选编码器，应用会查找常见的 Homebrew 安装路径或 `PATH`。两种编码器都不可用时，仍可预览和保存 PNG。
- 视频的奇数宽高会向右或向下补一像素黑边。编码器不同，画质、文件大小和耗时会有差异。导出成功后才会替换同名视频，请在保存目录预留空间。
- 变换时长可选 5、8、12 或 16 秒，视频帧率可选 60 或 120 帧/秒。导出时片头和片尾共增加 1 秒静帧，因此 8 秒变换会生成 9 秒视频。
