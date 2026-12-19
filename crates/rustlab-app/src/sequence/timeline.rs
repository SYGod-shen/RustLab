//! Navigation changes the selected snapshot only. Neither replay nor hints
//! start a process. The explicit play control advances on egui's clock.
use super::*;
use model::{Op, title};

const INTERVAL: f64 = 1.55;

impl View {
    fn advance(&mut self, ui: &Ui, count: usize) {
        let now = ui.input(|i| i.time);
        if let Some(next) = self.next {
            if now >= next {
                if self.step + 1 < count {
                    self.select(self.step + 1, now);
                    self.next = (self.step + 1 < count).then_some(now + INTERVAL);
                } else {
                    self.next = None;
                }
            }
            if let Some(at) = self.next {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64((at - now).max(0.)));
            }
        }
    }

    fn playback(&mut self, ui: &mut Ui, count: usize) {
        let now = ui.input(|i| i.time);
        let playing = self.next.is_some();
        let label = if playing {
            "暂停"
        } else if self.remaining.is_some() {
            "▶ 继续"
        } else {
            "▶ 回放"
        };
        if tab_hint(ui, label, playing, "回看本次记录，不会重新运行代码") {
            if let Some(next) = self.next.take() {
                self.remaining = Some((next - now).max(0.));
            } else if let Some(delay) = self.remaining.take() {
                self.next = Some(now + delay);
                ui.ctx().request_repaint();
            } else {
                self.select(0, now);
                self.next = (count > 1).then_some(now + INTERVAL);
                ui.ctx().request_repaint();
            }
        }
    }

    fn arrows(&mut self, ui: &mut Ui, count: usize) {
        let now = ui.input(|i| i.time);
        if ui
            .add_enabled(self.step > 0, Button::new("上一步"))
            .on_hover_text("Alt + Page Up")
            .clicked()
        {
            self.select(self.step.saturating_sub(1), now);
        }
        if ui
            .add_enabled(self.step + 1 < count, Button::new("下一步"))
            .on_hover_text("Alt + Page Down")
            .clicked()
        {
            self.select((self.step + 1).min(count - 1), now);
        }
    }
}

impl Panel {
    pub(super) fn timeline(&mut self, ui: &mut Ui, stale: bool) {
        let preview = self.changed_inputs() && !self.view.previous_inputs;
        let record = self
            .records
            .iter()
            .find(|r| !preview && r.index == self.book.index);
        let report = record.map(|r| &r.report);
        let scenario = report.map_or(&self.book.scenarios[self.book.index], |r| &r.scenario);
        let count = scenario.steps.len();
        let pending = self.pending.is_some();
        let view = &mut self.view;
        if view.raw
            && let Some(record) = record
        {
            raw_output(ui, view, record, stale);
            return;
        }
        view.advance(ui, count);
        let rect = ui.available_rect_before_wrap();
        let small = rect.width() < 888. || rect.height() < 265.;
        let mut detail = rect;
        if small {
            ui.horizontal(|ui| {
                ui.spacing_mut().button_padding.x = 7.;
                view.arrows(ui, count);
                if report.is_some() {
                    view.playback(ui, count);
                }
                ui.separator();
                ScrollArea::horizontal()
                    .id_salt("compact-steps")
                    .max_height(31.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, op) in scenario.steps.iter().enumerate() {
                                let label = format!("{}  {}", i + 1, short_op(op));
                                step_button(ui, &label, op, i, view, report, true);
                            }
                        });
                    });
            });
            detail.min.y = ui.cursor().top() + 1.;
        } else {
            let w = (rect.width() * 0.225).clamp(220., 278.);
            let rail = Rect::from_min_size(rect.min, vec2(w, rect.height()));
            let mut left = child(ui, rail, "sequence-steps");
            left.horizontal(|ui| {
                ui.label(txt(
                    format!("操作顺序   /   {count} 步"),
                    14.,
                    palette(ui.ctx()).muted,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if report.is_some() {
                        view.playback(ui, count);
                    }
                });
            });
            let mut footer = rail;
            footer.min.y = footer.max.y - 30.;
            let mut nav = child(&mut left, footer, "step-arrows");
            nav.horizontal(|ui| {
                view.arrows(ui, count);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    caption(ui, format!("{} / {count}", view.step + 1));
                });
            });
            let scroll_h = (footer.min.y - left.cursor().top() - 5.).max(26.);
            ScrollArea::vertical()
                .id_salt("step-list")
                .max_height(scroll_h)
                .min_scrolled_height(26.)
                .auto_shrink([false, false])
                .show(&mut left, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    for (i, op) in scenario.steps.iter().enumerate() {
                        step_button(ui, &op.label(), op, i, view, report, false);
                    }
                });
            detail.min.x = rail.max.x + 30.;
            ui.painter().vline(
                rail.max.x + 14.,
                rect.y_range(),
                Stroke::new(1.0_f32, palette(ui.ctx()).line),
            );
        }
        let mut body = child(ui, detail, "sequence-detail");
        super::readout::show(&mut body, view, scenario, report, pending, stale, small);
    }
}

