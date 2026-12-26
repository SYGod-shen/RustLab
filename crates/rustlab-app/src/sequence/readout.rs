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
        let (heading, ink) = timeline::headline(c, step, report, pending, stale);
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
        let hint = reasoning(
            op,
            prior,
            wanted,
            before,
            diff,
            report.filter(|_| !stale),
            view,
        );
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
        timeline::interruption(ui, report);
    });
}

pub(super) fn verdict(ui: &mut Ui, d: Difference, small: bool) {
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
    // A passing run opens on its last step, often Finish(0) rather than the
    // deletion. Offer the challenge there, but only when it has an answer.
    if let Some(r) = report
        && r.passed()
        && view.step == r.focus()
        && let [Op::Delete(i)] | [Op::Delete(i), Op::Finish(_)] = r.scenario.steps.as_slice()
        && i.checked_add(1) == Some(r.scenario.initial.len())
        && r.scenario.initial[1..].windows(2).any(|w| w[0] != w[1])
    {
        return if hint {
            "试着删除后面还有两项的任务。末项补位时，哪一项会跳到前面？".into()
        } else {
            "小挑战 · 只改一个下标，让保序删除和末项补位产生不同的清单。你会删除哪一项？".into()
        };
    }
    if let Op::Finish(i) = op
        && let Some((name, _)) = prior.get(*i)
        && let Some((other, done)) = actual_before.and_then(|v| v.get(*i))
        && name != other
    {
        if hint {
            return format!("先回到上一步，核对任务顺序。下标 {i} 在两份清单中已指向不同的任务。");
        }
        let changed = !done
            && report
                .and_then(|r| r.actual.get(view.step))
                .and_then(|a| a.items.get(*i))
                .is_some_and(|(s, completed)| s == other && *completed);
        let action = if changed {
            format!("实际完成了「{}」", title(other))
        } else {
            format!("实际下标 {i} 指向「{}」", title(other))
        };
        return format!(
            "预期完成「{}」，{action}。先检查上一步的顺序。",
            title(name)
        );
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
            if hint {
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

#[cfg(test)]
mod tests {
    use super::*;
    use model::Observation;

    fn second_step(report: &Report, hint: bool) -> String {
        reasoning(
            &report.scenario.steps[1],
            &report.expected[0],
            &report.expected[1],
            report.before(1),
            Some(report.differences[1]),
            Some(report),
            &View {
                step: 1,
                hint,
                ..Default::default()
            },
        )
    }

    #[test]
    fn passing_last_delete_offers_a_solvable_challenge_at_the_landing_step() {
        let mut scene = presets()[1].clone();
        scene.steps[0] = Op::Delete(2);
        let run = |s: &Scenario| {
            let actual = s
                .expected()
                .into_iter()
                .map(|items| Observation {
                    returned: items.len(),
                    items,
                })
                .collect();
            Report::new(s.clone(), actual, End::Complete)
        };
        let report = run(&scene);
        assert_eq!(report.focus(), 1);
        assert!(second_step(&report, false).contains("只改一个下标"));
        assert!(second_step(&report, true).contains("后面还有两项"));
        scene.initial[2] = scene.initial[1].clone();
        assert!(!second_step(&run(&scene), false).contains("小挑战"));
    }

    #[test]
    fn only_claim_a_task_was_completed_if_it_was_observed() {
        let run = |done| {
            let actual = [false, done].map(|flag| Observation {
                returned: 2,
                items: vec![("丙".into(), flag), ("乙".into(), false)],
            });
            Report::new(presets()[1].clone(), actual.into(), End::Complete)
        };
        assert!(second_step(&run(true), false).contains("预期完成「乙」，实际完成了「丙」"));
        assert!(second_step(&run(false), false).contains("实际下标 0 指向「丙」"));
    }
}
