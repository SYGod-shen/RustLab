//! Exercise real egui widgets with pointer/key frames, without a window or a
//! running toolchain. A fresh storage root is used for every scenario.
use super::*;
use egui::containers::panel::PanelState;
use tests::{app, close};
mod case_writing;
mod file_sequence;
mod regression;
mod release;
mod self_test;

struct Session {
    app: App,
    ctx: Context,
    time: f64,
    size: Vec2,
    labels: Vec<(String, Rect)>,
}

impl Session {
    fn new(name: &str) -> Result<Self> {
        let mut s = Self::new_with_defaults(name)?;
        // Ordinary UI tests run without spawning a language server.
        s.app.state.rust_analyzer = Some(false);
        Ok(s)
    }
    fn new_with_defaults(name: &str) -> Result<Self> {
        let ctx = Context::default();
        setup(&ctx);
        let mut s = Self {
            app: app(name)?,
            ctx,
            time: 1.,
            size: vec2(1320., 840.),
            labels: vec![],
        };
        s.wait(3);
        Ok(s)
    }

    fn tick(&mut self, events: Vec<Event>) {
        self.tick_after(events, 1. / 60.);
    }
    fn tick_after(&mut self, events: Vec<Event>, dt: f64) {
        self.time += dt;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            modifiers: events
                .iter()
                .find_map(|e| match e {
                    Event::Key { modifiers, .. } | Event::PointerButton { modifiers, .. } => {
                        Some(*modifiers)
                    }
                    _ => None,
                })
                .unwrap_or_default(),
            events,
            ..Default::default()
        };
        let output = self.ctx.run(input, |ctx| {
            self.app.shell(ctx);
            self.app.show_notice(ctx);
        });
        self.labels.clear();
        for item in output.shapes {
            if let Shape::Text(text) = item.shape {
                let rect = text.visual_bounding_rect().intersect(item.clip_rect);
                if rect.is_positive() && text.opacity_factor > 0. {
                    self.labels.push((text.galley.text().to_owned(), rect));
                }
            }
        }
    }

    fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.tick(vec![]);
        }
    }

    fn open_commands(&mut self) {
        self.key(Modifiers::CTRL | Modifiers::SHIFT, Key::P);
        self.wait(13);
        assert_eq!(self.app.dialog, Some(Dialog::Commands));
        assert!(
            self.ctx
                .memory(|m| m.has_focus(Id::new("rustlab-command-search")))
        );
    }

    fn command(&mut self, query: &str) {
        self.open_commands();
        self.tick(vec![Event::Text(query.into())]);
        self.key(Modifiers::NONE, Key::Enter);
        self.wait(18);
        assert!(self.app.dialog.is_none(), "{query}");
    }

    fn restart(self) -> Result<Self> {
        let mut app = self.app;
        app.persist()?;
        let root = app.db.root.clone();
        drop(app);
        let ctx = Context::default();
        setup(&ctx);
        let app = App::new(root)?;
        set_motion_enabled(&ctx, !app.state.reduce_motion);
        let mut restored = Self {
            app,
            ctx,
            time: 1.,
            size: self.size,
            labels: vec![],
        };
        restored.wait(3);
        Ok(restored)
    }
    fn center(&self, label: &str) -> Pos2 {
        self.labels
            .iter()
            .find(|(txt, _)| txt.trim() == label)
            .unwrap_or_else(|| panic!("missing {label:?} on {:?}", self.app.page))
            .1
            .center()
    }
    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.tick(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    fn click(&mut self, label: &str) {
        let pos = self.center(label);
        self.button(pos, true);
        self.button(pos, false);
        self.wait(1);
    }
    // Let a long pointer move settle before pressing inside a scroll area,
    // so it isn't mistaken for a touch drag.
    fn point_and_click(&mut self, label: &str) {
        self.tick(vec![Event::PointerMoved(self.center(label))]);
        self.wait(5);
        self.click(label);
    }
    fn key(&mut self, mut modifiers: Modifiers, key: Key) {
        modifiers.command = modifiers.ctrl;
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.tick(vec![event(true)]);
        self.tick(vec![event(false)]);
    }
    fn panel(&self, id: &str) -> Rect {
        PanelState::load(&self.ctx, Id::new(id))
            .unwrap_or_else(|| panic!("missing {id}"))
            .rect
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.button(from, true);
        self.tick(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        self.tick(vec![Event::PointerMoved(to)]);
        self.button(to, false);
        self.wait(2);
    }
}

#[test]
fn editor_vertical_cursors_alt_click_and_row_click() -> Result<()> {
    let mut s = Session::editing("ed-vertical", "aaa\nbbb\nccc\n")?;
    s.key(Modifiers::CTRL | Modifiers::ALT, Key::ArrowDown);
    s.key(Modifiers::CTRL | Modifiers::ALT, Key::ArrowDown);
    assert_eq!(s.app.work.editor.cursor_count(), 3);
    s.type_text("!");
    assert_eq!(s.code(), "!aaa\n!bbb\n!ccc\n");
    s.key(Modifiers::NONE, Key::Escape);
    s.app.work.editor.jump(1, 1);
    s.wait(2);
    let row = s.center("2");
    let point = pos2(s.app.editor_area.unwrap().left() + 73., row.y);
    for pressed in [true, false] {
        let modifiers = Modifiers::ALT;
        s.tick(vec![
            Event::PointerMoved(point),
            Event::PointerButton {
                pos: point,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            },
        ]);
    }
    assert_eq!(s.app.work.editor.cursor_count(), 2);
    s.type_text("_");
    assert_eq!(s.code(), "_!aaa\n_!bbb\n!ccc\n");
    s.click("2");
    assert_eq!(s.app.work.editor.selection(), "_!bbb\n");
    close(s.app)
}

#[test]
fn semantic_analysis_defaults_on_and_can_be_disabled_on_its_own() -> Result<()> {
    let mut s = Session::new_with_defaults("semantic-setting")?;
    assert!(s.app.state.analyzer_enabled());
    s.click("环境与设置");
    s.wait(18);
    s.click("环境与数据");
    s.wait(12);
    let pos = pos2(s.size.x - 81., s.center("rust-analyzer 语义分析").y + 12.);
    s.button(pos, true);
    s.button(pos, false);
    let s = s.restart()?;
    assert!(!s.app.state.analyzer_enabled());
    assert!(!s.app.state.manual_completion_only);
    close(s.app)
}

#[test]
fn autocomplete_letters_filter_and_accept_without_a_shortcut() -> Result<()> {
    let mut s = Session::editing("complete-typing", "")?;
    assert!(!s.app.state.analyzer_enabled());
    s.type_text("p");
    s.wait(4);
    let first = s.center("println!");
    s.center("print!");
    s.type_text("r");
    s.type_text("i");
    s.wait(3);
    assert!((s.center("println!").x - first.x).abs() < 1.);
    s.key(Modifiers::NONE, Key::ArrowDown);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.code(), "println!()");
    assert_eq!(s.app.work.editor.location(), (1, 10));
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), "pri");
    assert!(!s.labels.iter().any(|(t, _)| t == "print!"));
    s.type_text("n");
    s.type_text("t");
    s.type_text("l");
    s.wait(3);
    s.center("println!");
    assert!(!s.labels.iter().any(|(t, _)| t == "print!"));
    s.key(Modifiers::NONE, Key::Backspace);
    s.wait(2);
    s.center("print!");
    s.key(Modifiers::NONE, Key::ArrowDown);
    s.key(Modifiers::NONE, Key::Tab);
    assert_eq!(s.code(), "println!()");
    s.type_text("\"hello\"");
    assert_eq!(s.code(), "println!(\"hello\")");
    close(s.app)
}

#[test]
fn autocomplete_file_identifiers_mouse_escape_and_plain_enter() -> Result<()> {
    let mut s = Session::editing(
        "complete-choices",
        "let task_name = 1;\nlet task_count = 2;\n",
    )?;
    s.app.work.editor.jump(3, 1);
    s.wait(2);
    s.type_text("tas");
    s.wait(8);
    s.center("task_count");
    s.click("task_name");
    assert!(s.code().ends_with("task_name"));
    s.key(Modifiers::NONE, Key::Enter);
    s.type_text("le");
    s.wait(3);
    s.center("let");
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(15);
    assert!(!s.labels.iter().any(|(t, _)| t == "let"));
    s.key(Modifiers::NONE, Key::Enter);
    assert!(s.code().ends_with("le\n"));
    s.type_text("Str");
    s.wait(3);
    s.center("String");
    s.key(Modifiers::NONE, Key::Tab);
    assert!(s.code().ends_with("String"));
    close(s.app)
}

#[test]
fn autocomplete_ignores_non_code_paste_composition_and_multiple_cursors() -> Result<()> {
    let mut s = Session::editing("complete-filter", "")?;
    for source in [
        "// pri",
        "/* pri",
        "let x = \"pri",
        "let x = r#\"pri",
        "12pri",
        "'pri",
    ] {
        s.key(Modifiers::CTRL, Key::A);
        s.type_text(source);
        s.wait(6);
        assert!(!s.labels.iter().any(|(t, _)| t == "println!"), "{source}");
    }
    s.key(Modifiers::CTRL, Key::A);
    s.tick(vec![Event::Paste("pri".into())]);
    s.wait(5);
    assert!(!s.labels.iter().any(|(t, _)| t == "println!"));
    s.type_text("n");
    s.wait(3);
    s.center("println!");
    s.tick(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("pin".into())),
    ]);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.code(), "prin");
    s.tick(vec![Event::Ime(ImeEvent::Disabled)]);
    s.key(Modifiers::CTRL, Key::A);
    s.tick(vec![Event::Paste("a\nb".into())]);
    s.app.work.editor.jump(1, 1);
    s.wait(2);
    s.key(Modifiers::CTRL | Modifiers::ALT, Key::ArrowDown);
    s.type_text("pri");
    s.wait(6);
    assert!(!s.labels.iter().any(|(t, _)| t == "println!"));
    close(s.app)
}

