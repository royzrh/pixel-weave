# 像素重排 Pixel Weave

<img src="源码/assets/pixel-weave.png" alt="Pixel Weave" width="64">

基于 Rust 和 egui 的跨平台桌面图像重排与动画生成工具。支持 Windows 和 macOS，所有图像处理均在本地完成。

简体中文 | [English](README.en.md)

## 功能特性

| 模式 | 说明 |
| --- | --- |
| 双图转换 | 使用来源图的像素重建目标图案，目标图居中裁切以适配来源图的比例，支持交换两张图。 |
| 色板重排 | 将沿希尔伯特曲线排列的色块重排为目标图案。支持128、512、1024和4096像素的正方形画布；4096档包含全部16,777,216种24位RGB颜色，各出现一次。 |
| 打乱还原 | 将图像像素打乱后逐个还原，保持宽高比，长边最多4096像素。 |

- 实时动画预览、进度控制和目标图对照。
- 导出PNG静态图像与H.264 MP4动画。
- 中文和英文界面，在编译时选择语言。

## 安装与平台支持

| 平台 | 构建环境 | 视频编码 |
| --- | --- | --- |
| Windows | MSVC或MinGW-w64 | Media Foundation |
| macOS | Apple Silicon（已验证）；Intel（可从源码构建，尚未实机验证） | AVFoundation |

macOS 12及以上的Apple Silicon预编译版本可在[macOS Release](https://github.com/royzrh/pixel-weave/releases/tag/v1.0.1-macos)下载。解压ZIP后打开应用。应用采用临时签名，首次打开可能需要在系统设置的“隐私与安全性”中确认。

macOS发布包内嵌小米 MiSans Regular。从源码构建时优先使用系统已安装的 MiSans，也可以将环境变量 `PIXEL_WEAVE_MISANS_FONT` 指向原版 `MiSans-Regular.ttf` 以嵌入字体。[MiSans 官方下载](https://hyperos.mi.com/font/download)

## 快速开始

1. 选择「打乱还原」并拖入一张图片，或选择其他模式并导入相应图片。
2. 按空格键播放或暂停动画。
3. 拖动进度条查看中间帧，按住预览区可对照目标图。
4. 选择保存PNG或导出MP4。

| 快捷键 | Windows | macOS |
| --- | --- | --- |
| 打开目标图 | Ctrl+O | Cmd+O |
| 打开来源图 | Ctrl+Shift+O | Cmd+Shift+O |
| 播放/暂停 | Space | Space |

### 支持的输入与输出

| 项目 | 规格 |
| --- | --- |
| 输入格式 | PNG、JPG、JPEG、WebP、BMP、GIF |
| 单张图像限制 | 64 MiB、6400万像素、任意单边不超过32768像素 |
| 透明像素 | 与白色背景合成 |
| 静态图像 | PNG（最终结果、像素底图、初始希尔伯特色板或打乱图） |
| 动画 | H.264 MP4，60或120 fps |
| 变换时长 | 5、8、12、16秒，另有总计1秒的片头及片尾静帧 |

## 从源码构建

### 环境要求

- Rust 1.95或更新的稳定工具链，含Cargo。
- Windows MSVC环境需要Visual Studio C++生成工具与Windows SDK，确保开发者终端可运行 `cl.exe` 和 `rc.exe`。
- Windows GNU环境需要MinGW-w64，确保 `gcc` 和 `windres` 位于 `PATH`。
- macOS需要Xcode Command Line Tools，可运行 `xcode-select --install` 安装。

### Windows

在仓库根目录打开PowerShell：

```powershell
Set-Location .\源码
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP 'pixel-weave-target'
cargo build --release --locked
cargo run --release --locked
```

可执行文件位于 `$env:CARGO_TARGET_DIR\release\pixel-weave.exe`。将构建目录设为纯英文路径可避免部分MinGW工具的路径兼容问题。

### macOS

在仓库根目录执行：

```sh
cd 源码
cargo build --release --locked
cargo run --release --locked
```

可执行文件位于 `源码/target/release/pixel-weave`。如需分发，在仓库根目录执行：

```sh
./scripts/package-macos.sh zh
./scripts/package-macos.sh en
```

脚本默认构建本机架构，也接受第二个参数 `aarch64-apple-darwin` 或 `x86_64-apple-darwin`（需先通过Rustup安装对应target）。ZIP产物生成于 `dist/`。

### 语言与测试

在 `源码/` 目录运行：

```sh
cargo build --release --locked --features english
cargo test --release --locked
cargo test --release --locked --features english
```

默认编译中文版，启用 `english` feature后编译英文版。两版共用源码和可执行文件名。

## 导出与设置

默认保存位置适用于PNG及MP4，中英文版共享设置。可通过顶部设置或首次保存时选择文件夹，原有MP4保存目录会自动沿用。「另存为」可临时修改文件名或位置；若默认目录失效，下次保存会提示重新选择。导出完成后可通过「打开文件夹」定位文件。

程序优先使用平台原生编码器。若系统组件缺失或尺寸、帧率不受支持，则尝试使用带 `libx264` 的FFmpeg。

- Windows：将 `ffmpeg.exe` 所在目录加入 `PATH` 后重启应用。
- macOS：可通过 `brew install ffmpeg` 安装，应用会搜索常见的Homebrew路径及 `PATH`。

奇数宽高的视频会在右侧或底部填充一像素黑边。导出采用临时文件，编码成功后才替换同名视频，请预留磁盘空间。原生及备用编码器均不可用时，仍可预览和保存PNG。

## 项目结构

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
        ├── main.rs, ui.rs          # 应用状态与界面
        ├── engine.rs, inputs.rs    # 图像处理入口与输入校验
        ├── pixels.rs, scale.rs     # 像素置换与图像缩放
        ├── film.rs, motion.rs      # 像素匹配与动画轨迹
        ├── export.rs, media.rs     # 导出与编码器接口
        ├── media.c                # Windows Media Foundation
        ├── media_macos.m          # macOS AVFoundation
        └── settings.rs            # 保存位置设置
```

核心处理使用 `image` 和 `rayon`，界面使用 `eframe/egui`，文件对话框使用 `rfd`。预览与导出共用动画轨迹和时间坐标。

## 贡献

欢迎通过Issue反馈问题，或提交Pull Request。请附上操作系统、构建架构、复现步骤和必要的错误信息；修改代码后运行相关测试。
