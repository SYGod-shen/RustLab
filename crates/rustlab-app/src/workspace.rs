use super::*;

/// The native panel owns drag gestures. Draw just the grip so the handle
/// never intercepts a click or competes with the editor's text selection.
fn resize_grip(ctx: &Context, rect: Rect, edge: Align2, vertical: bool) {
    let colors = palette(ctx);
    let anchor = edge.pos_in_rect(&rect);
    let near = ctx.input(|i| {
        i.pointer.hover_pos().is_some_and(|p| {
            let distance = if vertical {
                (p.x - anchor.x).abs()
            } else {
                (p.y - anchor.y).abs()
            };
            distance <= 5. && rect.expand(5.).contains(p)
        })
    }) && ctx.memory(|m| m.top_modal_layer().is_none());
    let hover = toggle_amount(ctx, Id::new(("resize-grip", vertical)), near, timing::HOVER);
    let length = 32. + 16. * hover;
    let (offset, size) = if vertical {
        (
            vec2(
                if edge == Align2::LEFT_CENTER {
                    1.5
                } else {
                    -1.5
                },
                0.,
            ),
            vec2(3., length),
        )
    } else {
        (vec2(0., 1.5), vec2(length, 3.))
    };
    ctx.layer_painter(LayerId::background()).rect_filled(
        Rect::from_center_size(anchor + offset, size),
        2.,
        blend(colors.muted.gamma_multiply(0.38), colors.accent, hover),
    );
}

