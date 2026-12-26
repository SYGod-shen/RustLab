//! The console links only compiler-provided positions from the current
//! snapshot. Keep the original compiler output available for every fallback.
use super::*;
use runner::{Conflict, Site, Trace};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Details {
    #[default]
    First,
    Open(usize),
    Closed,
}

struct Explanation<'a> {
    title: String,
    links: Vec<(&'static str, &'a Site, bool)>,
    demo: Option<(&'static str, usize)>,
    hint: bool,
}

impl App {
    fn explanation<'a>(&self, trace: &'a Trace, end: usize) -> Explanation<'a> {
        match trace {
            Trace::Move(m) => {
                let mut links = Vec::new();
                if let Some(site) = &m.binding {
                    links.push(("创建", site, false));
                }
                links.extend([("移走", &m.moved, false), ("再次使用", &m.reused, true)]);
                Explanation {
                    title: feedback::movement_title(m, end),
                    links,
                    demo: Some(("看移动演示", 1)),
                    hint: self.active_index() == BORROWING && self.mode == Mode::Sample,
                }
            }
            Trace::Borrow {
                kind,
                first,
                conflict,
                later,
            } => {
                let clear = self.mode == Mode::Task
                    && self.active_index() == CLEAR_TITLE
                    && *kind == Conflict::SharedThenMutable;
                let (title, left, middle) = match kind {
                    Conflict::SharedThenMutable => (
                        if clear {
                            "共享借用仍在使用。清空之前，能不能只把长度保存下来？"
                        } else {
                            "后面还要读取共享引用，这时不能再可变借用。"
                        },
                        "共享借用",
                        "可变冲突",
                    ),
                    Conflict::MutableThenShared => (
                        "可变引用后面仍要使用，这时不能再共享借用。",
                        "可变借用",
                        "共享冲突",
                    ),
                    Conflict::TwoMutable => (
                        "第一个可变引用还要使用，第二个可变借用与它重叠。",
                        "首次借用",
                        "再次借用",
                    ),
                };
                Explanation {
                    title: title.into(),
                    links: vec![
                        (left, first, false),
                        (middle, conflict, true),
                        ("后续使用", later, false),
                    ],
                    demo: Some(("看借用演示", 3)),
                    hint: clear,
                }
            }
            Trace::Types {
                origin,
                value,
                expected,
                found,
            } => {
                let mut links = Vec::new();
                if let Some(site) = origin {
                    links.push(("类型要求", site, false));
                }
                links.push(("实际值", value, true));
                Explanation {
                    title: format!("这里需要 {expected}，实际得到的是 {found}。"),
                    links,
                    demo: None,
                    hint: false,
                }
            }
        }
    }

    pub(super) fn diagnostic_panel(&mut self, ui: &mut Ui) {
        if self.run.diagnostics.is_empty() {
            caption(ui, "暂无编译诊断。");
            return;
        }
        let colors = palette(ui.ctx());
        let mut jump = None;
        let mut change = None;
        let mut tip = false;
        let mut raw = false;
        let mut demo = None;
        let stale = self.run.checked_sources != self.work.files;
        let mut order: Vec<_> = self.run.diagnostics.iter().enumerate().collect();
        order.sort_by_key(|(_, d)| !d.error);
        ui.spacing_mut().item_spacing.y = 5.;
        for (rank, (index, problem)) in order.into_iter().enumerate() {
            let Problem {
                file,
                line,
                column,
                code,
                message,
                error,
                ..
            } = problem;
            let expanded = match self.run.details {
                Details::First => rank == 0,
                Details::Open(selected) => selected == index,
                Details::Closed => false,
            };
            let source = self.run.checked_sources.get(file);
            let harness = matches!(
                self.run.last_action,
                Some(
                    Action::Test
                        | Action::Sequence
                        | Action::TryCase
                        | Action::Batch
                        | Action::Regression { .. }
                )
            ) && file == MAIN
                && source.is_some_and(|s| *line > s.lines().count());
            let trace = self.run.traces.get(&index).filter(|_| !stale && !harness);
            ui.push_id(index, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.;
                    pill(
                        ui,
                        if code.is_empty() { "诊断" } else { code },
                        if *error { colors.red } else { colors.gold },
                    );
                    let here = format!("{file}:{line}:{column}");
                    if source.is_some() && stale {
                        caption(ui, "源码已修改，请重新检查");
                    } else if harness {
                        caption(
                            ui,
                            if matches!(self.run.last_action, Some(Action::TryCase | Action::Batch))
                            {
                                "个人测试调用中，请核对 matches 的函数名和签名"
                            } else if matches!(
                                self.run.last_action,
                                Some(Action::Regression { .. })
                            ) {
                                "回归测试调用中，请核对 apply 和 Command 的定义"
                            } else if self.run.last_action == Some(Action::Sequence) {
                                "自测调用中，请核对 apply 的函数名和签名"
                            } else {
                                "验收用例中，请核对函数名和签名"
                            },
                        );
                    } else if source.is_some() {
                        if ui.link(&here).on_hover_text("跳转到代码行").clicked() {
                            jump = Some((file.clone(), *line, *column, *error));
                        }
                    } else {
                        caption(ui, here);
                    }
                    if self.run.diagnostics.len() > 1
                        && ui
                            .link(if expanded {
                                "收起详情"
                            } else {
                                "展开详情"
                            })
                            .clicked()
                    {
                        change = Some(if expanded {
                            Details::Closed
                        } else {
                            Details::Open(index)
                        });
                    }
                    if expanded {
                        raw |= ui.link("原始输出").clicked();
                    }
                });
                if !expanded {
                    return;
                }
                if let Some(trace) = trace {
                    let details = self.explanation(trace, problem.end_column);
                    ui.add(Label::new(txt(details.title, 14., colors.text).strong()).wrap());
                    ui.horizontal_wrapped(|ui| {
                        let arrows = ui.available_width() >= 460.;
                        ui.spacing_mut().item_spacing.x = 5.;
                        ui.spacing_mut().button_padding = vec2(6., 4.);
                        for (i, (label, site, primary)) in details.links.iter().enumerate() {
                            if arrows && i > 0 && ui.available_width() > 155. {
                                caption(ui, "→");
                            }
                            let text = format!("{label} · 第 {} 行", site.line);
                            let active = self.work.file == *file
                                && self.work.editor.location() == (site.line, site.column);
                            let clicked = if active {
                                tab_hint(ui, &text, true, site.source.trim())
                            } else {
                                secondary(ui, &text)
                                    .on_hover_text(site.source.trim())
                                    .clicked()
                            };
                            if clicked {
                                jump = Some((file.clone(), site.line, site.column, *primary));
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if let Some((title, topic)) = details.demo
                            && ui
                                .link(title)
                                .on_hover_text("打开实验室预设示例，后退可返回这里")
                                .clicked()
                        {
                            demo = Some(topic);
                        }
                        if details.hint {
                            tip |= ui.link("给我一点提示").clicked();
                        }
                        ui.add(Label::new(txt(message, 13., colors.muted)).wrap());
                    });
                } else {
                    ui.add(Label::new(txt(message, 14., colors.gold)).wrap());
                    if harness && let Some(spec) = &self.lesson().checks {
                        ui.add(
                            Label::new(
                                RichText::new(format!("{}   {}", spec.function, spec.signature))
                                    .monospace(),
                            )
                            .wrap(),
                        );
                    } else {
                        ui.label(txt(workspace::explain(code), 14., colors.text));
                    }
                }
            });
            ui.separator();
        }
        if let Some(details) = change {
            self.run.details = details;
        }
        if let Some(topic) = demo {
            self.nav.send(Intent::Demonstrate(topic));
        }
        if raw {
            self.run.tab = 0;
        }
        if tip {
            self.open_tip();
        }
        if let Some((file, row, col, error)) = jump
            && self.work.files.contains_key(&file)
        {
            self.attempt(|s| {
                s.comparison = None;
                if s.work.file != file {
                    s.switch_file(file)?;
                }
                s.work.editor.focus();
                s.work.editor.jump_diagnostic(row, col, error);
                Ok(())
            });
        }
    }
}