#[test]
fn autocomplete_setting_persists_independently_of_language_server() -> Result<()> {
    let mut s = Session::new("completion-preference")?;
    s.click("环境与设置");
    s.wait(20);
    s.click("环境与数据");
    s.wait(15);
    let toggle = pos2(s.size.x - 81., s.center("输入时自动补全").y + 12.);
    s.button(toggle, true);
    s.button(toggle, false);
    assert!(s.app.db.load()?.manual_completion_only);
    let mut s = s.restart()?;
    assert!(s.app.state.manual_completion_only && !s.app.state.analyzer_enabled());
    s.click("环境与设置");
    s.wait(20);
    s.click("环境与数据");
    s.wait(15);
    s.button(toggle, true);
    s.button(toggle, false);
    assert!(!s.app.db.load()?.manual_completion_only && !s.app.state.analyzer_enabled());
    close(s.app)
}

#[test]
fn autocomplete_can_be_disabled_without_losing_manual_completion() -> Result<()> {
    let mut s = Session::editing("complete-off", "")?;
    s.app.state.manual_completion_only = true;
    s.type_text("pri");
    s.wait(9);
    assert!(!s.labels.iter().any(|(t, _)| t == "println!"));
    s.key(Modifiers::NONE, Key::F2);
    s.wait(7);
    s.center("println!");
    s.key(Modifiers::NONE, Key::ArrowDown);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.code(), "println!()");
    close(s.app)
}

#[test]
fn editor_local_completion_signature_and_hover_without_analyzer() -> Result<()> {
    let text = "/// 生成编号\nfn task_label(name: &str, index: usize) -> usize {index}\nfn main() {\n    let count = task_lab\n}\n";
    let mut s = Session::editing("ed-hints", text)?;
    s.app.work.editor.jump(4, 60);
    s.wait(2);
    s.key(Modifiers::NONE, Key::F2);
    s.wait(15);
    s.center("task_label");
    s.key(Modifiers::NONE, Key::Tab);
    assert!(s.code().contains("= task_label\n"));
    s.type_text("(");
    s.wait(10);
    s.center("fn task_label(name: &str, index: usize) -> usize");
    s.type_text("\"演示\"");
    s.wait(3);
    s.center("生成编号");
    s.type_text(",");
    s.wait(10);
    s.center("生成编号");
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(4);
    let y = s.center("2").y;
    let point = pos2(s.app.editor_area.unwrap().left() + 126., y);
    s.tick(vec![Event::PointerMoved(point)]);
    s.wait(35);
    s.center("生成编号");
    close(s.app)
}

#[test]
fn editor_mouse_fold_and_reopen_and_readonly_during_dialog() -> Result<()> {
    let source = "fn main() {\n    let n = 10;\n    let m = 12;\n}\n";
    let mut s = Session::editing("ed-fold-mouse", source)?;
    let point = pos2(s.app.editor_area.unwrap().left() + 49., s.center("1").y);
    s.button(point, true);
    s.button(point, false);
    s.wait(12);
    assert!(s.app.work.editor.is_folded(1));
    s.click("…  2 行");
    assert!(!s.app.work.editor.is_folded(1));
    s.key(Modifiers::NONE, Key::F1);
    s.wait(14);
    s.click("编辑器");
    s.wait(12);
    s.center("对比版本 / 下一处差异");
    s.key(Modifiers::CTRL, Key::D);
    s.type_text("x");
    assert_eq!(s.code(), source);
    close(s.app)
}

#[test]
fn editor_unmodified_and_replaced_text_keep_original_endings() -> Result<()> {
    let src = "fn main() {\r\n    let a = 2;\r\n}\r\n";
    let mut s = Session::editing("ed-crlf", src)?;
    s.app.work.editor.jump(2, 5);
    s.wait(2);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.code(), "fn main() {\r\n    \r\n    let a = 2;\r\n}\r\n");
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), src);
    close(s.app)
}

#[test]
fn editor_completion_scrolls_and_clicking_a_choice_does_not_select_code() -> Result<()> {
    let mut code = String::new();
    for i in 0..14 {
        code.push_str(&format!("let item_{i:02} = {i};\n"));
    }
    code.push_str("item_");
    let mut s = Session::editing("ed-popup", &code)?;
    s.app.work.editor.jump(15, 6);
    s.wait(20);
    s.key(Modifiers::NONE, Key::F2);
    s.wait(10);
    for _ in 0..11 {
        s.key(Modifiers::NONE, Key::ArrowDown);
    }
    s.wait(4);
    s.center("item_11");
    s.click("item_10");
    assert!(s.code().ends_with("item_10"), "{}", s.code());
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), code);
    close(s.app)
}

#[test]
fn editor_consecutive_diff_snapshots_never_change_the_file() -> Result<()> {
    let mut s = Session::editing("ed-versions", "fn example() {\n    println!(\"A\");\n}")?;
    s.app.persist()?;
    s.app
        .db
        .snapshot(&s.app.work.key, "第一份练习", &s.app.work.files)?;
    s.app.work.editor.jump(2, 5);
    s.wait(2);
    s.type_text("// ");
    let current = s.code().to_string();
    let file = s.app.work.dir.join(MAIN);
    let before = fs::read_to_string(&file)?;
    assert_ne!(current, before);
    s.key(Modifiers::CTRL | Modifiers::SHIFT, Key::D);
    s.wait(16);
    s.click("初始版本");
    s.wait(12);
    let label = s
        .labels
        .iter()
        .find(|(t, _)| t.ends_with("第一份练习"))
        .expect("snapshot")
        .0
        .clone();
    s.click(&label);
    s.wait(10);
    s.center("+1");
    s.center("−1");
    assert_eq!(fs::read_to_string(&file)?, before);
    s.click("// println!(\"A\");");
    s.wait(15);
    assert!(s.app.comparison.is_none());
    assert_eq!(s.app.work.editor.location().0, 2);
    assert_eq!(s.code(), current);
    close(s.app)
}

#[test]
#[ignore = "requires the local Cargo and rustfmt"]
fn editor_real_format_is_undoable_with_a_recovery_snapshot() -> Result<()> {
    let original = "fn main(){let a=1;println!(\"{a}\");}";
    let mut s = Session::editing("ed-live-format", original)?;
    s.app.state.offline = true;
    s.key(Modifiers::SHIFT | Modifiers::ALT, Key::F);
    assert!(matches!(s.app.run.job, Some((Action::Format, _))));
    let start = Instant::now();
    while s.app.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 60, "rustfmt 超时");
        s.app.poll(&s.ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(s.app.run.result, Some(true), "{}", s.app.run.log);
    s.wait(4);
    let formatted = s.code().to_owned();
    assert!(formatted.contains("    let a = 1;"));
    assert!(s.app.work.editor.can_undo());
    let history = s.app.db.history(&s.app.work.key)?;
    let backup = history
        .iter()
        .find(|(_, name)| name.ends_with("格式化前"))
        .unwrap();
    assert_eq!(s.app.db.recover(&s.app.work.key, backup.0)?[MAIN], original);
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), original);
    s.key(Modifiers::CTRL, Key::Y);
    assert_eq!(s.code(), formatted);
    close(s.app)
}

#[test]
fn editor_history_survives_formatting_and_does_not_override_external_reload() -> Result<()> {
    let mut s = Session::editing("ed-format", "fn main(){let a=1;}")?;
    let original = s.code().to_owned();
    let next = "fn main() {\n    let a = 1;\n}\n";
    s.app.work.editor.formatted(&original, next);
    s.app.work.files.insert(MAIN.into(), next.into());
    s.wait(1);
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), original);
    s.key(Modifiers::CTRL, Key::Y);
    assert_eq!(s.code(), next);
    s.app
        .work
        .files
        .insert(MAIN.into(), "fn replaced() {}".into());
    s.wait(2);
    assert!(!s.app.work.editor.can_undo());
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), "fn replaced() {}");
    close(s.app)
}

impl Session {
    fn editing(name: &str, text: &str) -> Result<Self> {
        let mut s = Self::new(name)?;
        s.app.load_lesson(0, Mode::Free)?;
        s.app.work.files.insert(MAIN.into(), text.into());
        s.app.work.dirty = true;
        s.app.work.editor.jump(1, 1);
        s.wait(20);
        Ok(s)
    }
    fn code(&self) -> &str {
        &self.app.work.files[MAIN]
    }
    fn type_text(&mut self, s: &str) {
        self.tick(vec![Event::Text(s.into())]);
    }
}

