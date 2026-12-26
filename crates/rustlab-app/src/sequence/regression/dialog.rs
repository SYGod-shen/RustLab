use super::*;

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Mode {
    Capture,
    Rename,
    Delete,
    Review,
}

pub(super) struct Edit {
    mode: Mode,
    item: Test,
    replace: Option<u64>,
    focus: bool,
    message: String,
    code: String,
}

impl Edit {
    fn new(mode: Mode, item: Test, source: &str) -> Self {
        Self {
            mode,
            replace: (mode != Mode::Capture).then_some(item.id),
            focus: matches!(mode, Mode::Capture | Mode::Rename),
            code: item.code(source),
            item,
            message: String::new(),
        }
    }

    fn proposed(&self, data: &book::Notebook) -> Result<(book::Notebook, Option<u64>)> {
        let mut next = data.clone();
        let id = if self.mode == Mode::Delete {
            next.remove(self.item.id)?
        } else {
            Some(next.put(self.item.clone(), self.replace)?)
        };
        next.validate()?;
        Ok((next, id))
    }
}

impl App {
    pub(crate) fn capture_regression(&mut self) {
        if !self.has_regressions() || self.run.job.is_some() {
            return;
        }
        let panel = &mut self.run.sequence;
        panel.pause();
        let item = panel.regression.book.data.draft(panel.current());
        panel.regression.edit = Some(Edit::new(Mode::Capture, item, &self.work.files[MAIN]));
        self.dialog = Some(Dialog::Regression);
    }

    pub(super) fn edit_regression(&mut self, mode: Mode) {
        if !self.has_regressions() || self.run.job.is_some() {
            return;
        }
        let lib = &mut self.run.sequence.regression;
        lib.pause();
        let Some(mut item) = lib.picked().cloned() else {
            return;
        };
        if mode == Mode::Review {
            item.expected = item.scene.expected();
            item.rule = RULE;
        }
        lib.edit = Some(Edit::new(mode, item, &self.work.files[MAIN]));
        self.dialog = Some(Dialog::Regression);
    }

