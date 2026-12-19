use super::*;

impl App {
    pub fn shell(&mut self, ctx: &Context) {
        let colors = self.colors();
        if palette(ctx) != colors {
            colors.install(ctx);
            self.motion.finish();
        }
        let before = self.state.layout;
        self.shortcuts(ctx);
        if self.page != Page::Learn || self.dialog.is_some() || !ctx.input(|i| i.focused) {
            self.run.sequence.suspend_replay(ctx.input(|i| i.time));
        }
        self.editor_area = None;
        let age = self.motion.begin(ctx, self.page, self.screenshot.is_some());
        self.footer(ctx);
        self.sidebar(ctx);
        let span = motion::PaintSpan::body(ctx);
        if self.page == Page::Learn {
            self.workspace(ctx);
            self.state.layout.hide_guide = self.wide;
            self.state.layout.hide_terminal = !self.run.expanded;
        } else {
            let gutter = if ctx.screen_rect().width() < 1080. {
                22
            } else {
                32
            };
            CentralPanel::default()
                .frame(Frame::new().fill(colors.bg).inner_margin(Margin {
                    left: gutter,
                    right: gutter - 12,
                    top: 22,
                    bottom: 22,
                }))
                .show(ctx, |ui| {
                    // The search field and review filters stay accessible while
                    // their result lists scroll independently.
                    match self.page {
                        Page::Course => self.catalogue(ui),
                        Page::Review => self.review(ui),
                        Page::Settings => self.settings(ui),
                        _ => {
                            let mut area = ScrollArea::vertical()
                                .id_salt(format!("page-{:?}", self.page))
                                .auto_shrink([false, false]);
                            // A course link starts a new demonstration. Back and
                            // Forward keep the reader's position in the example.
                            if self.page == Page::Lab
                                && std::mem::take(&mut self.nav.reset_lab_scroll)
                            {
                                area = area.vertical_scroll_offset(0.);
                            }
                            area.show(ui, |ui| {
                                ui.set_width(ui.available_width() - 12.);
                                match self.page {
                                    Page::Home => self.home(ui, age),
                                    Page::Lab => self.lab(ui),
                                    Page::Project => self.projects(ui),
                                    _ => unreachable!(),
                                }
                            });
                        }
                    }
                });
        }
        let clean_end = self.motion.paint(ctx, span, age);
        self.show_dialog(ctx);
        if self.state.layout != before {
            self.layout_changed = Some(Instant::now());
            ctx.request_repaint_after(Duration::from_millis(440));
        }
        self.motion
            .appearance(ctx, colors, self.colors(), self.screenshot.is_some());
        self.finish_navigation(ctx, span, clean_end);
    }