#[test]
fn editor_pairs_indents_comments_and_saves_undo_group() -> Result<()> {
    let mut s = Session::editing("ed-pairs", "")?;
    s.type_text("fn main() ");
    s.type_text("{");
    assert_eq!(s.code(), "fn main() {}");
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.code(), "fn main() {\n    \n}");
    s.type_text("let a = 1;");
    s.key(Modifiers::CTRL, Key::Slash);
    assert_eq!(s.code(), "fn main() {\n    // let a = 1;\n}");
    s.key(Modifiers::CTRL, Key::S);
    assert_eq!(fs::read_to_string(s.app.work.dir.join(MAIN))?, s.code());
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), "fn main() {\n    let a = 1;\n}");
    s.key(Modifiers::CTRL | Modifiers::SHIFT, Key::Z);
    assert!(s.code().contains("// let"));
    s.key(Modifiers::CTRL, Key::A);
    s.key(Modifiers::NONE, Key::Tab);
    assert!(s.code().starts_with("    fn main()"));
    s.key(Modifiers::SHIFT, Key::Tab);
    assert!(s.code().starts_with("fn main()"));
    close(s.app)
}

#[test]
fn editor_multiple_cursors_ime_and_undo_survive_file_switch() -> Result<()> {
    let mut s = Session::editing("ed-multi", "名 + 名 + 名")?;
    for _ in 0..3 {
        s.key(Modifiers::CTRL, Key::D);
    }
    assert_eq!(s.app.work.editor.cursor_count(), 3);
    s.tick(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("bian".into())),
    ]);
    assert_eq!(s.code(), "名 + 名 + 名");
    s.key(Modifiers::NONE, Key::Enter);
    s.tick(vec![
        Event::Ime(ImeEvent::Commit("变量".into())),
        Event::Ime(ImeEvent::Disabled),
    ]);
    assert_eq!(s.code(), "变量 + 变量 + 变量");
    s.key(Modifiers::NONE, Key::Escape);
    assert_eq!(s.app.work.editor.cursor_count(), 1);
    s.click("Cargo.toml");
    let manifest = s.app.work.files["Cargo.toml"].clone();
    s.click("src/main.rs");
    s.wait(1);
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), "名 + 名 + 名");
    assert_eq!(s.app.work.files["Cargo.toml"], manifest);
    s.key(Modifiers::CTRL, Key::Y);
    assert_eq!(s.code(), "变量 + 变量 + 变量");
    close(s.app)
}

#[test]
fn editor_fold_save_and_search_hidden_line() -> Result<()> {
    let source = "fn main() {\n    let 中文 = 1;\n    println!(\"{中文}\");\n}\n";
    let mut s = Session::editing("ed-fold", source)?;
    s.key(Modifiers::CTRL | Modifiers::SHIFT, Key::OpenBracket);
    assert!(s.app.work.editor.is_folded(1));
    s.key(Modifiers::CTRL, Key::S);
    assert_eq!(fs::read_to_string(s.app.work.dir.join(MAIN))?, source);
    assert_eq!(s.code(), source);
    s.key(Modifiers::CTRL, Key::F);
    s.type_text("中文");
    s.wait(2);
    assert!(!s.app.work.editor.is_folded(1));
    assert_eq!(s.app.work.editor.selection(), "中文");
    s.key(Modifiers::NONE, Key::F3);
    assert_eq!(s.app.work.editor.location().0, 3);
    s.key(Modifiers::NONE, Key::Escape);
    assert!(!s.app.work.editor.is_searching());
    s.key(Modifiers::CTRL, Key::G);
    s.type_text("2:5");
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.work.editor.location(), (2, 5));
    assert_eq!(s.code(), source);
    close(s.app)
}

#[test]
fn editor_replace_all_and_compare_are_isolated() -> Result<()> {
    let mut s = Session::editing("ed-search", "let value = 2;\nlet value2 = value;")?;
    s.key(Modifiers::CTRL, Key::H);
    s.type_text("value");
    s.click("全词");
    s.click("替换为");
    s.type_text("amount");
    s.click("全部替换");
    assert_eq!(s.code(), "let amount = 2;\nlet value2 = amount;");
    assert_eq!(s.app.work.editor.selection(), "amount");
    assert_eq!(s.app.work.editor.location().0, 1);
    s.key(Modifiers::NONE, Key::Escape);
    s.key(Modifiers::CTRL | Modifiers::SHIFT, Key::D);
    s.wait(15);
    assert!(s.app.comparison.is_some());
    s.type_text("should not edit");
    assert_eq!(s.code(), "let amount = 2;\nlet value2 = amount;");
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(2);
    assert!(s.app.comparison.is_none());
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), "let value = 2;\nlet value2 = value;");
    close(s.app)
}

#[test]
fn editor_command_palette_requests_and_modal_focus_do_not_edit_code() -> Result<()> {
    let mut s = Session::editing("ed-commands", "let value = 1;")?;
    s.command("查找");
    assert!(s.app.work.editor.is_searching());
    s.type_text("value");
    assert_eq!(s.app.work.editor.selection(), "value");
    s.key(Modifiers::NONE, Key::Escape);
    s.key(Modifiers::NONE, Key::F1);
    s.wait(15);
    s.type_text("文字");
    s.key(Modifiers::CTRL, Key::Z);
    assert_eq!(s.code(), "let value = 1;");
    close(s.app)
}

