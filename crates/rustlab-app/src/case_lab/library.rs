//! Saved tests have stable IDs. A draft is a separate object, even while
//! editing a saved test. The proof index is in memory and never awards credit.
use super::{
    batch::{Row, Status},
    book::{KeyId, RULE},
    model::{Draft, MAX_NAME},
    panel::{Click, Screen},
    *,
};
use std::collections::BTreeMap;

mod list;

#[derive(Default)]
pub(super) struct Library {
    pub selected: Option<KeyId>,
    pub filter: Option<usize>,
    pub proofs: BTreeMap<KeyId, (Case, Outcome)>,
    pub scroll: bool,
    pub show_batch: bool,
    rename: String,
    as_new: bool,
    pub batch_phase: bool,
}

impl Library {
    fn proof(&self, s: &Saved) -> Option<Outcome> {
        self.proofs
            .get(&s.id)
            .filter(|(case, _)| case == &s.case && s.rule == RULE)
            .map(|(_, v)| *v)
    }
    fn hits(&self, s: &Saved) -> [bool; 3] {
        self.proof(s).map(Outcome::hits).unwrap_or_default()
    }
    fn select(&mut self, id: Option<KeyId>) {
        self.selected = id;
        self.filter = None;
        self.scroll = true;
    }
}

impl Panel {
    pub(super) fn begin_save(&mut self) {
        self.view = View::Save;
        self.message.clear();
        self.focus_name = true;
        self.library.as_new = self.book.data.editing.is_none();
    }

    fn fail(&mut self, e: anyhow::Error) {
        self.message = e.to_string();
    }

    fn save_case(&mut self, root: &Path, id: Option<KeyId>) {
        let d = &self.book.data.draft;
        let Ok(case) = d.case() else { return };
        if !self.valid(&case) {
            self.message = "请先检验这条断言".into();
            return;
        }
        let name = d.name.clone();
        match self.book.save(root, id, &name, case.clone()) {
            Ok(id) => {
                self.library.select(Some(id));
                self.remember_observation(&case, self.comparison.as_ref().unwrap().outcome);
                self.message = format!("已保存「{}」", name.trim());
                self.view = View::Saved;
            }
            Err(e) => self.fail(e),
        }
    }

    fn rename_case(&mut self, root: &Path) {
        let Some(id) = self.library.selected else {
            return;
        };
        match self.book.rename(root, id, &self.library.rename) {
            Ok(()) => {
                self.view = View::Saved;
                self.message = "已改名".into();
            }
            Err(e) => self.fail(e),
        }
    }

