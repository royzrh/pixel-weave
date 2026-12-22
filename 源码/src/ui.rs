use super::Mode;
use crate::tr;
pub const SOURCE_BOX: Rect = Rect {
    min: pos2(22., 178.),
    max: pos2(280., 268.),
};
use super::App;
use eframe::egui::*;
const INK: Color32 = Color32::from_rgb(31, 34, 41);
const DIM: Color32 = Color32::from_rgb(100, 107, 117);
const BORDER: Color32 = Color32::from_rgb(225, 228, 232);
const RED: Color32 = Color32::from_rgb(216, 65, 29);
const PALE: Color32 = Color32::from_rgb(255, 245, 240);
const WHITE: Color32 = Color32::WHITE;
fn area(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn label(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        s.to_string(),
        FontId::proportional(size),
        c,
    );
}
fn path_label(ui: &Ui, rect: Rect, id: &str, value: &str) {
    let mut job = text::LayoutJob::simple_singleline(value.into(), FontId::proportional(13.), INK);
    job.wrap = text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.painter().layout_job(job);
    let pos = pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
    ui.painter().with_clip_rect(rect).galley(pos, galley, INK);
    hit(ui, rect, id, false).on_hover_text(value);
}
fn line(p: &Painter, x: f32, y: f32, x2: f32, y2: f32) {
    p.line_segment([pos2(x, y), pos2(x2, y2)], Stroke::new(1_f32, BORDER));
}
fn box_fill(p: &Painter, r: Rect, fill: Color32, b: Color32) {
    p.rect(r, 8, fill, Stroke::new(1_f32, b), StrokeKind::Inside);
}
fn hit(ui: &Ui, r: Rect, id: &str, active: bool) -> Response {
    ui.interact(
        r,
        ui.scope_id().with(id),
        if active {
            Sense::click()
        } else {
            Sense::hover()
        },
    )
    .on_hover_cursor(if active {
        CursorIcon::PointingHand
    } else {
        CursorIcon::Default
    })
}
fn button(ui: &Ui, r: Rect, title: &str, fill: Color32, enabled: bool) -> bool {
    let res = hit(ui, r, title, enabled);
    let bg = if enabled && res.hovered() {
        if fill == WHITE {
            Color32::from_gray(244)
        } else {
            fill.gamma_multiply(0.85)
        }
    } else {
        fill
    };
    box_fill(ui.painter(), r, bg, if fill == WHITE { BORDER } else { bg });
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(14.),
        if !enabled {
            Color32::from_gray(168)
        } else if fill == WHITE {
            INK
        } else {
            WHITE
        },
    );
    enabled && res.clicked()
}
fn photo(p: &Painter, r: Rect, t: &TextureHandle) {
    let s = t.resolution_vec2();
    let d = (r.width() / s.x).min(r.height() / s.y);
    p.image(
        t.id(),
        Rect::from_center_size(r.center(), s * d),
        area(0., 0., 1., 1.),
        WHITE,
    );
}
impl App {
    pub(super) fn panel(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = ui.painter().clone();
        let (w, h) = (ui.max_rect().width(), ui.max_rect().height());
        let active = self.job.is_none();
        let ready = active && self.work.is_some();
        let split = 302.;
        let top = 70.;
        let bottom = h - 76.;
        photo(&p, area(24., 18., 32., 32.), &self.logo);
        label(&p, 66., 34., tr("像素重排", "Pixel Weave"), 22., INK);
        #[cfg(not(feature = "english"))]
        label(&p, 174., 36., "PIXEL WEAVE", 12., DIM);
        line(&p, split, 16., split, 54.);
        label(
            &p,
            split + 21.,
            23.,
            tr("默认保存位置", "Default save folder"),
            12.,
            DIM,
        );
        let folder_action = if let Some(folder) = &self.save_folder {
            path_label(
                ui,
                area(split + 21., 33., w - split - 384., 25.),
                "save-folder",
                &folder.to_string_lossy(),
            );
            tr("更改", "Change")
        } else {
            label(
                &p,
                split + 21.,
                45.,
                tr("请先设置保存地址", "Set a save folder"),
                13.,
                RED,
            );
            tr("设置", "Set folder")
        };
        if button(
            ui,
            area(w - 349., 16., 80., 38.),
            folder_action,
            if active && self.save_folder.is_none() {
                RED
            } else {
                WHITE
            },
            active,
        ) {
            self.choose_save_folder();
        }
        if button(
            ui,
            area(w - 257., 16., 112., 38.),
            tr("导出 MP4", "Export MP4"),
            WHITE,
            ready,
        ) {
            self.save(ctx, 2)
        }
        if button(
            ui,
            area(w - 133., 16., 110., 38.),
            tr("保存 PNG", "Save PNG"),
            if ready { RED } else { WHITE },
            ready,
        ) {
            self.save(ctx, 0)
        }
        line(&p, 0., top, w, top);
        line(&p, split, top, split, h);

        label(&p, 23., 100., tr("重排方式", "Mode"), 15., INK);
        for (i, mode, title) in [
            (0, Mode::Pair, tr("双图转换", "Pair")),
            (1, Mode::Palette, tr("彩色拼图", "Palette")),
            (2, Mode::Shuffle, tr("打乱还原", "Shuffle")),
        ] {
            let on = self.cfg.mode == mode;
            if button(
                ui,
                area(22. + i as f32 * 88., 121., 82., 36.),
                title,
                if on { INK } else { WHITE },
                active,
            ) && !on
            {
                let mut next = self.cfg.clone();
                next.mode = mode;
                self.run(ctx, next, None, None)
            }
        }
        let pair = self.cfg.mode == Mode::Pair;
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        for source in [true, false] {
            if source && !pair {
                continue;
            }
            let y = if source || !pair { 178. } else { 309. };
            let rect = area(22., y, 258., 90.);
            let slot = if source {
                tr("像素来源", "Source")
            } else {
                tr("目标图片", "Target")
            };
            let selected = if source {
                self.cfg.source.is_some()
            } else {
                self.cfg.goal().is_some()
            };
            let change_area = if selected {
                area(22., y, 204., 90.)
            } else {
                rect
            };
            let res = hit(ui, change_area, slot, active);
            let hot = res.hovered()
                || (hovering
                    && (source == self.drop_source.unwrap_or(self.cfg.source.is_none()) || !pair));
            box_fill(
                &p,
                rect,
                if hot { PALE } else { WHITE },
                if hot { RED } else { BORDER },
            );
            let (item, texture) = if source {
                (self.cfg.source.as_ref(), &self.source_tex)
            } else {
                (self.cfg.goal(), &self.goal_tex)
            };
            let (Some(item), Some(texture)) = (item, texture) else {
                let tile = area(32., y + 10., 70., 70.);
                p.rect_filled(tile, 6, if hot { WHITE } else { Color32::from_gray(246) });
                let center = tile.center();
                for v in [vec2(10., 0.), vec2(0., 10.)] {
                    p.line_segment([center - v, center + v], Stroke::new(1.6_f32, RED));
                }
                label(&p, 115., y + 31., slot, 16., INK);
                label(
                    &p,
                    115.,
                    y + 58.,
                    tr("点击选择图片", "Click to choose an image"),
                    13.,
                    RED,
                );
                if res.clicked() && active {
                    self.open(ctx, source)
                }
                continue;
            };
            photo(&p, area(32., y + 10., 70., 70.), texture);
            label(&p, 115., y + 20., slot, 15., INK);
            let change = hit(
                ui,
                area(226., y, 54., 45.),
                if source {
                    "change-source"
                } else {
                    "change-goal"
                },
                active,
            );
            let remove = hit(
                ui,
                area(226., y + 45., 54., 45.),
                if source {
                    "remove-source"
                } else {
                    "remove-goal"
                },
                active,
            );
            if change.hovered() || remove.hovered() {
                p.rect_filled(
                    area(230., y + if change.hovered() { 7. } else { 50. }, 44., 32.),
                    6,
                    PALE,
                );
            }
            line(&p, 230., y + 45., 270., y + 45.);
            for (offset, title, color) in [
                (23., tr("更换", "Change"), INK),
                (66., tr("删除", "Clear"), RED),
            ] {
                p.text(
                    pos2(252., y + offset),
                    Align2::CENTER_CENTER,
                    title,
                    FontId::proportional(if cfg!(feature = "english") { 12. } else { 13. }),
                    color,
                );
            }
            let mut name = item.name.chars().take(7).collect::<String>();
            if name.len() != item.name.len() {
                name.push('…')
            }
            label(
                &p.with_clip_rect(change_area.shrink(3.)),
                115.,
                y + 46.,
                name,
                13.,
                DIM,
            );
            label(
                &p,
                115.,
                y + 68.,
                format!("{} × {}", item.pixels.width(), item.pixels.height()),
                12.5,
                DIM,
            );
            let replace = res.on_hover_text(&item.name).clicked() || change.clicked();
            if active
                && remove
                    .on_hover_text(tr(
                        "从当前模式移除，保留原文件",
                        "Remove from this mode and keep the original file",
                    ))
                    .clicked()
            {
                self.remove_photo(source);
                ctx.request_repaint();
            } else if active && replace {
                self.open(ctx, source)
            }
        }
        if pair {
            if button(
                ui,
                area(112., 274., 78., 29.),
                tr("对调", "Swap"),
                WHITE,
                active && (self.cfg.source.is_some() || self.cfg.goal().is_some()),
            ) {
                let mut next = self.cfg.clone();
                next.swap_pair();
                self.run(ctx, next, None, None)
            }
            if let Some(grid) = self.work.as_ref().and_then(|w| w.auxiliary.as_ref()) {
                label(
                    &p,
                    23.,
                    419.,
                    format!(
                        "{} × {} {}",
                        grid.width(),
                        grid.height(),
                        tr("粒子", "particles")
                    ),
                    13.,
                    INK,
                );
                label(
                    &p,
                    23.,
                    443.,
                    tr("目标图居中裁切", "Target cropped to fit"),
                    12.5,
                    DIM,
                );
                if button(
                    ui,
                    area(169., 415., 111., 34.),
                    tr("保存像素底图", "Save Grid"),
                    WHITE,
                    active,
                ) {
                    self.save(ctx, 1)
                }
            } else {
                label(
                    &p,
                    23.,
                    422.,
                    tr(
                        "可同时拖入两张图，第一张提供像素",
                        "The first image supplies the pixels.",
                    ),
                    13.,
                    DIM,
                );
                label(
                    &p,
                    23.,
                    444.,
                    tr("第二张决定重排后的图案", "The second sets the pattern."),
                    13.,
                    DIM,
                );
            }
        } else if self.cfg.mode == Mode::Shuffle {
            label(
                &p,
                23.,
                302.,
                tr(
                    "打乱目标图的像素，再逐个归位",
                    "Scatter the pixels, then restore them.",
                ),
                14.,
                INK,
            );
            label(
                &p,
                23.,
                327.,
                tr(
                    "保留原比例，长边最多 4096 像素",
                    "Preserves proportions up to 4096 px.",
                ),
                13.,
                DIM,
            );
            if button(
                ui,
                area(22., 353., 122., 36.),
                tr("重新打乱", "Reshuffle"),
                INK,
                ready,
            ) {
                self.run(ctx, self.cfg.clone(), None, None)
            }
            if button(
                ui,
                area(154., 353., 126., 36.),
                tr("保存打乱图", "Save Shuffle"),
                WHITE,
                ready,
            ) {
                self.save(ctx, 1)
            }
        } else {
            label(&p, 23., 303., tr("输出边长", "Side (px)"), 15., INK);
            label(
                &p,
                112.,
                304.,
                tr("居中裁成正方形", "Square center crop"),
                12.5,
                DIM,
            );
            for (i, n) in [128, 512, 1024, 4096].into_iter().enumerate() {
                let on = self.cfg.side == n;
                if button(
                    ui,
                    area(22. + i as f32 * 66., 330., 60., 35.),
                    &n.to_string(),
                    if on { INK } else { WHITE },
                    active,
                ) && !on
                {
                    let mut next = self.cfg.clone();
                    next.side = n;
                    self.run(ctx, next, None, None)
                }
            }
            label(
                &p,
                23.,
                393.,
                match self.cfg.side {
                    128 => tr("16,384 色", "16,384 colors"),
                    512 => tr("262,144 色", "262,144 colors"),
                    1024 => tr("1,048,576 色", "1,048,576 colors"),
                    _ => tr(
                        "16,777,216 色 · 全部 24 位 RGB",
                        "16,777,216 colors · Full 24-bit RGB",
                    ),
                },
                13.,
                DIM,
            );
            label(&p, 23., 433., tr("希尔伯特曲线", "Hilbert curve"), 14., INK);
            if button(
                ui,
                area(165., 415., 115., 35.),
                tr("保存起始图", "Save Palette"),
                WHITE,
                ready,
            ) {
                self.save(ctx, 1)
            }
        }
        line(&p, 22., 467., 280., 467.);
        label(&p, 23., 494., tr("变换时长", "Duration"), 15., INK);
        label(
            &p,
            123.,
            494.,
            tr("预览和导出同步", "Preview and export"),
            12.5,
            DIM,
        );
        for (i, n) in [5, 8, 12, 16].into_iter().enumerate() {
            if button(
                ui,
                area(22. + i as f32 * 66., 518., 60., 35.),
                &format!("{n} {}", tr("秒", "s")),
                if self.seconds == n { INK } else { WHITE },
                active,
            ) {
                self.seconds = n;
            }
        }
        label(&p, 23., 576., tr("MP4 帧率", "MP4 rate"), 14., INK);
        for (i, fps) in [60, 120].into_iter().enumerate() {
            if button(
                ui,
                area(96. + i as f32 * 95., 561., 89., 30.),
                &format!("{fps} {}", tr("帧/秒", "fps")),
                if self.export_fps == fps { INK } else { WHITE },
                active,
            ) {
                self.export_fps = fps;
            }
        }
        if h > 701. {
            label(
                &p,
                23.,
                h - 98.,
                "PNG / JPG / JPEG / WebP / BMP / GIF",
                12.5,
                DIM,
            );
            label(
                &p,
                23.,
                h - 76.,
                tr(
                    "每张最多 64 MiB、6400 万像素",
                    "Up to 64 MiB and 64 MP per image",
                ),
                12.5,
                DIM,
            );
        }
        if h > 645. {
            line(&p, 22., h - 59., 280., h - 59.);
            label(
                &p,
                24.,
                h - 31.,
                tr("本地处理", "Local processing"),
                13.,
                DIM,
            );
            label(
                &p,
                142.,
                h - 31.,
                self.work
                    .as_ref()
                    .map(|w| format!("{}  {:.1} ms", tr("重排", "Time"), w.ms))
                    .unwrap_or_default(),
                13.,
                DIM,
            );
        }
        let stage = area(split + 1., top + 1., w - split - 1., bottom - top - 1.);
        p.rect_filled(stage, 0, Color32::from_rgb(243, 244, 246));
        for x in (split as usize + 12..w as usize).step_by(18) {
            for y in (top as usize + 12..bottom as usize).step_by(18) {
                p.circle_filled(pos2(x as f32, y as f32), 0.85, Color32::from_gray(214));
            }
        }
        let view = stage.shrink(20.);
        if self.work.is_none() {
            let need_source = pair && self.cfg.source.is_none();
            let empty = need_source && self.cfg.goal().is_none();
            let c = view.center();
            let (heading, subtitle) = if !pair {
                (
                    tr("选择目标图片", "Choose a target image"),
                    tr(
                        "点击下方按钮或将一张图片拖入窗口",
                        "Click below or drop an image here.",
                    ),
                )
            } else if empty {
                (
                    tr("拖入两张图片", "Drop two images here"),
                    tr(
                        "第一张提供像素，第二张决定图案",
                        "The first supplies The second sets the pattern.",
                    ),
                )
            } else if need_source {
                (
                    tr("还需选择像素来源", "Choose a source image"),
                    tr("目标图片已就绪", "Your target is ready."),
                )
            } else {
                (
                    tr("还需选择目标图片", "Choose a target image"),
                    tr("像素来源已就绪", "Your source is ready."),
                )
            };
            {
                for (offset, stroke) in [(-13., DIM), (13., RED)] {
                    let r = Rect::from_center_size(
                        pos2(c.x + offset, c.y - 73. + offset * 0.45),
                        vec2(55., 53.),
                    );
                    p.rect(
                        r,
                        7,
                        WHITE,
                        Stroke::new(1.8_f32, stroke),
                        StrokeKind::Inside,
                    );
                    let b = r.center();
                    if offset > 0. {
                        for v in [vec2(8., 0.), vec2(0., 8.)] {
                            p.line_segment([b - v, b + v], Stroke::new(1.7_f32, stroke));
                        }
                    }
                }
            }
            p.text(
                c,
                Align2::CENTER_CENTER,
                heading,
                FontId::proportional(23.),
                INK,
            );
            p.text(
                c + vec2(0., 35.),
                Align2::CENTER_CENTER,
                subtitle,
                FontId::proportional(14.),
                DIM,
            );
            if button(
                ui,
                area(c.x - 75., c.y + 66., 150., 41.),
                if need_source {
                    tr("选择来源图", "Choose Source")
                } else {
                    tr("选择目标图", "Choose Target")
                },
                RED,
                active,
            ) {
                self.open(ctx, need_source)
            }
            line(&p, split, bottom, w, bottom);
            let hint = if self.note.is_empty() {
                if pair {
                    tr(
                        "选好两张图后，点击播放或按空格开始",
                        "Once both images are ready, click Play or press Space.",
                    )
                } else {
                    tr(
                        "选好图片后，点击播放或按空格开始",
                        "Once the image is ready, click Play or press Space.",
                    )
                }
            } else {
                &self.note
            };
            label(
                &p,
                split + 23.,
                bottom + 37.,
                hint,
                14.,
                if self.note.is_empty() { DIM } else { RED },
            );
            return;
        }
        let res = hit(ui, stage, "hold", active);
        if active && res.is_pointer_button_down_on() {
            photo(&p, view, self.goal_tex.as_ref().unwrap())
        } else {
            photo(&p, view, self.frame(ctx))
        }
        line(&p, split, bottom, w, bottom);
        let y = bottom + 29.;
        let title = if self.playing {
            tr("暂停", "Pause")
        } else if self.t >= 1. {
            tr("重播", "Replay")
        } else {
            tr("播放", "Play")
        };
        if button(ui, area(split + 20., y - 17., 72., 34.), title, INK, active) {
            self.toggle()
        }
        let slider = area(split + 110., y - 12., w - split - 193., 24.);
        let drag = ui
            .interact(slider, ui.scope_id().with("time"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        if active && let Some(pt) = drag.interact_pointer_pos() {
            self.playing = false;
            self.t = ((pt.x - slider.left()) / slider.width()).clamp(0., 1.);
        }
        p.rect_filled(area(slider.left(), y - 2., slider.width(), 4.), 2, BORDER);
        p.rect_filled(
            area(slider.left(), y - 2., slider.width() * self.t, 4.),
            2,
            RED,
        );
        p.circle_filled(pos2(slider.left() + slider.width() * self.t, y), 6., RED);
        label(&p, w - 63., y, format!("{:.0}%", self.t * 100.), 14., INK);
        if self.note.is_empty()
            && let Some(path) = &self.saved_file
        {
            let y = bottom + 59.;
            label(&p, split + 21., y, tr("已保存", "Saved"), 12.5, RED);
            path_label(
                ui,
                area(split + 85., y - 12., w - split - 227., 24.),
                "saved-file",
                &path.to_string_lossy(),
            );
            if button(
                ui,
                area(w - 130., y - 14., 107., 28.),
                tr("打开文件夹", "Open folder"),
                WHITE,
                active,
            ) && let Some(folder) = path.parent()
                && (!folder.is_dir()
                    || std::process::Command::new(if cfg!(target_os = "macos") {
                        "/usr/bin/open"
                    } else {
                        "explorer.exe"
                    })
                    .arg(folder)
                    .spawn()
                    .is_err())
            {
                self.note = tr("无法打开保存文件夹", "Could not open the export folder.").into();
            }
            return;
        }
        let dimensions = format!(
            "{} × {}  PNG",
            self.work.as_ref().unwrap().result.width(),
            self.work.as_ref().unwrap().result.height()
        );
        if self.note.is_empty() {
            label(&p, split + 21., bottom + 58., dimensions, 12., DIM);
        }
        let hint = if self.note.is_empty() {
            tr(
                "按住查看目标图   /   空格播放",
                "Hold to see the target   /   Space to play or pause",
            )
        } else {
            &self.note
        };
        p.text(
            pos2(w - 23., bottom + 58.),
            Align2::RIGHT_CENTER,
            hint,
            FontId::proportional(12.5),
            if self.note.is_empty() { DIM } else { RED },
        );
    }
}
