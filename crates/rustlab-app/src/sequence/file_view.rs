//! 05-10 shows two independent outcomes. An expected error may still
//! accompany a destructive write, so never infer file state from a return.
use super::*;
use files::{Difference, Observation, Report, Scenario, Snapshot};
use timeline::child;

mod evidence;

pub(super) fn operation(
    scene: Scenario,
    step: usize,
) -> (&'static str, &'static str, &'static str) {
    match (scene, step) {
        (Scenario::Corrupt, _) => ("尝试追加「丙」", "追加丙", "done = false"),
        (_, 0) => ("首次读取", "初读", "sync(…, None)"),
        (_, 1) => ("追加「甲」", "追加甲", "done = true"),
        (_, 2) => ("追加「乙」", "追加乙", "done = false"),
        _ => ("再次读取", "再读", "sync(…, None)"),
    }
}

pub(super) fn show(
    ui: &mut Ui,
    view: &mut View,
    scene: Scenario,
    report: Option<&Report>,
    pending: bool,
    stale: bool,
    small: bool,
) {
    let step = view.step;
    let actual = report.and_then(|r| r.actual.get(step));
    let diff = report.and_then(|r| r.differences.get(step)).copied();
    let c = palette(ui.ctx());
    let rect = ui.max_rect();
    let mut foot = rect;
    foot.min.y = foot.max.y - if small { 28. } else { 32. };
    let mut footer = child(ui, foot, "file-controls");
    footer.horizontal(|ui| {
        ui.spacing_mut().button_padding = vec2(7., 3.);
        ui.spacing_mut().interact_size.y = 26.;
        if actual.is_some()
            && tab_hint(
                ui,
                if view.file_detail {
                    "返回对照"
                } else {
                    "文件内容"
                },
                view.file_detail,
                "对照本次调用前后的 taskflow.json，不显示其他文件",
            )
        {
            view.file_detail = !view.file_detail;
            view.reset_scroll = true;
            view.next = None;
            view.remaining = None;
        }
        if let Some(r) = report {
            if !view.file_detail
                && tab(
                    ui,
                    if view.hint {
                        "收起提示"
                    } else {
                        "展开提示"
                    },
                    view.hint,
                )
            {
                view.hint = !view.hint;
                view.reset_scroll = true;
            }
            if tab(ui, "原始输出", false) {
                view.raw = true;
                view.next = None;
            }
            if let Some(first) = r.first
                && first != step
                && ui.link(format!("回到第 {} 步", first + 1)).clicked()
            {
                view.select(first, ui.input(|i| i.time));
            }
        }
        let note = if stale {
            "上次结果 · 代码已修改，请重新运行"
        } else if pending {
            "正在临时目录中运行…"
        } else if report.is_none() {
            "只使用临时样本。代码以当前用户权限执行，请只运行可信代码。"
        } else if report.is_some_and(Report::passed) {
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
    let mut content = child(ui, main, "file-observation");
    let mut area = ScrollArea::vertical()
        .id_salt("file-inspection")
        .auto_shrink([false, false])
        .min_scrolled_height(48.);
    if std::mem::take(&mut view.reset_scroll) {
        area = area.vertical_scroll_offset(0.);
    }
    if actual.is_none() {
        view.file_detail = false;
    }
    let progress = if motion_enabled(ui.ctx()) {
        view.started.map_or(1., |t| {
            ((ui.input(|i| i.time) - t) as f32 / 0.54).clamp(0., 1.)
        })
    } else {
        1.
    };
    if progress < 1. {
        ui.ctx().request_repaint();
    } else {
        view.started = None;
    }
    area.show(&mut content, |ui| {
        ui.set_width(ui.available_width() - 9.);
        ui.spacing_mut().item_spacing.y = if small { 3. } else { 8. };
        let (heading, color) = timeline::headline(c, step, report, pending, stale);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = if small { 6. } else { 10. };
            ui.label(txt(heading, if small { 15. } else { 18. }, color).strong());
            if let (Some(d), Some(obs)) = (diff, actual) {
                verdict(ui, scene, step, d, obs, small);
            } else {
                caption(ui, operation(scene, step).0);
            }
        });
        motion::reveal(ui, "file-mode", (step, view.file_detail, view.hint), |ui| {
            if let Some(obs) = actual
                && view.file_detail
            {
                evidence::detail(ui, obs, small);
                return;
            }
            let hint = guidance(scene, step, report, view.hint);
            ui.add(
                Label::new(txt(
                    hint,
                    if small { 13. } else { 14. },
                    if view.hint { c.accent } else { c.muted },
                ))
                .wrap(),
            );
            evidence::cards(ui, scene, step, report, pending, small, progress);
        });
        timeline::interruption(ui, report);
    });
}

fn verdict(
    ui: &mut Ui,
    scene: Scenario,
    step: usize,
    d: Difference,
    obs: &Observation,
    small: bool,
) {
    let c = palette(ui.ctx());
    let returned = match (scene, d.returned) {
        (Scenario::Corrupt, false) => "错误类型正确",
        (Scenario::Corrupt, true) => "未返回 InvalidData",
        (_, true) => "返回值不同",
        (_, false) => "返回正确",
    };
    let file = match (&obs.before, &obs.after) {
        (_, Snapshot::Unreadable(_)) | (Snapshot::Unreadable(_), _) => "无法核对文件",
        (Snapshot::Missing, Snapshot::Bytes(_)) if step == 0 => "意外创建文件",
        (Snapshot::Bytes(_), Snapshot::Missing) => "文件被删除",
        (_, Snapshot::Missing) if d.file => "文件未保存",
        _ if scene == Scenario::Corrupt => {
            if d.file {
                "原文件被改写"
            } else {
                "原字节保留"
            }
        }
        _ if step == 3 && obs.before != obs.after => "只读时改写文件",
        _ if d.file => "文件内容不同",
        _ if step == 0 => "未创建文件",
        _ if step == 3 => "文件未变",
        _ => "文件正确",
    };
    for (label, bad) in [(returned, d.returned), (file, d.file)] {
        let color = if bad { c.red } else { c.blue };
        if small {
            ui.label(txt(label, 12., color));
        } else {
            pill(ui, label, color);
        }
    }
}

fn guidance(scene: Scenario, step: usize, report: Option<&Report>, hint: bool) -> &'static str {
    let diff = report.and_then(|r| r.differences.get(step));
    let actual = report.and_then(|r| r.actual.get(step));
    if report.is_some() && actual.is_none() {
        return "这一步没有完整记录。下方只列出能够核实的内容和预期结果。";
    }
    if scene == Scenario::Corrupt {
        if hint {
            return "仅在文件不存在时从空清单开始。解析出错就返回 InvalidData，写入应放在解析成功之后。";
        }
        return match diff {
            Some(d) if !d.returned && d.file => {
                "错误类型正确。打开「文件内容」，检查返回错误前原文件发生了什么。"
            }
            Some(d) if d.returned && !d.file => {
                "文件得到了保留。解析损坏的 JSON 应返回哪种 I/O 错误？"
            }
            Some(d) if !d.any() => "追加已中止，损坏的 JSON 逐字节保留，可以留给用户恢复。",
            _ => "向损坏的 JSON 追加「丙」，应返回 InvalidData，并保留原文件的每个字节。",
        };
    }
    if hint {
        return match step {
            0 => "读取时区分 NotFound 和其他错误。收到 None 时直接返回清单，不调用写入。",
            1 | 2 => "先读入原清单，再追加并保存整份清单。检查顺序与 done 字段是否保留。",
            _ => "重新从同一路径读取 JSON。只读操作不应重新序列化或改写文件。",
        };
    }
    if let Some(d) = diff {
        if !d.returned && d.file {
            return "返回值符合预期。打开「文件内容」，检查本次调用在磁盘上留下了什么。";
        }
        if d.returned && !d.file {
            return "文件符合预期。对照返回值，检查标题、顺序和完成状态。";
        }
    }
    match step {
        0 => "文件还不存在。首次只读应返回空清单，磁盘上不应出现新文件。",
        1 => "追加已完成的「甲」，返回的清单和写入的 JSON 应包含相同的任务。",
        2 => "追加待办「乙」，保留前面的「甲」和它的完成状态。",
        _ => "在同一进程中再次读取，确认能找回两项任务，文件内容保持不变。",
    }
}