/// A file's selection and edit state never change its hit area or its neighbours.
fn file_tab(ui: &mut Ui, name: &str, selected: bool, dirty: bool) -> bool {
    let colors = palette(ui.ctx());
    let response = ui
        .add(
            Button::new(
                txt(name, 13., if selected { colors.text } else { colors.muted }).monospace(),
            )
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let r = response.rect;
    let active = toggle_amount(ui.ctx(), response.id.with("open"), selected, 0.16);
    let hover = hover_amount(&response);
    let half = (r.width() / 2. - 4.) * (0.65 + 0.35 * active);
    let c = blend(colors.line.gamma_multiply(hover), colors.accent, active);
    ui.painter().hline(
        r.center().x - half..=r.center().x + half,
        r.bottom() - 1.,
        Stroke::new(2.0_f32, c),
    );
    if selected && dirty {
        ui.painter()
            .circle_filled(r.right_center() - vec2(5., 0.), 2.5, colors.gold);
    }
    response.clicked()
}

fn explain(code: &str) -> &'static str {
    match code {
        "E0382" => {
            "所有权已经转移。找到第一次按值传递的位置，只读场景改用借用。修改函数参数时也要调整调用处。"
        }
        "E0499" => "出现重叠的可变借用。结束前一个引用的使用，再创建下一个。",
        "E0502" => "可变和共享借用的使用区间发生重叠。先把需要的内容读完，再进行修改。",
        "E0507" => "试图从借用的数据中移出值。考虑直接借用字段或明确取得所有权。",
        "E0597" | "E0515" => "借用可能比原始值活得更久。考虑让调用方持有数据，或返回有所有权的值。",
        "E0106" => "编译器无法判断返回引用来自哪个输入。检查是否需要明确生命周期关系。",
        "E0308" => "类型不匹配。对照 expected 与 found，检查返回值和表达式末尾的分号。",
        "E0384" | "E0596" => "当前绑定不可变。确实需要修改时使用 mut，检查参数是否应传递可变引用。",
        "E0425" | "E0433" => "标识符不在当前作用域。检查拼写、导入路径与 Cargo 依赖。",
        "E0277" => "这里缺少所需的 trait 实现。查看报错中要求的 trait 和实际传入的类型。",
        "E0004" => "模式没有覆盖所有可能的情况。检查缺失的枚举变体。",
        "E0282" | "E0283" => "类型信息不足。为变量、集合或泛型参数补充明确类型。",
        "E0599" => "当前类型上找不到该方法。检查接收者类型、方法名称和扩展 trait 是否导入。",
        _ => "查看原始编译信息与标注位置，再检查相邻表达式和变量类型。",
    }
}
impl App {
    pub fn workspace(&mut self, ctx: &egui::Context) {
        let colors = palette(ctx);
        let idx = self.active_index();
        let free = self.mode == Mode::Free;
        let busy = self.run.job.is_some();
        let shortcuts = self.dialog.is_none()
            && !ctx.memory(|m| m.any_popup_open() || m.top_modal_layer().is_some());
        if shortcuts
            && !busy
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::D))
        {
            self.compare();
        }
        if shortcuts && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::J)) {
            self.run.expanded = !self.run.expanded;
        }
        if shortcuts && !free && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::B)) {
            self.wide = !self.wide;
        }
        if shortcuts && !busy && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Enter)) {
            self.launch(Action::Run);
        }
        if shortcuts
            && !busy
            && self.comparison.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::ALT | Modifiers::SHIFT, Key::F))
        {
            self.launch(Action::Format);
        }
        if shortcuts && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S)) {
            self.attempt(|s| {
                s.persist()?;
                s.toast("已保存");
                Ok(())
            });
        }
        TopBottomPanel::top("work-head")
            .frame(
                Frame::new()
                    .fill(colors.panel)
                    .inner_margin(Margin::symmetric(14, 9)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.;
                    let compact = ui.available_width() < 810.;
                    let origin = self
                        .nav
                        .previous()
                        .filter(|p| matches!(p, Page::Review | Page::Course | Page::Lab));
                    let (return_page, label) = match origin {
                        Some(Page::Review) => (Page::Review, "← 复习"),
                        Some(Page::Lab) => (Page::Lab, "← 实验室"),
                        _ if free => (Page::Lab, "← 实验室"),
                        _ => (Page::Course, "← 课程"),
                    };
                    if tab(ui, label, false) {
                        if origin == Some(return_page) {
                            self.nav.send(Intent::Back);
                        } else {
                            self.nav.go(return_page);
                        }
                    }
                    if !free {
                        ui.separator();
                        ui.label(txt(self.lesson().id(), 13., colors.accent).monospace());
                        if self.mode == Mode::Practice {
                            pill(ui, "复练", colors.accent);
                        } else if !compact {
                            ui.label(txt(STAGES[idx / 10], 14., colors.text));
                            if self.prog(idx).passed {
                                pill(ui, "已通过", colors.blue);
                            }
                        }
                    } else {
                        ui.separator();
                        ui.label(txt("自由编程", 14., colors.text));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if busy {
                            if ui
                                .add_enabled(
                                    !self.run.stopping,
                                    Button::new(txt(
                                        if self.run.stopping {
                                            "正在停止"
                                        } else {
                                            "停止"
                                        },
                                        14.,
                                        colors.red,
                                    )),
                                )
                                .clicked()
                            {
                                self.stop_job();
                            }
                        } else {
                            if self.mode.submittable() && primary(ui, "提交验收") {
                                self.launch(Action::Test);
                            }
                            if self.mode == Mode::Sample && primary(ui, "进入练习  →") {
                                self.nav.send(Intent::Load(idx, Mode::Task));
                            }
                            if secondary(ui, "▶  运行")
                                .on_hover_text("Ctrl + Enter")
                                .clicked()
                            {
                                self.launch(Action::Run);
                            }
                            if tab(ui, "检查", false) {
                                self.launch(Action::Check);
                            }
                            ui.menu_button("工具", |ui| {
                                if ui.button("对比版本    Ctrl + Shift + D").clicked() {
                                    self.compare();
                                    ui.close_menu();
                                }
                                if self.comparison.is_none() {
                                    ui.menu_button("编辑", |ui| {
                                        for (label, action) in editor_bar::MENU {
                                            if ui.button(*label).clicked() {
                                                self.work.editor.request(*action);
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                }
                                ui.separator();
                                for (label, a) in
                                    [("格式化", Action::Format), ("Clippy", Action::Clippy)]
                                {
                                    if ui.button(label).clicked() {
                                        self.launch(a);
                                        ui.close_menu();
                                    }
                                }
                                if ui.button("重置当前代码").clicked() {
                                    self.dialog = Some(Dialog::Reset);
                                    ui.close_menu();
                                }
                                if ui.button("快照与导出").clicked() {
                                    self.nav.go(Page::Project);
                                    ui.close_menu();
                                }
                            });
                        }
                        if !free
                            && tab_hint(
                                ui,
                                if self.wide { "显示讲解" } else { "专注" },
                                self.wide,
                                "切换讲解面板    Ctrl + B",
                            )
                        {
                            self.wide = !self.wide;
                        }
                    });
                });
            });
        self.guide_panel(ctx, !free);
        self.terminal_panel(ctx);
        self.editor_area = Some(ctx.available_rect());
        CentralPanel::default()
            .frame(Frame::new().fill(colors.editor))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                Frame::new()
                    .fill(colors.panel)
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.;
                            if idx == BORROWING && !free && ui.available_width() < 480. {
                                ui.spacing_mut().button_padding.x = 6.;
                            }
                            if !free {
                                for (m, label) in [(Mode::Sample, "示例"), (Mode::Task, "练习")]
                                {
                                    if tab(ui, label, self.mode == m) && self.mode != m {
                                        self.nav.send(Intent::Load(idx, m));
                                    }
                                }
                                if idx == BORROWING
                                    && self.prog(idx).passed
                                    && tab(ui, "复练", self.mode == Mode::Practice)
                                    && self.mode != Mode::Practice
                                {
                                    self.nav.send(Intent::Load(idx, Mode::Practice));
                                }
                                ui.separator();
                            }
                            let full = ui.available_width() > 425.;
                            let bar_width = if full { 175. } else { 68. };
                            ScrollArea::horizontal()
                                .id_salt("files")
                                .max_width((ui.available_width() - bar_width).max(40.))
                                .min_scrolled_width(36.)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let mut names =
                                            self.work.files.keys().cloned().collect::<Vec<_>>();
                                        names.sort_by_key(|n| n != MAIN);
                                        for name in names {
                                            let current = self.work.file == name;
                                            if file_tab(ui, &name, current, self.work.dirty) {
                                                if current {
                                                    self.work.editor.focus();
                                                } else {
                                                    self.attempt(|s| s.switch_file(name));
                                                }
                                            }
                                        }
                                    });
                                });
                            self.editor_bar(ui, full, busy);
                        });
                    });
                if self.comparison.is_some() {
                    motion::reveal(ui, "work-content", true, |ui| {
                        self.show_comparison(ui, shortcuts)
                    });
                    return;
                }
                let w = &mut self.work;
                if let Some(code) = w.files.get_mut(&w.file) {
                    let locked = matches!(self.run.job, Some((Action::Format | Action::Test, _)));
                    w.editor.block_input(!shortcuts || self.dialog.is_some());
                    w.editor
                        .set_auto_complete(!self.state.manual_completion_only);
                    let problems: Vec<_> = self
                        .run
                        .diagnostics
                        .iter()
                        .filter(|p| {
                            p.file == w.file
                                && self.run.checked_sources.get(&w.file) == Some(&*code)
                        })
                        .cloned()
                        .collect();
                    motion::reveal(ui, "work-content", (false, &w.key, &w.file), |ui| {
                        ui.add_enabled_ui(!locked, |ui| {
                            if w.editor.show_with_problems(ui, code, &problems) {
                                w.dirty = true;
                                self.save_at = Instant::now();
                                ui.ctx().request_repaint_after(Duration::from_millis(660));
                            }
                        })
                    });
                }
            });
    }
    fn guide_panel(&mut self, ctx: &Context, has_lesson: bool) {
        let colors = palette(ctx);
        use egui::containers::panel::PanelState;
        let amount = toggle_amount(ctx, Id::new("guide-open"), !self.wide, motion::PANEL_TIME);
        if !has_lesson || amount == 0. {
            return;
        }
        let id = Id::new("guide");
        let max_width = (ctx.screen_rect().width() * 0.46)
            .min(ctx.available_rect().width() - 355.)
            .max(290.);
        let full = self
            .state
            .layout
            .guide_width
            .unwrap_or_else(|| (ctx.screen_rect().width() * 0.36).min(387.))
            .clamp(290., max_width);
        let right = self.state.layout.guide_right;
        let side = if right {
            SidePanel::right
        } else {
            SidePanel::left
        };
        let panel = if amount == 1. {
            if PanelState::load(ctx, id).is_some_and(|s| (s.rect.width() - full).abs() > 0.6) {
                ctx.data_mut(|d| d.remove::<PanelState>(id));
            }
            side(id)
                .resizable(true)
                .width_range(290.0..=max_width)
                .default_width(full)
        } else {
            side(Id::new("sliding-guide"))
                .resizable(false)
                .exact_width(full * amount)
        };
        let response = panel
            .frame(Frame::new().fill(colors.bg))
            .show(ctx, |panel| {
                panel.set_min_width(panel.max_rect().width());
                let mut rect = panel.max_rect();
                if amount < 1. && right {
                    rect.max.x = rect.min.x + full;
                } else if amount < 1. {
                    rect.min.x = rect.max.x - full;
                }
                // Lay out the text at its final width throughout. Only the visible
                // slice changes, so a paragraph never reflows while sliding.
                let mut ui = Ui::new(
                    ctx.clone(),
                    Id::new("lesson-guide"),
                    UiBuilder::new().max_rect(rect.shrink2(vec2(19., 16.))),
                );
                ui.set_clip_rect(panel.clip_rect().intersect(rect));
                ui.multiply_opacity(smooth(amount / 0.8));
                let idx = self.active_index();
                let busy = self.run.job.is_some();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.spacing_mut().button_padding.x =
                        if ui.available_width() < 263. { 9. } else { 12. };
                    for (i, label) in ["讲解", "提示", "笔记", "目录"].iter().enumerate() {
                        if tab(ui, label, self.guide == i as u8) {
                            self.guide = i as u8;
                        }
                    }
                });
                ui.separator();
                TopBottomPanel::bottom("prev-next")
                    .frame(Frame::new().inner_margin(Margin::symmetric(0, 6)))
                    .show_inside(&mut ui, |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(panel.clip_rect()));
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!busy && idx > 0, Button::new("← 上一节"))
                                .clicked()
                            {
                                self.nav.send(Intent::Open(idx - 1));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add_enabled(
                                        !busy && idx + 1 < self.lessons.len(),
                                        Button::new("下一节 →"),
                                    )
                                    .clicked()
                                {
                                    self.nav.send(Intent::Open(idx + 1));
                                }
                            });
                        });
                    });
                motion::reveal(
                    &mut ui,
                    "guide-content",
                    (idx, self.mode, self.guide),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt((self.guide, idx, self.mode))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width() - 5.);
                                self.guide(ui);
                            });
                    },
                );
            });
        let width = response.response.rect.width();
        if amount == 1. {
            resize_grip(
                ctx,
                response.response.rect,
                if right {
                    Align2::LEFT_CENTER
                } else {
                    Align2::RIGHT_CENTER
                },
                true,
            );
        }
        if amount == 1. && (width - full).abs() > 0.6 && ctx.input(|i| i.pointer.primary_down()) {
            self.state.layout.guide_width = Some(width);
        }
    }

    fn terminal_panel(&mut self, ctx: &Context) {
        let colors = palette(ctx);
        use egui::containers::panel::PanelState;
        let id = Id::new("terminal");
        let amount = toggle_amount(ctx, Id::new("terminal-open"), self.run.expanded, 0.195);
        let max = (ctx.available_rect().height() - 144.)
            .clamp(112., (ctx.screen_rect().height() * 0.54).max(140.));
        let full = self
            .state
            .layout
            .terminal_height
            .unwrap_or_else(|| {
                if self.active_index() == BORROWING && self.mode != Mode::Free {
                    (ctx.available_rect().height() * 0.54).min(251.)
                } else {
                    (ctx.available_rect().height() * 0.32).min(212.)
                }
            })
            .clamp(112., max);
        // Use a separate panel ID while collapsed. egui retains the last
        // manually resized height for the expanded terminal.
        let panel = if amount == 1. {
            if PanelState::load(ctx, id).is_some_and(|s| (s.rect.height() - full).abs() > 0.6) {
                ctx.data_mut(|d| d.remove::<PanelState>(id));
            }
            TopBottomPanel::bottom(id)
                .resizable(true)
                .height_range(112.0..=max)
                .default_height(full)
        } else {
            TopBottomPanel::bottom("sliding-terminal")
                .resizable(false)
                .exact_height(lerp(44.0..=full, amount))
        };
        let response = panel
            .frame(Frame::new().fill(colors.bg))
            .show(ctx, |panel| {
                panel.set_min_height(panel.max_rect().height());
                let mut rect = panel.max_rect();
                if amount < 1. {
                    rect.max.y = rect.min.y + full;
                }
                let mut ui = Ui::new(
                    ctx.clone(),
                    Id::new("terminal-content"),
                    UiBuilder::new().max_rect(rect.shrink2(vec2(13., 6.))),
                );
                ui.set_clip_rect(panel.clip_rect().intersect(rect));
                self.console(&mut ui, amount);
            });
        let height = response.response.rect.height();
        if amount == 1. {
            resize_grip(ctx, response.response.rect, Align2::CENTER_TOP, false);
        }
        if amount == 1. && (height - full).abs() > 0.6 && ctx.input(|i| i.pointer.primary_down()) {
            self.state.layout.terminal_height = Some(height);
        }
    }

    fn guide(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        let idx = self.active_index();
        let l = self.lesson().clone();
        let p = self.current_progress().clone();
        ui.add_space(6.);
        if self.guide == 3 {
            section(ui, STAGES[idx / 10]);
            ui.add_space(3.);
            for n in idx / 10 * 10..idx / 10 * 10 + 10 {
                let text = format!(
                    "{:02}  {}  {}",
                    n % 10 + 1,
                    self.lessons[n].title,
                    if self.prog(n).passed { "✓" } else { "" }
                );
                if tab(ui, &text, idx == n) && idx != n {
                    self.nav.send(Intent::Open(n));
                    break;
                }
            }
            return;
        }
        ui.horizontal(|ui| {
            caption(
                ui,
                if self.mode == Mode::Practice {
                    "03-05   /   独立复练".to_owned()
                } else {
                    format!("第 {:02} 阶段   /   第 {:02} 节", l.stage, l.number)
                },
            );
            if self.mode == Mode::Practice {
                if p.passed {
                    pill(ui, "复练已完成", colors.accent);
                }
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab(
                    ui,
                    if p.bookmarked { "已收藏" } else { "收藏" },
                    p.bookmarked,
                ) {
                    self.current_progress().bookmarked = !p.bookmarked;
                    self.attempt(|s| s.persist());
                }
            });
        });
        ui.add_space(2.);
        ui.label(txt(&l.title, 24., colors.text).strong());
        if self.guide == 2 {
            caption(ui, "记录本节的发现，也可以粘贴关键代码。");
            if ui
                .add(
                    TextEdit::multiline(&mut self.current_progress().note)
                        .id(Id::new(("note", idx)))
                        .desired_rows(17)
                        .desired_width(f32::INFINITY)
                        .hint_text("学习笔记…")
                        .margin(12),
                )
                .changed()
            {
                self.note_dirty = true;
                self.save_at = Instant::now();
                ui.ctx().request_repaint_after(Duration::from_millis(660));
            }
            return;
        }
        ui.add_space(6.);
        Frame::new()
            .fill(colors.panel)
            .stroke(Stroke::new(1.0_f32, colors.line))
            .inner_margin(14)
            .corner_radius(9)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(3., 14.), Sense::hover());
                    ui.painter().rect_filled(rect, 2., colors.accent);
                    ui.label(txt(if self.mode == Mode::Practice { "复练任务" } else { "本节任务" }, 14., colors.accent).strong());
                });
                if idx == BORROWING && self.mode == Mode::Sample {
                    markdown(ui, "让校验函数读到标题，并让调用方还能打印原标题。");
                } else if idx == BORROWING && self.mode == Mode::Task {
                    markdown(ui, "实现 is_urgent。只有以 [紧急] 开头的标题才返回 true，调用者还能继续使用原标题。");
                } else {
                    markdown(ui, &l.goal);
                }
            });
        ui.add_space(7.);
        if self.guide == 1 {
            if idx == BORROWING && self.mode == Mode::Sample {
                self.sample_hint(ui);
                return;
            }
            let level1 = if let Some(i) = l.starter.find("todo!") {
                l.starter[..i]
                    .lines()
                    .rev()
                    .find(|s| {
                        s.trim_start().starts_with("fn ") || s.trim_start().starts_with("async fn ")
                    })
                    .unwrap_or("先阅读目标函数的输入和返回值")
            } else {
                "从示例里的关键表达式开始"
            };
            section(ui, "01   确定输入和输出");
            ui.monospace(level1);
            caption(ui, "保留函数签名，先手动推导一组预期结果。");
            if self.hint == 0 && secondary(ui, "查看实现思路").clicked() {
                self.hint = 1;
            }
            if self.hint >= 1 {
                section(ui, "02   实现思路");
                markdown(ui, &l.hint);
            }
            if self.hint == 1 && secondary(ui, "展开参考代码").clicked() {
                self.hint = 2;
            }
            if self.hint == 2 {
                section(ui, "03   参考实现");
                caption(ui, "参考代码不会自动写入你的项目。");
                if secondary(ui, "复制参考代码").clicked() {
                    ui.ctx().copy_text(l.solution.clone());
                    self.toast("已复制参考代码");
                }
                Frame::new()
                    .fill(colors.editor)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.add(
                            Label::new(RichText::new(&l.solution).monospace().color(colors.blue))
                                .wrap(),
                        );
                    });
                if secondary(ui, "收起答案").clicked() {
                    self.hint = 0;
                }
            }
            return;
        }
        ui.label(txt("知识讲解", 17., colors.text).strong());
        if idx == BORROWING
            && self.mode == Mode::Sample
            && self.run.last_action == Some(Action::Run)
            && self.run.result == Some(true)
            && self.run.checked_sources == self.work.files
        {
            markdown(
                ui,
                "**示例已运行。** 检查控制台是否打印了原标题。准备好后点击「进入练习」，独立完成紧急任务识别。",
            );
        } else if idx == BORROWING && self.mode == Mode::Task {
            markdown(
                ui,
                "先运行一次，再提交验收。试着比较「[紧急] 修复问题」和「今天[紧急]」这两个输入。",
            );
        } else {
            markdown(ui, &l.explanation);
        }
        let preset = rustlab_visual::topic_for(l.stage, l.number);
        if preset.is_some() || l.stage == 3 || l.stage == 8 {
            if ui
                .button(txt(
                    if preset.is_some() {
                        "查看分步演示  →"
                    } else {
                        "查看内存变化  →"
                    },
                    14.,
                    colors.blue,
                ))
                .clicked()
            {
                let topic = if let Some(topic) = preset {
                    topic
                } else if l.stage == 8 {
                    6
                } else {
                    match l.number {
                        1 => 0,
                        2 => 5,
                        3 => 1,
                        4 => 2,
                        _ => 3,
                    }
                };
                self.nav.send(Intent::Demonstrate(topic));
            }
            ui.add_space(4.);
        }
        ui.separator();
        ui.label(
            txt(
                if self.mode == Mode::Sample {
                    "试一试"
                } else {
                    "验收要求"
                },
                17.,
                colors.text,
            )
            .strong(),
        );
        if self.mode == Mode::Sample {
            caption(
                ui,
                "先预测输出，再运行示例。修改一个值或参数，观察结果如何变化。示例与练习分别保存。",
            );
        } else {
            caption(
                ui,
                if self.mode == Mode::Practice {
                    "复练草稿单独保存，不会覆盖原题或增加已通过课程数。"
                } else {
                    "补全练习代码后提交验收，全部测试通过才能完成本节。"
                },
            );
            if l.stage == 12 && l.number > 1 && self.prog(idx - 1).passed {
                if secondary(ui, "沿用上一节通过验收的代码").clicked() {
                    self.attempt(Self::inherit_taskflow);
                }
                caption(ui, "将替换 src/tasks.rs 的标准实现，操作前会自动创建快照。");
            }
        }
        if self.mode != Mode::Sample || idx != BORROWING {
            ui.collapsing("查看测试用例", |ui| {
                if let Some(checks) = &l.title_checks {
                    for (input, expected) in &checks.cases {
                        ui.monospace(format!("{input:?} → {expected}"));
                    }
                } else {
                    ui.add(
                        Label::new(RichText::new(l.tests).monospace().color(colors.blue)).wrap(),
                    );
                }
            });
        }
        if secondary(ui, "需要提示").clicked() {
            self.guide = 1;
        }
        ui.add_space(12.);
        caption(ui, "代码以当前账号在本机执行，请确认来源可信。");
    }
    fn console(&mut self, ui: &mut Ui, openness: f32) {
        let colors = palette(ui.ctx());
        ui.horizontal(|ui| {
            let compact = ui.available_width()
                < if self.run.cases.is_empty() {
                    465.
                } else {
                    565.
                };
            ui.spacing_mut().item_spacing.x = 4.;
            if compact {
                ui.spacing_mut().button_padding.x = 6.;
            }
            let input = if compact { "输入" } else { "输入与参数" };
            for (i, name) in ["控制台", "诊断", input, "验收"].iter().enumerate() {
                if i as u8 == feedback::RESULTS && self.run.cases.is_empty() {
                    continue;
                }
                let label = if i == 1 && !self.run.diagnostics.is_empty() {
                    format!("诊断 {}", self.run.diagnostics.len())
                } else {
                    name.to_string()
                };
                if tab(ui, &label, self.run.expanded && self.run.tab == i as u8) {
                    self.run.tab = i as u8;
                    self.run.expanded = true;
                }
            }
            if !compact {
                if self.run.cancelled {
                    pill(ui, "已停止", colors.muted);
                } else if let Some(ok) = self.run.result {
                    let label = match (self.run.last_action, ok) {
                        (Some(Action::Test), true) => "已通过",
                        (Some(Action::Test), false) => "未通过",
                        (Some(Action::Run), true) => "运行完成",
                        (Some(Action::Format), true) => "已格式化",
                        (_, true) => "完成",
                        (_, false) => "执行失败",
                    };
                    pill(ui, label, if ok { colors.blue } else { colors.red });
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab_hint(
                    ui,
                    if self.run.expanded {
                        "收起"
                    } else {
                        "展开"
                    },
                    false,
                    "展开或收起控制台    Ctrl + J",
                ) {
                    self.run.expanded = !self.run.expanded;
                }
                if !self.run.log.is_empty() && ui.available_width() > 60. && tab(ui, "复制", false)
                {
                    ui.ctx().copy_text(self.run.log.clone());
                    self.toast("已复制控制台输出");
                }
                if self.run.last_action == Some(Action::Test)
                    && self.mode == Mode::Task
                    && self.run.result == Some(true)
                    && self.run.job.is_none()
                    && self.state.current + 1 < self.lessons.len()
                    && ui.available_width() >= 112.
                    && tab_hint(
                        ui,
                        "继续下一节 →",
                        true,
                        &self.lessons[self.state.current + 1].title,
                    )
                {
                    self.nav.send(Intent::Open(self.state.current + 1));
                }
            });
        });
        if openness <= 0. {
            return;
        }
        ui.multiply_opacity(smooth(openness / 0.8));
        ui.separator();
        motion::reveal(
            ui,
            "console-tab",
            (self.active_index(), self.mode, self.run.tab),
            |ui| self.console_body(ui),
        );
    }

    fn console_body(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        if self.run.tab == 2 {
            ui.columns(2, |cols| {
                for (column, title, text) in [
                    (0, "标准输入 · 运行时一次性送入", &mut self.run.input),
                    (1, "运行参数 · 每行一个", &mut self.run.args),
                ] {
                    let ui = &mut cols[column];
                    caption(ui, title);
                    ScrollArea::vertical()
                        .id_salt(("run-input", column))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add(
                                TextEdit::multiline(text)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                }
            });
            return;
        }
        let mut area = ScrollArea::vertical()
            .id_salt(("log", self.run.tab))
            .stick_to_bottom(self.run.tab == 0)
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.run.reset_scroll) && self.run.tab != 0 {
            area = area.vertical_scroll_offset(0.);
        }
        area.show(ui, |ui| {
            if self.run.tab == feedback::RESULTS {
                self.case_results(ui);
                return;
            }
            if self.run.tab == 0 {
                if !self.run.log.is_empty() {
                    ui.add(
                        Label::new(
                            RichText::new(&self.run.log)
                                .monospace()
                                .size(14.)
                                .color(colors.text),
                        )
                        .wrap()
                        .selectable(true),
                    );
                } else if let Some((action, _)) = &self.run.job
                    && !matches!(action, Action::Probe | Action::Fetch)
                {
                    ui.horizontal(|ui| {
                        activity(ui);
                        caption(ui, self.run.status());
                    });
                    pending_rows(ui);
                } else if self.run.cancelled {
                    caption(ui, "任务已停止，可以再次运行。");
                } else if self.run.result.is_some() {
                    caption(ui, "本次执行没有输出。");
                } else {
                    ui.add_space(6.);
                    ui.horizontal_wrapped(|ui| {
                        pill(ui, "Ctrl + Enter", colors.accent);
                        caption(ui, "运行代码");
                        ui.add_space(6.);
                        pill(ui, "Ctrl + S", colors.muted);
                        caption(ui, "保存");
                    });
                }
            } else {
                if self.run.diagnostics.is_empty() {
                    caption(ui, "暂无编译诊断。");
                }
                let mut jump = None;
                let mut tip = false;
                let sample = self.active_index() == BORROWING && self.mode == Mode::Sample;
                let stale = self.run.checked_sources != self.work.files;
                ui.spacing_mut().item_spacing.y = 5.;
                for (index, problem) in self.run.diagnostics.iter().enumerate() {
                    let Problem {
                        file,
                        line: row,
                        column: col,
                        code,
                        message: msg,
                        ..
                    } = problem;
                    let error = problem.error;
                    let trace = self.run.movements.get(&index);
                    let harness = self.run.last_action == Some(Action::Test)
                        && file == MAIN
                        && self
                            .run
                            .checked_sources
                            .get(file)
                            .is_some_and(|source| *row > source.lines().count());
                    ui.horizontal_wrapped(|ui| {
                        pill(
                            ui,
                            if code.is_empty() { "诊断" } else { code },
                            if error { colors.red } else { colors.gold },
                        );
                        let here = format!("{file}:{row}:{col}");
                        if self.work.files.contains_key(file) && stale {
                            caption(ui, "源码已修改，请重新检查");
                        } else if harness {
                            caption(ui, "验收用例中，请核对函数名和参数类型");
                        } else if self.work.files.contains_key(file) {
                            if ui.link(&here).on_hover_text("跳转到代码行").clicked() {
                                jump = Some((file.clone(), *row, *col, error));
                            }
                        } else {
                            caption(ui, here);
                        }
                    });
                    if let Some(trace) = trace.filter(|_| !stale && !harness) {
                        ui.label(
                            txt(
                                feedback::movement_title(trace, problem.end_column),
                                14.,
                                colors.text,
                            )
                            .strong(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.;
                            ui.spacing_mut().button_padding = vec2(6., 4.);
                            for (label, site, primary) in [
                                ("创建", trace.binding.as_ref(), false),
                                ("移走", Some(&trace.moved), false),
                                ("再次使用", Some(&trace.reused), true),
                            ] {
                                let Some(site) = site else { continue };
                                if label != "创建" && (trace.binding.is_some() || primary) {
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
                                    jump = Some((file.clone(), site.line, site.column, primary));
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .link("看移动演示")
                                .on_hover_text("打开实验室预设示例，后退可返回这里")
                                .clicked()
                            {
                                self.nav.send(Intent::Demonstrate(1));
                            }
                            if sample {
                                tip |= ui.link("给我一点提示").clicked();
                            }
                            ui.label(txt(msg, 13., colors.muted));
                        });
                    } else {
                        ui.label(txt(msg, 14., colors.gold));
                        if harness && let Some(spec) = &self.lesson().title_checks {
                            ui.monospace(format!("fn {}(title: &str) -> bool", spec.function));
                        } else {
                            ui.label(txt(explain(code), 14., colors.text));
                        }
                    }
                    ui.separator();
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
        });
    }
}
