use super::*;
use dialog::Mode as EditMode;

#[derive(Default)]
enum ActionOnClick {
    #[default]
    None,
    Sequence,
    Capture,
    Code,
    Run(bool),
    Stop,
    Edit(EditMode),
    Move(isize),
    Diagnostics,
    CopyFile,
    Copied,
}

impl App {
    pub(in crate::sequence) fn regression_panel(&mut self, ui: &mut Ui) {
        let mut click = ActionOnClick::None;
        let small = ui.available_width() < 900. || ui.available_height() < 325.;
        let busy = self.run.job.is_some();
        let lib = &mut self.run.sequence.regression;
        let diagnostics = matches!(self.run.last_action, Some(Action::Regression { .. }))
            && !self.run.diagnostics.is_empty()
            && self.run.checked_sources == self.work.files;
        if small {
            ui.spacing_mut().button_padding = vec2(6., 3.);
            ui.spacing_mut().item_spacing = vec2(4., 3.);
            ui.spacing_mut().interact_size.y = 24.;
        }
        lib.header(ui, small, &mut click);
        ui.separator();
        let mut rect = ui.available_rect_before_wrap();
        let mut bottom = rect;
        bottom.min.y = bottom.max.y - 36.;
        rect.max.y = bottom.top() - if small { 5. } else { 9. };
        ui.painter().hline(
            rect.x_range(),
            bottom.top() - 3.,
            Stroke::new(1.0_f32, palette(ui.ctx()).line),
        );
        let mut body = timeline::child(ui, rect, "regressions");
        motion::reveal(&mut body, "regression-tab", lib.page, |ui| {
            lib.body(ui, &self.work.files, small, &mut click);
        });
        let mut footer = timeline::child(ui, bottom, "regression-footer");
        lib.footer(
            &mut footer,
            busy,
            self.run.stopping,
            diagnostics,
            &mut click,
        );
        match click {
            ActionOnClick::None => {}
            ActionOnClick::Sequence => self.open_sequence(),
            ActionOnClick::Code => self.back_to_code(),
            ActionOnClick::Capture => self.capture_regression(),
            ActionOnClick::Edit(mode) => self.edit_regression(mode),
            ActionOnClick::Run(selected) => self.launch(Action::Regression { selected }),
            ActionOnClick::Stop => self.stop_job(),
            ActionOnClick::Diagnostics => {
                lib.pause();
                self.run.tab = 1;
                self.run.reset_scroll = true;
            }
            ActionOnClick::Move(by) => self.attempt(|s| {
                let lib = &mut s.run.sequence.regression;
                let id = lib.selected.context("请先选择一条回归测试")?;
                let mut next = lib.book.data.clone();
                next.move_by(id, by)?;
                lib.book.commit(&s.db.root, next)?;
                lib.scroll = true;
                Ok(())
            }),
            ActionOnClick::CopyFile => self.attempt(|s| {
                let lib = &mut s.run.sequence.regression;
                let path = lib.book.data.copy_to(&s.db.root)?;
                lib.copied = Some(path);
                Ok(())
            }),
            ActionOnClick::Copied => {
                if let Some(test) = lib.picked() {
                    ui.ctx().copy_text(test.code(&self.work.files[MAIN]));
                    self.toast("已复制完整 Rust 测试");
                }
            }
        }
    }
}

impl Status {
    fn badge(self, c: Palette) -> (&'static str, Color32) {
        match self {
            Self::Passed => ("通过", personal::good(c)),
            Self::Failed => ("未通过", c.red),
            Self::Review => ("待复核", c.gold),
            Self::Waiting => ("等待中", c.muted),
            _ => ("未验证", c.gold),
        }
    }
}