    pub(super) fn name_form(&mut self, ui: &mut Ui, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        let rename = self.view == View::Rename;
        let editing = self
            .book
            .data
            .editing
            .and_then(|id| self.book.data.item(id))
            .cloned();
        ui.horizontal(|ui| {
            ui.label(
                txt(
                    if rename {
                        "修改用例名"
                    } else {
                        "保存用例"
                    },
                    17.,
                    c.text,
                )
                .strong(),
            );
            if !rename && let Some(item) = &editing {
                for (value, label) in [(false, "更新原用例"), (true, "另存新用例")] {
                    if tab(ui, label, self.library.as_new == value) && value != self.library.as_new
                    {
                        self.library.as_new = value;
                        self.book.data.draft.name = if value {
                            self.book.data.unique_name(&item.name)
                        } else {
                            item.name.clone()
                        };
                        self.focus_name = true;
                    }
                }
            }
        });
        let mut submit = false;
        ui.horizontal(|ui| {
            caption(ui, "名称");
            let text = if rename {
                &mut self.library.rename
            } else {
                &mut self.book.data.draft.name
            };
            let response = ui.add(
                TextEdit::singleline(text)
                    .id_salt(("personal-name", rename))
                    .char_limit(MAX_NAME)
                    .desired_width(ui.available_width().clamp(180., 300.))
                    .margin(Margin::symmetric(8, 5))
                    .hint_text("例如「前后有制表符」"),
            );
            if std::mem::take(&mut self.focus_name) {
                response.request_focus();
            }
            if response.changed() {
                self.message.clear();
            }
            let enabled = !text.trim().is_empty() && !screen.busy && self.book.error.is_none();
            submit = ui
                .add_enabled_ui(enabled, |ui| {
                    primary(
                        ui,
                        if rename {
                            "确认改名"
                        } else {
                            "确认保存"
                        },
                    )
                })
                .inner
                || (enabled && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            if secondary(ui, "取消").clicked() {
                self.view = if rename { View::Saved } else { View::Write };
                self.message.clear();
            }
        });
        let data = &self.book.data;
        if rename {
            if let Some(item) = self.library.selected.and_then(|id| data.item(id)) {
                caption(ui, format!("原名  {}", item.name));
                ui.label(txt(item.case.assertion(), 14., c.blue).monospace());
            }
            if submit {
                self.rename_case(screen.home);
            }
            return;
        }
        let Some(case) = data.draft.case().ok().filter(|v| self.valid(v)) else {
            caption(ui, "当前预期尚未检验，请回到「设计用例」。");
            return;
        };
        let named = data.named(&data.draft.name);
        let target = if self.library.as_new {
            named
        } else {
            data.editing
        };
        let collision = !self.library.as_new && named.is_some() && named != target;
        if collision {
            ui.label(txt("已存在同名的其他用例，请改名后保存。", 14., c.gold));
        } else if let Some(old) = target.and_then(|id| data.item(id)) {
            caption(ui, format!("将更新「{}」，原来的断言如下", old.name));
            ui.label(txt(old.case.assertion(), 13., c.muted).monospace());
        } else {
            caption(ui, format!("新用例将排在第 {} 位。", data.saved.len() + 1));
        }
        ui.label(txt(case.assertion(), 14., c.blue).monospace());
        if submit && !collision {
            if let Some(id) = target {
                self.confirm = Some(Confirm::Replace(id));
            } else {
                self.save_case(screen.home, None);
            }
        }
    }

    pub(super) fn library_actions(&mut self, ui: &mut Ui, screen: &Screen<'_>, click: &mut Click) {
        let id = self.library.selected;
        let pos = id.and_then(|id| self.book.data.saved.iter().position(|s| s.id == id));
        let editable = !screen.busy && self.book.error.is_none();
        if ui
            .add_enabled_ui(!screen.busy, |ui| secondary(ui, "新建用例").clicked())
            .inner
        {
            self.confirm = Some(Confirm::New);
        }
        if let (Some(id), Some(pos)) = (id, pos) {
            if ui
                .add_enabled_ui(!screen.busy, |ui| secondary(ui, "载入编辑").clicked())
                .inner
            {
                self.confirm = Some(Confirm::Restore(id));
            }
            if ui
                .add_enabled_ui(editable, |ui| tab(ui, "改名", false))
                .inner
            {
                self.library.rename = self.book.data.saved[pos].name.clone();
                self.view = View::Rename;
                self.message.clear();
                self.focus_name = true;
            }
            for (delta, label) in [(-1, "上移"), (1, "下移")] {
                let available = editable
                    && self.library.filter.is_none()
                    && pos
                        .checked_add_signed(delta)
                        .is_some_and(|n| n < self.book.data.saved.len());
                if ui
                    .add_enabled_ui(available, |ui| {
                        tab_hint(ui, label, false, "按列表顺序运行。取消筛选后可调序。")
                    })
                    .inner
                {
                    if let Err(e) = self.book.move_by(screen.home, id, delta) {
                        self.fail(e);
                    } else {
                        self.library.scroll = true;
                        self.message.clear();
                    }
                }
            }
            if ui
                .add_enabled_ui(editable, |ui| tab(ui, "删除用例", false))
                .inner
            {
                self.confirm = Some(Confirm::Delete(id));
            }
        }
        if !screen.narrow && !self.message.is_empty() {
            let c = palette(ui.ctx());
            let width = (ui.available_width() - 305.).clamp(10., 240.);
            ui.add_sized(
                [width, 24.],
                Label::new(txt(&self.message, 13., c.accent)).truncate(),
            )
            .on_hover_text(&self.message);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let can_run = !screen.busy && self.book.data.saved.iter().any(|s| s.rule == RULE);
            if ui
                .add_enabled_ui(can_run, |ui| primary(ui, "运行全部"))
                .inner
            {
                *click = Click::Batch;
            }
            let selected = pos.is_some_and(|i| self.book.data.saved[i].rule == RULE);
            if ui
                .add_enabled_ui(!screen.busy && selected, |ui| {
                    secondary(ui, "只测这条")
                        .on_hover_text("复核并运行选中的测试，保留当前草稿    Ctrl + Shift + F6")
                        .clicked()
                })
                .inner
            {
                *click = Click::Try;
            }
            if !self.batch.rows.is_empty() && secondary(ui, "批量输出").clicked() {
                self.library.show_batch = true;
                self.library.batch_phase = self.batch.personal_log.is_empty();
                self.view = View::Raw;
            }
        });
    }

