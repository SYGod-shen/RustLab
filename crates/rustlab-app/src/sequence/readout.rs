use super::*;
use model::{Difference, List, Op, Titles, title};
use timeline::child;

pub(super) fn show(
    ui: &mut Ui,
    view: &mut View,
    scene: &Scenario,
    report: Option<&Report>,
    pending: bool,
    stale: bool,
    small: bool,
) {
    let step = view.step;
    let op = &scene.steps[step];
    let c = palette(ui.ctx());
    let preview;
    let expected = if let Some(r) = report {
        &r.expected
    } else {
        preview = scene.expected();
        &preview
    };
    let wanted = &expected[step];
    let prior = if step == 0 {
        &scene.initial
    } else {
        &expected[step - 1]
    };
    let before = match report {
        Some(r) => r.before(step),
        None => Some(prior),
    };
    let actual = report.and_then(|r| r.actual.get(step));
    let diff = report.and_then(|r| r.differences.get(step)).copied();
    let rect = ui.max_rect();
    let now = ui.input(|i| i.time);
    let progress = if motion_enabled(ui.ctx()) {
        view.started
            .map_or(1., |t| ((now - t) as f32 / 0.62).clamp(0., 1.))
    } else {
        1.
    };
    if progress < 1. {
        ui.ctx().request_repaint();
    } else {
        view.started = None;
    }
    let mut foot = rect;
    foot.min.y = foot.max.y - if small { 28. } else { 32. };
    let mut footer = child(ui, foot, "sequence-bottom");
    footer.horizontal(|ui| {
        ui.spacing_mut().button_padding = vec2(7., 3.);
        ui.spacing_mut().interact_size.y = 26.;
        if report.is_some() {
            if tab(
                ui,
                if view.hint {
                    "收起提示"
                } else {
                    "展开提示"
                },
                view.hint,
            ) {
                view.hint = !view.hint;
                view.reset_scroll = true;
            }
            if tab(ui, "原始输出", false) {
                view.raw = true;
                view.next = None;
            }
            if let Some(first) = report.and_then(|r| r.first)
                && first != step
                && ui.link(format!("回到第 {} 步", first + 1)).clicked()
            {
                view.select(first, now);
            }
        }
        let note = if stale && report.is_none() {
            "操作已修改，请重新运行。可切换到上次结果对照。"
        } else if stale {
            "上次结果 · 代码或操作已修改，请重新运行"
        } else if pending {
            "正在本机运行当前代码，请稍候…"
        } else if report.is_none() {
            "下标从 0 开始，越界不变。重复完成不取消，删除后保持顺序。只运行可信代码。"
        } else if report.is_some_and(|r| r.passed()) {
            "自测不计分，可换一组操作或提交验收"
        } else {
            "逐步查看同一次运行的记录"
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                Label::new(txt(
                    note,
                    if small { 12. } else { 13. },
                    if stale { c.gold } else { c.muted },
                ))
                .truncate(),
            )
            .on_hover_text(note);
        });
    });
    let mut main = rect;
    main.max.y = foot.min.y - 4.;
    let mut content = child(ui, main, "sequence-reading");
    let mut scroll = ScrollArea::vertical()
        .id_salt("comparison")
        .auto_shrink([false, false])
        .min_scrolled_height(48.);
    if std::mem::take(&mut view.reset_scroll) {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    scroll.show(&mut content, |ui| {
        ui.set_width(ui.available_width() - 9.);
        ui.spacing_mut().item_spacing.y = if small { 3. } else { 9. };
        let (heading, ink) = headline(c, step, report, pending, stale);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = if small { 6. } else { 10. };
            ui.label(txt(heading, if small { 15. } else { 18. }, ink).strong());
            if let Some(diff) = diff {
                verdict(ui, diff, small);
            } else {
                let code = op.code();
                ui.add(Label::new(txt(&code, 13., c.muted).monospace()).truncate())
                    .on_hover_text(code);
            }
        });
        let hint = reasoning(op, prior, wanted, before, diff, report, view);
        motion::reveal(ui, "sequence-guidance", (step, view.hint), |ui| {
            ui.add(
                Label::new(txt(
                    hint,
                    if small { 13. } else { 14. },
                    if view.hint { c.accent } else { c.muted },
                ))
                .wrap(),
            );
        });
        let unavailable = if pending {
            "正在运行…"
        } else {
            report.map_or("运行后在这里对照", |r| r.missing(step))
        };
        let panels = [
            states::Snapshot {
                label: if step == 0 {
                    "初始清单"
                } else if report.is_some() {
                    "实际操作前"
                } else {
                    "预计操作前"
                },
                from: None,
                items: before,
                returned: None,
                compare: None,
                empty: "无上一步记录",
                ink: c.muted,
            },
            states::Snapshot {
                label: "预期结果",
                from: Some(prior),
                items: Some(wanted),
                returned: Some(wanted.len()),
                compare: None,
                empty: "",
                ink: c.blue,
            },
            states::Snapshot {
                label: "你的结果",
                from: before,
                items: actual.map(|a| &a.items),
                returned: actual.map(|a| a.returned),
                compare: Some(wanted),
                empty: unavailable,
                ink: if diff.is_some_and(Difference::any)
                    || report.is_some_and(|r| r.end == End::Panic && step == r.actual.len())
                {
                    c.red
                } else {
                    c.accent
                },
            },
        ];
        states::draw(ui, panels, progress, small);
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
    });
}

