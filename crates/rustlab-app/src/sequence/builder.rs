use super::*;
use model::{List, MAX_ITEMS, MAX_NAME, MAX_STEPS, MAX_TITLE, Op};
use serde::{Deserialize, Serialize};

const DATA: &str = "self-tests/04-10.json";
const CUSTOM: usize = 2;

#[derive(Serialize, Deserialize)]
struct Saved {
    selected: String,
    custom: Vec<Scenario>,
}

pub(super) struct Book {
    pub scenarios: Vec<Scenario>,
    pub index: usize,
    pub error: Option<String>,
    // Only persist a selection after a learner has explicitly saved a scene.
    // The original bytes also let us detect external edits before replacing it.
    saved: Option<(PathBuf, Vec<u8>)>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            scenarios: presets().into(),
            index: 0,
            error: None,
            saved: None,
        }
    }
}

impl Book {
    fn bytes(home: &Path) -> Result<Option<Vec<u8>>> {
        match fs::read(home.join(DATA)) {
            Ok(data) => Ok(Some(data)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn read(home: &Path) -> Result<Self> {
        let mut book = Self::default();
        let Some(bytes) = Self::bytes(home)? else {
            return Ok(book);
        };
        let saved: Saved = serde_json::from_slice(&bytes)?;
        for item in saved.custom {
            item.validate()?;
            ensure!(
                !book.scenarios.iter().any(|s| s.name == item.name),
                "场景名称重复"
            );
            book.scenarios.push(item);
        }
        book.index = book
            .scenarios
            .iter()
            .position(|s| s.name == saved.selected)
            .unwrap_or(0);
        book.saved = Some((home.to_owned(), bytes));
        Ok(book)
    }

    fn write(&mut self, home: &Path, index: usize, items: Vec<Scenario>) -> Result<()> {
        ensure!(self.error.is_none(), "场景文件读取失败，未覆盖原文件");
        ensure!(
            Self::bytes(home)?.as_ref() == self.saved.as_ref().map(|(_, bytes)| bytes),
            "场景文件已在别处变更，未覆盖原文件。请重新进入本课再编辑。"
        );
        let data = Saved {
            selected: items[index].name.clone(),
            custom: items[CUSTOM..].to_vec(),
        };
        let contents = serde_json::to_string_pretty(&data)?;
        store::write_file(home, DATA, &contents)?;
        self.saved = Some((home.to_owned(), contents.into_bytes()));
        self.scenarios = items;
        self.index = index;
        Ok(())
    }
}

impl Panel {
    pub(super) fn custom(&self) -> bool {
        self.book.index >= CUSTOM
    }

    pub(crate) fn load(&mut self, home: &Path) {
        match Book::read(home) {
            Ok(book) => self.book = book,
            Err(e) => self.book.error = Some(format!("无法读取自编场景，已保留原文件。{e}")),
        }
    }

    pub(super) fn choose(&mut self, index: usize) {
        if self.pending.is_none() && index < self.book.scenarios.len() && self.book.index != index {
            if self.book.error.is_none()
                && let Some((home, _)) = &self.book.saved
                && let Err(error) =
                    self.book
                        .write(&home.clone(), index, self.book.scenarios.clone())
            {
                self.book.error = Some(format!("无法保存所选场景。{error}"));
            }
            self.book.index = index;
            self.reset_view();
        }
    }

    fn save(&mut self, home: &Path) -> Result<()> {
        ensure!(self.pending.is_none(), "请先停止运行");
        let draft = self.draft.as_ref().context("请先编辑场景")?;
        let item = draft.scenario()?;
        let mut items = self.book.scenarios.clone();
        let index = draft.target.unwrap_or(items.len());
        ensure!(
            !items
                .iter()
                .enumerate()
                .any(|(i, s)| i != index && s.name == item.name),
            "已有同名场景，请换一个名字"
        );
        if index == items.len() {
            items.push(item);
        } else {
            ensure!(index >= CUSTOM, "内置场景只能复制编辑");
            items[index] = item;
        }
        self.book.write(home, index, items)?;
        self.reset_view();
        Ok(())
    }

    fn delete(&mut self, home: &Path) -> Result<()> {
        ensure!(
            self.custom() && self.pending.is_none(),
            "内置或正在运行的场景不能删除"
        );
        let mut items = self.book.scenarios.clone();
        let deleted = self.book.index;
        items.remove(deleted);
        self.book.write(home, 0, items)?;
        self.records.retain(|r| r.index != deleted);
        for record in &mut self.records {
            if record.index > deleted {
                record.index -= 1;
            }
        }
        self.reset_view();
        Ok(())
    }
}

// Keep unfinished indices as strings. An empty, negative or overflowing value
// gets a useful error instead of silently changing the test to index zero.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Add,
    Finish,
    Delete,
}

struct Row {
    kind: Kind,
    value: String,
}

pub(super) struct Draft {
    target: Option<usize>,
    name: String,
    initial: List,
    rows: Vec<Row>,
    error: String,
    confirming: bool,
}

impl Draft {
    fn from(item: &Scenario, target: Option<usize>) -> Self {
        Self {
            target,
            name: if target.is_some() {
                item.name.clone()
            } else {
                format!("{} 副本", item.name)
            },
            initial: item.initial.clone(),
            rows: item
                .steps
                .iter()
                .map(|op| {
                    let (kind, value) = match op {
                        Op::Add(s) => (Kind::Add, s.clone()),
                        Op::Finish(i) => (Kind::Finish, i.to_string()),
                        Op::Delete(i) => (Kind::Delete, i.to_string()),
                    };
                    Row { kind, value }
                })
                .collect(),
            error: String::new(),
            confirming: false,
        }
    }

    fn scenario(&self) -> Result<Scenario> {
        let mut scenario = Scenario {
            name: self.name.trim().into(),
            initial: self.initial.clone(),
            steps: vec![],
        };
        for (idx, row) in self.rows.iter().enumerate() {
            let index = || {
                row.value
                    .trim()
                    .parse::<usize>()
                    .with_context(|| format!("第 {} 步的下标需要填写非负整数", idx + 1))
            };
            scenario.steps.push(match row.kind {
                Kind::Add => Op::Add(row.value.clone()),
                Kind::Finish => Op::Finish(index()?),
                Kind::Delete => Op::Delete(index()?),
            });
        }
        scenario.validate()?;
        Ok(scenario)
    }
}

impl App {
    pub(crate) fn edit_scene(&mut self, blank: bool) {
        let panel = &mut self.run.sequence;
        if self.run.job.is_some() || panel.file_scene.is_some() || panel.book.error.is_some() {
            return;
        }
        panel.pause();
        let mut draft = if blank {
            Draft {
                name: String::new(),
                target: None,
                initial: Vec::new(),
                rows: vec![Row {
                    kind: Kind::Add,
                    value: String::new(),
                }],
                error: String::new(),
                confirming: false,
            }
        } else {
            Draft::from(panel.current(), panel.custom().then_some(panel.book.index))
        };
        if !blank && draft.target.is_none() {
            let mut n = 2;
            while panel.book.scenarios.iter().any(|s| s.name == draft.name) {
                draft.name = format!("{} 副本 {n}", panel.current().name);
                n += 1;
            }
        }
        panel.draft = Some(draft);
        self.dialog = Some(Dialog::Sequence);
    }

    pub(crate) fn scene_editor(&mut self, ui: &mut Ui, closing: bool) -> bool {
        let panel = &mut self.run.sequence;
        let Some(draft) = &mut panel.draft else {
            return true;
        };
        let c = palette(ui.ctx());
        let mut save = false;
        let mut delete = false;
        let mut cancel = false;
        ui.spacing_mut().item_spacing = vec2(7., 7.);
        ui.spacing_mut().button_padding = vec2(9., 5.);
        ui.horizontal(|ui| {
            section(
                ui,
                if draft.target.is_some() {
                    "编辑场景"
                } else {
                    "自编场景"
                },
            );
            ui.label(txt("04-10   /   只保存输入，不计分", 13., c.muted));
        });
        ui.horizontal(|ui| {
            ui.label("名称");
            ui.add(
                TextEdit::singleline(&mut draft.name)
                    .char_limit(MAX_NAME)
                    .hint_text("如「删除第一项」")
                    .desired_width(ui.available_width()),
            );
        });
        let max = (ui.ctx().screen_rect().height() - 245.).clamp(125., 425.);
        ScrollArea::vertical()
            .id_salt("scene-rows")
            .max_height(max)
            .min_scrolled_height(max)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 12.);
                draft.edit_rows(ui);
            });
        ui.separator();
        if !draft.error.is_empty() {
            ui.add(Label::new(txt(&draft.error, 13., c.red)).wrap());
        }
        if draft.confirming {
            ui.horizontal(|ui| {
                ui.label(txt("只删除这组操作，保留源码和学习记录。", 14., c.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    delete = ui.button(txt("确认删除", 14., c.red)).clicked();
                    if secondary(ui, "保留").clicked() {
                        draft.confirming = false;
                    }
                });
            });
        } else {
            ui.horizontal(|ui| {
                if draft.target.is_some() && ui.button(txt("删除场景", 14., c.red)).clicked() {
                    draft.confirming = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    save = primary(ui, "保存并选用");
                    cancel = tab(ui, "取消", false);
                    caption(ui, "Ctrl + S");
                });
            });
            save |= ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::S));
        }
        if closing {
            return false;
        }
        if delete || save {
            let result = if delete {
                panel.delete(&self.db.root)
            } else {
                panel.save(&self.db.root)
            };
            match result {
                Ok(()) => return true,
                Err(e) => panel.draft.as_mut().unwrap().error = e.to_string(),
            }
        }
        cancel
    }
}