    pub(crate) fn regression_editor(&mut self, ui: &mut Ui, closing: bool) -> bool {
        let lib = &mut self.run.sequence.regression;
        let Some(edit) = &mut lib.edit else {
            return true;
        };
        let c = palette(ui.ctx());
        let compact = ui.ctx().screen_rect().height() < 620.;
        ui.spacing_mut().item_spacing = if compact { vec2(6., 5.) } else { vec2(9., 8.) };
        ui.spacing_mut().button_padding = vec2(9., 5.);
        let mode = edit.mode;
        let header = match mode {
            Mode::Capture => "保存为回归测试",
            Mode::Rename => "重命名回归测试",
            Mode::Delete => "删除回归测试？",
            Mode::Review => "复核预期",
        };
        ui.horizontal(|ui| {
            section(ui, header);
            pill(ui, "04-10  ·  不计分", c.accent);
            if matches!(mode, Mode::Capture | Mode::Review) {
                let scene = &edit.item.scene;
                let note = format!(
                    "来自「{}」    {} 项起始任务    {} 步操作",
                    scene.name,
                    scene.initial.len(),
                    scene.steps.len()
                );
                ui.add(Label::new(txt(&note, 13., c.muted)).truncate())
                    .on_hover_text(note);
            }
        });
        let confirming = mode == Mode::Capture && edit.replace.is_some();
        if matches!(mode, Mode::Capture | Mode::Rename) && !confirming {
            ui.horizontal(|ui| {
                ui.label("测试名称");
                let name = ui.add(
                    TextEdit::singleline(&mut edit.item.name)
                        .id_salt("regression-name")
                        .hint_text("给测试起一个名字")
                        .char_limit(book::NAME)
                        .desired_width(ui.available_width()),
                );
                if std::mem::take(&mut edit.focus) {
                    name.request_focus();
                }
                if name.changed() {
                    edit.message.clear();
                }
            });
        }
        let existing = lib.book.data.named(&edit.item.name);
        if mode == Mode::Capture {
            // A new name gets its own ID. A confirmed replacement retains
            // the target ID even when the original scene was since deleted.
            let id = existing.map_or(lib.book.data.next_id, |t| t.id);
            if edit.item.id != id {
                edit.item.id = id;
                edit.code = edit.item.code(&self.work.files[MAIN]);
            }
        }
        match mode {
            Mode::Capture | Mode::Review => {
                let (note, ink) = if mode == Mode::Review {
                    (
                        format!(
                            "「{}」将按当前规则重新生成预期。输入和操作保持不变。",
                            edit.item.name
                        ),
                        c.gold,
                    )
                } else if confirming {
                    (
                        format!(
                            "将覆盖「{}」的输入和断言。原场景和其他测试保持不变。",
                            edit.item.name.trim()
                        ),
                        c.gold,
                    )
                } else if existing.is_some() {
                    (
                        "已有同名测试。换个名称可保留两份，或选择覆盖原测试。".into(),
                        c.gold,
                    )
                } else {
                    ("按题意生成预期。每步核对返回长度、标题顺序和完成状态，原场景改动不影响此测试。".into(), c.muted)
                };
                ui.add(Label::new(txt(note, 13., ink)).wrap());
                let height = (ui.ctx().screen_rect().height() - 289.).clamp(94., 360.);
                detail::code_preview(ui, &edit.code, height, None);
            }
            Mode::Delete => {
                ui.label(txt(
                    format!(
                        "将删除「{}」。原场景、练习源码和成绩都会保留。",
                        edit.item.name
                    ),
                    15.,
                    c.text,
                ));
            }
            Mode::Rename => caption(ui, "只修改显示名称，操作、预期和生成的函数名保持不变。"),
        }
        if let Some(error) = &lib.book.error {
            ui.add(Label::new(txt(error, 13., c.gold)).truncate())
                .on_hover_text(error);
        }
        if !edit.message.is_empty() {
            ui.add(Label::new(txt(&edit.message, 13., c.gold)).truncate())
                .on_hover_text(&edit.message);
        }
        ui.separator();
        let mut save = false;
        let mut cancel = false;
        let mut copy = false;
        let mut back = false;
        ui.horizontal(|ui| {
            if matches!(mode, Mode::Capture | Mode::Review)
                && secondary(ui, "复制 Rust 测试").clicked()
            {
                ui.ctx().copy_text(edit.code.clone());
                edit.message = "已复制完整测试，可放到 src/main.rs 顶层。".into();
            }
            if !compact && mode == Mode::Capture && !confirming {
                caption(ui, "Ctrl + S    保存后可反复运行");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = match mode {
                    Mode::Capture if confirming => "确认覆盖",
                    Mode::Capture if existing.is_some() => "覆盖同名测试",
                    Mode::Capture => "保存测试",
                    Mode::Rename => "保存名称",
                    Mode::Delete => "确认删除",
                    Mode::Review => "确认新预期",
                };
                if lib.book.error.is_some() {
                    copy = primary(ui, "另存副本");
                } else if mode == Mode::Delete || confirming {
                    save = ui.button(txt(label, 14., c.red)).clicked();
                } else {
                    save = primary(ui, label);
                }
                if confirming {
                    back = tab(ui, "返回改名", false);
                }
                cancel = tab(ui, "取消", false);
            });
        });
        if closing {
            return false;
        }
        if mode != Mode::Delete && !confirming && lib.book.error.is_none() {
            save |= ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S));
        }
        if cancel {
            return true;
        }
        if back {
            edit.replace = None;
            edit.message.clear();
            edit.focus = true;
        }
        if save || copy {
            if mode == Mode::Capture
                && edit.replace.is_none()
                && let Some(t) = existing
            {
                edit.replace = Some(t.id);
                return false;
            }
            let result = edit.proposed(&lib.book.data).and_then(|(next, id)| {
                if copy {
                    let path = next.copy_to(&self.db.root)?;
                    edit.message = format!("副本已保存到 {}", path.display());
                    lib.copied = Some(path);
                    return Ok(None);
                }
                lib.book.commit(&self.db.root, next)?;
                Ok(Some(id))
            });
            match result {
                Err(e) => edit.message = format!("{e}"),
                Ok(Some(id)) => {
                    lib.select(id, ui.input(|i| i.time));
                    self.open_regressions();
                    return true;
                }
                Ok(None) => {}
            }
        }
        false
    }
}