fn headline(
    c: Palette,
    step: usize,
    report: Option<&Report>,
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

fn verdict(ui: &mut Ui, d: Difference, small: bool) {
    let c = palette(ui.ctx());
    let titles = match d.titles {
        Titles::Same => "顺序正确",
        Titles::Reordered => "顺序不同",
        Titles::Different => "清单内容不同",
    };
    let status = match (d.titles, d.status) {
        (Titles::Different, _) => ("状态无法对应", c.muted),
        (_, true) => ("完成状态不同", c.red),
        _ => ("状态正确", c.blue),
    };
    for (label, ink) in [
        if d.length {
            ("返回长度不同", c.red)
        } else {
            ("长度正确", c.blue)
        },
        (
            titles,
            if d.titles != Titles::Same {
                c.red
            } else {
                c.blue
            },
        ),
        status,
    ] {
        if small {
            ui.label(txt(label, 12., ink));
        } else {
            pill(ui, label, ink);
        }
    }
}

fn reasoning(
    op: &Op,
    prior: &List,
    expected: &List,
    actual_before: Option<&List>,
    diff: Option<Difference>,
    report: Option<&Report>,
    view: &View,
) -> String {
    let hint = view.hint;
    if diff.is_some_and(|d| d.length) && hint {
        return "检查 apply 返回的是操作前还是操作后的长度。清单内容和返回值需要分别核对。".into();
    }
    match op {
        Op::Finish(i) if prior.get(*i).is_some_and(|t| t.1) => {
            let name = title(&prior[*i].0);
            if hint {
                format!("完成操作只会把「{name}」设为已完成。取反会让已完成的任务重新变成待办。")
            } else {
                format!("「{name}」已经完成了。再完成一次，它应该回到待办吗？")
            }
        }
        Op::Finish(i) if *i < prior.len() => {
            let name = title(&prior[*i].0);
            if let Some(t) = actual_before.and_then(|v| v.get(*i))
                && t.0 != prior[*i].0
            {
                format!(
                    "预期完成「{name}」，你的下标 {i} 指向「{}」。先检查上一步的顺序。",
                    title(&t.0)
                )
            } else if hint {
                format!("找到下标 {i} 对应的任务，只更改它的完成状态，长度和标题都应保持不变。")
            } else {
                format!(
                    "下标 {i} 对应「{name}」。完成后，清单还应该有 {} 项。",
                    expected.len()
                )
            }
        }
        Op::Delete(i) if *i < prior.len() => {
            if hint {
                "删除后，后面的任务应依次前移。若用最后一项填补空位，剩余任务的顺序可能被打乱。"
                    .into()
            } else if prior.len() >= 3
                && *i + 1 == prior.len()
                && report.is_some_and(|r| r.passed())
            {
                "只改一个下标，让保序删除和末项补位产生不同的清单。你会删除哪一项？".into()
            } else if let Some(next) = expected.get(*i) {
                format!(
                    "删除「{}」后，「{}」应移到下标 {i}。检查留下来的任务是否仍按原顺序排列。",
                    title(&prior[*i].0),
                    title(&next.0)
                )
            } else {
                "删除最后一项后，其余任务的下标应保持不变。".into()
            }
        }
        Op::Add(s) if hint => format!(
            "把「{}」追加到末尾，初始状态为待办。即使标题相同，也应保留每一项。",
            title(s)
        ),
        Op::Add(_) if view.step == 0 && prior.is_empty() => {
            "从空清单开始。每一步都沿用上一步的清单，观察标题、顺序和完成状态。".into()
        }
        Op::Add(s) => format!(
            "添加「{}」后，应在下标 {} 看到一项新的待办。",
            title(s),
            prior.len()
        ),
        _ => "这个下标越界了。清单应保持不变，仍然返回原来的长度。".into(),
    }
}