#[test]
fn search_keyboard_history_and_selection() -> Result<()> {
    let mut s = Session::new("search")?;
    s.key(Modifiers::CTRL, Key::K);
    assert_eq!(s.app.page, Page::Course);
    assert!(s.ctx.memory(|m| m.has_focus(Id::new("search"))));
    s.tick(vec![Event::Text("01-".into())]);
    assert_eq!(s.app.search, "01-");
    assert_eq!(s.app.nav.selected_result, Some(0));
    s.key(Modifiers::NONE, Key::ArrowDown);
    assert_eq!(s.app.nav.selected_result, Some(1));
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!((s.app.page, s.app.state.current), (Page::Learn, 1));
    s.key(Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(s.app.page, Page::Course);
    assert_eq!(s.app.search, "01-");
    assert_eq!(s.app.nav.selected_result, Some(1));
    s.key(Modifiers::ALT, Key::ArrowRight);
    assert_eq!(s.app.page, Page::Learn);
    s.wait(18);
    s.click("← 课程");
    assert_eq!(s.app.page, Page::Course);
    s.key(Modifiers::NONE, Key::Escape);
    assert!(s.app.search.is_empty());
    s.key(Modifiers::NONE, Key::Escape);
    assert!(!s.ctx.memory(|m| m.has_focus(Id::new("search"))));
    close(s.app)
}

#[test]
fn quick_navigation_keeps_latest_target_and_stationary_hit_areas() -> Result<()> {
    let mut s = Session::new("retarget")?;
    let home = s.center("学习首页");
    for (label, expected) in [
        ("课程中心", Page::Course),
        ("环境与设置", Page::Settings),
        ("学习首页", Page::Home),
        ("复习中心", Page::Review),
        ("课程中心", Page::Course),
    ] {
        s.click(label);
        assert_eq!(s.app.page, expected);
        assert_eq!(s.center("学习首页"), home);
        assert_eq!(s.app.motion.entered.unwrap().0, expected);
    }
    s.wait(20);
    s.click("所有权与借用");
    assert_eq!(s.app.stage, 2);
    s.wait(12);
    s.click("03-05");
    assert_eq!(s.app.state.current, 24);
    assert_eq!(s.app.page, Page::Learn);
    let mut width = s.panel("nav").width();
    for _ in 0..20 {
        s.wait(1);
        let next = s.panel("nav").width();
        assert!(next <= width);
        width = next;
    }
    assert_eq!(width, 74.);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(18);
    assert_eq!(s.app.stage, 2);
    assert_eq!(s.panel("nav").width(), 204.);
    close(s.app)
}

#[test]
fn panel_drag_collapse_and_restore() -> Result<()> {
    let mut s = Session::new("panels")?;
    s.click("学习工作台");
    s.wait(20);
    let guide = s.panel("guide");
    let terminal = s.panel("terminal");
    assert_eq!(guide.width(), 387.);
    assert_eq!(terminal.height(), 212.);
    let from = guide.right_center();
    s.drag(from, from + vec2(60., 0.));
    let from = s.panel("terminal").center_top();
    s.drag(from, from - vec2(0., 42.));
    let resized = s.panel("guide").width();
    let height = s.panel("terminal").height();
    assert!(resized > guide.width() + 40.);
    assert!(height > terminal.height() + 30.);
    s.key(Modifiers::CTRL, Key::B);
    s.key(Modifiers::CTRL, Key::J);
    s.wait(3);
    assert!((1. ..resized).contains(&s.panel("sliding-guide").width()));
    assert!((44. ..height).contains(&s.panel("sliding-terminal").height()));
    s.wait(18);
    assert_eq!(s.panel("sliding-terminal").height(), 44.);
    s.click("展开");
    s.click("显示讲解");
    s.wait(18);
    assert_eq!(s.panel("guide").width(), resized);
    assert_eq!(s.panel("terminal").height(), height);
    close(s.app)
}

#[test]
fn modal_blocks_background_shortcuts_and_dismisses_with_escape() -> Result<()> {
    let mut s = Session::new("modal")?;
    s.click("学习工作台");
    s.wait(20);
    s.key(Modifiers::NONE, Key::F1);
    s.wait(12);
    assert_eq!(s.app.dialog, Some(Dialog::Shortcuts));
    s.key(Modifiers::CTRL, Key::B);
    s.key(Modifiers::CTRL, Key::K);
    assert!(!s.app.wide);
    assert_eq!(s.app.page, Page::Learn);
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(12);
    assert!(s.app.dialog.is_none());
    let original = s.app.work.files.clone();
    s.app.dialog = Some(Dialog::Reset);
    s.wait(15);
    s.click("取消");
    s.wait(12);
    assert!(s.app.dialog.is_none());
    assert_eq!(original, s.app.work.files);
    close(s.app)
}

#[test]
fn shortcuts_return_focus_to_the_search_field_after_dismissal() -> Result<()> {
    let mut s = Session::new("shortcut-focus")?;
    s.key(Modifiers::CTRL, Key::K);
    s.tick(vec![Event::Text("03-".into())]);
    s.key(Modifiers::NONE, Key::F1);
    s.wait(12);
    s.center("代码补全");
    s.key(Modifiers::NONE, Key::F1);
    s.wait(12);
    assert!(s.app.dialog.is_none());
    assert!(s.ctx.memory(|m| m.has_focus(Id::new("search"))));
    s.tick(vec![Event::Text("05".into())]);
    assert_eq!(s.app.search, "03-05");
    close(s.app)
}

#[test]
fn shortcuts_fit_the_smallest_supported_window_at_maximum_zoom() -> Result<()> {
    let mut s = Session::new("compact-shortcuts")?;
    s.ctx.set_zoom_factor(1.2);
    s.size = vec2(940., 620.) / 1.2;
    s.wait(4);
    s.key(Modifiers::NONE, Key::F1);
    s.wait(13);
    let first = s.center("键盘快捷键");
    let last = s.center("代码补全");
    assert!(first.y > 18. && last.y < s.size.y - 18.);
    close(s.app)
}

#[test]
fn rapid_retarget_keeps_the_original_outgoing_timeline() -> Result<()> {
    let mut s = Session::new("uninterrupted-transition")?;
    s.key(Modifiers::CTRL, Key::K);
    let (_, start) = s.app.motion.entered.unwrap();
    s.key(Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(s.app.motion.entered, Some((Page::Home, start)));
    s.key(Modifiers::ALT, Key::ArrowRight);
    assert_eq!(s.app.motion.entered, Some((Page::Course, start)));
    s.wait(18);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    assert!(s.app.motion.entered.unwrap().1 > start);
    close(s.app)
}

#[test]
fn immediate_back_interrupts_fading_help_without_changing_the_editor() -> Result<()> {
    let mut s = Session::new("interrupt-help")?;
    s.click("学习工作台");
    s.wait(18);
    let files = s.app.work.files.clone();
    s.key(Modifiers::NONE, Key::F1);
    s.wait(12);
    s.key(Modifiers::NONE, Key::Escape);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(s.app.page, Page::Home);
    s.wait(15);
    assert_eq!(s.app.work.files, files);
    assert!(s.ctx.memory(|m| m.top_modal_layer().is_none()));
    close(s.app)
}

#[test]
fn completion_feedback_counts_only_new_passes_and_finishes() -> Result<()> {
    let mut s = Session::new("celebration")?;
    s.app.load_lesson(24, Mode::Task)?;
    s.app.current_progress().mark(true);
    s.app.celebrate(false);
    s.wait(23);
    let where_shown = s.center("本节练习通过，已保存项目快照");
    assert!(s.app.editor_area.unwrap().contains(where_shown));
    assert!(where_shown.y < s.panel("terminal").top());
    s.center("1 / 10");
    s.app.celebrate(true);
    s.wait(38);
    s.center("再次通过，已保存项目快照");
    s.center("1 / 10");
    s.tick_after(vec![], 5.);
    assert!(s.app.notice.is_empty());
    assert!(s.app.completion.is_none());
    close(s.app)
}

#[test]
fn notice_text_stays_centered_and_close_works_across_scales() -> Result<()> {
    let mut s = Session::new("notice-alignment")?;
    let long_error = "保存文件失败，请检查目录权限。\n关闭其他窗口后可以重新保存。";
    for (zoom, light) in [(1., false), (0.85, true), (1.2, false)] {
        s.ctx.set_zoom_factor(zoom);
        s.size = vec2(940., 620.) / zoom;
        s.app.change_colors(&s.ctx, light, Accent::Rust);
        set_motion_enabled(&s.ctx, !light);
        for (kind, message) in [
            (NoticeKind::Stopped, "操作已停止"),
            (NoticeKind::Success, "已保存"),
            (NoticeKind::Error, long_error),
        ] {
            s.app.notify(kind, message);
            s.wait(23);
            let close_rect = s.ctx.read_response(Id::new("dismiss-notice")).unwrap().rect;
            let text = s.center(message);
            assert!(
                (close_rect.center().y - text.y).abs() <= 2.,
                "{kind:?} zoom={zoom} text={text:?} button={close_rect:?}"
            );
            assert!(text.x < close_rect.left() && close_rect.width() >= 27.);
            let target = close_rect.center() + vec2(9., -8.);
            s.button(target, true);
            s.button(target, false);
            s.wait(2);
            assert!(s.app.notice.is_empty());
            assert!(s.ctx.read_response(Id::new("dismiss-notice")).is_none());
        }
    }
    close(s.app)
}

#[test]
fn replacing_a_completion_with_a_stop_drops_progress_and_restarts_timeout() -> Result<()> {
    let mut s = Session::new("notice-replacement")?;
    s.app.celebrate(false);
    s.wait(20);
    s.tick_after(vec![], 2.9);
    s.app.notify(NoticeKind::Stopped, "操作已停止");
    s.wait(22);
    assert!(s.app.completion.is_none());
    assert_eq!(s.app.notice_kind, NoticeKind::Stopped);
    s.center("操作已停止");
    s.tick_after(vec![], 3.3);
    assert!(s.app.notice.is_empty());
    s.app.toast("已保存");
    assert_eq!(s.app.notice_kind, NoticeKind::Success);
    close(s.app)
}

#[test]
fn borrow_trace_links_expire_after_edit_and_preserve_the_cursor_on_return() -> Result<()> {
    let mut s = Session::new("move-links")?;
    s.app.load_lesson(BORROWING, Mode::Sample)?;
    s.app.run.tab = 1;
    s.app.run.checked_sources = s.app.work.files.clone();
    let site = |line: usize, column| runner::Site {
        line,
        column,
        source: s.app.work.files[MAIN]
            .lines()
            .nth(line - 1)
            .unwrap()
            .to_owned(),
    };
    let trace = runner::Trace::Move(runner::MoveTrace {
        binding: Some(site(6, 9)),
        moved: site(7, 23),
        reused: site(8, 29),
    });
    assert!(trace.matches_source(&s.app.work.files[MAIN]));
    assert!(!trace.matches_source(&format!("\n{}", s.app.work.files[MAIN])));
    s.app.run.traces.insert(0, Box::new(trace));
    s.app.run.diagnostics.push(Problem {
        file: MAIN.into(),
        line: 8,
        column: 29,
        end_line: 8,
        end_column: 34,
        error: true,
        code: "E0382".into(),
        message: "borrow of moved value".into(),
    });
    s.wait(20);
    s.center("title 的所有权已转移，后面又用到了它。");
    s.point_and_click("创建 · 第 6 行");
    assert_eq!(s.app.work.editor.location(), (6, 9));
    s.point_and_click("移走 · 第 7 行");
    assert_eq!(s.app.work.editor.location(), (7, 23));
    s.point_and_click("看移动演示");
    s.wait(18);
    assert_eq!((s.app.page, s.app.topic), (Page::Lab, 1));
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(18);
    assert_eq!(s.app.work.editor.location(), (7, 23));
    assert_eq!(s.app.run.tab, 1);
    s.point_and_click("给我一点提示");
    s.wait(15);
    s.point_and_click("查看实现思路");
    s.point_and_click("查看改法");
    s.center("if is_valid_title(&title) {");
    assert_eq!(s.app.work.files, s.app.run.checked_sources);
    s.app.work.files.get_mut(MAIN).unwrap().insert(0, '\n');
    s.wait(3);
    s.center("源码已修改，请重新检查");
    assert!(
        !s.labels
            .iter()
            .any(|(l, _)| l.contains("移走 ·") || l.starts_with("src/main.rs:"))
    );
    close(s.app)
}

#[test]
fn practice_preserves_course_state_and_independent_drafts() -> Result<()> {
    let mut s = Session::new("archive-draft")?;
    s.app.load_lesson(BORROWING, Mode::Sample)?;
    assert_eq!(s.app.mode, Mode::Sample);
    assert_eq!(s.app.work.key, "03-05-demo");
    assert!(s.app.load_lesson(BORROWING, Mode::Practice).is_err());
    s.app.load_lesson(BORROWING, Mode::Task)?;
    s.app.current_progress().mark(true);
    s.app.current_progress().note = "保留原题".into();
    let original = s.app.work.files.clone();
    s.app.load_lesson(60, Mode::Sample)?;
    let last = s.app.state.recent.clone();
    s.app.navigate(Page::Home);
    s.wait(20);
    assert!(!s.labels.iter().any(|(label, _)| label == "今日复练"));
    s.app.navigate(Page::Review);
    s.wait(20);
    s.point_and_click("开始复练");
    s.wait(20);
    assert_eq!(s.app.mode, Mode::Practice);
    assert_eq!(s.app.work.key, ARCHIVE);
    assert_eq!(s.app.state.current, 60);
    assert_eq!(s.app.state.recent, last);
    assert_eq!(s.app.lesson().title, "识别已归档任务");
    let draft = s.app.work.files[MAIN].replace("todo!(\"判断标题末尾的标签\")", "false");
    s.app.work.files.insert(MAIN.into(), draft.clone());
    s.app.work.dirty = true;
    s.app.current_progress().note = "复练笔记".into();
    s.app.current_progress().mark(false);
    s.app.current_progress().mark(false);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(20);
    assert_eq!(s.app.page, Page::Review);
    s.point_and_click("继续复练");
    s.wait(20);
    let mut s = s.restart()?;
    s.app.load_lesson(BORROWING, Mode::Practice)?;
    assert_eq!(s.app.mode, Mode::Practice);
    assert_eq!(s.app.state.current, 60);
    assert_eq!(s.app.state.recent, last);
    assert_eq!(s.app.work.files[MAIN], draft);
    assert_eq!(s.app.current_progress().note, "复练笔记");
    assert_eq!(s.app.prog(BORROWING).note, "保留原题");
    assert_eq!(s.app.prog(BORROWING).failures, 0);
    assert_eq!(s.app.total(), 1);
    s.wait(20);
    s.point_and_click("练习");
    assert_eq!(s.app.work.files, original);
    assert_eq!(s.app.mode, Mode::Task);
    assert_eq!(s.app.state.current, BORROWING);
    close(s.app)
}

#[test]
fn practice_reminder_is_local_optional_and_never_duplicates() -> Result<()> {
    let mut s = Session::new("archive-day")?;
    s.app.load_lesson(BORROWING, Mode::Task)?;
    s.app.run.log = (0..4)
        .map(|i| format!("test rustlab_acceptance::case_{i} ... ok\n"))
        .collect();
    s.app.finish_test(true)?;
    let today = s.app.db.local_date()?;
    assert!(!s.app.state.practices[ARCHIVE].due(&today));
    s.app.state.practices.get_mut(ARCHIVE).unwrap().assigned_on = Some("2000-01-01".into());
    s.app.finish_test(true)?;
    assert_eq!(s.app.state.practices.len(), 1);
    assert!(s.app.state.practices[ARCHIVE].due(&today));
    s.app.navigate(Page::Home);
    s.wait(25);
    s.center("今日复练");
    s.point_and_click("今天跳过");
    let mut s = s.restart()?;
    assert!(!s.labels.iter().any(|(label, _)| label == "今日复练"));
    let pending = s.app.state.practices.get_mut(ARCHIVE).unwrap();
    assert!(!pending.due(&today));
    assert!(pending.due("2099-01-01"));
    pending.progress.mark(true);
    assert!(!pending.due("2099-01-01"));
    s.app.navigate(Page::Review);
    s.wait(20);
    s.center("再次复练");
    close(s.app)
}

#[test]
fn incomplete_and_toolchain_failures_do_not_grant_credit() -> Result<()> {
    let mut a = app("no-evidence")?;
    a.state.rust_analyzer = Some(false);
    a.load_lesson(BORROWING, Mode::Task)?;
    a.run.log = "没有可用的 Cargo".into();
    a.finish_test(false)?;
    assert_eq!(a.prog(BORROWING).failures, 0);
    assert!(a.run.cases.is_empty());
    a.run.log = "test rustlab_acceptance::case_0 ... ok\n".into();
    a.finish_test(true)?;
    assert!(!a.prog(BORROWING).passed);
    assert!(a.state.practices.is_empty());
    assert_eq!(a.run.cases[1], Verdict::Unreported);
    assert_eq!(a.prog(BORROWING).failures, 0);
    a.run.log = "error: failed to get dependency".into();
    a.finish_test(false)?;
    assert_eq!(a.prog(BORROWING).failures, 0);
    close(a)
}

#[test]
fn diagnostic_click_targets_the_file_and_line_and_preserves_source() -> Result<()> {
    let mut s = Session::new("diagnostic-jump")?;
    s.app.load_lesson(24, Mode::Sample)?;
    let code = s.app.work.files[MAIN].clone();
    s.app.run.tab = 1;
    s.app.run.checked_sources = s.app.work.files.clone();
    s.app.run.diagnostics.push(Problem {
        file: MAIN.into(),
        line: 8,
        column: 9,
        end_line: 8,
        end_column: 14,
        error: true,
        code: "E0382".into(),
        message: "borrow of moved value".into(),
    });
    s.wait(20);
    s.click("src/main.rs:8:9");
    s.wait(3);
    assert_eq!(s.app.work.editor.location(), (8, 9));
    assert_eq!(s.app.work.files[MAIN], code);
    assert!(!s.app.work.dirty);
    close(s.app)
}

#[test]
fn zoom_shortcuts_are_bounded_and_persist() -> Result<()> {
    let mut s = Session::new("key-zoom")?;
    for _ in 0..7 {
        s.key(Modifiers::CTRL, Key::Equals);
    }
    assert_eq!(s.ctx.zoom_factor(), 1.2);
    assert_eq!(s.app.db.load()?.scale, 1.2);
    for _ in 0..9 {
        s.key(Modifiers::CTRL, Key::Minus);
    }
    assert_eq!(s.ctx.zoom_factor(), 0.85);
    assert_eq!(s.app.db.load()?.scale, 0.85);
    s.key(Modifiers::CTRL, Key::Num0);
    assert_eq!(s.ctx.zoom_factor(), 1.);
    assert_eq!(s.app.db.load()?.scale, 1.);
    close(s.app)
}

#[test]
fn ime_candidate_navigation_does_not_open_a_lesson() -> Result<()> {
    let mut s = Session::new("ime")?;
    s.key(Modifiers::CTRL, Key::K);
    s.tick(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("借".into())),
    ]);
    let first = s.app.nav.selected_result;
    assert!(first.is_some());
    s.key(Modifiers::NONE, Key::ArrowDown);
    assert_eq!(s.app.nav.selected_result, first);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.page, Page::Course);
    assert!(s.ctx.memory(|m| m.has_focus(Id::new("search"))));
    s.tick(vec![
        Event::Ime(ImeEvent::Commit("借用".into())),
        Event::Ime(ImeEvent::Disabled),
    ]);
    assert_eq!(s.app.search, "借用");
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.page, Page::Learn);
    close(s.app)
}

