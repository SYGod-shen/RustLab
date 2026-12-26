//! One frozen trajectory, two ways to inspect it. Only verified observations
//! can populate the right-hand column; an unexecuted step has no actual list.
use super::*;
use model::{Difference, List, Op, Titles, title};

pub(super) struct CodeFocus {
    pub step: usize,
    pub reset: bool,
    pub failure: Option<&'static str>,
}

pub(super) fn code_preview(ui: &mut Ui, code: &str, height: f32, focus: Option<CodeFocus>) {
    let c = palette(ui.ctx());
    Frame::new()
        .fill(c.editor)
        .corner_radius(9)
        .inner_margin(Margin::symmetric(11, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let height = (height - 16.).max(52.);
            let mut area = ScrollArea::vertical()
                .id_salt("regression-code")
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false]);
            if focus.as_ref().is_some_and(|f| f.reset) {
                area = area.vertical_scroll_offset(0.);
            }
            area.show(ui, |ui| {
                ui.set_width(ui.available_width() - 9.);
                let narrow = ui.available_width() < 730.;
                let font = if narrow { 12. } else { 13. };
                ui.spacing_mut().item_spacing.y = if narrow { 0. } else { 1. };
                let mut step = 0;
                for line in code.lines() {
                    if line.is_empty() {
                        ui.add_space(if narrow { 5. } else { 10. });
                        continue;
                    }
                    let text = line.trim_start();
                    if text.starts_with("// 第 ") {
                        step += 1;
                    }
                    let active = focus.as_ref().is_some_and(|f| f.step + 1 == step);
                    let failed = active
                        && focus
                            .as_ref()
                            .and_then(|f| f.failure)
                            .is_some_and(|prefix| text.starts_with(prefix));
                    let ink = if failed {
                        c.red
                    } else if text.starts_with("//") {
                        if active { c.accent } else { c.muted }
                    } else if text.starts_with("#[") {
                        c.gold
                    } else if text.starts_with("fn ") || text.starts_with("let ") {
                        c.blue
                    } else if text.starts_with("assert_eq!") {
                        c.accent
                    } else {
                        c.text
                    };
                    let mut content = txt(line, font, ink).monospace();
                    if failed {
                        content = content
                            .background_color(blend(c.editor, c.red, 0.14))
                            .strong();
                    }
                    let label = ui.add(Label::new(content).wrap().selectable(true));
                    if active
                        && step > 1
                        && text.starts_with("//")
                        && focus.as_ref().is_some_and(|f| f.reset)
                    {
                        label.scroll_to_me(Some(Align::Min));
                    }
                }
            });
        });
}

fn explain(
    op: &Op,
    before: &List,
    expected: &List,
    row: Option<&Row>,
    i: usize,
    diff: Option<Difference>,
) -> String {
    if let Some(r) = row {
        if r.status == Status::Failed && i > r.focus() {
            return format!(
                "第 {} 步的断言已失败，本步没有执行。这里只展示按题意推演的清单。",
                r.focus() + 1
            );
        }
        if r.status == Status::Panic && i > r.focus() {
            return format!("第 {} 步发生 panic，后续步骤没有执行。", r.focus() + 1);
        }
        if !r.status.reason().is_empty() && i >= r.focus() {
            return r.status.reason().into();
        }
        if let Some(d) = diff
            && let Some(a) = r.actual.get(i)
        {
            if d.length {
                return format!(
                    "apply 应返回 {}，实际返回 {}。第 {} 步的返回长度断言失败。",
                    expected.len(),
                    a.returned,
                    i + 1
                );
            }
            if d.titles != Titles::Same {
                if let Some((j, (want, got))) = expected
                    .iter()
                    .zip(&a.items)
                    .enumerate()
                    .find(|(_, (w, a))| w.0 != a.0)
                {
                    return format!(
                        "返回长度都是 {}。下标 {j} 应是「{}」，实际是「{}」。{}",
                        expected.len(),
                        title(&want.0),
                        title(&got.0),
                        if d.titles == Titles::Reordered && matches!(op, Op::Delete(_)) {
                            "删除后应保留原有顺序。"
                        } else {
                            "请核对任务标题。"
                        }
                    );
                }
                return format!(
                    "返回值符合预期，但清单应有 {} 项，实际有 {} 项。",
                    expected.len(),
                    a.items.len()
                );
            }
            if d.status
                && let Some((j, (want, _))) = expected
                    .iter()
                    .zip(&a.items)
                    .enumerate()
                    .find(|(_, (w, a))| w.1 != a.1)
            {
                let state = if want.1 { "已完成" } else { "待办" };
                return format!(
                    "下标 {j}「{}」应为{state}。{}",
                    title(&want.0),
                    if matches!(op, Op::Finish(_)) && before.get(j).is_some_and(|v| v.1) {
                        "再次完成同一项时，已经完成的任务应保持原状态。"
                    } else {
                        "核对这一步改变了哪项任务的状态。"
                    }
                );
            }
        }
    }
    match op {
        Op::Delete(index)
            if *index < before.len() && *index + 1 == before.len() && before.len() >= 3 =>
        {
            "删除末项时，remove 和 swap_remove 结果相同。改删第一项，再检查后面两项的顺序。".into()
        }
        Op::Delete(index) if *index < before.len() => {
            "删除后，后面的任务依次前移。即使返回长度相同，也要检查标题顺序。".into()
        }
        Op::Finish(index) if *index < before.len() => {
            "完成指定任务。再次完成时，已完成状态应保持不变。".into()
        }
        Op::Add(_) => "新任务以待办状态追加到末尾。允许重复标题和空标题。".into(),
        _ => "下标越界，清单应保持不变，返回原来的长度。".into(),
    }
}