pub(super) fn child(parent: &mut Ui, rect: Rect, id: &'static str) -> Ui {
    let mut ui = parent.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    ui.set_clip_rect(parent.clip_rect().intersect(rect.expand(1.)));
    ui
}

fn short_op(op: &Op) -> String {
    match op {
        Op::Add(s) if s.chars().count() <= 4 => format!("添加 {}", title(s)),
        Op::Add(_) => "添加".into(),
        Op::Finish(i) if *i <= 999 => format!("完成 {i}"),
        Op::Delete(i) if *i <= 999 => format!("删除 {i}"),
        Op::Finish(_) => "完成".into(),
        Op::Delete(_) => "删除".into(),
    }
}

fn step_button(
    ui: &mut Ui,
    label: &str,
    op: &Op,
    index: usize,
    view: &mut View,
    report: Option<&Report>,
    small: bool,
) {
    let c = palette(ui.ctx());
    let active = view.step == index;
    let problem = report
        .and_then(|r| r.differences.get(index))
        .is_some_and(|d| d.any());
    let ok = report.is_some_and(|r| r.actual.len() > index) && !problem;
    let first = report.and_then(|r| r.first) == Some(index);
    let panic = report.is_some_and(|r| r.end == End::Panic && r.actual.len() == index);
    let missing = report
        .filter(|r| index >= r.actual.len())
        .map(|r| match r.end {
            End::Panic if panic => "异常",
            End::CompileError | End::Panic => "未执行",
            _ => "无记录",
        });
    let color = if problem || panic {
        c.red
    } else if ok {
        c.blue
    } else {
        c.muted
    };
    let response = if small {
        let label =
            missing.map_or_else(|| label.to_owned(), |status| format!("{label} · {status}"));
        ui.add(
            Button::new(txt(label, 13., if active { c.accent } else { color }))
                .stroke(if active {
                    Stroke::new(1.0_f32, c.accent)
                } else {
                    Stroke::NONE
                })
                .fill(if active { c.selected } else { c.panel }),
        )
    } else {
        let w = ui.available_width() - 6.;
        let (r, response) = ui.allocate_exact_size(vec2(w, 49.), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
        let p = ui.painter();
        let a = toggle_amount(ui.ctx(), response.id.with("active"), active, timing::TAB);
        let h = hover_amount(&response);
        p.rect_filled(r, 9., blend(blend(c.panel, c.raised, h), c.selected, a));
        if response.has_focus() {
            p.rect_stroke(r, 9., Stroke::new(1.0_f32, c.blue), StrokeKind::Inside);
        }
        let center = r.left_center() + vec2(22., 0.);
        p.circle_filled(center, 12., blend(c.raised, c.accent, a));
        p.text(
            center,
            Align2::CENTER_CENTER,
            index + 1,
            FontId::monospace(13.),
            blend(c.muted, c.on_accent, a),
        );
        let tag = if first {
            "首次差异"
        } else if problem {
            "有差异"
        } else if ok {
            "符合"
        } else {
            missing.unwrap_or_default()
        };
        let clip = Rect::from_x_y_ranges(
            r.min.x + 43. ..=r.max.x - if tag.is_empty() { 10. } else { 72. },
            r.y_range(),
        );
        let text_painter = p.with_clip_rect(clip);
        text_painter.text(
            clip.left_center() - vec2(0., 9.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.),
            c.text,
        );
        text_painter.text(
            clip.left_center() + vec2(0., 10.),
            Align2::LEFT_CENTER,
            op.code(),
            FontId::monospace(12.),
            c.muted,
        );
        p.text(
            r.right_center() - vec2(11., 0.),
            Align2::RIGHT_CENTER,
            tag,
            FontId::proportional(13.),
            color,
        );
        response
    };
    let status = report
        .map(|r| {
            if ok {
                "符合预期"
            } else if first {
                "首次出现差异"
            } else if problem {
                "与预期不同"
            } else {
                r.missing(index)
            }
        })
        .unwrap_or("操作预览");
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!("{}  ·  {status}\n{}", op.label(), op.code()));
    if view.reset_scroll && active {
        response.scroll_to_me(Some(Align::Center));
    }
    if response.clicked() {
        view.select(index, ui.input(|i| i.time));
    }
}

fn raw_output(ui: &mut Ui, view: &mut View, record: &Record, stale: bool) {
    let c = palette(ui.ctx());
    ui.horizontal(|ui| {
        if secondary(ui, "← 返回步骤").clicked() {
            view.raw = false;
        }
        ui.label(txt(
            if stale {
                "上次结果 · 原始输出"
            } else {
                "原始输出"
            },
            15.,
            c.text,
        ));
        if ui.available_width() > 410. {
            caption(ui, "Cargo 的 ok 只说明观测程序执行完成。");
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if tab(ui, "复制输出", false) {
                ui.ctx().copy_text(record.raw.clone());
            }
        });
    });
    ScrollArea::vertical()
        .id_salt("raw-sequence-output")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                Label::new(txt(&record.raw, 13., c.muted).monospace())
                    .wrap()
                    .selectable(true),
            );
        });
}