impl Draft {
    fn edit_rows(&mut self, ui: &mut Ui) {
        let c = palette(ui.ctx());
        let mut added = false;
        ui.horizontal(|ui| {
            ui.label(
                txt(
                    format!("初始清单  ·  {} 项", self.initial.len()),
                    15.,
                    c.text,
                )
                .strong(),
            );
            if ui
                .add_enabled(self.initial.len() < MAX_ITEMS, Button::new("＋ 任务"))
                .clicked()
            {
                self.initial.push((String::new(), false));
                added = true;
            }
            caption(ui, "下标从 0 开始，标题可重复或留空");
        });
        if self.initial.is_empty() {
            caption(ui, "从空清单开始");
        }
        edit_list(
            ui,
            "initial",
            &mut self.initial,
            added,
            |ui, (name, done)| {
                let field = ui.add(
                    TextEdit::singleline(name)
                        .char_limit(MAX_TITLE)
                        .hint_text("空标题")
                        .desired_width(294.),
                );
                ui.checkbox(done, "已完成");
                field
            },
        );
        added = false;
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.label(txt(format!("操作顺序  ·  {} 步", self.rows.len()), 15., c.text).strong());
            for (kind, label) in [
                (Kind::Add, "＋ 添加"),
                (Kind::Finish, "＋ 完成"),
                (Kind::Delete, "＋ 删除"),
            ] {
                if ui
                    .add_enabled(self.rows.len() < MAX_STEPS, Button::new(label))
                    .clicked()
                {
                    added = true;
                    self.rows.push(Row {
                        kind,
                        value: if kind == Kind::Add {
                            String::new()
                        } else {
                            "0".into()
                        },
                    });
                }
            }
        });
        edit_list(ui, "steps", &mut self.rows, added, |ui, row| {
            let options = [
                (Kind::Add, "添加"),
                (Kind::Finish, "完成"),
                (Kind::Delete, "删除"),
            ];
            let old = row.kind;
            ComboBox::from_id_salt("verb")
                .width(78.)
                .selected_text(options[old as usize].1)
                .show_ui(ui, |ui| {
                    for (kind, label) in options {
                        ui.selectable_value(&mut row.kind, kind, label);
                    }
                });
            if row.kind != old && (old == Kind::Add || row.kind == Kind::Add) {
                row.value = if row.kind == Kind::Add {
                    String::new()
                } else {
                    "0".into()
                };
            }
            let adding = row.kind == Kind::Add;
            caption(ui, if adding { "标题" } else { "下标" });
            ui.add(
                TextEdit::singleline(&mut row.value)
                    .char_limit(MAX_TITLE)
                    .hint_text(if adding {
                        "空标题"
                    } else {
                        "非负整数，可越界"
                    })
                    .desired_width(248.),
            )
        });
        caption(
            ui,
            format!(
                "最多 {MAX_ITEMS} 个初始任务、{MAX_STEPS} 步操作，标题最多 {MAX_TITLE} 字。下标允许越界。"
            ),
        );
    }
}

