#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod engine;
mod export;
mod film;
mod inputs;
mod media;
mod motion;
mod pixels;
use engine::Mode;
mod scale;
mod settings;
mod ui;

use eframe::egui::{self, *};
use image::RgbImage;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    time::Instant,
};

/// Select the UI language at compile time, including text used by worker threads.
const fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if cfg!(feature = "english") { en } else { zh }
}

fn main() -> eframe::Result<()> {
    let size = NativeOptionsBuilder::options();
    eframe::run_native(
        tr("像素重排", "Pixel Weave"),
        size,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
fn app_icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/pixel-weave.png"))
        .expect("invalid embedded application icon")
}

struct NativeOptionsBuilder;
impl NativeOptionsBuilder {
    fn options() -> eframe::NativeOptions {
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([1040., 724.])
                .with_min_inner_size([860., 654.])
                .with_icon(app_icon()),
            ..Default::default()
        }
    }
}

fn texture(ctx: &Context, img: &RgbImage, limit: u32) -> TextureHandle {
    let (w, h) = img.dimensions();
    let small;
    let image = if w.max(h) > limit {
        let d = w.max(h) as u64;
        small = scale::resize(
            img,
            ((w as u64 * limit as u64 / d) as u32).max(1),
            ((h as u64 * limit as u64 / d) as u32).max(1),
        );
        &small
    } else {
        img
    };
    ctx.load_texture(
        "photo",
        ColorImage::from_rgb(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}

#[derive(Clone)]
struct Photo {
    pixels: Arc<RgbImage>,
    name: String,
    file: Option<PathBuf>,
}
impl Photo {
    fn new(img: RgbImage, name: &str) -> Self {
        Self {
            pixels: Arc::new(img),
            name: name.to_owned(),
            file: None,
        }
    }
    fn read(path: &std::path::Path, slot: &str) -> Result<Self, String> {
        let img = inputs::load(path).map_err(|e| format!("{slot}: {e}"))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Ok(Self {
            file: Some(path.to_path_buf()),
            ..Self::new(img, &name)
        })
    }
}
#[derive(Clone)]
struct Setup {
    source: Option<Photo>,
    goals: [Option<Photo>; 3],
    mode: Mode,
    side: u32,
}
impl Setup {
    fn goal(&self) -> Option<&Photo> {
        self.goals[self.mode as usize].as_ref()
    }
    fn swap_pair(&mut self) {
        std::mem::swap(&mut self.source, &mut self.goals[Mode::Pair as usize]);
    }
    fn calculate(&self, seed: u32) -> Option<engine::Work> {
        let goal = self.goal()?;
        let source = if self.mode == Mode::Pair {
            Some(self.source.as_ref()?.pixels.as_ref())
        } else {
            None
        };
        Some(engine::process(
            source,
            &goal.pixels,
            self.mode,
            self.side,
            seed,
        ))
    }
}
enum Done {
    Ready(Setup, Option<engine::Work>),
    Saved(PathBuf),
}
type Job = Receiver<Result<Done, String>>;
struct App {
    logo: TextureHandle,
    cfg: Setup,
    work: Option<Arc<engine::Work>>,
    source_tex: Option<TextureHandle>,
    goal_tex: Option<TextureHandle>,
    display: Option<TextureHandle>,
    job: Option<Job>,
    note: String,
    t: f32,
    last_t: f32,
    playing: bool,
    tick: Instant,
    seed: u32,
    seconds: u32,
    export_fps: u32,
    save_folder: Option<PathBuf>,
    saved_file: Option<PathBuf>,
    drop_source: Option<bool>,
}
impl App {
    fn new(ctx: &Context) -> Self {
        let mut fonts = FontDefinitions::default();
        #[cfg(target_os = "windows")]
        let root =
            PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
                .join("Fonts");
        #[cfg(target_os = "windows")]
        let files = ["msyh.ttc", "simhei.ttf", "simsun.ttc"];
        #[cfg(target_os = "macos")]
        let root = PathBuf::from("/System/Library/Fonts");
        #[cfg(target_os = "macos")]
        let files = [
            "Hiragino Sans GB.ttc",
            "STHeiti Light.ttc",
            "STHeiti Medium.ttc",
        ];
        for file in files {
            if let Ok(bytes) = std::fs::read(root.join(file)) {
                fonts
                    .font_data
                    .insert("zh".into(), Arc::new(FontData::from_owned(bytes)));
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .push("zh".into());
                break;
            }
        }
        #[cfg(target_os = "macos")]
        let font_dirs = [
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Fonts")),
            Some(PathBuf::from("/Library/Fonts")),
        ];
        #[cfg(target_os = "windows")]
        let font_dirs = [
            std::env::var_os("LOCALAPPDATA")
                .map(|base| PathBuf::from(base).join("Microsoft/Windows/Fonts")),
            Some(root),
        ];
        let embedded = include_bytes!(concat!(env!("OUT_DIR"), "/misans.ttf"));
        let misans = if embedded.is_empty() {
            font_dirs.into_iter().flatten().find_map(|dir| {
                std::fs::read(dir.join("MiSans-Regular.ttf"))
                    .ok()
                    .map(FontData::from_owned)
            })
        } else {
            Some(FontData::from_static(embedded))
        };
        if let Some(font) = misans {
            fonts.font_data.insert("MiSans".into(), Arc::new(font));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "MiSans".into());
        }
        ctx.set_fonts(fonts);
        let mut visuals = Visuals::light();
        visuals.selection.bg_fill = Color32::from_gray(224);
        visuals.selection.stroke.color = Color32::from_gray(35);
        ctx.set_visuals(visuals);

        let cfg = Setup {
            source: None,
            goals: [None, None, None],
            mode: Mode::Pair,
            side: 4096,
        };
        let icon = app_icon();
        let logo = ctx.load_texture(
            "pixel-weave",
            ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            TextureOptions::LINEAR,
        );
        let mut app = Self {
            logo,
            source_tex: None,
            goal_tex: None,
            work: None,
            cfg,
            display: None,
            job: None,
            note: String::new(),
            t: 0.,
            last_t: -1.,
            playing: false,
            tick: Instant::now(),
            seed: 783,
            seconds: 8,
            export_fps: 120,
            save_folder: settings::save_folder_file()
                .as_deref()
                .and_then(settings::load_folder),
            saved_file: None,
            drop_source: None,
        };
        #[cfg(test)]
        let paths: Vec<PathBuf> = vec![];
        #[cfg(not(test))]
        let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
        if !paths.is_empty() {
            app.files(ctx, paths, false)
        }
        app
    }

    fn remove_photo(&mut self, source: bool) {
        if self.job.is_some() {
            return;
        }
        if source {
            self.cfg.source = None;
            self.source_tex = None;
        } else {
            self.cfg.goals[self.cfg.mode as usize] = None;
            self.goal_tex = None;
        }
        self.work = None;
        self.display = None;
        self.last_t = -1.;
        self.t = 0.;
        self.playing = false;
        self.note.clear();
    }

    // 选图按钮明确指定一栏。拖到画布时只补一个空位，重复的文件事件不能填到另一栏。
    fn dropped(&mut self, ctx: &Context, mut paths: Vec<PathBuf>, slot: Option<bool>) {
        paths.dedup();
        let pair = self.cfg.mode == Mode::Pair;
        if let [path] = paths.as_slice() {
            if pair
                && [self.cfg.source.as_ref(), self.cfg.goal()]
                    .iter()
                    .any(|p| p.and_then(|img| img.file.as_ref()) == Some(path))
            {
                self.note = tr(
                    "这张图片已选中，可用「对调」移动到另一栏",
                    "Image already selected. Click Swap to move it to the other slot.",
                )
                .into();
                return;
            }
        }
        let source = pair && slot.unwrap_or(self.cfg.source.is_none());
        self.files(ctx, paths, source);
    }
    fn files(&mut self, ctx: &Context, mut paths: Vec<PathBuf>, source: bool) {
        paths.dedup();
        let cfg = self.cfg.clone();
        match paths.as_slice() {
            [path] if source => self.run(ctx, cfg, Some(path.clone()), None),
            [path] => self.run(ctx, cfg, None, Some(path.clone())),
            [a, b] => self.run(
                ctx,
                Setup {
                    mode: Mode::Pair,
                    ..cfg
                },
                Some(a.clone()),
                Some(b.clone()),
            ),
            _ => self.note = tr("请选择一张或两张图片", "Choose one or two images.").into(),
        }
    }
    fn run(&mut self, ctx: &Context, cfg: Setup, a: Option<PathBuf>, b: Option<PathBuf>) {
        if self.job.is_some() {
            return;
        }
        self.playing = false;
        self.note = tr("正在重排像素…", "Rearranging pixels…").into();
        let (tx, rx) = channel();
        self.job = Some(rx);
        let ctx = ctx.clone();
        let seed = pixels::random(&mut self.seed);
        std::thread::spawn(move || {
            let run = move || {
                // 两个文件都通过校验后才提交结果，失败时保持原来的两张图。
                let mut next = cfg;
                if let Some(path) = a {
                    next.source = Some(Photo::read(&path, tr("来源", "Source"))?);
                }
                if let Some(path) = b {
                    next.goals[next.mode as usize] =
                        Some(Photo::read(&path, tr("目标", "Target"))?);
                }
                let work = next.calculate(seed);
                Ok(Done::Ready(next, work))
            };
            let _ = tx.send(run());
            ctx.request_repaint();
        });
    }
    fn open(&mut self, ctx: &Context, source: bool) {
        self.playing = false;
        if let Some(p) = rfd::FileDialog::new()
            .set_title(if source {
                tr("选择像素来源图", "Choose Source")
            } else {
                tr("选择目标图", "Choose Target")
            })
            .add_filter(tr("允许的图片", "Supported images"), inputs::EXTENSIONS)
            .pick_file()
        {
            self.files(ctx, vec![p], source)
        }
    }
    fn choose_save_folder(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new().set_title(tr(
            "请设置 PNG 和 MP4 的默认保存位置",
            "Set the default folder for PNG and MP4",
        ));
        if let Some(folder) = &self.save_folder {
            if folder.is_dir() {
                dialog = dialog.set_directory(folder);
            } else {
                self.save_folder = None;
            }
        }
        let Some(folder) = dialog.pick_folder() else {
            return false;
        };
        let saved = settings::save_folder_file()
            .is_some_and(|file| settings::save_folder(&file, &folder).is_ok());
        if !saved {
            self.note = tr(
                "无法保存默认地址，请检查目录和写入权限",
                "Cannot save the default folder. Check the path and permissions.",
            )
            .into();
            return false;
        }
        self.save_folder = Some(folder);
        self.note.clear();
        true
    }
    fn save_dialog(&mut self) -> Option<rfd::FileDialog> {
        if !self.save_folder.as_ref().is_some_and(|p| p.is_dir()) && !self.choose_save_folder() {
            return None;
        }
        Some(rfd::FileDialog::new().set_directory(self.save_folder.as_ref()?))
    }
    fn save(&mut self, ctx: &Context, kind: u8) {
        if self.job.is_some() {
            return;
        }
        let Some(work) = self.work.clone() else {
            return;
        };
        let Some(dialog) = self.save_dialog() else {
            return;
        };
        let (ext, title) = if kind == 2 {
            ("mp4", tr("导出 MP4", "Export MP4"))
        } else {
            ("png", tr("保存 PNG", "Save PNG"))
        };
        let base = match kind {
            1 if self.cfg.mode == Mode::Pair => tr("像素底图", "pixel-grid"),
            1 if self.cfg.mode == Mode::Palette => tr("希尔伯特起始图", "hilbert-palette"),
            1 => tr("打乱起点", "shuffled"),
            2 => tr("重排动画", "pixel-weave"),
            _ if self.cfg.mode == Mode::Shuffle => tr("还原结果", "restored"),
            _ if self.cfg.mode == Mode::Pair => tr("双图重排", "two-images"),
            _ => tr("色板重排", "Palette"),
        };
        let Some(path) = dialog
            .set_title(title)
            .set_file_name(format!("{base}.{ext}"))
            .add_filter(ext, &[ext])
            .save_file()
        else {
            return;
        };
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(ext))
        {
            self.note = format!(
                "{} .{ext} {}",
                tr("请使用", "Use the"),
                tr("后缀", "extension.")
            );
            return;
        }
        self.playing = false;
        self.note = if kind == 2 {
            tr("正在编码动画…", "Encoding video…")
        } else {
            tr("正在保存图片…", "Saving image…")
        }
        .into();
        let (tx, rx) = channel();
        self.job = Some(rx);
        let ctx = ctx.clone();

        let seconds = self.seconds;
        let fps = self.export_fps;
        std::thread::spawn(move || {
            let r = if kind == 2 {
                work.motion.export(&path, seconds, fps)
            } else {
                let img = if kind == 1 {
                    work.auxiliary.as_ref().unwrap_or(&work.result)
                } else {
                    &work.result
                };
                img.save(&path).map_err(|_| {
                    tr(
                        "写入失败，请换一个保存位置",
                        "Could not save the image. Try another folder.",
                    )
                    .to_string()
                })
            };
            let _ = tx.send(r.map(|_| Done::Saved(path)));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.job else { return };
        use std::sync::mpsc::TryRecvError;
        match rx.try_recv() {
            Ok(Ok(Done::Ready(cfg, work))) => {
                self.saved_file = None;
                self.cfg = cfg;
                self.work = work.map(Arc::new);
                self.goal_tex = self.cfg.goal().map(|p| texture(ctx, &p.pixels, 512));
                self.source_tex = self
                    .cfg
                    .source
                    .as_ref()
                    .map(|p| texture(ctx, &p.pixels, 512));
                self.display = None;
                self.t = 0.;
                self.last_t = -1.;
                self.playing = false;
                self.tick = Instant::now();
                self.note.clear();
            }
            Ok(Ok(Done::Saved(path))) => {
                // A one-off Save As destination never changes the user's default.
                self.saved_file = Some(path);
                self.note.clear();
            }
            Ok(Err(msg)) => self.note = msg,
            Err(TryRecvError::Disconnected) => {
                self.note = tr(
                    "处理失败，请更换图片",
                    "Processing failed. Try another image.",
                )
                .into()
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
        }
        self.job = None;
    }
    fn toggle(&mut self) {
        if self.work.is_none() || self.job.is_some() {
            return;
        }
        if self.t >= 1. {
            self.t = 0.
        }
        self.playing = !self.playing;
        self.tick = Instant::now();
    }

    fn frame(&mut self, ctx: &Context) -> &TextureHandle {
        if self.last_t != self.t || self.display.is_none() {
            let img = match &self.work.as_ref().expect("ready").motion {
                motion::Motion::Film(film) => film.preview(self.t),
                motion::Motion::Classic(classic) => {
                    let frame = classic.frame(self.t);
                    ColorImage::from_rgb(
                        [frame.width() as usize, frame.height() as usize],
                        frame.as_raw(),
                    )
                }
            };
            if let Some(tex) = &mut self.display {
                tex.set_partial([0, 0], img, TextureOptions::LINEAR);
            } else {
                self.display = Some(ctx.load_texture("preview", img, TextureOptions::LINEAR))
            }
            self.last_t = self.t;
        }
        self.display.as_ref().unwrap()
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        if self.job.is_none() {
            let (paths, hover, position) = ctx.input_mut(|i| {
                let files = std::mem::take(&mut i.raw.dropped_files);
                (
                    files
                        .into_iter()
                        .map(|f| f.path().to_owned())
                        .collect::<Vec<_>>(),
                    !i.raw.hovered_files.is_empty(),
                    i.pointer.latest_pos(),
                )
            });
            if let Some(p) = position {
                self.drop_source = if self.cfg.mode != Mode::Pair {
                    None
                } else if ui::SOURCE_BOX.contains(p) {
                    Some(true)
                } else if ui::SOURCE_BOX.translate(vec2(0., 131.)).contains(p) {
                    Some(false)
                } else {
                    None
                };
            }
            if !paths.is_empty() {
                let slot = self.drop_source.take();
                self.dropped(ctx, paths, slot);
            } else if !hover {
                self.drop_source = None;
            }
            if ctx.input(|i| i.key_pressed(Key::Space)) {
                self.toggle()
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O)) {
                self.open(
                    ctx,
                    self.cfg.mode == Mode::Pair && ctx.input(|i| i.modifiers.shift),
                )
            }
        }
        if self.playing {
            self.t = (self.t + self.tick.elapsed().as_secs_f32().min(0.05) / self.seconds as f32)
                .min(1.);
            self.tick = Instant::now();
            if self.t >= 1. {
                self.playing = false
            } else {
                ctx.request_repaint();
            }
        }
    }
    fn ui(&mut self, root: &mut Ui, _: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::WHITE))
            .show(root, |ui| self.panel(ui, &ctx));
    }
}

