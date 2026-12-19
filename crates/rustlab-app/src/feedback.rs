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
        let mut evidence = self.run.log.contains("rustlab_acceptance::");
        let passed = if let Some(spec) = &self.lesson().title_checks {
            let results = spec.results(&self.run.log);
            evidence = results.iter().any(|v| *v != Verdict::Unreported);
            let complete = results.iter().all(|v| *v == Verdict::Passed);
            if evidence {
                self.run.cases = results;
                self.run.tab = RESULTS;
                self.run.reset_scroll = true;
            }
            success && evidence && complete
        } else {
            success
                && self
                    .run
                    .log
                    .lines()
                    .any(|l| l.contains("rustlab_acceptance::") && l.trim_end().ends_with("ok"))
        };
        self.run.result = Some(passed);
        let repeated = self.current_progress().passed;
        let compile_error = self
            .run
            .diagnostics
            .iter()
            .any(|d| d.error && self.run.checked_sources.contains_key(&d.file));
        if passed || evidence || compile_error {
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
                if self.state.current == BORROWING && !repeated {
                    let date = self.db.local_date()?;
                    self.state
                        .practices
                        .entry(ARCHIVE.into())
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
        if !self.prog(BORROWING).passed {
            return;
        }
        let status = self.state.practices.get(ARCHIVE);
        let done = status.is_some_and(|p| p.progress.passed);
        let pending = status.is_some_and(|p| p.progress.visited && !done);
        if home {
            ui.ctx().request_repaint_after(Duration::from_secs(60));
            if !self
                .db
                .local_date()
                .ok()
                .is_some_and(|today| status.is_some_and(|p| p.due(&today)))
            {
                return;
            }
        }
        let colors = palette(ui.ctx());
        let label = if done {
            "再次复练"
        } else if pending {
            "继续复练"
        } else {
            "开始复练"
        };
        card(ui)
            .inner_margin(Margin::symmetric(13, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    pill(
                        ui,
                        if home {
                            "今日复练"
                        } else if done {
                            "复练已完成"
                        } else {
                            "换题复练"
                        },
                        colors.accent,
                    );
                    ui.label(txt("03-05   识别已归档任务", 15., colors.text).strong());
                    if secondary(ui, label).clicked() {
                        self.nav.send(Intent::Load(BORROWING, Mode::Practice));
                    }
                    if home && tab(ui, "今天跳过", false) {
                        self.attempt(|s| {
                            let today = s.db.local_date()?;
                            s.state
                                .practices
                                .entry(ARCHIVE.into())
                                .or_default()
                                .skipped_on = Some(today);
                            s.persist()?;
                            s.toast("已跳过今天的提醒，可从复习中心继续");
                            Ok(())
                        });
                    }
                });
            });
        ui.add_space(8.);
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
        let Some(spec) = self.lesson().title_checks.as_ref() else {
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
                } else if secondary(ui, "立即复练").clicked() {
                    next = Some(Intent::Load(BORROWING, Mode::Practice));
                }
            } else {
                focus = secondary(ui, "回到代码").clicked();
                tips = secondary(ui, "展开提示").clicked();
                raw = ui.link("原始输出").clicked();
            }
        });
        if !success {
            let text = match cases.iter().position(|v| *v != Verdict::Passed) {
                Some(i) => match cases[i] {
                    Verdict::Mismatch(_) if spec.cases[i].0.is_empty() => {
                        "空标题没有标签，应该返回 false。"
                    }
                    Verdict::Mismatch(true) if practice => {
                        "有 [归档] 就够了吗？看看标签后面还有没有文字。"
                    }
                    Verdict::Mismatch(false) if practice => {
                        "标题末尾正好是 [归档]，为什么没有被识别？"
                    }
                    Verdict::Mismatch(true) if spec.cases[i].0.contains("[紧急]") => {
                        "这条标题包含 [紧急]，但标记在开头吗？"
                    }
                    Verdict::Mismatch(true) => "这个标题没有 [紧急] 标记，为什么返回了 true？",
                    Verdict::Mismatch(false) => "标题开头就是 [紧急]，为什么没有被识别？",
                    Verdict::Failed => "用例执行失败，未取得返回值。请查看原始输出中的报错。",
                    _ => "没有收到完整的测试结果，请查看原始输出。",
                },
                None => "课程用例已通过，但仍有其他测试或构建错误。请查看原始输出。",
            };
            ui.label(txt(text, 14., colors.text));
        }
        let mut order: Vec<_> = (0..cases.len()).collect();
        order.sort_by_key(|&i| cases[i] == Verdict::Passed);
        let width = ui.available_width().min(720.);
        let compact = width < 465.;
        let cell = (width * 0.185).max(51.);
        let columns = [8., width - 3. * cell, width - 2. * cell, width - cell];
        // Reserve a single compact line per case, using identical column
        // origins for headers and values even at 120% zoom.
        ui.spacing_mut().item_spacing.y = 1.;
        let mut row = |texts: [&str; 4], status: Option<Color32>| {
            let height = if compact { 20. } else { 23. };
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
            for (col, value) in texts.iter().enumerate() {
                let x = rect.left() + columns[col];
                let right = rect.left() + columns.get(col + 1).copied().unwrap_or(width) - 3.;
                let clip = rect.with_min_x(x).with_max_x(right);
                let (font, color) = match (status, col) {
                    (None, _) => (FontId::proportional(12.), colors.muted),
                    (Some(_), 0) => (FontId::proportional(13.), colors.text),
                    (Some(_), 1) => (FontId::monospace(13.), colors.muted),
                    (Some(c), 2) => (FontId::monospace(13.), c),
                    (Some(c), _) => (FontId::proportional(13.), c),
                };
                ui.painter().with_clip_rect(clip).text(
                    pos2(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    value,
                    font,
                    color,
                );
            }
            if status.is_some() {
                response.on_hover_text(format!(
                    "{}    预期 {}    实际 {}",
                    texts[0], texts[1], texts[2]
                ));
            }
        };
        row(["输入", "预期", "实际", "结果"], None);
        for i in order {
            let (input, expected) = &spec.cases[i];
            let (actual, label, color) = match cases[i] {
                Verdict::Passed => (expected.to_string(), "通过", colors.accent),
                Verdict::Mismatch(value) => (value.to_string(), "不符", colors.red),
                Verdict::Failed => ("—".to_owned(), "异常", colors.red),
                Verdict::Unreported => ("—".to_owned(), "无结果", colors.muted),
            };
            let text = if input.is_empty() {
                "\"\"".to_owned()
            } else {
                input.clone()
            };
            row([&text, &expected.to_string(), &actual, label], Some(color));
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
