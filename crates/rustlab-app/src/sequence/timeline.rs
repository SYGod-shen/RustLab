//! Navigation changes the selected snapshot only. Neither replay nor hints
//! start a process. The explicit play control advances on egui's clock.
use super::*;
use model::{Op, title};

const INTERVAL: f64 = 1.55;

impl View {
    pub(super) fn advance(&mut self, ui: &Ui, count: usize) {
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

    pub(super) fn playback(&mut self, ui: &mut Ui, count: usize) {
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

    pub(super) fn arrows(&mut self, ui: &mut Ui, count: usize) {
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
        let pending = self.pending.is_some();
        if let Some(scene) = self.file_scene {
            let record = self
                .file_records
                .iter()
                .find(|r| r.report.scenario == scene);
            let view = &mut self.view;
            if view.raw
                && let Some(r) = record
            {
                raw_output(ui, view, &r.raw, stale);
                return;
            }
            let report = record.map(|r| &r.report);
            let steps = (0..scene.count())
                .map(|i| {
                    let (name, short, call) = file_view::operation(scene, i);
                    Step {
                        name: name.into(),
                        short: short.into(),
                        call: call.into(),
                        outcome: report.map(|r| Outcome::at(r, i)),
                    }
                })
                .collect::<Vec<_>>();
            let (mut body, small) = layout(ui, view, &steps, scene == files::Scenario::Corrupt);
            file_view::show(&mut body, view, scene, report, pending, stale, small);
            return;
        }
        let preview = self.changed_inputs() && !self.view.previous_inputs;
        let record = self
            .records
            .iter()
            .find(|r| !preview && r.index == self.book.index);
        let report = record.map(|r| &r.report);
        let scenario = report.map_or(&self.book.scenarios[self.book.index], |r| &r.scenario);
        let view = &mut self.view;
        if view.raw
            && let Some(record) = record
        {
            raw_output(ui, view, &record.raw, stale);
            return;
        }
        let steps = scenario
            .steps
            .iter()
            .enumerate()
            .map(|(i, op)| Step {
                name: op.label(),
                short: short_op(op),
                call: op.code(),
                outcome: report.map(|r| Outcome::at(r, i)),
            })
            .collect::<Vec<_>>();
        let (mut body, small) = layout(ui, view, &steps, false);
        super::readout::show(&mut body, view, scenario, report, pending, stale, small);
    }
}

// The navigation rail knows only the step labels and the observed outcome.
// Opening raw output or changing steps never needs the underlying test project.
struct Step {
    name: String,
    short: String,
    call: String,
    outcome: Option<Outcome>,
}

struct Outcome {
    end: End,
    completed: usize,
    first: Option<usize>,
    problem: bool,
    missing: &'static str,
}

impl Outcome {
    fn at<S, E, A, D: Mismatch>(r: &model::Run<S, E, A, D>, i: usize) -> Self {
        Self {
            end: r.end,
            completed: r.actual.len(),
            first: r.first,
            problem: r.differences.get(i).is_some_and(|d| d.any()),
            missing: r.missing(i),
        }
    }
}

pub(super) fn headline<S, E, A, D: Mismatch>(
    c: Palette,
    step: usize,
    report: Option<&model::Run<S, E, A, D>>,
    pending: bool,
    stale: bool,
) -> (String, Color32) {
    let n = step + 1;
    if stale && report.is_some() {
        return (format!("上次结果  ·  第 {n} 步"), c.gold);
    }
    let Some(r) = report else {
        return (
            if pending {
                "正在连续执行".into()
            } else {
                format!("操作预览  ·  第 {n} 步")
            },
            c.text,
        );
    };
    if r.first == Some(step) {
        (format!("第 {n} 步首次出现差异"), c.red)
    } else if r.actual.get(step).is_none() {
        let status = match r.end {
            End::Panic if step == r.actual.len() => "执行异常",
            End::Panic => "未执行",
            End::CompileError => "编译失败",
            End::Stopped => "已停止",
            _ => "记录不完整",
        };
        (format!("第 {n} 步  ·  {status}"), c.gold)
    } else if r.passed() {
        ("这组自测通过".into(), c.blue)
    } else if r.differences[step].any() {
        (format!("第 {n} 步仍有差异"), c.gold)
    } else {
        (format!("第 {n} 步符合预期"), c.text)
    }
}

pub(super) fn interruption<S, E, A, D>(ui: &mut Ui, report: Option<&model::Run<S, E, A, D>>) {
    let c = palette(ui.ctx());
    if let Some(r) = report
        && r.end != End::Complete
    {
        let note = match r.end {
            End::Panic => format!(
                "第 {} 步发生 panic，后续操作未执行。可在原始输出中查看位置。",
                r.actual.len() + 1
            ),
            End::Stopped => format!("运行已停止，只保留已确认的 {} 步。", r.actual.len()),
            End::CompileError => "编译失败。请先根据诊断修复代码，再运行这组操作。".into(),
            _ => "本次运行未取得完整记录。请查看原始输出，修复后重跑。".into(),
        };
        ui.label(txt(note, 13., c.gold));
    }
}

fn layout(ui: &mut Ui, view: &mut View, steps: &[Step], damaged_json: bool) -> (Ui, bool) {
    let count = steps.len();
    let observed = steps[0].outcome.is_some();
    view.advance(ui, count);
    let rect = ui.available_rect_before_wrap();
    let small = rect.width() < 888. || rect.height() < 265.;
    let mut detail = rect;
    if small {
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 7.;
            if count > 1 {
                view.arrows(ui, count);
            } else {
                caption(
                    ui,
                    if damaged_json {
                        "损坏的 JSON"
                    } else {
                        "单次操作"
                    },
                );
            }
            if observed {
                view.playback(ui, count);
            }
            ui.separator();
            ScrollArea::horizontal()
                .id_salt("compact-steps")
                .max_height(31.)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, step) in steps.iter().enumerate() {
                            step_button(ui, step, i, view, true, 0.);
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
                if observed {
                    view.playback(ui, count);
                }
            });
        });
        let mut footer = rail;
        footer.min.y = footer.max.y - 30.;
        let mut nav = child(&mut left, footer, "step-arrows");
        nav.horizontal(|ui| {
            if count > 1 {
                view.arrows(ui, count);
            } else {
                caption(ui, "单次调用");
            }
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
                let height = ((scroll_h + 4.) / count as f32 - 4.).clamp(41., 49.);
                for (i, step) in steps.iter().enumerate() {
                    step_button(ui, step, i, view, false, height);
                }
                if damaged_json {
                    ui.add_space(10.);
                    caption(
                        ui,
                        "自测会先放入损坏的 JSON，再尝试追加「丙」。两项检查互相独立。",
                    );
                }
            });
        detail.min.x = rail.max.x + 30.;
        ui.painter().vline(
            rail.max.x + 14.,
            rect.y_range(),
            Stroke::new(1.0_f32, palette(ui.ctx()).line),
        );
    }
    (child(ui, detail, "sequence-detail"), small)
}

