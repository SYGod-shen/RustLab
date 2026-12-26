use super::*;

#[derive(Default, PartialEq, Eq)]
pub(super) enum Click {
    #[default]
    None,
    Check,
    Try,
    Batch,
    Back,
    Stop,
    Diagnostics,
}

pub(super) struct Screen<'a> {
    pub files: &'a Files,
    pub home: &'a Path,
    pub busy: bool,
    pub diagnostics: bool,
    pub batch_diagnostics: bool,
    pub narrow: bool,
}

impl App {
    pub(crate) fn case_panel(&mut self, ctx: &Context) -> bool {
        if !self.has_case_lab() {
            return false;
        }
        let open = self.case_lab_visible();
        let rect = ctx.available_rect();
        let narrow = rect.width() < 890.;
        let full = (rect.height() * 0.49)
            .clamp(366., 393.)
            .min((rect.height() - 125.).max(215.));
        let amount = toggle_amount(ctx, Id::new("personal-tests-panel"), open, timing::PANEL);
        if !open && (self.run.tab != TAB || amount <= 0.) {
            return false;
        }
        toggle_amount(ctx, Id::new("terminal-open"), false, 0.16);
        let c = palette(ctx);
        let screen = Screen {
            files: &self.work.files,
            home: &self.db.root,
            busy: self.run.job.is_some(),
            batch_diagnostics: self.run.last_action == Some(Action::Batch)
                && !self.run.diagnostics.is_empty()
                && self.run.checked_sources == self.work.files,
            diagnostics: self.run.last_action == Some(Action::TryCase)
                && !self.run.diagnostics.is_empty()
                && self.run.checked_sources == self.work.files,
            narrow,
        };
        let lab = &mut self.run.lab;
        let before = lab.book.data.draft.clone();
        let mut click = Click::None;
        TopBottomPanel::bottom("personal-tests")
            .frame(Frame::new().fill(c.bg).stroke(Stroke::new(1.0_f32, c.line)))
            .exact_height(lerp(44. ..=full, amount))
            .show(ctx, |outer| {
                let bounds = outer.max_rect();
                let area = Rect::from_min_size(bounds.min, vec2(bounds.width(), full)).shrink2(
                    if narrow {
                        vec2(10., 6.)
                    } else {
                        vec2(18., 10.)
                    },
                );
                let mut ui = outer.new_child(UiBuilder::new().max_rect(area));
                ui.set_clip_rect(outer.clip_rect().intersect(bounds));
                ui.multiply_opacity(smooth(amount * 2.));
                if !open {
                    ui.disable();
                }
                let spacing = ui.spacing_mut();
                spacing.item_spacing = if narrow { vec2(5., 4.) } else { vec2(8., 6.) };
                spacing.button_padding = if narrow { vec2(6., 4.) } else { vec2(10., 5.) };
                spacing.interact_size.y = if narrow { 25. } else { 28. };
                lab.header(&mut ui, &mut click);
                ui.separator();
                let footer_y = area.bottom() - 37.;
                let max = ui.available_rect_before_wrap();
                let body = Rect::from_min_max(max.min, pos2(max.right(), footer_y - 11.));
                let mut content = ui.new_child(UiBuilder::new().max_rect(body));
                content.set_clip_rect(ui.clip_rect().intersect(body.expand(2.)));
                let view = lab.view;
                motion::reveal(&mut content, "personal-view", view, |ui| {
                    if view == View::Saved && lab.confirm.is_none() {
                        lab.saved(ui, &screen, &mut click);
                        return;
                    }
                    ScrollArea::vertical()
                        .id_salt(("personal-content", view))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width() - 3.);
                            if let Some(confirm) = lab.confirm {
                                lab.confirmation(ui, confirm, &screen);
                            } else {
                                match view {
                                    View::Write => lab.design(ui, &screen),
                                    View::Saved => unreachable!(),
                                    View::Save | View::Rename => lab.name_form(ui, &screen),
                                    View::Code => lab.code(ui, screen.files),
                                    View::Hint => lab.hints(ui),
                                    View::Raw => lab.raw(ui, &screen, &mut click),
                                }
                            }
                        });
                });
                ui.painter()
                    .hline(area.x_range(), footer_y - 6., Stroke::new(1.0_f32, c.line));
                let mut footer = ui.new_child(
                    UiBuilder::new()
                        .max_rect(Rect::from_min_max(pos2(area.left(), footer_y), area.max)),
                );
                lab.footer(&mut footer, &screen, &mut click);
            });
        if before != lab.book.data.draft {
            self.save_at = Instant::now();
            ctx.request_repaint_after(Duration::from_millis(660));
        }
        match click {
            Click::Back => self.toggle_case_lab(),
            Click::Check => self.launch(Action::CheckCase),
            Click::Try => self.launch(Action::TryCase),
            Click::Batch => self.launch(Action::Batch),
            Click::Stop => self.stop_job(),
            Click::Diagnostics => {
                self.run.tab = 1;
                self.run.reset_scroll = true;
            }
            Click::None => {}
        }
        true
    }
}

