use super::*;

const MIN_PERCENT: i32 = 85;
const MAX_PERCENT: i32 = 120;
const STEP: i32 = 5;

impl App {
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        ui.set_width(ui.available_width() - 12.);
        ui.horizontal(|ui| {
            ui.label(txt("环境与设置", 27., colors.text).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab(ui, "环境与数据", self.environment_tab) {
                    self.environment_tab = true;
                }
                if tab(ui, "外观与布局", !self.environment_tab) {
                    self.environment_tab = false;
                }
            });
        });
        ui.add_space(9.);
        motion::reveal(ui, "settings-content", self.environment_tab, |ui| {
            ScrollArea::vertical()
                .id_salt(("settings", self.environment_tab))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if self.environment_tab {
                        self.environment(ui);
                    } else {
                        self.appearance(ui);
                    }
                });
        });
    }

    fn environment(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut auto = !self.state.manual_completion_only;
            if row(
                ui,
                "输入时自动补全",
                "输入字母时显示候选，↑ ↓ 选择，Tab 或 Enter 插入。关闭后仍可按 F2 手动补全。",
                42.,
                |ui| switch(ui, "输入时自动补全", &mut auto),
            ) {
                self.state.manual_completion_only = !auto;
                self.work.editor.set_auto_complete(auto);
                self.attempt(|s| s.db.save(&s.state));
            }
            ui.separator();
            let mut analyzer=self.state.analyzer_enabled();
            if row(
                ui,
                "rust-analyzer 语义分析",
                "优先按当前作用域、接收者类型和项目依赖补全，同时提供诊断、悬停文档与参数提示。",
                42.,
                |ui| switch(ui, "rust-analyzer 语义分析", &mut analyzer),
            ) {
                self.state.rust_analyzer=Some(analyzer);
                self.work.editor.enable_lsp(analyzer);
                self.attempt(|s| s.db.save(&s.state));
            }
            if analyzer {
                caption(ui, "在本机离线分析。首次打开项目需要建立索引，期间提供基础提示。请只打开可信项目。");
            } else {
                caption(ui, "已关闭语义分析。仅使用当前文件中的声明、语言关键字和基础名称。");
            }
        });

        ui.add_space(6.);
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let busy = self.run.job.is_some();
            let probe = matches!(self.run.job, Some((Action::Probe, _)));
            let fetch = matches!(self.run.job, Some((Action::Fetch, _)));
            ui.horizontal(|ui| {
                section(ui, "Rust 工具链");
                if probe {
                    activity(ui);
                    pill(ui, "检测中", colors.blue);
                } else {
                    let (status, color) = match self.env_ok {
                        None => ("未检测", colors.muted),
                        Some(true) => ("环境就绪", colors.accent),
                        Some(false) => ("需要检查", colors.gold),
                    };
                    pill(ui, status, color);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if probe {
                        self.stop_environment_job(ui);
                    } else {
                        let label = if self.env_ok.is_some() { "重新检测" } else { "检测环境" };
                        let button = Button::new(txt(label, 14., colors.accent)).fill(colors.selected);
                        if ui.add_enabled(!busy, button).clicked() {
                            self.launch(Action::Probe);
                        }
                    }
                });
            });
            caption(
                ui,
                "优先使用 mise，也可使用独立安装的 Rust。检测时会编译并链接一段示例程序。",
            );
            ui.collapsing("安装说明", |ui| {
                caption(
                    ui,
                    "在 PowerShell 7 中配置 Rust。Windows MSVC 还需要 C++ Build Tools 和 Windows SDK。",
                );
                let command = "mise use -g rust@1.100.1";
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(command);
                    if secondary(ui, "复制命令").clicked() {
                        ui.ctx().copy_text(command.to_owned());
                        self.toast("已复制安装命令");
                    }
                });
            });
            ui.separator();
            row(
                ui,
                "课程依赖",
                "联网下载 Windows x64 MSVC 课程依赖，供离线练习使用。",
                112.,
                |ui| {
                    if fetch {
                        activity(ui);
                        self.stop_environment_job(ui);
                    } else {
                        let button = Button::new("预下载依赖").min_size(vec2(112., 32.));
                        if ui.add_enabled(!busy, button).clicked() {
                            self.launch(Action::Fetch);
                        }
                    }
                },
            );
            ui.separator();
            if row(
                ui,
                "离线构建",
                "仅使用 Cargo 已缓存的依赖。开启前请先下载课程依赖。",
                42.,
                |ui| switch(ui, "离线构建", &mut self.state.offline),
            ) {
                self.attempt(|s| s.db.save(&s.state));
            }
            if probe || fetch || !self.env_log.is_empty() {
                let log = &self.env_log;
                Frame::new()
                    .fill(colors.editor)
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("toolchain-log")
                            .max_height(160.)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                if log.is_empty() {
                                    caption(ui,self.run.status());
                                    pending_rows(ui);
                                    return;
                                }
                                let text = RichText::new(log).monospace().size(13.).color(colors.muted);
                                ui.add(Label::new(text).wrap().selectable(true));
                            });
                    });
            }
        });
        ui.add_space(6.);
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if row(
                ui,
                "学习数据",
                &self.db.root.display().to_string(),
                112.,
                |ui| ui.add_sized([112., 32.], Button::new("打开目录")).clicked(),
            ) {
                self.attempt(|s| show_folder(&s.db.root));
            }
        });
    }

    fn stop_environment_job(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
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
    }
}