fn edit_list<T>(
    ui: &mut Ui,
    id: &str,
    items: &mut Vec<T>,
    added: bool,
    mut edit: impl FnMut(&mut Ui, &mut T) -> Response,
) {
    let len = items.len();
    let mut change = None;
    for (i, item) in items.iter_mut().enumerate() {
        ui.push_id((id, i), |ui| {
            ui.horizontal(|ui| {
                let c = palette(ui.ctx());
                let label = if id == "initial" {
                    format!("[{i}]")
                } else {
                    format!("{:02}", i + 1)
                };
                ui.add_sized(
                    [30., 26.],
                    Label::new(txt(label, 13., c.accent).monospace()),
                );
                let field = edit(ui, item);
                if added && i + 1 == len {
                    field.request_focus();
                    field.scroll_to_me(None);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (symbol, hint, enabled, dest) in [
                        ("×", "移除这一行", true, None),
                        ("↓", "下移", i + 1 < len, Some(i + 1)),
                        ("↑", "上移", i > 0, Some(i.saturating_sub(1))),
                    ] {
                        if ui
                            .add_enabled(enabled, Button::new(symbol).min_size(vec2(30., 28.)))
                            .on_hover_text(hint)
                            .clicked()
                        {
                            change = Some((i, dest));
                        }
                    }
                });
            });
        });
    }
    if let Some((i, dest)) = change {
        if let Some(to) = dest {
            items.swap(i, to);
        } else {
            items.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_round_trip_as_inputs_only_and_edited_steps_invalidate_the_result() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        let mut panel = Panel::default();
        panel.choose(1);
        assert!(panel.delete(path).is_err());
        let mut copy = Draft::from(panel.current(), None);
        copy.name = "删除第一项".into();
        copy.rows[0].value = "2".into();
        panel.draft = Some(copy);
        panel.save(path)?;
        let current = panel.current().clone();
        assert!(panel.custom());
        assert_eq!(current.steps[0], Op::Delete(2));
        assert_eq!(panel.book.scenarios[1].steps[0], Op::Delete(0));
        panel.records.push_front(Record {
            index: 2,
            sources: Files::default(),
            raw: "not stored".into(),
            report: Report::new(current.clone(), vec![], End::Stopped),
        });
        let mut change = Draft::from(&current, Some(2));
        change.rows[0].value = "0".into();
        change.initial[1] = (String::new(), true);
        change.initial.push(("甲".into(), false));
        change.rows.push(Row {
            kind: Kind::Add,
            value: "试验 \"标题\"".into(),
        });
        panel.draft = Some(change);
        panel.save(path)?;
        assert!(panel.stale(&Files::default()));
        assert_eq!(panel.record().unwrap().report.scenario, current);
        let saved = fs::read_to_string(path.join(DATA))?;
        assert!(!saved.contains("not stored") && !saved.contains("src/main.rs"));
        let mut restored = Panel::default();
        restored.load(path);
        assert_eq!(restored.current(), panel.current());
        assert!(!restored.stale(&Files::default()));
        restored.delete(path)?;
        assert_eq!(Book::read(path)?.scenarios, presets());
        Ok(())
    }

    #[test]
    fn invalid_index_or_name_and_unreadable_data_cannot_replace_a_saved_scene() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        let mut panel = Panel::default();
        let mut d = Draft::from(panel.current(), None);
        for value in ["-1", "1.5", "", "18446744073709551616"] {
            d.rows[1].value = value.into();
            assert!(d.scenario().is_err());
        }
        d.rows[1].value = "999".into();
        d.name = panel.current().name.clone();
        panel.draft = Some(d);
        assert!(panel.save(path).is_err());
        assert!(!path.join(DATA).exists());
        store::write_file(path, DATA, "{bad data")?;
        panel.load(path);
        assert!(panel.book.error.is_some());
        assert_eq!(panel.current(), &presets()[0]);
        panel.draft.as_mut().unwrap().name = "another scene".into();
        assert!(panel.save(path).is_err());
        assert_eq!(fs::read_to_string(path.join(DATA))?, "{bad data");
        Ok(())
    }

    #[test]
    fn switching_scenes_remembers_the_selection_without_overwriting_concurrent_edits() -> Result<()>
    {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        let mut panel = Panel::default();
        panel.load(path);
        panel.choose(1);
        assert!(!path.join(DATA).exists());
        for name in ["删除首项", "删除末项"] {
            let mut copy = Draft::from(&panel.book.scenarios[1], None);
            copy.name = name.into();
            if name == "删除末项" {
                copy.rows[0].value = "2".into();
            }
            panel.draft = Some(copy);
            panel.save(path)?;
        }
        panel.choose(2);
        let mut other = Panel::default();
        other.load(path);
        assert_eq!(other.current().name, "删除首项");
        assert_eq!(other.current().steps[0], Op::Delete(0));
        let mut edit = Draft::from(other.current(), Some(2));
        edit.initial.push(("已在另一个窗口更改".into(), true));
        other.draft = Some(edit);
        other.save(path)?;
        let updated = fs::read(path.join(DATA))?;
        let mut stale = Draft::from(panel.current(), Some(panel.book.index));
        stale.initial.clear();
        panel.draft = Some(stale);
        assert!(panel.save(path).unwrap_err().to_string().contains("变更"));
        assert!(panel.delete(path).is_err());
        panel.choose(1);
        assert_eq!(panel.current(), &presets()[1]);
        assert!(panel.book.error.is_some());
        assert_eq!(fs::read(path.join(DATA))?, updated);
        Ok(())
    }
}
