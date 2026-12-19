//! Course feedback uses one Cargo run. The UI never re-evaluates learner code.
use super::*;

pub(super) const RESULTS: u8 = 3;

pub(super) fn movement_title(trace: &runner::MoveTrace, end: usize) -> String {
    let name: String = trace
        .reused
        .source
        .chars()
        .skip(trace.reused.column - 1)
        .take(end.saturating_sub(trace.reused.column))
        .collect();
    if !name.is_empty()
        && name.chars().count() <= 24
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && trace
            .moved
            .source
            .chars()
            .skip(trace.moved.column - 1)
            .take(name.chars().count())
            .eq(name.chars())
    {
        format!("{name} 的所有权已转移，后面又用到了它。")
    } else {
        "值已经移走，后面的代码又用到了它。".into()
    }
}

impl App {
    pub(super) fn finish_test(&mut self, success: bool) -> Result<()> {
        let (passed, failed) = if let Some(spec) = &self.lesson().checks {
            let results = spec.results(&self.run.log);
            let complete = results.iter().all(|v| *v == Verdict::Passed);
            let failed = results
                .iter()
                .any(|v| matches!(v, Verdict::Mismatch(_) | Verdict::Failed));
            if results.iter().any(|v| *v != Verdict::Unreported) {
                self.run.cases = results;
                self.run.tab = RESULTS;
                self.run.reset_scroll = true;
            }
            (success && complete, failed)
        } else {
            let mut outcomes = self
                .run
                .log
                .lines()
                .filter(|l| l.starts_with("test rustlab_acceptance::"));
            let passed = success && outcomes.clone().any(|l| l.trim_end().ends_with(" ok"));
            (passed, outcomes.any(|l| l.trim_end().ends_with(" FAILED")))
        };
        self.run.result = Some(passed);
        let repeated = self.current_progress().passed;
        let compile_error = self
            .run
            .diagnostics
            .iter()
            .any(|d| d.error && self.run.checked_sources.contains_key(&d.file));
        if passed || failed || compile_error {
            self.current_progress().mark(passed);
        }
        if passed {
            self.db
                .snapshot(&self.work.key, "验收通过", &self.work.files)?;
            if self.mode == Mode::Practice {
                // The open result panel already confirms completion. A second
                // bottom toast would cover its last rows on a short display.
                if self.page != Page::Learn || !self.run.expanded {
                    self.toast("复练已完成，原题进度保持不变");
                }
            } else {
                if !repeated && let Some(&(key, _)) = self.practices.get(&self.state.current) {
                    let date = self.db.local_date()?;
                    self.state
                        .practices
                        .entry(key.into())
                        .or_default()
                        .assigned_on = Some(date);
                }
                self.celebrate(repeated);
            }
        } else if success {
            self.run
                .log
                .push_str("\n课程用例未完整执行，请检查测试配置。");
        }
        self.persist()
    }