fn verified(row: &Row) -> bool {
    matches!(row.status, Status::Passed | Status::Failed | Status::Panic)
}

fn step_tag(row: Option<&Row>, step: usize) -> &'static str {
    match row {
        None => "",
        Some(r) if r.status == Status::Waiting => "",
        Some(r) if r.status == Status::Failed && r.focus() == step => "失败",
        Some(r) if r.status == Status::Panic && r.focus() == step => "panic",
        Some(r) if verified(r) && step < r.actual.len() => "符合",
        Some(_) => "未验证",
    }
}

fn navigation(ui: &mut Ui, view: &mut View, test: &Test, row: Option<&Row>, small: bool) {
    let n = test.scene.steps.len();
    let replay = row.filter(|r| verified(r)).map_or(0, |r| r.actual.len());
    view.advance(ui, replay);
    let c = palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        ui.spacing_mut().button_padding = vec2(6., 3.);
        ui.spacing_mut().interact_size.y = if small { 23. } else { 27. };
        if n > 1 {
            view.arrows(ui, n);
        }
        if replay > 0 {
            view.playback(ui, replay);
        }
        ui.separator();
        ScrollArea::horizontal()
            .id_salt("regression-steps")
            .auto_shrink([false, true])
            .max_height(31.)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, op) in test.scene.steps.iter().enumerate() {
                        let tag = step_tag(row, i);
                        let active = view.step == i;
                        let color = match tag {
                            "失败" | "panic" => c.red,
                            "未验证" => c.muted,
                            "符合" => personal::good(c),
                            _ if active => c.accent,
                            _ => c.text,
                        };
                        let label = format!(
                            "{}  {}{}",
                            i + 1,
                            timeline::short_op(op),
                            if tag.is_empty() {
                                String::new()
                            } else {
                                format!(" · {tag}")
                            }
                        );
                        let button = ui
                            .add(
                                Button::new(txt(label, 13., color))
                                    .stroke(if active {
                                        Stroke::new(1.0_f32, color)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .fill(if active { c.selected } else { c.panel }),
                            )
                            .on_hover_text(format!("第 {} 步    {}", i + 1, op.code()));
                        if active && view.reset_scroll {
                            button.scroll_to_me(Some(Align::Center));
                        }
                        if button.clicked() {
                            view.select(i, ui.input(|i| i.time));
                        }
                    }
                });
            });
    });
}