#[test]
fn notes_survive_immediate_navigation_and_return() -> Result<()> {
    let mut s = Session::new("note-navigation")?;
    s.click("学习工作台");
    s.wait(20);
    s.click("笔记");
    s.wait(12);
    s.click("学习笔记…");
    let note = "借用不会转移所有权。";
    s.tick(vec![Event::Text(note.into())]);
    assert!(s.app.note_dirty);
    let current = s.app.lesson().id();
    s.key(Modifiers::CTRL, Key::K);
    assert!(!s.app.note_dirty);
    assert_eq!(s.app.db.load()?.lessons[&current].note, note);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(18);
    assert_eq!(s.app.page, Page::Learn);
    s.center(note);
    close(s.app)
}

#[test]
fn search_scroll_and_highlight_survive_return() -> Result<()> {
    let mut s = Session::new("search-scroll")?;
    s.key(Modifiers::CTRL, Key::K);
    s.tick(vec![Event::Text("fn".into())]);
    for _ in 0..17 {
        s.key(Modifiers::NONE, Key::ArrowDown);
    }
    s.wait(30);
    let selected = s.app.nav.selected_result.unwrap();
    let label = s.app.lessons[selected].id();
    let before = s.center(&label);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.state.current, selected);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(30);
    assert_eq!(s.app.nav.selected_result, Some(selected));
    assert!((before.y - s.center(&label).y).abs() < 1.);
    close(s.app)
}