    pub(super) fn confirmation(&mut self, ui: &mut Ui, action: Confirm, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        let name = |id| {
            self.book
                .data
                .item(id)
                .map(|s| s.name.as_str())
                .unwrap_or_default()
        };
        let (text, button) = match action {
            Confirm::New => (
                "新建一条用例，替换当前草稿？已保存的测试会保留。".into(),
                "确认新建",
            ),
            Confirm::DiscardLine => (
                "这条断言还没写完。丢弃手写内容，返回填写区？".into(),
                "丢弃手写内容",
            ),
            Confirm::Challenge => (
                "换一组输入，自己判断预期。开始后会替换当前草稿。".into(),
                "开始练习",
            ),
            Confirm::Restore(id) => (
                format!("用「{}」替换当前草稿？修改后需要重新保存。", name(id)),
                "确认载入",
            ),
            Confirm::Delete(id) => (
                format!("删除已保存的「{}」？当前草稿会保留。", name(id)),
                "确认删除",
            ),
            Confirm::Replace(id) => (
                format!(
                    "用「{}」覆盖已保存的「{}」？",
                    self.book.data.draft.name.trim(),
                    name(id)
                ),
                "确认覆盖",
            ),
        };
        ui.label(txt(text, 16., c.text).strong());
        if action == Confirm::Challenge {
            ui.horizontal_wrapped(|ui| {
                for (index, label) in ["中文标题", "制表符", "空输入", "组合条件"]
                    .into_iter()
                    .enumerate()
                {
                    if tab(ui, label, self.preset == index) {
                        self.preset = index;
                    }
                }
            });
            let d = self.exercise();
            ui.label(txt(format!("matches({:?}, {:?})", d.title, d.key), 15., c.blue).monospace());
            caption(
                ui,
                [
                    "自己找一个中文关键词。",
                    "关键词两端各有一个真实的 Tab。",
                    "两个字符串都为空。",
                    "关键词在标题中间，还带有 Tab 和大小写变化。",
                ][self.preset],
            );
        }
        if let Confirm::Replace(id) = action
            && let Some(old) = self.book.data.item(id)
        {
            ui.label(txt(format!("原用例  {}", old.case.assertion()), 14., c.muted).monospace());
            if let Ok(new) = self.book.data.draft.case() {
                ui.label(txt(format!("新用例  {}", new.assertion()), 14., c.blue).monospace());
            }
        }
        ui.horizontal(|ui| {
            if primary(ui, button) {
                self.confirm = None;
                match action {
                    Confirm::New | Confirm::Challenge => {
                        self.book.data.editing = None;
                        let mut d = if action == Confirm::New {
                            Draft::default()
                        } else {
                            self.exercise()
                        };
                        d.name = self.book.data.unique_name(&d.name);
                        self.book.data.draft = d;
                        self.reset_view();
                    }
                    Confirm::DiscardLine => self.book.data.draft.line = None,
                    Confirm::Replace(id) => self.save_case(screen.home, Some(id)),
                    Confirm::Restore(id) => {
                        if let Some(item) = self.book.data.item(id).cloned() {
                            self.book.data.draft.use_case(item.case);
                            self.book.data.draft.name = item.name;
                            self.book.data.editing = Some(id);
                            self.reset_view();
                        }
                    }
                    Confirm::Delete(id) => {
                        let pos = self
                            .book
                            .data
                            .saved
                            .iter()
                            .position(|s| s.id == id)
                            .unwrap_or_default();
                        match self.book.remove(screen.home, id) {
                            Ok(()) => {
                                self.library.proofs.remove(&id);
                                let left = &self.book.data.saved;
                                self.library
                                    .select(left.get(pos).or_else(|| left.last()).map(|s| s.id));
                                self.message = "已删除用例".into();
                            }
                            Err(e) => self.fail(e),
                        }
                    }
                }
            }
            if secondary(ui, "取消").clicked() {
                self.confirm = None;
            }
        });
    }

    fn exercise(&self) -> Draft {
        let (name, title, key) = match self.preset {
            1 => ("制表符", "RustLab", "\tRust\t"),
            2 => ("空输入", "", ""),
            3 => ("组合条件", model::DEFAULT_TITLE, "\tRuSt\t"),
            _ => ("中文搜索", "写周报", ""),
        };
        Draft {
            name: name.into(),
            title: title.into(),
            key: key.into(),
            ..Draft::default()
        }
    }
}
