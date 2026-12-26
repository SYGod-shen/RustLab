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
                if tab_hint(ui, "换题练习", false, "试试中文、空白、空字符串或组合条件")
                {
                    self.preset = 0;
                    self.confirm = Some(Confirm::Challenge);
                }
                if !writing && ui.available_width() > 96. {
                    let key = &mut self.book.data.draft.key;
                    let wrapped = key.starts_with('\t') && key.ends_with('\t') && key.len() >= 2;
                    if ui
                        .add_enabled_ui(wrapped || key.chars().count() + 2 <= MAX_FIELD, |ui| {
                            tab_hint(
                                ui,
                                if wrapped {
                                    "去掉 Tab"
                                } else {
                                    "两端加 Tab"
                                },
                                wrapped,
                                "为关键词添加或去掉两端各一个真实的制表符",
                            )
                        })
                        .inner
                    {
                        *key = if wrapped {
                            key[1..key.len() - 1].into()
                        } else {
                            format!("\t{key}\t")
                        };
                    }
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
        ui.label(txt("怎样让一条断言识别不同的错误？", 17., c.text).strong());
        caption(
            ui,
            "01   换一个位置，试试不同的空白字符。标题和关键词都为空时又会怎样？",
        );
        if self.hint >= 2 {
            caption(
                ui,
                "02   先让参考实现通过，再观察哪些样本失败。用「两端加 Tab」换一种空白。",
            );
        }
        if self.hint >= 3 {
            ui.label(txt(format!("03   {EXAMPLE}"), 15., c.accent).monospace());
            caption(
                ui,
                "再试试把关键词换成 \"\\tRuSt\\t\"。最后把两个参数都写成 \"\"，观察每组差异。",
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
}
