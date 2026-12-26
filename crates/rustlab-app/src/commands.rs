//! Search operations and lessons in one modal without stealing editor input.
use super::*;

#[derive(Default)]
pub(super) struct Menu {
    query: String,
    cursor: usize,
    composing: bool,
    focus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Command {
    Navigate(Intent),
    Settings(bool),
    Mode(bool),
    Accent(Accent),
    Motion,
    Guide,
    Terminal,
    Sequence,
    CaptureRegression,
    Regressions,
    CaseLab,
    SavedCases,
    GuideSide,
    Compact,
    ResetLayout,
    ZoomDefault,
    Save,
    Run(Action),
    Edit(EditorAction),
    Compare,
    Stop,
}

impl Command {
    pub(super) fn navigates(self) -> bool {
        matches!(
            self,
            Self::Navigate(_) | Self::Settings(_) | Self::Edit(_) | Self::Compare
        )
    }
}

struct Entry {
    command: Command,
    title: String,
    hint: &'static str,
    group: &'static str,
    rank: u8,
}

impl App {
    pub(super) fn open_commands(&mut self) {
        self.commands = Menu {
            focus: true,
            ..Default::default()
        };
        self.dialog = Some(Dialog::Commands);
    }

    fn matches(&self) -> Vec<Entry> {
        let query = self.commands.query.trim().to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let mut items = Vec::new();
        let mut add =
            |command, group: &'static str, label: &str, hint: &'static str, aliases: &str| {
                let rank = if query.is_empty() {
                    1
                } else {
                    let title = label.to_lowercase();
                    let key = format!("{title} {group} {aliases}");
                    if !words.iter().all(|word| key.contains(word)) {
                        return;
                    }
                    if title == query {
                        0
                    } else if title.starts_with(&query) {
                        1
                    } else if title.contains(&query) {
                        2
                    } else {
                        3
                    }
                };
                items.push(Entry {
                    command,
                    title: label.to_owned(),
                    hint,
                    group,
                    rank,
                });
            };
        add(
            Command::Navigate(Intent::Search),
            "导航",
            "搜索课程",
            "Ctrl + K",
            "search courses",
        );
        let busy = self.run.job.is_some();
        if self.page == Page::Learn {
            add(
                Command::Save,
                "工作台",
                "保存代码和笔记",
                "Ctrl + S",
                "save",
            );
            if self.mode != Mode::Free {
                add(
                    Command::Guide,
                    "工作台",
                    if self.wide {
                        "显示讲解面板"
                    } else {
                        "隐藏讲解面板"
                    },
                    "Ctrl + B",
                    "专注 focus guide",
                );
            }
            add(
                Command::Terminal,
                "工作台",
                if self.run.expanded {
                    "收起控制台"
                } else {
                    "展开控制台"
                },
                "Ctrl + J",
                "terminal console",
            );
            if self.has_case_lab() {
                add(
                    Command::CaseLab,
                    "工作台",
                    if self.case_lab_visible() {
                        "收起写测试"
                    } else {
                        "打开写测试"
                    },
                    "F6",
                    "个人测试 断言 assert",
                );
                add(
                    Command::SavedCases,
                    "工作台",
                    "我的测试",
                    "Shift + F8",
                    "写测试 已保存 个人用例 列表",
                );
                if !busy {
                    add(
                        Command::Run(Action::CheckCase),
                        "工作台",
                        "检验用例",
                        "Ctrl + F6",
                        "写测试 参考实现",
                    );
                    add(
                        Command::Run(Action::TryCase),
                        "工作台",
                        if self.case_list_visible() {
                            "只测选中的用例"
                        } else {
                            "测我的代码"
                        },
                        "Ctrl + Shift + F6",
                        "写测试 个人用例",
                    );
                    add(
                        Command::Run(Action::Batch),
                        "工作台",
                        "运行全部个人测试",
                        "F8",
                        "写测试 批量 我的测试",
                    );
                }
            }
            if self.has_regressions() {
                add(
                    Command::Regressions,
                    "工作台",
                    "我的回归测试",
                    "Shift + F8",
                    "回归测试 列表",
                );
                if !busy {
                    add(
                        Command::CaptureRegression,
                        "工作台",
                        "保存为回归测试",
                        "Alt + F8",
                        "自编场景 保存",
                    );
                    add(
                        Command::Run(Action::Regression { selected: true }),
                        "工作台",
                        "只测选中的回归测试",
                        "Ctrl + Shift + F6",
                        "回归 单条",
                    );
                    add(
                        Command::Run(Action::Regression { selected: false }),
                        "工作台",
                        "运行全部回归测试",
                        "F8",
                        "批量 回归",
                    );
                }
            }
            if self.has_sequence() {
                add(
                    Command::Sequence,
                    "工作台",
                    if self.sequence_visible() {
                        "收起连续自测"
                    } else {
                        "打开连续自测"
                    },
                    "F6",
                    "连续自测 逐步对照 sequence",
                );
                if !busy {
                    add(
                        Command::Run(Action::Sequence),
                        "工作台",
                        "运行连续自测",
                        "Ctrl + F6",
                        "sequence",
                    );
                }
            }
            if !busy {
                add(
                    Command::Run(Action::Run),
                    "工作台",
                    "运行代码",
                    "Ctrl + Enter",
                    "run",
                );
                add(
                    Command::Run(Action::Check),
                    "工作台",
                    "检查代码",
                    "",
                    "check cargo",
                );
                if self.mode.submittable() {
                    add(Command::Run(Action::Test), "工作台", "提交验收", "", "test");
                }
                if self.mode != Mode::Free {
                    let index = self.active_index();
                    if index > 0 {
                        add(
                            Command::Navigate(Intent::Open(index - 1)),
                            "工作台",
                            "上一节课",
                            "",
                            "previous",
                        );
                    }
                    if index + 1 < self.lessons.len() {
                        add(
                            Command::Navigate(Intent::Open(index + 1)),
                            "工作台",
                            "下一节课",
                            "",
                            "next",
                        );
                    }
                }
                add(
                    Command::Compare,
                    "编辑器",
                    if self.comparison.is_some() {
                        "返回编辑"
                    } else {
                        "对比版本"
                    },
                    "Ctrl + Shift + D",
                    "diff 快照",
                );
                if self.comparison.is_none() {
                    add(
                        Command::Run(Action::Format),
                        "编辑器",
                        "格式化项目",
                        "Alt + Shift + F",
                        "format rustfmt",
                    );
                    for (label, action) in editor_bar::MENU {
                        let (name, key) = label.split_once("    ").unwrap_or((label, ""));
                        add(
                            Command::Edit(*action),
                            "编辑器",
                            name,
                            key,
                            match action {
                                EditorAction::Find => "find search",
                                EditorAction::Replace => "replace",
                                EditorAction::GoTo => "goto",
                                EditorAction::Undo => "undo",
                                EditorAction::Redo => "redo",
                                EditorAction::Comment => "comment",
                                EditorAction::Fold | EditorAction::Unfold => "fold",
                                _ => "",
                            },
                        );
                    }
                }
            }
        }
        if busy && !self.run.stopping {
            add(Command::Stop, "任务", "停止当前任务", "", "stop cancel");
        }
        for (page, title) in PAGES {
            if page != Page::Settings && (page != self.page || !query.is_empty()) {
                add(
                    Command::Navigate(Intent::Go(page)),
                    "导航",
                    title,
                    "",
                    match page {
                        Page::Home => "home",
                        Page::Course => "course",
                        Page::Learn => "workbench editor",
                        Page::Lab => "lab",
                        Page::Project => "projects 快照",
                        Page::Review => "review",
                        _ => "",
                    },
                );
            }
        }
        add(
            Command::Settings(false),
            "设置",
            "外观与布局",
            "",
            "主题 settings appearance",
        );
        add(
            Command::Settings(true),
            "设置",
            "环境与数据",
            "",
            "环境与设置 rust 工具链 依赖 environment",
        );
        let colors = self.colors();
        add(
            Command::Mode(!colors.light),
            "外观",
            if colors.light {
                "切换到深色模式"
            } else {
                "切换到浅色模式"
            },
            "",
            if colors.light {
                "暗色 dark theme"
            } else {
                "亮色 light theme"
            },
        );
        for accent in Accent::ALL {
            add(
                Command::Accent(accent),
                "主题色",
                accent.label(),
                if accent == colors.hue { "当前" } else { "" },
                accent.key(),
            );
        }
        add(
            Command::Motion,
            "外观",
            if self.state.reduce_motion {
                "开启界面动效"
            } else {
                "关闭界面动效"
            },
            "",
            "动画 animation",
        );
        add(
            Command::Compact,
            "布局",
            if self.state.layout.compact_nav {
                "展开导航栏"
            } else {
                "使用紧凑导航栏"
            },
            "",
            "sidebar",
        );
        add(
            Command::GuideSide,
            "布局",
            if self.state.layout.guide_right {
                "讲解面板移至左侧"
            } else {
                "讲解面板移至右侧"
            },
            "",
            "guide",
        );
        add(
            Command::ResetLayout,
            "布局",
            "恢复默认布局",
            "",
            "layout reset",
        );
        add(
            Command::ZoomDefault,
            "外观",
            "恢复默认缩放",
            "Ctrl + 0",
            "zoom 100%",
        );
        if !query.is_empty() && !busy {
            for (index, lesson) in self.lessons.iter().enumerate() {
                add(
                    Command::Navigate(Intent::Open(index)),
                    "课程",
                    &format!("{}    {}", lesson.id(), lesson.title),
                    "打开",
                    STAGES[index / 10],
                );
            }
        }
        if !query.is_empty() {
            items.sort_by_key(|item| item.rank);
        }
        items
    }

