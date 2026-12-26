use super::{model::*, panel::Screen, *};

fn field(ui: &mut Ui, id: &str, label: &str, text: &mut String, width: f32) {
    let c = palette(ui.ctx());
    ui.add_sized([48., 26.], Label::new(txt(label, 14., c.muted)));
    ui.add(
        TextEdit::singleline(text)
            .id_salt(id)
            .desired_width(width)
            .margin(Margin::symmetric(8, 5))
            .char_limit(MAX_FIELD)
            .hint_text("空字符串"),
    );
}

/// The syntax preview uses escaped literals, including whitespace. A long
/// assertion scrolls horizontally so users can inspect and copy the full text.
fn preview(ui: &mut Ui, source: &str, case: Option<&Case>, compact: bool) {
    let c = palette(ui.ctx());
    let mut code = text::LayoutJob::default();
    let mut add = |text: &str, color| {
        code.append(text, 0., TextFormat::simple(FontId::monospace(14.), color))
    };
    if !compact {
        add("#[test]\n", c.gold);
        add("fn ", c.accent);
        add(&Case::fn_name(source), c.blue);
        add("() {\n    ", c.text);
    }
    if let Some(case) = case {
        add("assert!", c.accent);
        add(if case.expected { "(" } else { "(!" }, c.text);
        add("matches", c.blue);
        add("(", c.text);
        add(&format!("{:?}", case.title), c.gold);
        add(", ", c.text);
        add(&format!("{:?}", case.key), c.gold);
        add("));", c.text);
    } else {
        add("// 选好预期后，在这里查看断言", c.muted);
    }
    if !compact {
        add("\n}", c.text);
    }
    Frame::new()
        .fill(c.editor)
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::horizontal()
                .id_salt("case-preview")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(Label::new(code).extend().selectable(true));
                });
        });
}

