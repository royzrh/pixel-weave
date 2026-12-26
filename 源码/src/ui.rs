use super::Mode;
use crate::tr;
pub const SOURCE_BOX: Rect = Rect {
    min: pos2(22., 178.),
    max: pos2(280., 268.),
};
use super::App;
use eframe::egui::*;
const INK: Color32 = Color32::from_gray(28);
const DIM: Color32 = Color32::from_gray(82);
const BORDER: Color32 = Color32::from_gray(218);
const SURFACE: Color32 = Color32::from_gray(245);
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
fn path_label(painter: &Painter, rect: Rect, value: &str) {
    let mut job = text::LayoutJob::simple_singleline(value.into(), FontId::proportional(14.), INK);
    job.wrap = text::TextWrapping::truncate_at_width(rect.width());
    let galley = painter.layout_job(job);
    let pos = pos2(rect.left(), rect.center().y - galley.size().y * 0.5);
    painter.with_clip_rect(rect).galley(pos, galley, INK);
}
fn line(p: &Painter, x: f32, y: f32, x2: f32, y2: f32) {
    p.line_segment([pos2(x, y), pos2(x2, y2)], Stroke::new(1_f32, BORDER));
}
fn box_fill(p: &Painter, r: Rect, fill: Color32, b: Color32) {
    p.rect(r, 6, fill, Stroke::new(1_f32, b), StrokeKind::Inside);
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
    let bg = if !enabled {
        SURFACE
    } else if res.hovered() || res.has_focus() {
        if fill == WHITE {
            Color32::from_gray(244)
        } else {
            Color32::from_gray(56)
        }
    } else {
        fill
    };
    box_fill(
        ui.painter(),
        r,
        bg,
        if fill == WHITE || !enabled {
            BORDER
        } else {
            bg
        },
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(14.),
        if !enabled {
            Color32::from_gray(116)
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
        let bottom = h - 82.;
        photo(&p, area(24., 21., 28., 28.), &self.logo);
        label(&p, 62., 35., tr("像素重排", "Pixel Weave"), 21., INK);
        if button(
            ui,
            area(w - 411., 16., 142., 38.),
            tr("保存位置", "Save Folder"),
            WHITE,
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
            INK,
            ready,
        ) {
            self.save(ctx, 0)
        }
        line(&p, 0., top, w, top);
        line(&p, split, top, split, h);

        label(&p, 23., 100., tr("重排方式", "Mode"), 15., INK);
        for (i, mode, title) in [
            (0, Mode::Pair, tr("双图转换", "Pair")),
            (1, Mode::Palette, tr("色板重排", "Palette")),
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
                if hot { SURFACE } else { WHITE },
                if hot { DIM } else { BORDER },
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
                    p.line_segment([center - v, center + v], Stroke::new(1.6_f32, INK));
                }
                label(&p, 115., y + 45., slot, 16., INK);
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
                    SURFACE,
                );
            }
            line(&p, 230., y + 45., 270., y + 45.);
            for (offset, title) in [(23., tr("更换", "Change")), (66., tr("移除", "Clear"))] {
                p.text(
                    pos2(252., y + offset),
                    Align2::CENTER_CENTER,
                    title,
                    FontId::proportional(14.),
                    if active { INK } else { DIM },
                );
            }
            path_label(&p, area(115., y + 34., 105., 30.), &item.name);
            let replace = res.on_hover_text(&item.name).clicked() || change.clicked();
            if active && remove.clicked() {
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
            if button(
                ui,
                area(22., 415., 258., 36.),
                tr("保存像素底图", "Save Grid"),
                WHITE,
                ready,
            ) {
                self.save(ctx, 1)
            }
        } else if self.cfg.mode == Mode::Shuffle {
            if button(
                ui,
                area(22., 288., 122., 36.),
                tr("重新打乱", "Reshuffle"),
                INK,
                ready,
            ) {
                self.run(ctx, self.cfg.clone(), None, None)
            }
            if button(
                ui,
                area(154., 288., 126., 36.),
                tr("保存打乱图", "Save Shuffle"),
                WHITE,
                ready,
            ) {
                self.save(ctx, 1)
            }
        } else {
            label(&p, 23., 303., tr("输出边长", "Side (px)"), 15., INK);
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
            if button(
                ui,
                area(22., 381., 258., 36.),
                tr("保存起始图", "Save Palette"),
                WHITE,
                ready,
            ) {
                self.save(ctx, 1)
            }
        }
        line(&p, 22., 467., 280., 467.);
        label(&p, 23., 494., tr("变换时长", "Duration"), 15., INK);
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
        let stage = area(split + 1., top + 1., w - split - 1., bottom - top - 1.);
        p.rect_filled(stage, 0, SURFACE);
        let view = stage.shrink(20.);
        if self.work.is_none() {
            let need_source = pair && self.cfg.source.is_none();
            let c = view.center();
            if button(
                ui,
                area(c.x - 84., c.y - 21., 168., 42.),
                if need_source {
                    tr("选择来源图", "Choose Source")
                } else {
                    tr("选择目标图", "Choose Target")
                },
                WHITE,
                active,
            ) {
                self.open(ctx, need_source)
            }
            line(&p, split, bottom, w, bottom);
            path_label(
                &p,
                area(split + 20., bottom + 20., w - split - 40., 36.),
                &self.note,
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
            INK,
        );
        p.circle_filled(pos2(slider.left() + slider.width() * self.t, y), 6., INK);
        label(&p, w - 63., y, format!("{:.0}%", self.t * 100.), 14., INK);
        if self.note.is_empty()
            && let Some(path) = &self.saved_file
        {
            let y = bottom + 59.;
            let status = format!("{}: {}", tr("已保存", "Saved"), path.display());
            let rect = area(split + 20., y - 14., w - split - 164., 28.);
            path_label(&p, rect, &status);
            hit(ui, rect, "saved-file", false).on_hover_text(&status);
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
        let status = if self.note.is_empty() {
            let result = &self.work.as_ref().unwrap().result;
            format!("{} × {}", result.width(), result.height())
        } else {
            self.note.clone()
        };
        let rect = area(split + 20., bottom + 44., w - split - 40., 28.);
        path_label(&p, rect, &status);
        hit(ui, rect, "status", false).on_hover_text(status);
    }
}