#[test]
fn disabled_motion_takes_effect_immediately_and_is_saved() -> Result<()> {
    let mut s = Session::new("motion-preference")?;
    s.click("环境与设置");
    s.wait(20);
    let switch = pos2(s.size.x - 81., s.center("界面动效").y + 12.);
    s.button(switch, true);
    s.button(switch, false);
    s.wait(1);
    assert!(!motion_enabled(&s.ctx));
    assert!(s.app.db.load()?.reduce_motion);
    s.click("学习工作台");
    assert_eq!(s.panel("nav").width(), 74.);
    s.key(Modifiers::CTRL, Key::J);
    assert_eq!(s.panel("sliding-terminal").height(), 44.);
    s.key(Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(s.panel("nav").width(), 204.);
    close(s.app)
}

#[test]
fn switching_examples_keeps_the_toolbar_and_user_layout_in_place() -> Result<()> {
    let mut s = Session::new("local-transition")?;
    s.click("学习工作台");
    s.wait(20);
    s.key(Modifiers::CTRL, Key::B);
    s.key(Modifiers::CTRL, Key::J);
    s.wait(20);
    let entered = s.app.motion.entered;
    let pos = s.center("示例");
    s.click("练习");
    assert_eq!(s.app.mode, Mode::Task);
    assert_eq!(s.app.motion.entered, entered);
    for _ in 0..15 {
        s.wait(1);
        assert!(s.app.wide);
        assert!(!s.app.run.expanded);
        assert_eq!(pos, s.center("示例"));
        assert_eq!(s.panel("sliding-terminal").height(), 44.);
    }
    s.click("示例");
    assert_eq!(s.app.mode, Mode::Sample);
    assert_eq!(s.app.motion.entered, entered);
    close(s.app)
}

#[test]
fn lab_playback_yields_to_navigation_and_dialogs() -> Result<()> {
    let mut s = Session::new("lab-controls")?;
    s.click("实验室");
    s.wait(20);
    s.click("移动");
    assert_eq!(s.app.topic, 1);
    s.key(Modifiers::NONE, Key::Space);
    assert!(s.app.playback.playing());
    s.time += 3.25;
    s.wait(2);
    assert_eq!(s.app.step, 1);
    s.key(Modifiers::NONE, Key::F1);
    assert!(!s.app.playback.playing());
    s.wait(12);
    s.key(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(s.app.step, 1);
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(12);
    s.key(Modifiers::NONE, Key::ArrowRight);
    assert_eq!(s.app.step, 2);
    s.click("重新播放");
    assert_eq!(s.app.step, 0);
    assert!(s.app.playback.playing());
    s.key(Modifiers::NONE, Key::ArrowRight);
    assert!(!s.app.playback.playing());
    assert_eq!(s.app.step, 1);
    s.key(Modifiers::NONE, Key::Space);
    s.key(Modifiers::CTRL, Key::K);
    assert!(!s.app.playback.playing());
    s.time += 4.;
    s.key(Modifiers::ALT, Key::ArrowLeft);
    assert_eq!(s.app.page, Page::Lab);
    assert_eq!(s.app.step, 1);
    assert!(!s.app.playback.playing());
    close(s.app)
}

#[test]
fn ownership_lab_compares_two_repairs_and_opens_the_editable_exercise() -> Result<()> {
    let mut s = Session::new("ownership-lab")?;
    s.size = vec2(1320., 1024.);
    s.wait(2);
    s.click("实验室");
    s.wait(20);
    s.click("移动");
    s.click("下一步");
    assert_eq!(s.app.step, 1);
    s.click("下一步");
    assert_eq!(s.app.step, 2);
    s.center("E0382：所有权已移到 b，不能再读取 a。");
    s.click("改用借用");
    s.center("a（拥有）与 b（借用） → 同一个缓冲区");
    s.click("改用克隆");
    s.center("a → 原缓冲区；b → 独立副本");
    assert!(
        s.labels
            .iter()
            .any(|(label, _)| label.trim() == "在 03-05 中动手修复 E0382   →"),
        "{:?}",
        s.labels
    );
    s.click("在 03-05 中动手修复 E0382   →");
    s.wait(20);
    assert_eq!(s.app.page, Page::Learn);
    assert_eq!(s.app.state.current, 24);
    assert_eq!(s.app.mode, Mode::Sample);
    close(s.app)
}

#[test]
fn borrowing_lab_compares_shared_conflict_and_sequential_access() -> Result<()> {
    let mut s = Session::new("borrowing-lab")?;
    s.size = vec2(1320., 1024.);
    s.wait(2);
    s.click("实验室");
    s.wait(20);
    s.click("借用");
    s.click("下一步");
    s.click("下一步");
    assert_eq!(s.app.step, 2);
    s.center("共享 r + 共享 q → 同时读取");
    s.click("读写冲突");
    s.center("共享 r 尚未结束 → 请求可变借用 → 冲突");
    s.center("E0502：后面还要读取 r，所以此处不能同时可变借用 s。");
    s.click("先读后改");
    s.center("共享 r → 最后一次读取 → 可变 m → 修改");
    s.click("上一步");
    s.click("下一步");
    s.center("共享 r + 共享 q → 同时读取");
    close(s.app)
}

#[test]
fn passed_exercise_offers_a_direct_next_step_in_focus_mode() -> Result<()> {
    let mut s = Session::new("accept-next")?;
    s.app.load_lesson(0, Mode::Task)?;
    s.app.wide = true;
    s.app.run.last_action = Some(Action::Test);
    s.app.run.log = "test result: ok".into();
    s.app.run.result = Some(false);
    s.wait(20);
    assert!(!s.labels.iter().any(|(label, _)| label == "继续下一节 →"));
    s.app.run.result = Some(true);
    s.wait(2);
    s.click("继续下一节 →");
    assert_eq!(s.app.state.current, 1);
    assert!(s.app.wide);
    assert!(s.app.run.result.is_none());
    close(s.app)
}

#[test]
fn returning_to_the_same_project_preserves_output_and_history_opens_the_right_lesson() -> Result<()>
{
    let mut s = Session::new("lesson-history")?;
    s.click("学习工作台");
    s.wait(20);
    s.app.run.log = "hello".into();
    s.app.run.args = "--help".into();
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(20);
    s.click("继续学习    →");
    assert_eq!(s.app.run.log, "hello");
    assert_eq!(s.app.run.args, "--help");
    s.key(Modifiers::CTRL, Key::K);
    s.tick(vec![Event::Text("03-05".into())]);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.state.current, 24);
    for (key, expected) in [(Key::ArrowLeft, 0), (Key::ArrowRight, 24)] {
        s.key(Modifiers::ALT, key);
        assert_eq!(s.app.page, Page::Course);
        s.key(Modifiers::ALT, key);
        assert_eq!(s.app.page, Page::Learn);
        assert_eq!(s.app.state.current, expected);
    }
    close(s.app)
}

#[test]
fn command_palette_keyboard_and_chinese_input_are_isolated() -> Result<()> {
    let mut s = Session::new("palette")?;
    s.key(Modifiers::CTRL, Key::K);
    s.tick(vec![Event::Text("进度".into())]);
    s.open_commands();
    s.tick(vec![
        Event::Ime(ImeEvent::Enabled),
        Event::Ime(ImeEvent::Preedit("qian".into())),
    ]);
    s.key(Modifiers::NONE, Key::ArrowDown);
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.dialog, Some(Dialog::Commands));
    s.tick(vec![
        Event::Ime(ImeEvent::Commit("浅色".into())),
        Event::Ime(ImeEvent::Disabled),
    ]);
    s.key(Modifiers::NONE, Key::Enter);
    s.wait(15);
    assert!(s.app.state.light);
    assert_eq!(s.app.search, "进度");
    assert!(s.ctx.memory(|m| m.has_focus(Id::new("search"))));
    s.open_commands();
    s.tick(vec![Event::Text("没有这个指令xyz".into())]);
    s.wait(2);
    s.center("没有匹配的操作或课程");
    s.key(Modifiers::NONE, Key::Enter);
    assert_eq!(s.app.dialog, Some(Dialog::Commands));
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(13);
    s.command("03-05");
    assert_eq!(s.app.state.current, 24);
    assert_eq!(s.app.page, Page::Learn);
    s.command("搜索课程");
    assert_eq!(s.app.page, Page::Course);
    assert!(s.ctx.memory(|m| m.has_focus(Id::new("search"))));
    close(s.app)
}

#[test]
fn palette_supports_arrows_clicks_and_no_background_execution() -> Result<()> {
    let mut s = Session::new("palette-pick")?;
    s.open_commands();
    s.tick(vec![Event::Text("主题色".into())]);
    s.key(Modifiers::NONE, Key::ArrowDown);
    s.key(Modifiers::NONE, Key::Enter);
    s.wait(14);
    assert_eq!(palette(&s.ctx).hue, Accent::Ice);
    s.command("学习工作台");
    s.open_commands();
    s.key(Modifiers::CTRL, Key::Enter);
    s.key(Modifiers::CTRL, Key::J);
    assert!(s.app.run.job.is_none() && s.app.run.expanded);
    s.click("隐藏讲解面板");
    s.wait(18);
    assert!(s.app.wide);
    assert!(s.app.state.layout.hide_guide);
    close(s.app)
}

#[test]
fn theme_and_panel_preferences_survive_restart_and_explicit_reset() -> Result<()> {
    let mut s = Session::new("color-layout")?;
    s.click("环境与设置");
    s.wait(18);
    s.click("浅色");
    s.click("Rust 橙");
    s.click("右侧");
    assert!(s.app.state.layout.guide_right);
    assert_eq!(palette(&s.ctx), Palette::new(true, Accent::Rust));
    s.click("学习工作台");
    s.wait(20);
    let guide = s.panel("guide");
    assert!(guide.left() > s.size.x / 2.);
    let from = guide.left_center();
    s.drag(from, from - vec2(53., 0.));
    let width = s.panel("guide").width();
    assert!(width > guide.width() + 40.);
    let top = s.panel("terminal").center_top();
    s.drag(top, top - vec2(0., 56.));
    let height = s.panel("terminal").height();
    assert!(height > 250.);
    s.size = vec2(940., 620.) / 1.2;
    s.wait(8);
    assert!(s.panel("guide").width() < width);
    s.size = vec2(1320., 840.);
    s.wait(8);
    assert_eq!(s.panel("guide").width(), width);
    assert_eq!(s.panel("terminal").height(), height);
    s.key(Modifiers::CTRL, Key::J);
    s.key(Modifiers::CTRL, Key::B);
    s.wait(20);
    let mut s = s.restart()?;
    assert_eq!(palette(&s.ctx), Palette::new(true, Accent::Rust));
    s.click("学习工作台");
    s.wait(20);
    assert!(s.app.wide && !s.app.run.expanded);
    s.key(Modifiers::CTRL, Key::B);
    s.key(Modifiers::CTRL, Key::J);
    s.wait(20);
    assert_eq!(s.panel("guide").width(), width);
    assert_eq!(s.panel("terminal").height(), height);
    assert!(s.panel("guide").left() > s.size.x / 2.);
    s.command("恢复默认布局");
    assert_eq!(s.panel("guide").width(), 387.);
    assert_eq!(s.panel("terminal").height(), 212.);
    assert_eq!(s.app.state.layout, store::WorkspaceLayout::default());
    close(s.app)
}