impl Library {
    fn header(&mut self, ui: &mut Ui, small: bool, click: &mut ActionOnClick) {
        let c = palette(ui.ctx());
        ui.horizontal(|ui| {
            if !small {
                ui.label(txt("#[test]", 16., c.accent).monospace().strong());
                ui.label(txt("回归测试", 17., c.text).strong());
            }
            pill(ui, "不计分", c.accent);
            if secondary(ui, "← 连续自测")
                .on_hover_text("回到原场景和逐步记录")
                .clicked()
            {
                *click = ActionOnClick::Sequence;
            }
            ui.separator();
            let list = format!("我的测试 {}", self.count());
            for (page, label, enabled) in [
                (Page::Steps, list.as_str(), true),
                (Page::Rust, "Rust 代码", self.picked().is_some()),
                (Page::Output, "原始输出", !self.batch.rows.is_empty()),
            ] {
                if ui
                    .add_enabled_ui(enabled, |ui| tab(ui, label, self.page == page))
                    .inner
                    && page != self.page
                {
                    self.pause();
                    self.page = page;
                    self.view.reset_scroll = true;
                    self.scroll = true;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab_hint(ui, "回到代码", false, "恢复编辑焦点，修好后按 F8 重跑")
                {
                    *click = ActionOnClick::Code;
                }
                if self.picked().is_some()
                    && secondary(ui, "复制 Rust 测试")
                        .on_hover_text("复制选中测试的完整函数，不改写练习")
                        .clicked()
                {
                    *click = ActionOnClick::Copied;
                }
            });
        });
    }