pub(super) fn steps(
    ui: &mut Ui,
    view: &mut View,
    test: &Test,
    row: Option<&Row>,
    stale: bool,
    narrow: bool,
) {
    let c = palette(ui.ctx());
    let small = narrow || ui.available_width() < 691. || ui.available_height() < 250.;
    navigation(ui, view, test, row, small);
    let i = view.step;
    let step = i + 1;
    let expected = &test.expected[i];
    let op = &test.scene.steps[i];
    let prior = if i == 0 {
        &test.scene.initial
    } else {
        &test.expected[i - 1]
    };
    let actual = row.filter(|r| verified(r)).and_then(|r| r.actual.get(i));
    let diff = actual.map(|a| a.compare(expected));
    let tag = step_tag(row, i);
    let waiting = row.is_some_and(|r| r.status == Status::Waiting);
    let (heading, color) = if test.rule != RULE {
        (format!("第 {step} 步 · 待复核"), c.gold)
    } else if stale && row.is_some() {
        (format!("上次结果 · 第 {step} 步"), c.gold)
    } else if waiting {
        ("正在运行回归测试…".into(), c.accent)
    } else {
        match tag {
            "失败" => (format!("第 {step} 步断言失败"), c.red),
            "panic" => (format!("第 {step} 步发生 panic"), c.red),
            "符合" => (format!("第 {step} 步符合预期"), personal::good(c)),
            "未验证" => (format!("第 {step} 步 · 未验证"), c.gold),
            _ => (format!("第 {step} 步 · 预期"), c.text),
        }
    };
    let now = ui.input(|i| i.time);
    let progress = if motion_enabled(ui.ctx()) {
        view.started
            .map_or(1., |at| ((now - at) as f32 / 0.62).clamp(0., 1.))
    } else {
        1.
    };
    if progress < 1. {
        ui.ctx().request_repaint();
    } else {
        view.started = None;
    }
    let mut area = ScrollArea::vertical()
        .id_salt("regression-comparison")
        .auto_shrink([false, false])
        .min_scrolled_height(40.);
    if std::mem::take(&mut view.reset_scroll) {
        area = area.vertical_scroll_offset(0.);
    }
    area.show(ui, |ui| {
        ui.set_width(ui.available_width() - 9.);
        ui.spacing_mut().item_spacing.y = if small { 3. } else { 7. };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = if small { 6. } else { 9. };
            ui.label(txt(heading, if small { 15. } else { 17. }, color).strong());
            if let Some(diff) = diff {
                readout::verdict(ui, diff, small);
            }
            ui.add(Label::new(txt(op.code(), 13., c.muted).monospace()).truncate())
                .on_hover_text(op.code());
        });
        let hint = if test.rule != RULE {
            Status::Review.reason().into()
        } else if row.is_some_and(|r| r.status == Status::Passed)
            && !stale
            && i + 1 == test.scene.steps.len()
            && let [Op::Delete(index), Op::Finish(_)] = test.scene.steps.as_slice()
            && index.checked_add(1) == Some(test.scene.initial.len())
            && test.scene.initial.len() >= 3
            && test.scene.initial[1..]
                .windows(2)
                .any(|pair| pair[0] != pair[1])
        {
            "删除末项时，remove 和 swap_remove 结果相同。试试删除第一项，再检查剩余顺序。".into()
        } else {
            explain(op, prior, expected, row, i, diff)
        };
        ui.add(Label::new(txt(hint, if small { 13. } else { 14. }, c.muted)).wrap());
        let missing = if waiting {
            "正在运行…"
        } else if row.is_some() || test.rule != RULE {
            "未验证"
        } else {
            "未运行"
        };
        let panels = [
            states::Snapshot {
                label: if i == 0 {
                    "初始清单"
                } else if actual.is_some() {
                    "操作前"
                } else {
                    "预期操作前"
                },
                from: None,
                items: Some(prior),
                returned: None,
                compare: None,
                empty: "",
                ink: c.muted,
            },
            states::Snapshot {
                label: "保存的预期",
                from: Some(prior),
                items: Some(expected),
                returned: Some(expected.len()),
                compare: None,
                empty: "",
                ink: c.blue,
            },
            states::Snapshot {
                label: if stale {
                    "上次结果"
                } else {
                    "你的结果"
                },
                from: actual.map(|_| prior),
                items: actual.map(|a| &a.items),
                returned: actual.map(|a| a.returned),
                compare: Some(expected),
                empty: missing,
                ink: if diff.is_some_and(Difference::any) || tag == "panic" {
                    c.red
                } else if actual.is_some() {
                    personal::good(c)
                } else {
                    c.muted
                },
            },
        ];
        states::draw(ui, panels, progress, small);
    });
}