impl Panel {
    pub(super) fn inputs(&mut self, ui: &mut Ui, screen: &Screen<'_>) {
        let writing = self.book.data.draft.line.is_some();
        let old = self.book.data.draft.clone();
        ui.horizontal(|ui| {
            if tab(ui, "引导填写", !writing)
                && writing
                && self.book.data.draft.switch_to_form().is_err()
            {
                self.confirm = Some(Confirm::DiscardLine);
            }
            if tab(ui, "手写一行", writing) && !writing {
                self.book.data.draft.start_writing();
                self.focus_line = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab_hint(ui, "换题练习", false, "换一个中文标题，自己设计用例")
                {
                    self.confirm = Some(Confirm::Challenge);
                }
            });
        });
        let draft = &mut self.book.data.draft;
        let c = palette(ui.ctx());
        if let Some(line) = &mut draft.line {
            ui.label(txt("#[test]", 14., c.gold).monospace());
            ui.label(
                txt(
                    format!("fn {}() {{", Case::fn_name(&screen.files[MAIN])),
                    14.,
                    c.blue,
                )
                .monospace(),
            );
            let edit = ui.add(
                TextEdit::singleline(line)
                    .id_salt("case-manual")
                    .desired_width(f32::INFINITY)
                    .font(TextStyle::Monospace)
                    .char_limit(MAX_LINE)
                    .margin(Margin::symmetric(10, 8))
                    .hint_text("assert!(matches(\"…\", \"…\"));"),
            );
            if std::mem::take(&mut self.focus_line) {
                edit.request_focus();
            }
            ui.label(txt("}", 14., c.blue).monospace());
            if let Err(e) = draft.case() {
                ui.label(txt(e.to_string(), 13., c.gold));
            } else {
                caption(
                    ui,
                    "只运行这条断言。切换到「引导填写」可查看两个字符串的值。",
                );
            }
        } else {
            ui.horizontal(|ui| {
                field(
                    ui,
                    "case-title",
                    "标题",
                    &mut draft.title,
                    ui.available_width() - 74.,
                );
            });
            ui.horizontal(|ui| {
                let shortcuts = draft.title == model::DEFAULT_TITLE;
                field(
                    ui,
                    "case-key",
                    "关键词",
                    &mut draft.key,
                    (ui.available_width() - if shortcuts { 244. } else { 74. }).max(64.),
                );
                if shortcuts {
                    for key in ["阅读", "rust", "Go"] {
                        if tab(ui, key, key == draft.key) {
                            draft.key = key.into();
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized([48., 26.], Label::new(txt("预期", 14., c.muted)));
                for (value, label) in [(true, "应该找到"), (false, "应该找不到")] {
                    let selected = draft.expected == Some(value);
                    if tab(ui, label, selected) {
                        draft.expected = Some(value);
                    }
                }
                if let Some(expect) = draft.expected {
                    ui.label(txt(format!("→  {expect}"), 14., c.accent).monospace());
                }
            });
            preview(
                ui,
                &screen.files[MAIN],
                draft.case().ok().as_ref(),
                screen.narrow,
            );
        }
        if *draft != old {
            self.message.clear();
            self.why = false;
            self.completed_at = None;
        }
    }

    pub(super) fn code(&self, ui: &mut Ui, files: &Files) {
        section(ui, "可复制的单元测试");
        if let Ok(case) = self.book.data.draft.case() {
            preview(ui, &files[MAIN], Some(&case), false);
            caption(
                ui,
                "可放在 src/main.rs 顶层。「复制 Rust 测试」只写入剪贴板。",
            );
            caption(ui, "自行粘贴进练习后，提交验收时会运行该文件中的测试。");
        } else {
            caption(ui, "完成一条有效的断言后，这里会显示完整的 Rust 测试函数。");
        }
    }

    pub(super) fn hints(&mut self, ui: &mut Ui) {
        let c = palette(ui.ctx());
        ui.label(txt("怎样让这个测试发现错误？", 17., c.text).strong());
        caption(
            ui,
            "01   只改关键词，分别试试标题的开头、中间和末尾。哪里还能找到它？",
        );
        if self.hint >= 2 {
            caption(
                ui,
                "02   同一条断言要在参考实现上通过，在样本 A 上失败。先对比两个返回值。",
            );
        }
        if self.hint >= 3 {
            ui.label(txt(format!("03   {EXAMPLE}"), 15., c.accent).monospace());
            caption(
                ui,
                "标题中间有 Rust。搜索忽略 ASCII 大小写，所以 rust 应该能找到。",
            );
        }
        ui.horizontal(|ui| {
            if self.hint < 3
                && secondary(
                    ui,
                    if self.hint == 1 {
                        "下一条提示"
                    } else {
                        "看示范断言"
                    },
                )
                .clicked()
            {
                self.hint += 1;
            }
            if tab(ui, "继续填写", false) {
                self.view = View::Write;
            }
        });
    }

    pub(super) fn saved(&mut self, ui: &mut Ui, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        if let Some(e) = &self.book.error {
            ui.label(txt(e, 14., c.gold));
            if let Some(path) = &self.book.copy {
                ui.label(txt(format!("草稿副本  {}", path.display()), 13., c.muted));
            }
            if secondary(ui, "另存副本").clicked() {
                self.message = match self.book.save_copy(screen.home) {
                    Ok(()) => "已另存草稿".into(),
                    Err(e) => format!("另存失败  {e}"),
                };
            }
        }
        let case = self.book.data.draft.case().ok();
        let valid = case.as_ref().is_some_and(|case| self.valid(case));
        ui.horizontal(|ui| {
            ui.label(txt("用例名称", 14., c.text));
            let edit = ui.add(
                TextEdit::singleline(&mut self.book.data.draft.name)
                    .id_salt("personal-name")
                    .char_limit(MAX_NAME)
                    .desired_width(215.)
                    .margin(Margin::symmetric(8, 5)),
            );
            if std::mem::take(&mut self.focus_name) {
                edit.request_focus();
            }
            let can_save = valid
                && !self.book.data.draft.name.trim().is_empty()
                && self.book.error.is_none()
                && !screen.busy;
            if ui
                .add_enabled_ui(can_save, |ui| primary(ui, "确认保存"))
                .inner
            {
                if self.book.data.saved.is_some() {
                    self.confirm = Some(Confirm::Replace);
                } else {
                    self.remember(screen.home);
                }
            }
        });
        if valid {
            if let Some(case) = case {
                ui.label(txt(case.assertion(), 14., c.blue).monospace());
            }
        } else {
            caption(ui, "检验预期后可保存当前用例。草稿和已保存的用例分开保留。");
        }
        ui.separator();
        if let Some(saved) = &self.book.data.saved {
            ui.horizontal_wrapped(|ui| {
                pill(ui, "已保存", c.accent);
                ui.label(txt(&saved.name, 15., c.text).strong());
                if secondary(ui, "载入编辑").clicked() {
                    self.confirm = Some(Confirm::Restore);
                }
                if tab(ui, "删除用例", false) {
                    self.confirm = Some(Confirm::Delete);
                }
            });
            ui.label(txt(saved.case.assertion(), 14., c.text).monospace());
            caption(ui, "载入后可改名或修改断言。重开客户端后需重新检验预期。");
        } else {
            caption(
                ui,
                "还没有保存的用例。这次试用可保存一条，未完成的草稿会自动保留。",
            );
        }
    }

    fn remember(&mut self, home: &Path) {
        let d = &self.book.data.draft;
        let Ok(case) = d.case() else { return };
        if !self.valid(&case) || d.name.trim().is_empty() {
            return;
        }
        let item = Saved {
            case,
            name: d.name.trim().into(),
        };
        if self.book.remember(home, Some(item)).is_ok() {
            self.message = "已保存到「我的测试」".into();
        }
    }

    pub(super) fn confirmation(&mut self, ui: &mut Ui, action: Confirm, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        let name = self
            .book
            .data
            .saved
            .as_ref()
            .map(|s| s.name.as_str())
            .unwrap_or_default();
        let (title, button) = match action {
            Confirm::DiscardLine => (
                "这条断言还没写完。丢弃手写内容，返回填写区？".into(),
                "丢弃手写内容",
            ),
            Confirm::Challenge => (
                "用「写周报」替换当前草稿？已保存的用例会保留。".into(),
                "开始练习",
            ),
            Confirm::Restore => (format!("用「{name}」替换当前草稿？"), "确认载入"),
            Confirm::Delete => (
                format!("删除已保存的「{name}」？当前草稿会保留。"),
                "确认删除",
            ),
            Confirm::Replace => (format!("用当前草稿覆盖已保存的「{name}」？"), "确认覆盖"),
        };
        ui.label(txt(title, 16., c.text).strong());
        ui.horizontal(|ui| {
            if primary(ui, button) {
                self.confirm = None;
                match action {
                    Confirm::DiscardLine => self.book.data.draft.line = None,
                    Confirm::Challenge => {
                        self.book.data.draft = Draft {
                            title: "写周报".into(),
                            key: String::new(),
                            name: "中文搜索".into(),
                            ..Draft::default()
                        };
                        self.reset_view();
                    }
                    Confirm::Replace => self.remember(screen.home),
                    Confirm::Restore => {
                        if let Some(saved) = self.book.data.saved.clone() {
                            self.book.data.draft.use_case(saved.case);
                            self.book.data.draft.name = saved.name;
                            self.reset_view();
                        }
                    }
                    Confirm::Delete => {
                        if self.book.remember(screen.home, None).is_ok() {
                            self.message = "已删除用例".into();
                        }
                    }
                }
            }
            if secondary(ui, "取消").clicked() {
                self.confirm = None;
            }
        });
    }
}