#[test]
fn compact_navigation_and_theme_changes_do_not_move_the_sidebar_icons() -> Result<()> {
    let mut s = Session::new("compact-nav")?;
    s.command("紧凑");
    assert_eq!(s.panel("nav").width(), 74.);
    let mut s = s.restart()?;
    assert_eq!(s.panel("nav").width(), 74.);
    let logo = pos2(37., 42.);
    s.button(logo, true);
    s.button(logo, false);
    s.wait(18);
    assert_eq!(s.panel("nav").width(), 204.);
    let home = s.center("学习首页");
    s.click("环境与设置");
    s.wait(20);
    s.click("浅色");
    s.click("冰蓝");
    s.click("Rust 橙");
    s.click("深色");
    s.wait(20);
    assert_eq!(palette(&s.ctx), Palette::new(false, Accent::Rust));
    assert_eq!(s.center("学习首页"), home);
    s.click("环境与数据");
    s.wait(13);
    s.center("Rust 工具链");
    s.click("外观与布局");
    s.wait(12);
    s.center("界面外观");
    close(s.app)
}

#[test]
fn native_bounds_remain_in_pixels_at_different_ui_scales() {
    let mut state = store::WindowPlacement::default();
    for (native, zoom) in [(1., 1.), (1.5, 1.2), (2., 0.85), (1.25, 1.05)] {
        let ctx = Context::default();
        ctx.set_zoom_factor(zoom);
        let mut input = RawInput::default();
        let v = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        v.native_pixels_per_point = Some(native);
        v.maximized = Some(false);
        v.outer_rect =
            Some(Rect::from_min_max(pos2(-1580., 60.), pos2(-140., 980.)) / (zoom * native));
        let _ = ctx.run(input.clone(), |_| {});
        let _ = ctx.run(input.clone(), |ctx| window::remember(ctx, &mut state));
        assert_eq!(state.bounds, Some([-1580, 60, -140, 980]));
        let v = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        v.maximized = Some(true);
        v.outer_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(2400., 1500.)));
        let _ = ctx.run(input, |ctx| window::remember(ctx, &mut state));
        assert!(state.maximized);
        assert_eq!(state.bounds, Some([-1580, 60, -140, 980]));
    }
}

#[test]
fn lifetime_lab_rewinds_and_opens_the_matching_course() -> Result<()> {
    let mut s = Session::new("lifetime-lab")?;
    s.size = vec2(1320., 1024.);
    s.click("实验室");
    s.wait(20);
    s.click("生命周期");
    s.click("06");
    s.center("预期输出 · Hi Hi");
    s.click("上一步");
    assert_eq!(s.app.step, 4);
    s.click("打开 03-09 课程示例  →");
    s.wait(20);
    assert_eq!(s.app.state.current, 28);
    assert_eq!(s.app.mode, Mode::Sample);
    close(s.app)
}

fn narrow_future() -> Result<Session> {
    let mut s = Session::new("narrow-future")?;
    s.click("实验室");
    s.wait(20);
    s.ctx.set_zoom_factor(1.2);
    s.size = vec2(940., 620.) / 1.2;
    s.wait(18);
    s.point_and_click("Future");
    s.wait(18);
    assert_eq!(s.app.step, 0);
    assert_eq!(rustlab_visual::course(s.app.topic), Some((9, 1)));
    Ok(s)
}

#[test]
fn narrow_future_controls_and_timeline_fit_at_maximum_zoom() -> Result<()> {
    let mut s = narrow_future()?;
    let future = s.app.topic;
    let left = s.panel("nav").right();
    for i in 1..=8 {
        s.point_and_click(&format!("{i:02}"));
        assert_eq!(s.app.step, i - 1);
        // All controls and three rows must fit without scrolling. Verify the
        // visible glyph bounds, including those of the last highlighted cell.
        assert!((s.center("上一步").y - s.center("下一步").y).abs() < 2.);
        let top = s.center("步骤").y - 12.;
        let bottom = s.center("就绪队列").y + 12.;
        let grid: Vec<_> = s
            .labels
            .iter()
            .filter(|(_, r)| r.left() > left && (top..bottom).contains(&r.center().y))
            .collect();
        assert_eq!(
            grid.len(),
            4 * 9,
            "missing timeline cells at step {i}: {grid:?}"
        );
        for (n, (label, rect)) in grid.iter().enumerate() {
            for (other, next) in &grid[n + 1..] {
                assert!(
                    !rect.intersects(*next),
                    "overlap at step {i}: {label} / {other}"
                );
            }
        }
    }
    s.center("Ready(42)");
    s.center(r#"println!("{:?}", f.as_mut().poll(cx));"#);
    s.point_and_click("上一步");
    assert_eq!(s.app.step, 6);
    s.point_and_click("下一步");
    assert_eq!(s.app.step, 7);
    s.point_and_click("回到开头");
    assert_eq!(s.app.step, 0);
    s.point_and_click("08");
    assert_eq!(s.app.step, 7);
    s.point_and_click("Mutex");
    assert_ne!(s.app.topic, future);
    assert_eq!(s.app.step, 0);
    s.point_and_click("播放演示");
    s.tick_after(vec![], 3.3);
    assert_eq!(s.app.step, 1);
    s.point_and_click("Future");
    assert_eq!((s.app.topic, s.app.step), (future, 0));
    assert!(!s.app.playback.playing());
    close(s.app)
}

#[test]
fn narrow_future_course_link_restarts_at_top_but_history_keeps_position() -> Result<()> {
    let mut s = narrow_future()?;
    let future = s.app.topic;
    s.point_and_click("06");
    assert_eq!(s.app.step, 5);
    s.center("w.wake_by_ref();");
    let scroll = |s: &mut Session, pos, delta| {
        s.tick(vec![
            Event::PointerMoved(pos),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., delta),
                modifiers: Modifiers::NONE,
            },
        ]);
        s.wait(40);
    };
    scroll(&mut s, pos2(360., 330.), -1500.);
    let open = "打开 09-01 课程示例  →";
    let before = s.center(open);
    s.point_and_click(open);
    s.wait(22);
    assert_eq!(s.app.page, Page::Learn);
    assert_eq!(s.app.lesson().id(), "09-01");

    // History navigation should restore the original reading position.
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(22);
    assert_eq!((s.app.page, s.app.step), (Page::Lab, 5));
    assert!((s.center(open).y - before.y).abs() < 1.);
    s.point_and_click(open);
    s.wait(22);
    // Opening a lesson explicitly starts a new demonstration at the top.
    scroll(&mut s, pos2(195., 290.), -240.);
    s.point_and_click("查看分步演示  →");
    s.wait(22);
    assert_eq!(
        (s.app.page, s.app.topic, s.app.step),
        (Page::Lab, future, 0)
    );
    s.center("播放演示");
    s.center("建队列");
    s.center("就绪队列");
    s.point_and_click("下一步");
    assert_eq!(s.app.step, 1);
    close(s.app)
}

#[test]
fn lab_topics_reset_and_reach_their_last_frame() -> Result<()> {
    let mut s = Session::new("lab-topics")?;
    s.size = vec2(1320., 1024.);
    s.click("实验室");
    s.wait(20);
    for (title, course, count, output) in [
        ("生命周期", (3, 9), 6, "Hi Hi"),
        ("Vec", (4, 7), 6, "[1, 2]"),
        ("HashMap", (4, 8), 6, "Some(1) Some(3) None"),
        ("迭代器", (7, 3), 7, "Some(20) [40]"),
        ("多线程", (8, 5), 7, "10"),
        ("Mutex", (8, 7), 8, "2"),
        ("Future", (9, 1), 8, "Ready(42)"),
        ("Rc", (8, 3), 7, "2 1 1 None"),
    ] {
        s.click(title);
        assert_eq!(s.app.step, 0, "{title}");
        assert_eq!(rustlab_visual::course(s.app.topic), Some(course));
        for _ in 1..count {
            s.key(Modifiers::NONE, Key::ArrowRight);
        }
        s.wait(2);
        s.center(&format!("预期输出 · {output}"));
        s.key(Modifiers::NONE, Key::ArrowRight);
        assert_eq!(s.app.step, count - 1);
    }
    s.click("栈与堆");
    assert_eq!(s.app.step, 0);
    close(s.app)
}