impl Panel {
    fn header(&mut self, ui: &mut Ui, click: &mut Click) {
        let c = palette(ui.ctx());
        let wide = ui.available_width() > 845.;
        ui.horizontal(|ui| {
            if wide {
                ui.label(txt("#[test]", 16., c.accent).monospace().strong());
                ui.label(txt("写测试", 17., c.text).strong());
            }
            pill(ui, "不计分", c.accent);
            ui.separator();
            for (view, name) in [
                (View::Write, "设计用例"),
                (View::Saved, "我的测试"),
                (View::Code, "Rust 代码"),
                (View::Hint, "提示"),
                (View::Raw, "原始输出"),
            ] {
                if tab(ui, name, view == self.view && self.confirm.is_none()) {
                    self.view = view;
                    self.confirm = None;
                    self.message.clear();
                    if view == View::Saved {
                        self.library.scroll = true;
                    }
                    if view == View::Hint {
                        self.hint = self.hint.max(1);
                    }
                    if view == View::Write {
                        self.scroll_to_result = Some(false);
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab_hint(ui, "回到代码", false, "收起面板，恢复编辑焦点    F6") {
                    *click = Click::Back;
                }
                if wide && self.book.error.is_some() {
                    ui.label(txt("另存草稿", 13., c.gold))
                        .on_hover_text("个人测试文件异常，打开「我的测试」查看副本。");
                } else if wide && self.view == View::Write && self.pending.is_none() {
                    caption(
                        ui,
                        format!("已保存 {} 条   /   F8 运行全部", self.book.data.saved.len()),
                    );
                }
            });
        });
    }

    fn design(&mut self, ui: &mut Ui, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        let focus = self.scroll_to_result.take();
        if screen.narrow {
            let top = ui.cursor().min;
            self.looking_at_results = top.y + 70. < ui.clip_rect().top();
            self.inputs(ui, screen);
            ui.separator();
            let result_top = ui.cursor().top();
            self.results(ui, screen);
            // Leave enough scroll range for even a short comparison to
            // fill the viewport without a partial line from the input form.
            let remaining = ui.clip_rect().height() - (ui.cursor().top() - result_top);
            if remaining > 0. {
                ui.allocate_space(vec2(1., remaining));
            }
            if let Some(results) = focus {
                let (pos, align) = if results {
                    (ui.cursor().min, Align::BOTTOM)
                } else {
                    (top, Align::TOP)
                };
                ui.scroll_to_rect(Rect::from_min_size(pos, vec2(1., 1.)), Some(align));
            }
        } else {
            let bounds = ui.available_rect_before_wrap();
            let split = bounds.left() + bounds.width() * 0.47;
            let mut left = ui.new_child(UiBuilder::new().id_salt("inputs").max_rect(
                Rect::from_min_max(bounds.min, pos2(split - 16., bounds.bottom())),
            ));
            let mut right = ui.new_child(UiBuilder::new().id_salt("results").max_rect(
                Rect::from_min_max(pos2(split + 16., bounds.top()), bounds.max),
            ));
            left.set_clip_rect(
                ui.clip_rect()
                    .intersect(left.max_rect().expand2(vec2(6., 999.))),
            );
            right.set_clip_rect(
                ui.clip_rect()
                    .intersect(right.max_rect().expand2(vec2(6., 999.))),
            );
            self.inputs(&mut left, screen);
            self.results(&mut right, screen);
            let bottom = left.min_rect().bottom().max(right.min_rect().bottom());
            ui.painter().vline(
                split,
                bounds.top()..=bounds.bottom().max(bottom),
                Stroke::new(1.0_f32, c.line),
            );
            ui.allocate_space(vec2(bounds.width(), bottom - bounds.top()));
        }
    }

    fn footer(&mut self, ui: &mut Ui, screen: &Screen<'_>, click: &mut Click) {
        let c = palette(ui.ctx());
        let case = self.book.data.draft.case().ok();
        let valid = case.as_ref().is_some_and(|case| self.valid(case));
        let unlocked = !screen.busy && self.confirm.is_none();
        let width = ui.available_width();
        ui.horizontal_centered(|ui| {
            if let Some((reference, count)) = self.batch.progress() {
                if secondary(ui, "停止测试").clicked() {
                    *click = Click::Stop;
                }
                caption(
                    ui,
                    format!(
                        "{}   ·   {count} 条",
                        if reference {
                            "1 / 2   检验预期和三个样本"
                        } else {
                            "2 / 2   测试我的实现"
                        }
                    ),
                );
                let phase = if motion_enabled(ui.ctx()) {
                    ui.ctx().request_repaint();
                    (ui.input(|i| i.time) * 1.1).fract() as f32
                } else {
                    0.45
                };
                let (bar, _) = ui
                    .allocate_exact_size(vec2(ui.available_width().min(230.), 5.), Sense::hover());
                ui.painter().rect_filled(bar, 3., c.line);
                let x = bar.left()
                    + bar.width() * (0.5 - 0.5 * (phase * std::f32::consts::TAU).cos()) * 0.72;
                ui.painter().rect_filled(
                    Rect::from_min_size(pos2(x, bar.top()), vec2(bar.width() * 0.28, bar.height())),
                    3.,
                    c.accent,
                );
                return;
            }
            if self.pending.is_some() {
                if secondary(ui, "停止测试").clicked() {
                    *click = Click::Stop;
                }
                caption(
                    ui,
                    if self.animating_mine {
                        "Cargo 正在测试你的代码…"
                    } else {
                        "Cargo 正在检验用例…"
                    },
                );
                return;
            }
            if self.confirm.is_some() {
                caption(ui, "确认后才会更改用例。");
                return;
            }
            if self.view == View::Saved {
                self.library_actions(ui, screen, click);
                return;
            }
            if matches!(self.view, View::Save | View::Rename) {
                caption(
                    ui,
                    if self.message.is_empty() {
                        "名称只用于显示。每次覆盖都会先确认。"
                    } else {
                        &self.message
                    },
                );
                return;
            }
            if ui
                .add_enabled_ui(case.is_some(), |ui| {
                    secondary(ui, "复制 Rust 测试").clicked()
                })
                .inner
                && let Some(value) = &case
            {
                ui.ctx().copy_text(value.function(&screen.files[MAIN]));
                self.message = "已复制完整测试".into();
            }
            if ui
                .add_enabled_ui(valid && unlocked, |ui| {
                    secondary(ui, "保存用例")
                        .on_hover_text("先检验预期，再为这条用例命名。")
                        .clicked()
                })
                .inner
            {
                self.begin_save();
            }
            if screen.narrow
                && self.view == View::Write
                && tab(
                    ui,
                    if self.looking_at_results {
                        "改用例"
                    } else {
                        "看结果"
                    },
                    false,
                )
            {
                self.scroll_to_result = Some(!self.looking_at_results);
            }
            if width > 860. {
                let message = if self.book.error.is_some() {
                    "原文件已保留，请查看「我的测试」"
                } else if !self.message.is_empty() {
                    &self.message
                } else if valid {
                    "个人测试只在临时副本中运行。"
                } else if case.is_some() {
                    "先用参考实现检验这条断言。"
                } else if self.book.data.draft.line.is_some() {
                    "只需写一条 assert! 断言。"
                } else {
                    "先选预期，再检验用例。"
                };
                caption(ui, message);
            } else if !self.message.is_empty() {
                ui.add(Label::new(txt(&self.message, 12., c.accent)).truncate());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if width > 855.
                    && !self.book.data.saved.is_empty()
                    && ui
                        .add_enabled_ui(unlocked, |ui| {
                            secondary(ui, "运行全部")
                                .on_hover_text("按列表顺序测试所有已保存的用例    F8")
                                .clicked()
                        })
                        .inner
                {
                    *click = Click::Batch;
                }
                if ui
                    .add_enabled_ui(unlocked && valid, |ui| {
                        if valid {
                            primary(ui, "测我的代码")
                        } else {
                            secondary(ui, "测我的代码")
                                .on_hover_text("先检验当前用例    Ctrl + Shift + F6")
                                .clicked()
                        }
                    })
                    .inner
                {
                    *click = Click::Try;
                }
                if ui
                    .add_enabled_ui(unlocked && case.is_some(), |ui| {
                        if valid {
                            secondary(ui, "检验用例")
                                .on_hover_text("重新检验    Ctrl + F6")
                                .clicked()
                        } else {
                            primary(ui, "检验用例")
                        }
                    })
                    .inner
                {
                    *click = Click::Check;
                }
            });
        });
    }
}