pub(super) fn child(parent: &mut Ui, rect: Rect, id: &'static str) -> Ui {
    let mut ui = parent.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    ui.set_clip_rect(parent.clip_rect().intersect(rect.expand(1.)));
    ui
}

pub(super) fn short_op(op: &Op) -> String {
    match op {
        Op::Add(s) if s.chars().count() <= 4 => format!("添加 {}", title(s)),
        Op::Add(_) => "添加".into(),
        Op::Finish(i) if *i <= 999 => format!("完成 {i}"),
        Op::Delete(i) if *i <= 999 => format!("删除 {i}"),
        Op::Finish(_) => "完成".into(),
        Op::Delete(_) => "删除".into(),
    }
}

fn step_button(ui: &mut Ui, step: &Step, index: usize, view: &mut View, small: bool, height: f32) {
    let c = palette(ui.ctx());
    let active = view.step == index;
    let report = step.outcome.as_ref();
    let problem = report.is_some_and(|r| r.problem);
    let ok = report.is_some_and(|r| r.completed > index) && !problem;
    let first = report.and_then(|r| r.first) == Some(index);
    let panic = report.is_some_and(|r| r.end == End::Panic && r.completed == index);
    let missing = report
        .filter(|r| index >= r.completed)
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
        let label = format!("{}  {}", index + 1, step.short);
        let label = if let Some(status) = missing {
            format!("{label} · {status}")
        } else {
            label
        };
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
        let (r, response) = ui.allocate_exact_size(vec2(w, height), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &step.name));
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
            &step.name,
            FontId::proportional(14.),
            c.text,
        );
        text_painter.text(
            clip.left_center() + vec2(0., 10.),
            Align2::LEFT_CENTER,
            &step.call,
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
                r.missing
            }
        })
        .unwrap_or("操作预览");
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!("{}  ·  {status}\n{}", step.name, step.call));
    if view.reset_scroll && active {
        response.scroll_to_me(Some(Align::Center));
    }
    if response.clicked() {
        view.select(index, ui.input(|i| i.time));
    }
}

fn raw_output(ui: &mut Ui, view: &mut View, raw: &str, stale: bool) {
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
                ui.ctx().copy_text(raw.to_owned());
            }
        });
    });
    ScrollArea::vertical()
        .id_salt("raw-sequence-output")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                Label::new(txt(raw, 13., c.muted).monospace())
                    .wrap()
                    .selectable(true),
            );
        });
}