#[test]
fn three_drafts_and_reminders_survive_restart_without_changing_the_course() -> Result<()> {
    let mut s = Session::new("three-drafts")?;
    let lessons = [(24, ARCHIVE), (26, "03-07-processed"), (27, "03-08-body")];
    for (parent, key) in lessons {
        assert!(s.app.load_lesson(parent, Mode::Practice).is_err());
        s.app.load_lesson(parent, Mode::Task)?;
        let count = s.app.lesson().checks.as_ref().unwrap().cases.len();
        s.app.run.log = (0..count)
            .map(|i| format!("test rustlab_acceptance::case_{i} ... ok\n"))
            .collect();
        s.app.finish_test(true)?;
        s.app.state.practices.get_mut(key).unwrap().assigned_on = Some("2000-02-29".into());
        s.app.current_progress().note = format!("原题 {key}");
    }
    assert!(s.app.load_lesson(21, Mode::Practice).is_err());
    s.app.load_lesson(68, Mode::Task)?;
    s.app.work.editor.jump(2, 3);
    s.app.current_progress().note = "继续学习的位置".into();
    s.wait(16);
    s.app.persist()?;
    let position = s.app.work.editor.location();
    let recent = s.app.state.recent.clone();
    let saved = s.app.db.history("07-09")?;
    s.size = vec2(940., 620.) / 1.2;
    s.ctx.set_zoom_factor(1.2);
    s.app.navigate(Page::Home);
    s.wait(22);
    let skips: Vec<_> = s
        .labels
        .iter()
        .filter(|(l, _)| l == "今天跳过")
        .map(|(_, r)| r.center())
        .collect();
    assert_eq!(skips.len(), 3);
    assert!(skips[2].y + 16. < s.size.y - 36.);
    for down in [true, false] {
        s.button(skips[1], down);
    }
    s.wait(6);
    let mut s = s.restart()?;
    let today = s.app.db.local_date()?;
    for (parent, key) in lessons {
        assert_eq!(s.app.state.practices[key].due(&today), parent != 26);
        assert!(s.app.state.practices[key].due("2099-01-01"));
    }
    s.size = vec2(940., 620.) / 1.2;
    s.ctx.set_zoom_factor(1.2);
    s.app.state.reduce_motion = true;
    set_motion_enabled(&s.ctx, false);
    s.app.navigate(Page::Review);
    s.wait(5);
    let buttons: Vec<_> = s
        .labels
        .iter()
        .filter(|(l, _)| l == "开始复练")
        .map(|(_, r)| r.center())
        .collect();
    assert_eq!(buttons.len(), 3);
    for down in [true, false] {
        s.button(buttons[1], down);
    }
    s.wait(3);
    assert_eq!(s.app.work.key, "03-07-processed");
    for (parent, key) in lessons {
        s.app.load_lesson(parent, Mode::Practice)?;
        assert_eq!(s.app.active_index(), parent);
        assert_eq!(s.app.work.key, key);
        assert_eq!(s.app.guide, 0);
        assert_eq!(s.app.hint, 0);
        let draft = format!("// 草稿 {key}\n{}", s.app.lesson().starter);
        s.app.work.files.insert(MAIN.into(), draft);
        s.app.work.dirty = true;
        s.app.current_progress().note = format!("复练 {key}");
        s.app.work.editor.jump(2, 4);
        s.wait(4);
        s.app.hint = 2;
        s.app.guide = 1;
        assert_eq!(s.app.work.editor.location(), (2, 4));
        s.app.persist()?;
    }
    let mut s = s.restart()?;
    for (parent, key) in lessons {
        s.app.load_lesson(parent, Mode::Practice)?;
        s.wait(8);
        assert_eq!(s.app.work.editor.location(), (2, 4));
        assert_eq!(s.app.current_progress().note, format!("复练 {key}"));
        assert_eq!(s.app.prog(parent).note, format!("原题 {key}"));
        assert_eq!(
            s.app.work.files[MAIN],
            format!("// 草稿 {key}\n{}", s.app.lesson().starter)
        );
        s.app.compare();
        assert!(s.app.comparison.is_some());
        s.app.compare();
        let original_history = s.app.db.history(&s.app.lessons[parent].id())?;
        let draft = s.app.work.files.clone();
        s.app.replace(None)?;
        assert_eq!(s.app.work.files[MAIN], s.app.lesson().starter);
        let backup = s.app.db.history(key)?[0].0;
        s.app.replace(Some(backup))?;
        assert_eq!(s.app.work.files, draft);
        assert_eq!(
            s.app.db.history(&s.app.lessons[parent].id())?,
            original_history
        );
        assert_eq!(s.app.total(), 3);
        assert_eq!(s.app.state.current, 68);
        assert_eq!(s.app.state.recent, recent);
    }
    s.app.open(s.app.state.current);
    s.wait(12);
    assert_eq!(s.app.work.key, "07-09");
    assert_eq!(s.app.work.editor.location(), position);
    assert_eq!(s.app.current_progress().note, "继续学习的位置");
    assert_eq!(s.app.db.history("07-09")?, saved);
    close(s.app)
}

#[test]
fn diagnostics_expand_one_at_a_time_and_remember_the_choice_on_return() -> Result<()> {
    let mut s = Session::new("more-errors")?;
    s.app.load_lesson(0, Mode::Free)?;
    s.app.run.checked_sources = s.app.work.files.clone();
    s.app.run.tab = 1;
    s.app.run.expanded = true;
    for (error, code, message) in [(false, "unused", "警告内容"), (true, "E0308", "类型错误")]
    {
        s.app.run.diagnostics.push(Problem {
            file: MAIN.into(),
            line: 2,
            column: 5,
            end_line: 2,
            end_column: 9,
            error,
            code: code.into(),
            message: message.into(),
        });
    }
    s.wait(20);
    s.center("类型错误");
    assert!(!s.labels.iter().any(|(l, _)| l == "警告内容"));
    s.point_and_click("展开详情");
    s.wait(5);
    s.center("警告内容");
    assert!(!s.labels.iter().any(|(l, _)| l == "类型错误"));
    s.point_and_click("原始输出");
    assert_eq!(s.app.run.tab, 0);
    s.point_and_click("诊断 2");
    s.wait(14);
    s.center("警告内容");
    s.point_and_click("收起详情");
    assert!(
        !s.labels
            .iter()
            .any(|(l, _)| l == "警告内容" || l == "类型错误")
    );
    close(s.app)
}

#[test]
#[ignore = "uses real Cargo to drive the native editor's problem links"]
fn language_diagnostics_preserve_input_and_link_the_exact_sites() -> Result<()> {
    let source = "fn main() {\n    let count: usize =\n        \"文字\";\n}\n";
    let mut s = Session::editing("linked-types", source)?;
    s.app.state.offline = true;
    s.ctx.set_zoom_factor(1.2);
    s.size = vec2(940., 620.) / 1.2;
    set_motion_enabled(&s.ctx, false);
    assert!(!tests::perform(&mut s.app, Action::Check)?);
    s.wait(8);
    s.center("这里需要 usize，实际得到的是 &str。");
    s.type_text("//");
    assert!(s.code().starts_with("//fn main()"));
    s.wait(2);
    s.center("源码已修改，请重新检查");
    assert!(!s.labels.iter().any(|(l, _)| l.starts_with("实际值 ·")));
    s.key(Modifiers::CTRL, Key::Z);
    s.wait(3);
    assert_eq!(s.code(), source);
    s.point_and_click("类型要求 · 第 2 行");
    assert_eq!(s.app.work.editor.location(), (2, 16));
    s.point_and_click("实际值 · 第 3 行");
    assert_eq!(s.app.work.editor.location(), (3, 9));

    let conflict = "fn main() {\n    let mut n = 0;\n    let a = &mut n;\n    let b = &mut n;\n    *a += *b;\n}\n";
    s.key(Modifiers::CTRL, Key::A);
    s.tick(vec![Event::Paste(conflict.into())]);
    assert_eq!(s.code(), conflict);
    assert!(!tests::perform(&mut s.app, Action::Check)?);
    s.wait(5);
    for (link, line) in [
        ("首次借用 · 第 3 行", 3),
        ("再次借用 · 第 4 行", 4),
        ("后续使用 · 第 5 行", 5),
    ] {
        s.point_and_click(link);
        assert_eq!(s.app.work.editor.location().0, line);
    }
    s.point_and_click("看借用演示");
    assert_eq!((s.app.page, s.app.topic), (Page::Lab, 3));
    s.key(Modifiers::ALT, Key::ArrowLeft);
    s.wait(4);
    assert_eq!(s.code(), conflict);
    assert_eq!(s.app.work.editor.location().0, 5);
    assert_eq!(s.app.run.tab, 1);
    close(s.app)
}

#[test]
fn previously_completed_lessons_are_manual_only_even_after_a_retry() -> Result<()> {
    let mut s = Session::new("manual-practices")?;
    for idx in [BORROWING, CLEAR_TITLE, 27] {
        s.app.load_lesson(idx, Mode::Task)?;
        s.app.current_progress().mark(true);
        let count = s.app.lesson().checks.as_ref().unwrap().cases.len();
        s.app.run.log = (0..count)
            .map(|i| format!("test rustlab_acceptance::case_{i} ... ok\n"))
            .collect();
        s.app.finish_test(true)?;
    }
    assert!(s.app.state.practices.is_empty());
    let mut s = s.restart()?;
    assert!(!s.labels.iter().any(|(l, _)| l == "今日复练"));
    s.app.navigate(Page::Review);
    s.wait(20);
    assert_eq!(s.labels.iter().filter(|(l, _)| l == "开始复练").count(), 3);
    s.point_and_click("开始复练");
    s.wait(10);
    assert_eq!(s.app.mode, Mode::Practice);
    assert!(!s.app.state.practices[ARCHIVE].due("2099-12-31"));
    close(s.app)
}