    pub(super) fn practice_offer(&mut self, ui: &mut Ui, home: bool) {
        let today = if home {
            ui.ctx().request_repaint_after(Duration::from_secs(60));
            let Ok(today) = self.db.local_date() else {
                return;
            };
            Some(today)
        } else {
            None
        };
        let visible: Vec<_> = self
            .practices
            .iter()
            .filter_map(|(&idx, &(key, ref lesson))| {
                let status = self.state.practices.get(key);
                if !self.prog(idx).passed
                    || today
                        .as_deref()
                        .is_some_and(|day| !status.is_some_and(|p| p.due(day)))
                {
                    return None;
                }
                let done = status.is_some_and(|p| p.progress.passed);
                let label = if done {
                    "再次复练"
                } else if status.is_some_and(|p| p.progress.visited) {
                    "继续复练"
                } else {
                    "开始复练"
                };
                Some((idx, key, lesson, label, done))
            })
            .collect();
        if visible.is_empty() {
            return;
        }

        let colors = palette(ui.ctx());
        let mut skip = None;
        let mut start = None;
        let ids: Vec<_> = visible.iter().map(|row| row.0).collect();
        motion::reveal(ui, "practice-list", (home, ids), |ui| {
            card(ui)
                .inner_margin(Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.horizontal_wrapped(|ui| {
                        pill(
                            ui,
                            if home { "今日复练" } else { "换题复练" },
                            colors.accent,
                        );
                        caption(
                            ui,
                            if home {
                                "跳过后，仍可从复习中心打开。"
                            } else {
                                "独立保存草稿，不重复计算课程进度。"
                            },
                        );
                    });
                    for (idx, key, lesson, label, done) in visible {
                        ui.push_id(key, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(txt(lesson.id(), 13., colors.muted).monospace());
                                ui.label(txt(&lesson.title, 15., colors.text).strong());
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if home && tab(ui, "今天跳过", false) {
                                        skip = Some(key);
                                    }
                                    if secondary(ui, label).clicked() {
                                        start = Some(idx);
                                    }
                                    if done {
                                        pill(ui, "已完成", colors.blue);
                                    }
                                });
                            });
                        });
                    }
                });
        });
        ui.add_space(8.);
        if let Some(idx) = start {
            self.nav.send(Intent::Load(idx, Mode::Practice));
        }
        if let (Some(key), Some(day)) = (skip, today) {
            self.attempt(|s| {
                s.state.practices.entry(key.into()).or_default().skipped_on = Some(day);
                s.persist()
            });
        }
    }

    pub(super) fn sample_hint(&mut self, ui: &mut Ui) {
        section(ui, "01   谁还要使用标题？");
        caption(
            ui,
            "函数只检查标题是否为空，调用方之后还要打印它。能不能让函数只读一次标题？",
        );
        if self.hint == 0 && secondary(ui, "查看实现思路").clicked() {
            self.hint = 1;
        }
        if self.hint >= 1 {
            section(ui, "02   借用原来的字符串");
            caption(
                ui,
                "让函数接收字符串切片 &str，再在调用处借用 title。这样函数就不会拿走原来的 String。",
            );
            if self.hint == 1 && secondary(ui, "查看改法").clicked() {
                self.hint = 2;
            }
        }
        if self.hint == 2 {
            section(ui, "03   对照原始示例");
            for (label, line) in [
                ("修改参数类型", "fn is_valid_title(title: &str) -> bool {"),
                ("调用时传入引用", "if is_valid_title(&title) {"),
            ] {
                caption(ui, label);
                ui.add(
                    Label::new(
                        RichText::new(line)
                            .monospace()
                            .color(palette(ui.ctx()).blue),
                    )
                    .wrap(),
                );
            }
            caption(ui, "只改这两处，再按 Ctrl + Enter 验证。");
            if secondary(ui, "收起改法").clicked() {
                self.hint = 0;
            }
        }
    }

    pub(super) fn open_tip(&mut self) {
        self.wide = false;
        self.guide = 1;
        self.hint = 0;
    }

    pub(super) fn case_results(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        let Some(spec) = self.lesson().checks.as_ref() else {
            return;
        };
        let cases = &self.run.cases;
        let passed = cases.iter().filter(|v| **v == Verdict::Passed).count();
        let success = self.run.result == Some(true);
        let practice = self.mode == Mode::Practice;
        let stale = self.work.files != self.run.checked_sources;
        let mut tips = false;
        let mut focus = false;
        let mut raw = false;
        let mut next = None;
        ui.spacing_mut().item_spacing = vec2(8., 5.);
        ui.spacing_mut().button_padding = vec2(8., 4.);
        if stale {
            ui.label(txt(
                "代码已修改，下方是上次验收结果。请重新提交。",
                13.,
                colors.gold,
            ));
        }
        ui.horizontal_wrapped(|ui| {
            let status = if success { colors.accent } else { colors.gold };
            pill(ui, &format!("{passed} / {} 通过", cases.len()), status);
            if success {
                ui.label(
                    txt(
                        if practice {
                            "复练已完成"
                        } else {
                            "练习已通过"
                        },
                        15.,
                        colors.text,
                    )
                    .strong(),
                );
                if practice {
                    if secondary(ui, "继续学习").clicked() {
                        next = Some(Intent::Open(self.state.current));
                    }
                } else if self.practices.contains_key(&self.active_index())
                    && secondary(ui, "立即复练").clicked()
                {
                    next = Some(Intent::Load(self.active_index(), Mode::Practice));
                }
            } else {
                focus = secondary(ui, "回到代码").clicked();
                tips = secondary(ui, "展开提示").clicked();
                raw = ui.link("原始输出").clicked();
            }
        });
        if !success {
            let text = if let Some(i) = cases.iter().position(|v| matches!(v, Verdict::Mismatch(_)))
            {
                spec.cases[i].feedback(&cases[i])
            } else if cases.contains(&Verdict::Failed) {
                "用例执行异常，未取得可靠的返回值。请查看原始输出。"
            } else if cases.contains(&Verdict::Unreported) {
                "未收到完整的测试结果，请查看原始输出。"
            } else {
                "课程用例已通过，但仍有其他测试或构建错误。请查看原始输出。"
            };
            ui.label(txt(text, 14., colors.text));
        }
        let mut order: Vec<_> = (0..cases.len()).collect();
        order.sort_by_key(|&i| match cases[i] {
            Verdict::Mismatch(_) => 0,
            Verdict::Failed => 1,
            Verdict::Unreported => 2,
            Verdict::Passed => 3,
        });
        let width = ui.available_width().min(800.);
        let compact = width < 465.;
        let result = (width - if compact { 49. } else { 65. }).max(1.);
        let columns = [7., result * 0.4, result * 0.7, result];
        ui.spacing_mut().item_spacing.y = 1.;
        // Allocate by the tallest wrapped cell so Chinese and long Debug
        // representations never overlap another column or the next record.
        let mut row = |texts: [&str; 4], status: Option<Color32>| {
            let mut height: f32 = if compact { 21. } else { 23. };
            let cells: Vec<_> = texts
                .iter()
                .enumerate()
                .map(|(i, text)| {
                    let limit = columns.get(i + 1).copied().unwrap_or(width) - columns[i] - 5.;
                    let (font, color) = match (status, i) {
                        (None, _) => (FontId::proportional(12.), colors.muted),
                        (Some(_), 0) => (FontId::proportional(13.), colors.text),
                        (Some(_), 1) => (FontId::monospace(13.), colors.muted),
                        (Some(c), 2) => (FontId::monospace(13.), c),
                        (Some(c), _) => (FontId::proportional(13.), c),
                    };
                    let cell = ui
                        .painter()
                        .layout(text.to_string(), font, color, limit.max(1.));
                    height = height.max(cell.size().y + 5.);
                    (cell, color)
                })
                .collect();
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            if status == Some(colors.red) {
                ui.painter()
                    .rect_filled(rect, 4., colors.red.gamma_multiply(0.10));
                ui.painter()
                    .rect_filled(rect.with_max_x(rect.left() + 2.), 1., colors.red);
            } else if status.is_none() {
                ui.painter().rect_filled(rect, 4., colors.panel);
            } else if response.hovered() {
                ui.painter().rect_filled(rect, 4., colors.raised);
            }
            for (i, (cell, color)) in cells.into_iter().enumerate() {
                ui.painter()
                    .galley(pos2(rect.left() + columns[i], rect.top() + 2.), cell, color);
            }
            if status.is_some() {
                response.on_hover_text(format!(
                    "{}    预期 {}    实际 {}",
                    texts[0], texts[1], texts[2]
                ));
            }
        };
        let multiple = spec.cases.iter().any(|c| c.fields.len() > 1);
        row(
            [
                if multiple {
                    "输入 / 检查项"
                } else {
                    "输入"
                },
                "预期",
                "实际",
                "结果",
            ],
            None,
        );
        for i in order {
            let case = &spec.cases[i];
            for (j, field) in case.fields.iter().enumerate() {
                let (actual, label, color) = match &cases[i] {
                    Verdict::Passed => (field.expected.as_str(), "通过", colors.accent),
                    Verdict::Mismatch(values) => {
                        let field = &values[j];
                        if field.matched {
                            (field.value.as_str(), "通过", colors.accent)
                        } else {
                            (field.value.as_str(), "不符", colors.red)
                        }
                    }
                    Verdict::Failed => ("—", "异常", colors.red),
                    Verdict::Unreported => ("—", "无结果", colors.muted),
                };
                let text = if multiple {
                    format!("{} · {}", case.input, field.label)
                } else {
                    case.input.clone()
                };
                row([&text, &field.expected, actual, label], Some(color));
            }
        }
        if let Some(intent) = next {
            self.nav.send(intent);
        }
        if focus {
            self.comparison = None;
            self.attempt(|s| {
                if s.work.file != MAIN {
                    s.switch_file(MAIN.into())?;
                }
                s.work.editor.focus();
                Ok(())
            });
        }
        if tips {
            self.open_tip();
        }
        if raw {
            self.run.tab = 0;
        }
    }
}