pub(super) fn row<T>(
    ui: &mut Ui,
    label: &str,
    help: &str,
    width: f32,
    controls: impl FnOnce(&mut Ui) -> T,
) -> T {
    let colors = palette(ui.ctx());
    let stacked = ui.available_width() < width + 250.;
    let labels = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 5.;
        ui.label(txt(label, 16., colors.text));
        caption(ui, help);
    };
    if stacked {
        ui.vertical(labels);
        return ui.horizontal_wrapped(controls).inner;
    }
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(
                ui.available_width() - width - ui.spacing().item_spacing.x,
                0.,
            ),
            Layout::top_down(Align::Min),
            labels,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.allocate_ui_with_layout(
                vec2(width, 32.),
                Layout::left_to_right(Align::Center),
                controls,
            )
            .inner
        })
        .inner
    })
    .inner
}

pub(super) fn switch(ui: &mut Ui, label: &str, value: &mut bool) -> bool {
    let colors = palette(ui.ctx());
    let (r, mut response) = ui.allocate_exact_size(vec2(42., 24.), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, label));
    let t = toggle_amount(ui.ctx(), response.id.with(label), *value, 0.17);
    let rail = blend(colors.rail, colors.accent, t);
    ui.painter().rect_filled(r, 12., rail);
    if response.has_focus() || response.hovered() {
        ui.painter().rect_stroke(
            r.expand(2.),
            14.,
            Stroke::new(1.0_f32, colors.blue),
            StrokeKind::Outside,
        );
    }
    let center = pos2(r.left() + 12. + 18. * t, r.center().y);
    ui.painter().circle_filled(
        center,
        8.,
        blend(
            if colors.light {
                Color32::WHITE
            } else {
                colors.text
            },
            colors.on_accent,
            t,
        ),
    );
    response.on_hover_cursor(CursorIcon::PointingHand).changed()
}

impl App {
    pub(super) fn zoom_shortcuts(&mut self, ctx: &Context) {
        if self.zoom_preview.is_some() {
            return;
        }
        let current = (ctx.zoom_factor() * 100.).round() as i32;
        let next = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::CTRL, Key::Num0) {
                Some(100)
            } else if i.consume_key(Modifiers::CTRL, Key::Plus)
                || i.consume_key(Modifiers::CTRL, Key::Equals)
            {
                Some(current + STEP)
            } else if i.consume_key(Modifiers::CTRL, Key::Minus) {
                Some(current - STEP)
            } else {
                None
            }
        });
        if let Some(value) = next {
            self.apply_zoom(ctx, value);
        }
    }

    pub(super) fn apply_zoom(&mut self, ctx: &Context, value: i32) {
        let value = value.clamp(MIN_PERCENT, MAX_PERCENT);
        if (ctx.zoom_factor() * 100.).round() as i32 != value {
            self.state.scale = value as f32 / 100.;
            ctx.set_zoom_factor(self.state.scale);
            self.attempt(|s| s.db.save(&s.state));
        }
    }

    // Keep the scale fixed for a whole pointer gesture. Otherwise the pointer changes
    // coordinates as the layout scales and immediately moves the slider again.
    pub(super) fn zoom_control(&mut self, ui: &mut Ui) -> Response {
        let colors = palette(ui.ctx());
        let applied = (ui.ctx().zoom_factor() * 100.).round() as i32;
        let mut percent = self.zoom_preview.unwrap_or(applied);
        let minus = ui
            .add_enabled(
                percent > MIN_PERCENT,
                Button::new("−").min_size(vec2(32., 32.)),
            )
            .on_hover_text("缩小 5%")
            .clicked();
        let response = ui
            .scope(|ui| {
                let buttons = 32. + 53. + 84. + 3. * ui.spacing().item_spacing.x;
                ui.spacing_mut().slider_width = (ui.available_width() - buttons).clamp(95., 240.);
                ui.spacing_mut().slider_rail_height = 5.;
                ui.spacing_mut().interact_size.y = 24.;
                let visuals = ui.visuals_mut();
                visuals.selection.bg_fill = colors.accent;
                visuals.widgets.inactive.bg_fill = colors.line;
                for w in [
                    &mut visuals.widgets.inactive,
                    &mut visuals.widgets.hovered,
                    &mut visuals.widgets.active,
                ] {
                    w.fg_stroke = Stroke::new(2.0_f32, colors.accent);
                }
                ui.add(
                    Slider::new(&mut percent, MIN_PERCENT..=MAX_PERCENT)
                        // Preserve existing values from older versions and keyboard zoom.
                        .clamping(SliderClamping::Edits)
                        .show_value(false)
                        .smart_aim(false)
                        .step_by(STEP as f64)
                        .trailing_fill(true),
                )
            })
            .inner;
        #[cfg(feature = "ui-replay")]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new("replay-slider"), response.rect));
        let plus = ui
            .add_enabled(
                percent < MAX_PERCENT,
                Button::new("+").min_size(vec2(32., 32.)),
            )
            .on_hover_text("放大 5%")
            .clicked();
        ui.add_sized(
            [53., 32.],
            Label::new(txt(format!("{percent}%"), 15., colors.accent).monospace())
                .selectable(false),
        );
        let reset = ui
            .add_enabled(
                applied != 100,
                Button::new("恢复默认").min_size(vec2(84., 32.)),
            )
            .clicked();

        if self.zoom_preview.is_some()
            && ui.input_mut(|i| !i.focused || i.consume_key(Modifiers::NONE, Key::Escape))
        {
            ui.ctx().stop_dragging();
            self.zoom_preview = None;
            return response;
        }
        let next = if minus {
            Some(percent - STEP)
        } else if plus {
            Some(percent + STEP)
        } else if reset {
            Some(100)
        } else if response.dragged() || response.is_pointer_button_down_on() {
            self.zoom_preview = Some(percent);
            return response;
        } else if response.drag_stopped() || response.changed() {
            Some(percent)
        } else {
            None
        };
        self.zoom_preview = None;
        if let Some(value) = next {
            self.apply_zoom(ui.ctx(), value);
        }
        response
    }
}