    fn footer(&mut self, ctx: &Context) {
        let colors = palette(ctx);
        TopBottomPanel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(colors.editor)
                    .inner_margin(Margin::symmetric(12, 3)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    ui.spacing_mut().button_padding = vec2(7., 3.);
                    ui.spacing_mut().interact_size.y = 26.;
                    for (page, action, symbol, shortcut) in [
                        (self.nav.previous(), Intent::Back, "←", "Alt + ←"),
                        (self.nav.next(), Intent::Forward, "→", "Alt + →"),
                    ] {
                        let response = ui.add_enabled(
                            page.is_some(),
                            Button::new(txt(symbol, 17., colors.muted)).min_size(vec2(29., 26.)),
                        );
                        if let Some(page) = page {
                            let label = PAGES[page as usize].1;
                            if response
                                .on_hover_text(format!("{label}    {shortcut}"))
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.nav.send(action);
                            }
                        }
                    }
                    ui.add_space(6.);
                    let (status, color) = match self.env_ok {
                        Some(true) => ("●  工具链就绪", colors.accent),
                        Some(false) => ("●  环境需检查", colors.gold),
                        None => ("○  检测环境", colors.muted),
                    };
                    if ui
                        .add(Label::new(txt(status, 12., color)).sense(Sense::click()))
                        .on_hover_text("打开环境与设置")
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.environment_tab = true;
                        self.nav.go(Page::Settings);
                    }
                    if ui.available_width() > 665.
                        && (self.run.job.is_none() || ui.available_width() > 920.)
                    {
                        caption(ui, "    Rust 2024     ·     TaskFlow");
                    }
                    if self.run.job.is_some() {
                        activity(ui);
                        caption(ui, self.run.status());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(txt("快捷键  F1", 12., colors.muted))
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.dialog = Some(Dialog::Shortcuts);
                        }
                        let command_label = if ui.available_width() >= 580. {
                            "命令面板   Ctrl + Shift + P"
                        } else {
                            "命令面板"
                        };
                        if ui
                            .button(txt(command_label, 12., colors.muted))
                            .on_hover_text("搜索操作或跳转到课程    Ctrl + Shift + P")
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.open_commands();
                        }
                        ui.add_space(8.);
                        if self.page == Page::Learn {
                            ui.add(
                                Label::new(txt(self.work.editor.status(), 13., colors.muted))
                                    .truncate(),
                            );
                            if ui.available_width() > 90. {
                                caption(
                                    ui,
                                    if self.work.dirty || self.note_dirty {
                                        "保存中…"
                                    } else {
                                        "本地已保存"
                                    },
                                );
                            }
                        } else {
                            caption(ui, format!("本地学习     ·     已通过 {} 节", self.total()));
                        }
                    });
                });
            });
    }

    fn sidebar(&mut self, ctx: &Context) {
        let colors = palette(ctx);
        let short = ctx.screen_rect().height() < 630.;
        let wide_screen = ctx.screen_rect().width() >= 1080.;
        // Never animate a window resize. Only entering/leaving the workbench
        // changes the sidebar extent, keeping the icon hit targets stationary.
        let expanded = toggle_amount(
            ctx,
            Id::new("expanded-navigation"),
            self.page != Page::Learn && !self.state.layout.compact_nav,
            motion::PANEL_TIME,
        );
        let width = if wide_screen {
            lerp(74.0..=204., expanded)
        } else {
            74.
        };
        let labels = smooth((width - 132.) / 72.);
        SidePanel::left("nav")
            .resizable(false)
            .exact_width(width)
            .frame(
                Frame::new()
                    .fill(colors.editor)
                    .inner_margin(Margin::symmetric(13, if short { 9 } else { 18 })),
            )
            .show(ctx, |ui| {
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::hover());
                let c = r.left_center() + vec2(24., 0.);
                mark(ui.painter(), c, 17., colors.accent);
                if labels > 0. {
                    ui.painter().text(
                        c + vec2(27., -1.),
                        Align2::LEFT_CENTER,
                        "RustLab",
                        FontId::proportional(24.),
                        colors.text.gamma_multiply(labels),
                    );
                }
                if wide_screen && self.page != Page::Learn {
                    let compact = self.state.layout.compact_nav;
                    let at = if compact {
                        c
                    } else {
                        r.right_center() - vec2(12., 0.)
                    };
                    let hit = ui.interact(
                        Rect::from_center_size(at, Vec2::splat(30.)),
                        Id::new("toggle-sidebar"),
                        Sense::click(),
                    );
                    let hover = hover_amount(&hit);
                    let label = if compact {
                        "展开导航栏"
                    } else {
                        "收起导航栏"
                    };
                    let p = ui.painter();
                    let amount = if compact { hover } else { labels };
                    if amount > 0. {
                        if compact {
                            p.circle_filled(at, 21., colors.editor.gamma_multiply(amount));
                        }
                        p.rect_filled(hit.rect.shrink(1.), 7., colors.raised.gamma_multiply(hover));
                        let stroke = Stroke::new(
                            1.5_f32,
                            blend(colors.muted, colors.accent, hover).gamma_multiply(amount),
                        );
                        p.rect_stroke(
                            Rect::from_center_size(at, vec2(16., 14.)),
                            3.,
                            stroke,
                            StrokeKind::Middle,
                        );
                        p.vline(at.x - 2., at.y - 6. ..=at.y + 6., stroke);
                    }
                    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
                    if hit
                        .on_hover_text(label)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.state.layout.compact_nav = !compact;
                        ctx.request_repaint();
                    }
                }
                ui.spacing_mut().item_spacing.y = if short { 4. } else { 7. };
                ui.add_space(if short { 6. } else { 18. });
                for (i, (page, label)) in PAGES.iter().enumerate() {
                    if !short && (i == 0 || i == 4) {
                        if i == 4 {
                            ui.add_space(12.);
                        }
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover());
                        if labels > 0. {
                            ui.painter().text(
                                r.left_center() + vec2(14., 0.),
                                Align2::LEFT_CENTER,
                                if i == 0 {
                                    "学习空间"
                                } else {
                                    "个人中心"
                                },
                                FontId::proportional(12.),
                                colors.muted.gamma_multiply(labels),
                            );
                        }
                        if labels < 1. && i == 4 {
                            ui.painter().hline(
                                r.x_range(),
                                r.center().y,
                                Stroke::new(1.0_f32, colors.line.gamma_multiply(1. - labels)),
                            );
                        }
                    } else if i == 4 || i == 6 {
                        ui.add_space(4.);
                        ui.separator();
                        ui.add_space(4.);
                    }
                    if nav(ui, i, label, self.page == *page, labels) {
                        self.nav.go(*page);
                    }
                }
                if labels > 0. && ui.available_height() > 113. {
                    ui.add_space(ui.available_height() - 102.);
                    // Fixed width avoids reflow while the sidebar collapses.
                    let mut panel = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
                        ui.next_widget_position(),
                        vec2(178., 102.),
                    )));
                    panel.multiply_opacity(labels);
                    card(ui).inner_margin(14).show(&mut panel, |ui| {
                        ui.set_width(ui.available_width());
                        let total = self.total();
                        let ratio = total as f32 / self.lessons.len() as f32;
                        ui.horizontal(|ui| {
                            ui.label(txt("课程进度", 14., colors.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(txt(format!("{:.0}%", ratio * 100.), 14., colors.accent));
                            });
                        });
                        bar(ui, ratio, colors.accent);
                        caption(ui, format!("已通过 {total} / {} 节", self.lessons.len()));
                    });
                }
            });
    }

    fn lab(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(txt("实验室", 26., colors.text).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "自由编程  →") {
                    self.nav.send(Intent::Load(self.state.current, Mode::Free));
                }
            });
        });
        caption(ui, "空格播放或暂停，← → 逐步查看。内存布局为教学示意。");
        ui.add_space(8.);
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if self.dialog.is_some() {
                self.playback.pause(ui.input(|i| i.time));
            }
            rustlab_visual::show(ui, &mut self.topic, &mut self.step, &mut self.playback);
        });
        ui.add_space(8.);
        if let Some((stage, number)) = rustlab_visual::course(self.topic)
            && let Some(index) = self
                .lessons
                .iter()
                .position(|l| (l.stage, l.number) == (stage, number))
        {
            section(ui, "动手验证");
            caption(
                ui,
                "打开可编辑的相关课程示例，修改并运行。演示不会改写课程代码。",
            );
            if secondary(ui, &format!("打开 {stage:02}-{number:02} 课程示例  →")).clicked()
            {
                self.nav.send(Intent::Load(index, Mode::Sample));
            }
            return;
        }
        section(ui, "编译错误实验");
        if self.topic == 3 {
            caption(
                ui,
                "先读完切片，再修改原字符串。用 03-07 验证字节数和清空后的标题。",
            );
            if secondary(ui, "在 03-07 中练习借用   →").clicked() {
                self.nav.send(Intent::Load(CLEAR_TITLE, Mode::Task));
            }
            return;
        }
        caption(
            ui,
            "对照预设演示后，打开 03-05 的错误示例，修改代码并实际运行，验证你的修复。",
        );
        if secondary(ui, "在 03-05 中动手修复 E0382   →").clicked() {
            self.nav.send(Intent::Load(BORROWING, Mode::Sample));
        }
    }
    fn projects(&mut self, ui: &mut Ui) {
        heading(
            ui,
            "我的项目",
            "每节课都有独立的 Cargo 目录。切换章节会保留已写的代码，恢复版本前会自动备份。",
        );
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, &format!("TaskFlow   /   {}", self.work.key));
            caption(ui, self.work.dir.display().to_string());
            ui.horizontal_wrapped(|ui| {
                if primary(ui, "返回编辑") {
                    self.nav.go(Page::Learn);
                }
                if secondary(ui, "打开目录").clicked() {
                    self.attempt(|s| show_folder(&s.work.dir));
                }
                if secondary(ui, "重新加载").clicked() {
                    self.attempt(|s| {
                        s.reload()?;
                        s.toast("已从磁盘重新加载");
                        Ok(())
                    });
                }
                if secondary(ui, "保存快照").clicked() {
                    self.attempt(|s| {
                        s.db.snapshot(&s.work.key, "手动保存", &s.work.files)?;
                        s.show_files()?;
                        s.toast("已保存项目快照");
                        Ok(())
                    });
                }
                if secondary(ui, "导出源码").clicked() {
                    self.attempt(|s| {
                        let mut files = s.work.files.clone();
                        if let Ok(lock) = fs::read_to_string(s.work.dir.join("Cargo.lock")) {
                            files.insert("Cargo.lock".into(), lock);
                        }
                        let path = s.db.export(&s.work.key, &files)?;
                        s.toast(format!("已导出至 {}", path.display()));
                        show_folder(&path)
                    });
                }
            });
        });
        ui.add_space(8.);
        section(ui, "历史快照");
        let mut restore = None;
        for (id, label) in &self.snapshots {
            ui.horizontal(|ui| {
                ui.label(label);
                if tab(ui, "恢复此版本", false) {
                    restore = Some(*id);
                }
            });
        }
        if let Some(id) = restore {
            self.dialog = Some(Dialog::Restore(id));
        }
        ui.add_space(12.);
        section(ui, "最近的课程项目");
        let ids = self.state.recent.clone();
        self.lesson_rows(ui, &ids);
    }
}