    fn footer(
        &self,
        ui: &mut Ui,
        busy: bool,
        stopping: bool,
        diagnostics: bool,
        click: &mut ActionOnClick,
    ) {
        let c = palette(ui.ctx());
        ui.horizontal_centered(|ui| {
            if let Some(item) = self.picked() {
                let index = self.book.data.position(item.id).unwrap_or_default();
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        if tab(ui, "改名", false) {
                            *click = ActionOnClick::Edit(EditMode::Rename);
                        }
                        for (can, name, by) in [
                            (index > 0, "上移", -1),
                            (index + 1 < self.count(), "下移", 1),
                        ] {
                            if ui.add_enabled_ui(can, |ui| tab(ui, name, false)).inner {
                                *click = ActionOnClick::Move(by);
                            }
                        }
                        if tab(ui, "删除测试", false) {
                            *click = ActionOnClick::Edit(EditMode::Delete);
                        }
                        if item.rule != RULE && secondary(ui, "复核预期").clicked() {
                            *click = ActionOnClick::Edit(EditMode::Review);
                        }
                    });
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.batch.pending.is_some() {
                    let name = if stopping {
                        "正在停止"
                    } else {
                        "停止测试"
                    };
                    if ui
                        .add_enabled(!stopping, Button::new(txt(name, 14., c.red)))
                        .clicked()
                    {
                        *click = ActionOnClick::Stop;
                    }
                    activity(ui);
                    return;
                }
                if self.count() == 0 {
                    if ui
                        .add_enabled_ui(!busy, |ui| primary(ui, "保存为回归测试"))
                        .inner
                    {
                        *click = ActionOnClick::Capture;
                    }
                    return;
                }
                let all = ui.add_enabled_ui(
                    !busy && self.book.data.tests.iter().any(|t| t.rule == RULE),
                    |ui| primary(ui, "运行全部"),
                );
                if all.inner {
                    *click = ActionOnClick::Run(false);
                }
                all.response
                    .on_hover_text("按列表顺序测试当前代码，跳过待复核项    F8");
                if ui
                    .add_enabled_ui(
                        !busy && self.picked().is_some_and(|t| t.rule == RULE),
                        |ui| {
                            secondary(ui, "只测这条")
                                .on_hover_text("只运行选中测试    Ctrl + Shift + F6")
                                .clicked()
                        },
                    )
                    .inner
                {
                    *click = ActionOnClick::Run(true);
                }
                if diagnostics && tab(ui, "编译诊断", false) {
                    *click = ActionOnClick::Diagnostics;
                }
                if ui.available_width() > 340. {
                    caption(ui, "在临时项目执行当前代码，请只运行可信代码");
                } else if ui.available_width() > 126. {
                    caption(ui, "仅运行可信代码");
                }
            });
        });
    }

    fn body(&mut self, ui: &mut Ui, files: &Files, small: bool, click: &mut ActionOnClick) {
        let c = palette(ui.ctx());
        let stale = self.batch.completed.is_some() && self.batch.sources != *files;
        let changed = self.batch.changed(&self.book.data.tests);
        if let Some(error) = &self.book.error {
            ui.horizontal(|ui| {
                if self.count() > 0 && secondary(ui, "另存副本").clicked() {
                    *click = ActionOnClick::CopyFile;
                }
                let label = self.copied.as_ref().map_or_else(
                    || error.clone(),
                    |p| format!("副本已保存到 {}", p.display()),
                );
                ui.add(Label::new(txt(&label, 13., c.gold)).truncate())
                    .on_hover_text(label);
            });
        }
        if self.page == Page::Output {
            self.output(ui, stale || changed);
            return;
        }
        if self.book.data.tests.is_empty() {
            ui.add_space(12.);
            section(ui, "把一组操作留给下一次修改");
            caption(
                ui,
                "在连续自测里选择或自编场景，保存后可单独运行，也可按 F8 一起检查。",
            );
            caption(
                ui,
                "每一步都会核对返回长度、标题顺序和完成状态。原场景和课程成绩保持独立。",
            );
            if secondary(ui, "选择场景").clicked() {
                *click = ActionOnClick::Sequence;
            }
            return;
        }
        if self.page == Page::Steps {
            self.summary(ui, stale, changed);
        }
        let mut rect = ui.available_rect_before_wrap();
        let mut rail = rect;
        if small {
            rail.max.y = rail.min.y + 29.;
            rect.min.y = rail.bottom() + 4.;
        } else {
            rail.max.x = rail.min.x + (rect.width() * 0.242).clamp(226., 318.);
            rect.min.x = rail.right() + 26.;
            ui.painter().vline(
                rail.right() + 12.,
                rect.y_range(),
                Stroke::new(1.0_f32, c.line),
            );
        }
        let mut left = timeline::child(ui, rail, "regression-list");
        self.list(&mut left, small, stale);
        let Some(id) = self.selected else { return };
        let Some(test) = self.book.data.get(id) else {
            return;
        };
        let row = self.batch.row(test);
        let mut body = timeline::child(ui, rect, "regression-detail");
        motion::reveal(&mut body, "regression-selected", id, |ui| {
            if self.page == Page::Rust {
                let step = self.view.step;
                let failure = row
                    .filter(|r| !stale && r.status == Status::Failed && r.focus() == step)
                    .map(|r| {
                        if r.actual[step].returned != test.expected[step].len() {
                            ("assert_eq!(len,", "返回长度")
                        } else {
                            ("assert_eq!(v,", "清单")
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if let Some((_, name)) = failure {
                        ui.label(
                            txt(format!("第 {} 步 · {name}断言失败", step + 1), 13., c.red)
                                .strong(),
                        );
                    }
                    if test.rule != RULE {
                        caption(ui, "以下是旧版规则生成的测试，请先复核预期。");
                    } else if stale && row.is_some() {
                        caption(ui, "上次结果 · 代码已修改，重新运行后可定位失败断言。");
                    } else {
                        caption(
                            ui,
                            "可放在 src/main.rs 顶层。自行粘贴后，提交验收时也会运行它。",
                        );
                    }
                });
                let focus = detail::CodeFocus {
                    step,
                    reset: std::mem::take(&mut self.view.reset_scroll),
                    failure: failure.map(|(prefix, _)| prefix),
                };
                detail::code_preview(
                    ui,
                    &test.code(&files[MAIN]),
                    ui.available_height(),
                    Some(focus),
                );
            } else {
                detail::steps(ui, &mut self.view, test, row, stale && row.is_some(), small);
            }
        });
    }

    fn summary(&mut self, ui: &mut Ui, stale: bool, changed: bool) {
        let c = palette(ui.ctx());
        let b = &self.batch;
        let n = b.rows.len();
        let note = if b.pending.is_some() {
            format!("正在用 Cargo 运行 {} 条回归测试", b.targets().len())
        } else if n == 0 {
            let review = self
                .book
                .data
                .tests
                .iter()
                .filter(|t| t.rule != RULE)
                .count();
            if review > 0 {
                format!("{review} 条待复核，运行时会跳过。请选择对应测试复核预期。")
            } else {
                "已独立保存。修改或删除原场景不会改变测试。按 F8 用当前代码运行全部。".into()
            }
        } else if stale || changed {
            format!(
                "上次结果 · {}，请重新运行。",
                if stale {
                    "代码已修改"
                } else {
                    "测试列表已改变"
                }
            )
        } else {
            let count = |s| b.rows.iter().filter(|r| r.status == s).count();
            let (pass, fail, review) = (
                count(Status::Passed),
                count(Status::Failed),
                count(Status::Review),
            );
            let other = n - pass - fail - review;
            let scope = if let Some(test) = b.only.and_then(|id| self.book.data.get(id)) {
                format!("本轮只测「{}」", test.name)
            } else {
                format!("{n} 条测试")
            };
            let review = if review > 0 {
                format!("    待复核 {review}")
            } else {
                String::new()
            };
            let pending = if other > 0 {
                format!("    未验证 {other}")
            } else {
                String::new()
            };
            format!("{scope}    通过 {pass}    未通过 {fail}{pending}{review}")
        };
        let mut choose = None;
        let mut replay = false;
        let now = ui.input(|i| i.time);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 19.;
            ui.spacing_mut().button_padding.y = 2.;
            let show_strip = b.only.is_none() && !changed && !stale && b.completed.is_some();
            let span = if show_strip {
                (ui.available_width() * 0.34).clamp(232., 368.)
            } else {
                ui.available_width()
            };
            ui.allocate_ui_with_layout(
                vec2(span, 20.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let ink = if stale || (changed && n != 0) {
                        c.gold
                    } else {
                        c.muted
                    };
                    ui.add(Label::new(txt(&note, 13., ink)).truncate())
                        .on_hover_text(note);
                },
            );
            if let Some(at) = b.completed.filter(|_| show_strip) {
                let rows: Vec<_> = self
                    .book
                    .data
                    .tests
                    .iter()
                    .filter_map(|t| {
                        b.row(t).map(|r| personal::Entry {
                            id: t.id,
                            name: &t.name,
                            badge: r.status.badge(c),
                        })
                    })
                    .collect();
                let issues: Vec<_> = self
                    .book
                    .data
                    .tests
                    .iter()
                    .filter(|t| b.row(t).is_some_and(|r| r.status.problem()))
                    .map(|t| t.id)
                    .collect();
                if issues.len() > 1
                    && tab_hint(ui, "下一个问题", false, "定位下一个未通过或未验证的测试")
                {
                    let i = issues
                        .iter()
                        .position(|id| Some(*id) == self.selected)
                        .map_or(0, |i| (i + 1) % issues.len());
                    choose = Some(issues[i]);
                }
                if motion_enabled(ui.ctx()) && ui.available_width() > 438. {
                    replay = tab_hint(
                        ui,
                        "回放结果",
                        false,
                        "重新展示本轮结果和首个问题，不会运行代码",
                    );
                }
                if let Some(id) = personal::result_strip(ui, &rows, self.selected, at) {
                    choose = Some(id);
                }
            }
        });
        if replay {
            self.batch.completed = Some(now);
            choose = self.batch.focus();
        }
        if let Some(id) = choose {
            self.select(Some(id), now);
        }
    }

    fn list(&mut self, ui: &mut Ui, small: bool, stale: bool) {
        let c = palette(ui.ctx());
        let scroll = std::mem::take(&mut self.scroll);
        let mut choose = None;
        let now = ui.input(|i| i.time);
        let mut entries = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = vec2(5., 4.);
            for (n, t) in self.book.data.tests.iter().enumerate() {
                let row = self.batch.row(t);
                let badge = if t.rule != RULE {
                    Status::Review.badge(c)
                } else if let Some(r) = row {
                    if stale {
                        ("上次结果", c.gold)
                    } else {
                        r.status.badge(c)
                    }
                } else if self.batch.rows.iter().any(|r| r.test.id == t.id) {
                    ("已修改", c.gold)
                } else if self.batch.only.is_some() {
                    ("本轮未测", c.muted)
                } else {
                    ("未运行", c.muted)
                };
                let active = Some(t.id) == self.selected;
                let hint = format!(
                    "{}    ·    {}\\n来自「{}」    {} 步    {} 项初始任务",
                    t.name,
                    badge.0,
                    t.scene.name,
                    t.scene.steps.len(),
                    t.scene.initial.len()
                );
                let response = if small {
                    let short: String = t.name.chars().take(9).collect();
                    let ellipsis = if short == t.name { "" } else { "…" };
                    let text = format!("{:02}  {short}{ellipsis} · {}", n + 1, badge.0);
                    ui.add(
                        Button::new(txt(text, 13., if active { c.text } else { badge.1 }))
                            .fill(if active { c.selected } else { c.panel })
                            .stroke(if active {
                                Stroke::new(1.0_f32, c.accent)
                            } else {
                                Stroke::NONE
                            }),
                    )
                } else {
                    let elapsed = self
                        .batch
                        .completed
                        .filter(|_| !stale && row.is_some())
                        .map(|at| (now - at) as f32 - n.min(8) as f32 * 0.065);
                    let detail = format!("{} 步", t.scene.steps.len());
                    personal::Entry {
                        id: t.id,
                        name: &t.name,
                        badge,
                    }
                    .draw(ui, n, active, &detail, false, elapsed)
                };
                let response = response.on_hover_text(hint);
                if active && scroll {
                    response.scroll_to_me(Some(Align::Center));
                }
                if response.clicked() {
                    choose = Some(t.id);
                }
            }
        };
        if small {
            ScrollArea::horizontal()
                .id_salt("regression-small")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| entries(ui));
                });
        } else {
            ScrollArea::vertical()
                .id_salt("regression-wide")
                .auto_shrink([false, false])
                .show(ui, &mut entries);
        }
        if let Some(id) = choose {
            self.select(Some(id), now);
        }
    }

    fn output(&mut self, ui: &mut Ui, stale: bool) {
        let mut choose = None;
        let c = palette(ui.ctx());
        ui.horizontal(|ui| {
            if stale {
                pill(ui, "上次结果", c.gold);
            }
            caption(ui, "点击测试名回看步骤    /    Cargo 原始输出");
            if tab(ui, "复制输出", false) {
                ui.ctx().copy_text(self.batch.log.clone());
            }
        });
        ScrollArea::vertical()
            .id_salt("regression-log")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 8.);
                for row in &self.batch.rows {
                    if let Some(name) = &row.target {
                        let msg = format!(
                            "{name}    {}    {} 步",
                            row.test.name,
                            row.test.scene.steps.len()
                        );
                        if self
                            .book
                            .data
                            .get(row.test.id)
                            .is_some_and(|t| row.test.same_check(t))
                        {
                            if ui.link(txt(msg, 13., c.blue).monospace()).clicked() {
                                choose = Some(row.test.id);
                            }
                        } else {
                            ui.label(
                                txt(format!("{msg}    已更新或删除"), 13., c.muted).monospace(),
                            );
                        }
                    }
                }
                ui.separator();
                if self.batch.pending.is_some() {
                    caption(ui, "运行结束后在此查看输出。");
                } else {
                    ui.add(
                        Label::new(txt(&self.batch.log, 13., c.text).monospace())
                            .wrap()
                            .selectable(true),
                    );
                }
            });
        if let Some(id) = choose {
            self.page = Page::Steps;
            self.select(Some(id), ui.input(|i| i.time));
        }
    }
}