// 使用真实的 egui 控件验证初始状态、换图、切换模式和手动播放。
#[cfg(test)]
mod interaction {
    use super::*;
    fn test_file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("pixel-{}-{name}.png", std::process::id()));
        engine::test_image().save(&path).unwrap();
        path
    }
    fn render(app: &mut App, ctx: &Context, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1040., 724.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |root| {
            app.poll(ctx);
            CentralPanel::default()
                .frame(Frame::NONE.fill(Color32::WHITE))
                .show(root, |ui| app.panel(ui, ctx));
        });
    }
    fn click(app: &mut App, ctx: &Context, x: f32, y: f32) {
        let pos = pos2(x, y);
        for pressed in [true, false] {
            render(
                app,
                ctx,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        let now = Instant::now();
        while app.job.is_some() {
            assert!(now.elapsed().as_secs() < 12);
            std::thread::sleep(std::time::Duration::from_millis(10));
            app.poll(ctx);
        }
        render(app, ctx, vec![]);
    }
    #[test]
    fn save_as_keeps_the_explicit_default_folder() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let finish = |app: &mut App, result| {
            let (tx, rx) = channel();
            app.job = Some(rx);
            tx.send(result).unwrap();
            app.poll(&ctx);
        };
        let chosen = PathBuf::from(r"D:\视频");
        app.save_folder = Some(chosen.clone());
        finish(&mut app, Err("disk full".into()));
        assert_eq!(app.save_folder.as_ref(), Some(&chosen));
        assert!(app.saved_file.is_none());

        let actual = PathBuf::from(r"D:\自选目录\另存为 01.mp4");
        finish(&mut app, Ok(Done::Saved(actual.clone())));
        assert_eq!(app.save_folder.as_ref(), Some(&chosen));
        assert_eq!(app.saved_file.as_ref(), Some(&actual));
        assert!(app.note.is_empty());
        let png = PathBuf::from(r"D:\图片\另存为 02.png");
        finish(&mut app, Ok(Done::Saved(png.clone())));
        assert_eq!(app.saved_file.as_ref(), Some(&png));
        assert_eq!(app.save_folder.as_ref(), Some(&chosen));
    }

    #[test]
    fn export_rate_is_independent_of_playback() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        render(&mut app, &ctx, vec![]);
        assert_eq!(app.export_fps, 120);
        click(&mut app, &ctx, 133., 575.);
        assert_eq!(app.export_fps, 60);
        click(&mut app, &ctx, 179., 535.);
        assert_eq!((app.seconds, app.export_fps), (12, 60));
        click(&mut app, &ctx, 230., 575.);
        assert_eq!((app.seconds, app.export_fps), (12, 120));
    }

    #[test]
    fn manual_playback() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.job = None;
        app.note.clear();
        render(&mut app, &ctx, vec![]);
        assert!(app.cfg.source.is_none() && app.cfg.goal().is_none() && app.work.is_none());
        click(&mut app, &ctx, 151., 139.);
        assert!(app.cfg.mode == Mode::Palette && app.cfg.goal().is_none() && app.work.is_none());
        assert_eq!(app.cfg.side, 4096);
        let img = test_file("playback");
        app.files(&ctx, vec![img.clone()], false);
        click(&mut app, &ctx, 90., 55.);
        assert_eq!(app.work.as_ref().unwrap().result.dimensions(), (4096, 4096));
        assert!(!app.playing && app.t == 0.);
        click(&mut app, &ctx, 183., 349.);
        assert_eq!(app.cfg.side, 1024);
        assert_eq!(app.work.as_ref().unwrap().result.dimensions(), (1024, 1024));
        assert!(!app.playing && app.t == 0.);
        click(&mut app, &ctx, 355., 671.);
        assert!(app.playing);
        click(&mut app, &ctx, 238., 139.);
        assert!(app.cfg.mode == Mode::Shuffle && !app.playing && app.t == 0.);
        assert!(app.cfg.goal().is_none() && app.work.is_none() && app.display.is_none());
        app.files(&ctx, vec![img.clone()], false);
        click(&mut app, &ctx, 90., 55.);
        assert!(app.work.is_some());
        click(&mut app, &ctx, 75., 306.);
        assert!(!app.playing && app.t == 0.);
        click(&mut app, &ctx, 60., 139.);
        assert!(
            app.cfg.mode == Mode::Pair
                && app.cfg.source.is_none()
                && app.cfg.goal().is_none()
                && app.work.is_none()
        );
        app.files(&ctx, vec![img.clone()], true);
        click(&mut app, &ctx, 90., 55.);
        assert!(app.cfg.source.is_some() && app.cfg.goal().is_none() && app.work.is_none());
        app.files(&ctx, vec![img], false);
        click(&mut app, &ctx, 90., 55.);
        assert!(app.work.is_some() && !app.playing && app.t == 0.);
    }

    #[test]
    fn independent_slots_and_removal() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        render(&mut app, &ctx, vec![]);
        let img = test_file("slots");
        let before = std::fs::read(&img).unwrap();
        let wait = |app: &mut App| click(app, &ctx, 90., 55.);
        app.dropped(&ctx, vec![img.clone(), img.clone()], None);
        wait(&mut app);
        assert!(app.cfg.source.is_some() && app.cfg.goal().is_none() && app.work.is_none());
        app.dropped(&ctx, vec![img.clone()], None);
        wait(&mut app);
        assert!(app.cfg.goal().is_none());
        click(&mut app, &ctx, 150., 137.);
        app.files(&ctx, vec![img.clone()], false);
        wait(&mut app);
        click(&mut app, &ctx, 55., 137.);
        assert!(app.cfg.source.is_some() && app.cfg.goal().is_none());
        click(&mut app, &ctx, 250., 243.);
        assert!(app.cfg.source.is_none() && app.cfg.goal().is_none());
        app.files(&ctx, vec![img.clone()], false);
        wait(&mut app);
        assert!(app.cfg.source.is_none() && app.cfg.goal().is_some() && app.work.is_none());
        app.files(&ctx, vec![img.clone()], true);
        wait(&mut app);
        assert!(app.work.is_some());
        app.toggle();
        app.t = 0.6;
        click(&mut app, &ctx, 248., 375.);
        assert!(app.cfg.goal().is_none() && app.goal_tex.is_none() && app.cfg.source.is_some());
        assert!(!app.playing && app.t == 0. && app.work.is_none() && app.display.is_none());
        click(&mut app, &ctx, 152., 139.);
        assert!(app.cfg.goal().is_some());
        click(&mut app, &ctx, 249., 247.);
        click(&mut app, &ctx, 179., 341.);
        assert!(app.cfg.goal().is_none() && app.work.is_none());
        click(&mut app, &ctx, 234., 139.);
        assert!(app.cfg.goal().is_none() && app.work.is_none());
        app.files(&ctx, vec![img.clone()], false);
        wait(&mut app);
        assert!(app.cfg.goal().is_some());
        click(&mut app, &ctx, 249., 247.);
        assert!(app.cfg.goal().is_none() && app.work.is_none());
        click(&mut app, &ctx, 61., 137.);
        assert!(app.cfg.source.is_some() && app.cfg.goal().is_none());
        assert_eq!(before, std::fs::read(img).unwrap());
    }
}