    pub(super) fn command_menu(&mut self, ui: &mut Ui, closing: bool) -> Option<Command> {
        let colors = palette(ui.ctx());
        let id = Id::new("rustlab-command-search");
        let opening = std::mem::take(&mut self.commands.focus);
        let ime = !closing && composing(ui, id, &mut self.commands.composing);
        let (up, down, enter) = if closing || ime {
            (false, false, false)
        } else {
            ui.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                    i.consume_key(Modifiers::NONE, Key::Enter),
                )
            })
        };
        ui.horizontal(|ui| {
            section(ui, "命令面板");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                caption(ui, "Esc  关闭");
            });
        });
        let field = ui.add(
            TextEdit::singleline(&mut self.commands.query)
                .id(id)
                .desired_width(f32::INFINITY)
                .background_color(colors.editor)
                .hint_text(txt("搜索操作、主题或课程编号…", 15., colors.muted))
                .margin(Margin::symmetric(14, 11)),
        );
        if !closing && (opening || !field.has_focus()) {
            field.request_focus();
        }
        let reset = opening || field.changed();
        if reset {
            self.commands.cursor = 0;
        }
        let items = self.matches();
        let count = items.len();
        let cursor = &mut self.commands.cursor;
        *cursor = (*cursor).min(count.saturating_sub(1));
        if count > 0 {
            if down {
                *cursor = (*cursor + 1) % count;
            }
            if up {
                *cursor = (*cursor + count - 1) % count;
            }
        }
        let mut picked = None;
        if enter {
            picked = items.get(*cursor).map(|item| item.command);
        }
        let height = (ui.ctx().screen_rect().height() - 236.).clamp(130., 322.);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let mut list = ui.new_child(UiBuilder::new().id_salt("command-results").max_rect(rect));
        if count == 0 {
            list.vertical_centered(|ui| {
                ui.add_space(height * 0.3);
                section(ui, "没有匹配的操作或课程");
                caption(ui, "试试「浅色」「工作台」或「03-05」");
            });
        } else {
            let mut area = ScrollArea::vertical()
                .max_height(height)
                .id_salt("command-list")
                .auto_shrink([false, false]);
            if reset {
                area = area.vertical_scroll_offset(0.);
            }
            area.show(&mut list, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                for (index, item) in items.iter().enumerate() {
                    let selected = index == *cursor;
                    let (_, r) = ui.allocate_space(vec2(ui.available_width() - 10., 43.));
                    if selected && (up || down) {
                        ui.scroll_to_rect_animation(r, None, style::ScrollAnimation::none());
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let hit = ui
                        .interact(r, ui.id().with(("cmd", &item.title)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let hot = hover_amount(&hit);
                    let focus =
                        toggle_amount(ui.ctx(), hit.id.with("active"), selected, timing::HOVER);
                    let p = ui.painter();
                    p.rect_filled(
                        r,
                        8.,
                        blend(
                            blend(colors.panel, colors.raised, hot),
                            colors.selected,
                            focus,
                        ),
                    );
                    if focus > 0. {
                        let marker = Rect::from_center_size(
                            r.left_center() + vec2(2., 0.),
                            vec2(3., 20. * focus),
                        );
                        p.rect_filled(marker, 2., colors.accent.gamma_multiply(focus));
                    }
                    let start = r.left_center() + vec2(11., 0.);
                    p.text(
                        start,
                        Align2::LEFT_CENTER,
                        item.group,
                        FontId::proportional(12.),
                        if selected {
                            colors.accent
                        } else {
                            colors.muted
                        },
                    );
                    let mut job = text::LayoutJob::simple_singleline(
                        item.title.clone(),
                        FontId::proportional(15.),
                        colors.text,
                    );
                    job.wrap = text::TextWrapping::truncate_at_width((r.width() - 211.).max(118.));
                    let galley = p.layout_job(job);
                    let pos = start + vec2(58., -galley.size().y / 2.);
                    p.galley(pos, galley, colors.text);
                    let hint = if item.hint.is_empty() && selected {
                        "Enter"
                    } else {
                        item.hint
                    };
                    p.text(
                        r.right_center() - vec2(12., 0.),
                        Align2::RIGHT_CENTER,
                        hint,
                        FontId::proportional(13.),
                        if selected {
                            colors.accent
                        } else {
                            colors.muted
                        },
                    );
                    hit.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::SelectableLabel,
                            true,
                            selected,
                            &item.title,
                        )
                    });
                    if !closing && hit.clicked() {
                        picked = Some(item.command);
                    }
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            caption(ui, "↑  ↓  选择     Enter  执行");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                caption(ui, format!("共 {count} 项"));
            });
        });
        if closing { None } else { picked }
    }

    pub(super) fn execute_command(&mut self, ctx: &Context, command: Command) {
        let colors = self.colors();
        match command {
            Command::Navigate(intent) => self.nav.send(intent),
            Command::Settings(environment) => {
                self.environment_tab = environment;
                self.nav.go(Page::Settings);
            }
            Command::Mode(light) => self.change_colors(ctx, light, colors.hue),
            Command::Accent(hue) => self.change_colors(ctx, colors.light, hue),
            Command::Motion => {
                self.state.reduce_motion = !self.state.reduce_motion;
                set_motion_enabled(ctx, !self.state.reduce_motion);
                self.motion.finish();
                self.attempt(|s| s.db.save(&s.state));
            }
            Command::Guide => self.toggle_guide(ctx),
            Command::Terminal => self.toggle_terminal(),
            Command::Sequence => self.toggle_sequence(),
            Command::Regressions => self.open_regressions(),
            Command::CaptureRegression => self.capture_regression(),
            Command::CaseLab => self.toggle_case_lab(),
            Command::SavedCases => self.open_saved_cases(),
            Command::GuideSide => self.state.layout.guide_right = !self.state.layout.guide_right,
            Command::Compact => self.state.layout.compact_nav = !self.state.layout.compact_nav,
            Command::ResetLayout => self.reset_layout(ctx),
            Command::ZoomDefault => self.apply_zoom(ctx, 100),
            Command::Save => self.attempt(|s| {
                s.persist()?;
                s.toast("已保存");
                Ok(())
            }),
            Command::Run(a) => {
                if a == Action::Sequence {
                    self.open_sequence();
                }
                self.launch(a);
            }
            Command::Edit(action) => self.work.editor.request(action),
            Command::Compare => self.compare(),
            Command::Stop => self.stop_job(),
        }
        ctx.request_repaint();
    }
}
