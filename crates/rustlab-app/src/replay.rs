//! Opt-in native QA fixture, never built into the distributed client.
//! Select a scenario with --replay followed by one of the options in Scenario::choose.
//! egui consumes these events itself. Nothing is sent to other windows.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    Journey,
    Editor,
    EditorSmall,
    Autocomplete,
    Semantic,
    Strings,
    Narrow,
    Lab,
    Zoom,
    Appearance,
    Feedback,
    Borrow,
    BorrowSmall,
    Conflict,
    ConflictSmall,
    Practice,
    Sequence,
    SequenceSmall,
    Files,
    FilesSmall,
    Cases,
    CasesSmall,
    Batch,
    BatchSmall,
    Regression,
    RegressionSmall,
    Stop,
    Timings,
}

impl Scenario {
    fn choose() -> Self {
        for arg in std::env::args() {
            match arg.as_str() {
                "--lab" => return Self::Lab,
                "--zoom" => return Self::Zoom,
                "--narrow" => return Self::Narrow,
                "--editor" => return Self::Editor,
                "--editor-small" => return Self::EditorSmall,
                "--autocomplete" => return Self::Autocomplete,
                "--semantic" => return Self::Semantic,
                "--strings" => return Self::Strings,
                "--appearance" => return Self::Appearance,
                "--feedback" => return Self::Feedback,
                "--borrow" => return Self::Borrow,
                "--borrow-small" => return Self::BorrowSmall,
                "--conflict" => return Self::Conflict,
                "--conflict-small" => return Self::ConflictSmall,
                "--practice" => return Self::Practice,
                "--sequence" => return Self::Sequence,
                "--sequence-small" => return Self::SequenceSmall,
                "--files" => return Self::Files,
                "--files-small" => return Self::FilesSmall,
                "--case" => return Self::Cases,
                "--case-small" => return Self::CasesSmall,
                "--batch" => return Self::Batch,
                "--batch-small" => return Self::BatchSmall,
                "--regression" => return Self::Regression,
                "--regression-small" => return Self::RegressionSmall,
                "--stop" => return Self::Stop,
                "--timings" => return Self::Timings,
                _ => {}
            }
        }
        Self::Journey
    }
    fn config(self) -> (&'static str, u32) {
        match self {
            Self::Journey => ("replay", 226),
            Self::Editor => ("editor-replay", 338),
            Self::EditorSmall => ("editor-small-replay", 338),
            Self::Autocomplete => ("autocomplete-replay", 207),
            Self::Semantic => ("semantic-replay", 190),
            Self::Strings => ("strings-replay", 230),
            Self::Narrow => ("narrow", 226),
            Self::Lab => ("lab-replay", 154),
            Self::Zoom => ("zoom-replay", 88),
            Self::Appearance => ("appearance-replay", 404),
            Self::Feedback => ("feedback-replay", 184),
            Self::Borrow => ("borrow-replay", 288),
            Self::BorrowSmall => ("borrow-small-replay", 288),
            Self::Conflict => ("conflict-replay", 288),
            Self::ConflictSmall => ("conflict-small-replay", 288),
            Self::Practice => ("practice-replay", 208),
            Self::Sequence => ("sequence-replay", 480),
            Self::SequenceSmall => ("sequence-small-replay", 480),
            Self::Files => ("files-replay", 730),
            Self::FilesSmall => ("files-small-replay", 730),
            Self::Cases => ("case-replay", 700),
            Self::CasesSmall => ("case-small-replay", 700),
            Self::Batch => ("batch-replay", 1008),
            Self::BatchSmall => ("batch-small-replay", 1008),
            Self::Regression => ("regression-replay", 1380),
            Self::RegressionSmall => ("regression-small-replay", 1380),
            Self::Stop => ("stop-replay", 60),
            Self::Timings => ("timings", 680),
        }
    }
}

pub(super) fn run(mut options: eframe::NativeOptions) -> eframe::Result<()> {
    let scenario = Scenario::choose();
    let (folder, last) = scenario.config();
    let narrow = matches!(
        scenario,
        Scenario::Narrow
            | Scenario::EditorSmall
            | Scenario::BorrowSmall
            | Scenario::ConflictSmall
            | Scenario::Practice
            | Scenario::SequenceSmall
            | Scenario::RegressionSmall
            | Scenario::FilesSmall
            | Scenario::CasesSmall
            | Scenario::BatchSmall
    );
    if narrow {
        options.viewport = options.viewport.with_inner_size([940., 620.]);
    }
    eframe::run_native(
        "RustLab UI replay",
        options,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            rustlab_editor::prepare_highlighting(ctx);
            setup(ctx);
            window::appearance(
                ctx,
                #[cfg(windows)]
                cc,
                palette(ctx),
            );
            if narrow {
                ctx.set_zoom_factor(1.2);
            }
            let frames = PathBuf::from("target").join(folder);
            fs::create_dir_all(&frames)?;
            let run_id = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_micros();
            let mut app = App::new(frames.join(format!("data-{run_id}")))?;
            app.screenshot = None;
            // These fixed-clock recordings exercise the offline fallback.
            // Semantic scenarios wait for live analyzer responses.
            if !matches!(scenario, Scenario::Semantic | Scenario::Strings) {
                app.state.rust_analyzer = Some(false);
            }
            if matches!(
                scenario,
                Scenario::Sequence
                    | Scenario::SequenceSmall
                    | Scenario::Regression
                    | Scenario::RegressionSmall
                    | Scenario::Files
                    | Scenario::FilesSmall
                    | Scenario::Cases
                    | Scenario::CasesSmall
                    | Scenario::Batch
                    | Scenario::BatchSmall
            ) {
                app.state.offline = true;
                app.state.light = narrow;
                app.state.reduce_motion = narrow;
                set_motion_enabled(ctx, !narrow);
                if matches!(
                    scenario,
                    Scenario::Cases | Scenario::CasesSmall | Scenario::Batch | Scenario::BatchSmall
                ) {
                    app.open_case_trial()?;
                } else if matches!(scenario, Scenario::Files | Scenario::FilesSmall) {
                    app.open_file_trial()?;
                    fs::write(app.work.dir.join("taskflow.json"), "项目内的模拟数据")?;
                } else {
                    app.open_sequence_trial()?;
                }
            } else if scenario == Scenario::Zoom {
                app.page = Page::Settings;
            } else if scenario == Scenario::Strings {
                assert!(app.state.analyzer_enabled());
                app.load_lesson(0, Mode::Free)?;
                let code = "fn main() {\n    let mut title = String::from(\"学习\");\n    let name = \"  RustLab  \";\n    title\n}\n";
                app.work.files.insert(MAIN.into(), code.into());
                app.work.dirty = true;
                app.persist()?;
                app.work.editor.jump(4, 10);
            } else if scenario == Scenario::Semantic {
                assert!(app.state.analyzer_enabled());
                app.load_lesson(0, Mode::Free)?;
                let model = r#"pub struct StudyTask {
    pub title: String,
    pub completed: bool,
    private_id: usize,
}
impl StudyTask {
    pub fn new(title: &str) -> Self {
        Self { title: title.into(), completed: false, private_id: 1 }
    }
    /// 更新当前学习任务的标题。
    pub fn rename_title(&mut self, title: &str) { self.title=title.to_owned(); }
    pub fn toggle_done(&mut self) { self.completed = !self.completed; }
    pub fn title_len(&self) -> usize { self.title.len() }
    fn secret(&self) -> usize { self.private_id }
}
"#;
                store::write_file(&app.work.dir, "src/task.rs", model)?;
                app.work.files.insert("src/task.rs".into(), model.into());
                let code = "mod task;\nuse task::StudyTask;\n\nfn main() {\n    let mut lesson = StudyTask::new(\"所有权与借用\");\n    lesson\n}\n";
                app.work.files.insert(MAIN.into(), code.to_owned());
                app.work.dirty = true;
                app.persist()?;
                app.work.editor.jump(6, 11);
            } else if scenario == Scenario::Autocomplete {
                app.load_lesson(0, Mode::Free)?;
                let code = "fn main() {\n    let task_title = \"学习 Rust\";\n    let task_count = 3;\n    let task_done = false;\n\n    \n}\n";
                app.work.files.insert(MAIN.into(), code.into());
                app.work.dirty = true;
                app.work.editor.jump(6, 5);
            } else if matches!(scenario, Scenario::Editor | Scenario::EditorSmall) {
                if narrow {
                    app.state.light = true;
                    app.state.accent = "ice".into();
                }
                app.load_lesson(24, Mode::Sample)?;
                app.work.editor.jump(1, 1);
            } else if matches!(
                scenario,
                Scenario::Feedback | Scenario::Borrow | Scenario::BorrowSmall
            ) {
                if scenario == Scenario::BorrowSmall {
                    app.state.light = true;
                    app.state.accent = "ice".into();
                }
                app.state.offline = true;
                app.load_lesson(24, Mode::Sample)?;
            } else if matches!(scenario, Scenario::Conflict | Scenario::ConflictSmall) {
                app.state.offline = true;
                app.state.light = narrow;
                app.state.reduce_motion = narrow;
                set_motion_enabled(ctx, !app.state.reduce_motion);
                app.load_lesson(CLEAR_TITLE, Mode::Task)?;
                let source = app.lesson().starter.replace(
                    "todo!(\"完成本节需求\")",
                    "let view = t.as_str();\n    t.clear();\n    view.len()",
                );
                app.work.files.insert(MAIN.into(), source);
                app.work.dirty = true;
            } else if scenario == Scenario::Practice {
                app.state.offline = true;
                for (&parent, &(key, _)) in &app.practices {
                    let progress = app
                        .state
                        .lessons
                        .entry(app.lessons[parent].id())
                        .or_default();
                    progress.visited = true;
                    progress.mark(true);
                    app.state
                        .practices
                        .entry(key.into())
                        .or_default()
                        .assigned_on = Some("2000-01-01".into());
                }
                app.load_lesson(68, Mode::Task)?;
                app.load_lesson(27, Mode::Practice)?;
                let draft = app.lesson().solution.replace("split_once", "rsplit_once");
                app.work.files.insert(MAIN.into(), draft);
                app.work.dirty = true;
                app.persist()?;
                let root = app.db.root.clone();
                drop(app);
                app = App::new(root)?;
            } else if scenario == Scenario::Stop {
                app.state.offline = true;
                app.state.accent = Accent::Rust.key().into();
                app.load_lesson(0, Mode::Free)?;
                let code = "fn main() {\n    println!(\"任务运行中\");\n    std::thread::sleep(std::time::Duration::from_secs(5));\n}\n";
                app.work.files.insert(MAIN.into(), code.into());
                app.work.dirty = true;
            } else if scenario == Scenario::Lab {
                app.page = Page::Lab;
                app.topic = 1;
            }
            Ok(Box::new(Replay {
                app,
                frames,
                scenario,
                last,
                target: None,
                intervals: Vec::new(),
                last_frame: None,
                step: 0,
                waiting_frames: 0,
                logged: None,
                started: Instant::now(),
            }))
        }),
    )
}

struct Replay {
    started: Instant,
    app: App,
    frames: PathBuf,
    scenario: Scenario,
    target: Option<Pos2>,
    last_frame: Option<Instant>,
    intervals: Vec<(u32, Page, Duration, Duration)>,
    last: u32,
    step: u32,
    waiting_frames: u32,
    logged: Option<Page>,
}

impl eframe::App for Replay {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        if self.scenario != Scenario::Timings {
            raw.time = Some(1. + f64::from(self.step + self.waiting_frames) / 40.);
            raw.predicted_dt = 1. / 40.;
        }
        raw.focused = true;
        raw.modifiers = Modifiers::NONE;
        let mut key = |mut modifiers: Modifiers, key| {
            // winit reports both flags for Ctrl on Windows. TextEdit uses
            // command for Ctrl+A while native shortcuts consume ctrl.
            modifiers.command = modifiers.ctrl;
            raw.modifiers = modifiers;
            for pressed in [true, false] {
                raw.events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                });
            }
        };
        if matches!(
            self.scenario,
            Scenario::Regression | Scenario::RegressionSmall
        ) {
            let small = self.scenario == Scenario::RegressionSmall;
            match self.step {
                34 | 215 if small => self.app.edit_scene(false),
                65 | 90 | 248 | 272 => key(Modifiers::CTRL, Key::A),
                68 => raw.events.push(Event::Text("删除末项".into())),
                93 => raw.events.push(Event::Text("2".into())),
                251 => raw.events.push(Event::Text("删除首项".into())),
                275 => raw.events.push(Event::Text("0".into())),
                314 => key(Modifiers::CTRL, Key::F6),
                462 if small => self.app.replay_repeat_scene(),
                1040 | 1075 => {
                    let needle = if self.step == 1040 {
                        "swap_remove"
                    } else {
                        "!t.1"
                    };
                    let (line, text) = self.app.work.files[MAIN]
                        .lines()
                        .enumerate()
                        .find(|(_, s)| s.contains(needle))
                        .expect("trial implementation");
                    self.app
                        .work
                        .editor
                        .jump(line + 1, text.find(needle).unwrap() + 1);
                }
                1042..=1052 | 1078..=1081 => key(Modifiers::SHIFT, Key::ArrowRight),
                1056 => raw.events.push(Event::Text("remove".into())),
                1093 => raw.events.push(Event::Text("true".into())),
                1112 => key(Modifiers::SHIFT, Key::F8),
                1158 => key(Modifiers::NONE, Key::F8),
                1240 => key(Modifiers::ALT | Modifiers::SHIFT, Key::PageDown),
                _ => self.click_target(raw),
            }
            return;
        }
        let batch = matches!(self.scenario, Scenario::Batch | Scenario::BatchSmall);
        if batch || matches!(self.scenario, Scenario::Cases | Scenario::CasesSmall) {
            let phase = if !batch {
                self.step
            } else if (856..=875).contains(&self.step) {
                self.step - 318
            } else {
                u32::MAX
            };
            match phase {
                335 => key(Modifiers::CTRL, Key::A),
                339 => raw.events.push(Event::Text(
                    r#"assert!(matches("阅读 Rust 书籍", "rust"));"#.into(),
                )),
                538 => {
                    let (line, text) = self.app.work.files[MAIN]
                        .lines()
                        .enumerate()
                        .find(|(_, line)| line.contains(".starts_with("))
                        .expect("trial function");
                    self.app
                        .work
                        .editor
                        .jump(line + 1, text.find("starts_with").unwrap() + 1);
                }
                542..=552 => key(Modifiers::SHIFT, Key::ArrowRight),
                557 => raw.events.push(Event::Text("contains".into())),
                576 => key(Modifiers::NONE, Key::F6),
                _ if batch && self.step == 900 => key(Modifiers::NONE, Key::F8),
                _ => self.click_target(raw),
            }
            return;
        }
        if matches!(self.scenario, Scenario::Files | Scenario::FilesSmall) {
            match self.step {
                542 => key(Modifiers::CTRL, Key::A),
                545 => raw
                    .events
                    .push(Event::Paste(self.app.lesson().solution.clone())),
                558 => key(Modifiers::NONE, Key::F6),
                579 | 650 => key(Modifiers::CTRL, Key::F6),
                _ => self.click_target(raw),
            }
            return;
        }
        if matches!(self.scenario, Scenario::Sequence | Scenario::SequenceSmall) {
            match self.step {
                285 => key(Modifiers::CTRL, Key::A),
                287 => raw
                    .events
                    .push(Event::Paste(self.app.lesson().solution.clone())),
                300 => key(Modifiers::NONE, Key::F6),
                320 | 380 => key(Modifiers::CTRL, Key::F6),
                434 if self.scenario == Scenario::SequenceSmall => self.app.edit_scene(false),
                469 => key(Modifiers::NONE, Key::Escape),
                _ => self.click_target(raw),
            }
            return;
        }
        if self.scenario == Scenario::Strings {
            match self.step {
                8 | 152 => raw.events.push(Event::Text(".".into())),
                52 => key(Modifiers::NONE, Key::ArrowUp),
                64 => key(Modifiers::NONE, Key::ArrowDown),
                76 => raw.events.push(Event::Text("p".into())),
                82 => raw.events.push(Event::Text("u".into())),
                88 => raw.events.push(Event::Text("s".into())),
                94 => raw.events.push(Event::Text("h".into())),
                100 => raw.events.push(Event::Text("_".into())),
                112 => key(Modifiers::NONE, Key::Tab),
                121 => raw.events.push(Event::Text("\" Rust\"".into())),
                129 => raw.events.push(Event::Text(")".into())),
                132 | 219 => raw.events.push(Event::Text(";".into())),
                137 | 211 => key(Modifiers::NONE, Key::Enter),
                144 => raw.events.push(Event::Text("let _ = name".into())),
                178 => raw.events.push(Event::Text("t".into())),
                184 => raw.events.push(Event::Text("r".into())),
                190 => raw.events.push(Event::Text("i".into())),
                196 => raw.events.push(Event::Text("m".into())),
                _ => {}
            }
            return;
        }
        if self.scenario == Scenario::Semantic {
            match self.step {
                8 | 124 => raw.events.push(Event::Text(".".into())),
                44 => raw.events.push(Event::Text("r".into())),
                52 => raw.events.push(Event::Text("e".into())),
                72 => key(Modifiers::NONE, Key::Enter),
                89 => raw.events.push(Event::Text("\"生命周期\"".into())),
                97 => raw.events.push(Event::Text(")".into())),
                100 => raw.events.push(Event::Text(";".into())),
                104 => key(Modifiers::NONE, Key::Enter),
                110 => raw.events.push(Event::Text("lesson".into())),
                136 => raw.events.push(Event::Text("t".into())),
                142 => raw.events.push(Event::Text("i".into())),
                154 => key(Modifiers::NONE, Key::ArrowDown),
                170 => key(Modifiers::NONE, Key::Tab),
                179 => raw.events.push(Event::Text(";".into())),
                _ => {}
            }
            return;
        }
        if self.scenario == Scenario::Autocomplete {
            // No manual completion command and no language server.
            let text = match self.step {
                8 => "p",
                17 => "r",
                25 => "i",
                77 => "\"",
                81 => "任务数 {}",
                87 => "\"",
                91 => ", ",
                101 => "t",
                110 => "a",
                118 => "s",
                124 => "k",
                129 => "_",
                182 => ")",
                190 => ";",
                40 | 146 => {
                    key(Modifiers::NONE, Key::ArrowDown);
                    return;
                }
                66 => {
                    key(Modifiers::NONE, Key::Enter);
                    return;
                }
                162 => {
                    key(Modifiers::NONE, Key::Tab);
                    return;
                }
                _ => return,
            };
            raw.events.push(Event::Text(text.into()));
            return;
        }
        if matches!(self.scenario, Scenario::Editor | Scenario::EditorSmall) {
            match self.step {
                8 => key(Modifiers::CTRL | Modifiers::SHIFT, Key::OpenBracket),
                26 => key(Modifiers::CTRL, Key::H),
                32 => raw.events.push(Event::Text("title".into())),
                66 => raw.events.push(Event::Text("task_title".into())),
                103 | 149 | 231 | 290 => key(Modifiers::NONE, Key::Escape),
                117 => key(Modifiers::CTRL | Modifiers::SHIFT, Key::D),
                163 | 241 => key(Modifiers::CTRL, Key::Z),
                174 => self.app.work.editor.jump(6, 11),
                183 | 196 | 207 => key(Modifiers::CTRL, Key::D),
                220 => raw.events.push(Event::Text("name".into())),
                248 => key(Modifiers::NONE, Key::Escape),
                258 => self.app.work.editor.jump(7, 23),
                268 => key(Modifiers::CTRL | Modifiers::SHIFT, Key::Space),
                298 => self.app.work.editor.jump(6, 13),
                305 => key(Modifiers::NONE, Key::F2),
                331 => key(Modifiers::NONE, Key::Escape),
                _ => self.click_target(raw),
            }
            return;
        }
        if self.scenario == Scenario::Zoom {
            match self.step {
                8..=42 => {
                    let track = ctx
                        .data(|d| d.get_temp::<Rect>(Id::new("replay-slider")))
                        .expect("zoom slider");
                    let t = match self.step {
                        8..=16 => 0.44 + 0.54 * (self.step - 8) as f32 / 8.,
                        17..=29 => 0.98 - 0.96 * (self.step - 16) as f32 / 13.,
                        _ => 0.02 + 0.96 * (self.step.min(41) - 29) as f32 / 12.,
                    };
                    let pos = track.left_center().lerp(track.right_center(), t);
                    raw.events.push(Event::PointerMoved(pos));
                    if matches!(self.step, 8 | 42) {
                        raw.events.push(Event::PointerButton {
                            button: PointerButton::Primary,
                            pos,
                            pressed: self.step == 8,
                            modifiers: Modifiers::NONE,
                        });
                    }
                }
                43 => raw.events.push(Event::PointerGone),
                67 => key(Modifiers::CTRL, Key::Num0),
                _ => {}
            }
            return;
        }
        if self.scenario == Scenario::Lab {
            match self.step {
                16 | 56 => key(Modifiers::NONE, Key::ArrowRight),
                94 | 124 => key(Modifiers::NONE, Key::ArrowLeft),
                _ => {}
            }
            return;
        }
        if self.scenario == Scenario::Stop {
            if self.step == 3 {
                key(Modifiers::CTRL, Key::Enter);
            } else {
                self.click_target(raw);
            }
            return;
        }
        if self.scenario == Scenario::Practice {
            match self.step {
                32 => key(Modifiers::CTRL | Modifiers::SHIFT, Key::P),
                44 => raw.events.push(Event::Text("复习中心".into())),
                49 => key(Modifiers::NONE, Key::Enter),
                132 => key(Modifiers::CTRL, Key::A),
                135 => raw
                    .events
                    .push(Event::Paste(self.app.lesson().solution.clone())),
                _ => self.click_target(raw),
            }
            return;
        }
        if matches!(self.scenario, Scenario::Conflict | Scenario::ConflictSmall) {
            match self.step {
                85 => key(Modifiers::ALT, Key::ArrowLeft),
                114 | 172 | 242 => self.app.work.editor.jump(1, 1),
                117 | 175 | 244 => key(Modifiers::CTRL, Key::A),
                119 => raw.events.push(Event::Paste(
                    self.app
                        .lesson()
                        .starter
                        .replace("todo!(\"完成本节需求\")", "t.len()"),
                )),
                178 | 246 => raw
                    .events
                    .push(Event::Paste(self.app.lesson().solution.clone())),
                _ => self.click_target(raw),
            }
            return;
        }
        if matches!(self.scenario, Scenario::Borrow | Scenario::BorrowSmall) {
            match self.step {
                5 | 109 => key(Modifiers::CTRL, Key::Enter),
                71 => key(Modifiers::ALT, Key::ArrowLeft),
                99 | 140 | 184 | 242 => self.app.work.editor.jump(1, 1),
                101 | 143 | 186 | 244 => key(Modifiers::CTRL, Key::A),
                104 => raw.events.push(Event::Paste(
                    self.app
                        .lesson()
                        .example
                        .replace("title: String", "title: &str")
                        .replace("is_valid_title(title)", "is_valid_title(&title)"),
                )),
                145 => raw.events.push(Event::Paste(
                    self.app
                        .lesson()
                        .solution
                        .replace("starts_with", "contains"),
                )),
                188 | 246 => raw
                    .events
                    .push(Event::Paste(self.app.lesson().solution.clone())),
                _ => self.click_target(raw),
            }
            return;
        }
        if self.scenario == Scenario::Feedback {
            match self.step {
                8 => key(Modifiers::CTRL, Key::Enter),
                81 => self.app.work.editor.jump(1, 1),
                85 => key(Modifiers::CTRL, Key::A),
                88 => raw
                    .events
                    .push(Event::Paste(self.app.lesson().solution.clone())),
                _ => self.click_target(raw),
            }
            return;
        }
        if self.scenario == Scenario::Appearance {
            match self.step {
                18 => key(Modifiers::CTRL | Modifiers::SHIFT, Key::P),
                32 => raw.events.push(Event::Text("外观".into())),
                46 => key(Modifiers::NONE, Key::Enter),
                155 => key(Modifiers::CTRL, Key::K),
                172 => raw.events.push(Event::Text("03-05".into())),
                185 => key(Modifiers::NONE, Key::Enter),
                214 | 272 => key(Modifiers::CTRL, Key::J),
                234 | 254 => key(Modifiers::CTRL, Key::B),
                287 | 305 => key(Modifiers::ALT, Key::ArrowLeft),
                _ => self.click_target(raw),
            }
            return;
        }
        match self.step % 227 {
            8 => raw.events.push(Event::PointerMoved(pos2(1060., 160.))),
            21 => raw.events.push(Event::PointerGone),
            27 => key(Modifiers::CTRL, Key::K),
            44 => raw.events.push(Event::Text("03-05".into())),
            57 => key(Modifiers::NONE, Key::Enter),
            78 | 96 => key(Modifiers::CTRL, Key::B),
            114 | 128 => key(Modifiers::CTRL, Key::J),
            147 => key(Modifiers::NONE, Key::F1),
            168 => key(Modifiers::NONE, Key::Escape),
            182 | 201 => key(Modifiers::ALT, Key::ArrowLeft),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let started = Instant::now();
        let mut finished = false;
        ctx.input(|input| {
            for event in &input.events {
                if let Event::Screenshot {
                    user_data, image, ..
                } = event
                    && let Some(num) = user_data
                        .data
                        .as_ref()
                        .and_then(|v| v.downcast_ref::<u32>())
                {
                    let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                    image::save_buffer(
                        self.frames.join(format!("frame-{num:03}.png")),
                        &rgba,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .expect("save replay frame");
                    finished |= *num == self.last;
                }
            }
        });
        self.app.update(ctx, frame);
        let regression = matches!(
            self.scenario,
            Scenario::Regression | Scenario::RegressionSmall
        );
        if regression {
            self.find_target(ctx);
            if matches!(self.step, 319 | 550 | 1161) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(300),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            self.app.check_regression_frame(self.step);
        }
        let batch = matches!(self.scenario, Scenario::Batch | Scenario::BatchSmall);
        if batch {
            self.find_target(ctx);
            if matches!(self.step, 82 | 285 | 494 | 672 | 903) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(240),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            self.app.check_batch_frame(self.step);
        }
        let cases = matches!(self.scenario, Scenario::Cases | Scenario::CasesSmall);
        if cases {
            self.find_target(ctx);
            if matches!(self.step, 41 | 136 | 251 | 360 | 457 | 603) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(180),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            self.app.check_case_frame(self.step);
        }
        let files = matches!(self.scenario, Scenario::Files | Scenario::FilesSmall);
        if files {
            self.find_target(ctx);
            if matches!(self.step, 21 | 375 | 582 | 655) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(240),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            match self.step {
                10 => assert!(self.app.sequence_visible() && self.app.run.job.is_none()),
                54 | 72 | 266 | 645 => self.app.run.sequence.verify_step(2, false),
                113 | 330 => self.app.run.sequence.verify_step(3, false),
                140 | 403 | 433 => self.app.run.sequence.verify_step(0, false),
                204 => self.app.run.sequence.verify_step(1, false),
                541 => assert!(!self.app.sequence_visible()),
                575 => {
                    assert_eq!(self.app.work.files[MAIN], self.app.lesson().solution);
                    assert!(self.app.sequence_visible());
                }
                620 => self.app.run.sequence.verify_step(0, true),
                690 | 730 => {
                    self.app.run.sequence.verify_step(3, true);
                    assert_eq!(self.app.total(), 0);
                    assert_eq!(self.app.prog(sequence::FILE_LESSON).failures, 0);
                    assert_eq!(
                        fs::read_to_string(self.app.work.dir.join("taskflow.json")).unwrap(),
                        "项目内的模拟数据"
                    );
                }
                _ => {}
            }
        }
        let sequence = matches!(self.scenario, Scenario::Sequence | Scenario::SequenceSmall);
        if sequence {
            self.find_target(ctx);
            if matches!(self.step, 21 | 193 | 324 | 390) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(120),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            match self.step {
                10 => assert!(self.app.sequence_visible() && self.app.run.job.is_none()),
                54 | 105 => self.app.run.sequence.verify_step(2, false),
                72 => self.app.run.sequence.verify_step(1, false),
                228 => self.app.run.sequence.verify_step(0, false),
                265 => self.app.run.sequence.verify_step(1, false),
                283 => assert!(!self.app.sequence_visible()),
                318 => {
                    assert_eq!(self.app.work.files[MAIN], self.app.lesson().solution);
                    assert!(self.app.sequence_visible());
                }
                358 => self.app.run.sequence.verify_step(1, true),
                429 => self.app.run.sequence.verify_step(2, true),
                460 => assert_eq!(self.app.dialog, Some(Dialog::Sequence)),
                480 => {
                    assert!(self.app.dialog.is_none());
                    assert_eq!(self.app.total(), 0);
                    assert_eq!(self.app.prog(sequence::LESSON).failures, 0);
                }
                _ => {}
            }
        }
        if matches!(self.scenario, Scenario::Semantic | Scenario::Strings) {
            let ed = &self.app.work.editor;
            let names = ed.semantic_candidates().collect::<Vec<_>>();
            let source = &self.app.work.files[MAIN];
            use Scenario::{Semantic, Strings};
            let waiting = match (self.scenario, self.step) {
                (Semantic, 14 | 132) => !ed.analyzer_ready() || !names.contains(&"rename_title"),
                (Semantic, 64) => !names.contains(&"rename_title"),
                (Semantic, 150) => !names.contains(&"title_len"),
                (Strings, 28) => !ed.analyzer_ready() || !names.contains(&"as_str"),
                (Strings, 106) => !names.contains(&"push_str"),
                (Strings, 161) => !names.contains(&"len"),
                (Strings, 204) => !names.contains(&"trim"),
                _ => false,
            };
            if waiting {
                assert!(
                    self.started.elapsed() < Duration::from_secs(55),
                    "step {} {:?} {} {}",
                    self.step,
                    names,
                    ed.status(),
                    source
                );
                // Let the editor's debounce and retry timers keep advancing.
                self.waiting_frames += 1;
                ctx.request_repaint_after(Duration::from_millis(20));
                return;
            }
            match (self.scenario, self.step) {
                (Strings, 39 | 169) => {
                    let owned = self.step == 39;
                    for method in ["len", "chars", "trim", "to_uppercase"] {
                        assert!(names.contains(&method), "missing {method} in {names:?}");
                    }
                    assert_eq!(names.contains(&"push_str"), owned);
                    assert_eq!(names.contains(&"push"), owned);
                    assert!(names.len() > 48);
                    println!(
                        "step {} · {} methods · {:?}",
                        self.step,
                        names.len(),
                        &names[..7]
                    );
                }
                (Strings, 110) => assert_eq!(names.first(), Some(&"push_str")),
                (Strings, 118) => assert!(source.contains("title.push_str()"), "{source}"),
                (Strings, 135) => {
                    assert!(source.contains("title.push_str(\" Rust\");"), "{source}")
                }
                (Strings, 225) => assert!(source.contains("let _ = name.trim();"), "{source}"),
                (Semantic, 30) => {
                    for expected in [
                        "title",
                        "completed",
                        "toggle_done",
                        "title_len",
                        "rename_title",
                    ] {
                        assert!(names.contains(&expected), "missing {expected} in {names:?}");
                    }
                    for other in ["private_id", "secret", "push_str", "len", "println!"] {
                        assert!(!names.contains(&other));
                    }
                }
                (Semantic, 80) => assert!(source.contains("lesson.rename_title()"), "{source}"),
                (Semantic, 103) => assert!(
                    source.contains("lesson.rename_title(\"生命周期\");"),
                    "{source}"
                ),
                (Semantic, 186) => assert!(source.contains("lesson.title_len();"), "{source}"),
                _ => {}
            }
        }
        if self.scenario == Scenario::Autocomplete {
            let source = &self.app.work.files[MAIN];
            match self.step {
                37 => assert!(source.contains("    pri\n")),
                71 => assert!(source.contains("println!()"), "{source}"),
                200 => assert!(
                    source.contains("println!(\"任务数 {}\", task_count);"),
                    "{source}"
                ),
                _ => {}
            }
        }
        if self.scenario == Scenario::Timings {
            match self.step % 227 {
                45 => assert_eq!(self.app.page, Page::Course),
                78 => assert_eq!(self.app.page, Page::Learn),
                225 => assert_eq!(self.app.page, Page::Home),
                _ => {}
            }
            if let Some(previous) = self.last_frame.replace(started) {
                self.intervals.push((
                    self.step,
                    self.app.page,
                    started - previous,
                    started.elapsed(),
                ));
            }
            if self.step == self.last {
                self.save_timings();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else if self.step < self.last {
                ctx.request_repaint();
            }
            self.step += 1;
            return;
        }
        if matches!(
            self.scenario,
            Scenario::Feedback
                | Scenario::Borrow
                | Scenario::BorrowSmall
                | Scenario::Conflict
                | Scenario::ConflictSmall
                | Scenario::Practice
                | Scenario::Appearance
                | Scenario::Stop
                | Scenario::Editor
                | Scenario::EditorSmall
        ) {
            self.find_target(ctx);
        }
        if matches!(self.scenario, Scenario::Editor | Scenario::EditorSmall) {
            let code = &self.app.work.files[MAIN];
            match self.step {
                21 => assert!(self.app.work.editor.is_folded(1)),
                52 => assert_eq!(self.app.work.editor.selection(), "title"),
                99 => {
                    assert!(
                        code.contains("task_title") && !code.contains("is_valid_task_title"),
                        "{code}"
                    );
                    assert_eq!(self.app.work.editor.location().0, 1);
                }
                130 => assert!(self.app.comparison.is_some()),
                169 => assert_eq!(code, &self.app.lesson().example),
                217 => assert_eq!(self.app.work.editor.cursor_count(), 3),
                226 => assert!(
                    code.contains("let name") && code.contains("is_valid_title(name)"),
                    "{code}"
                ),
                251 => assert_eq!(code, &self.app.lesson().example),
                _ => {}
            }
        }
        if self.scenario == Scenario::Stop {
            if self.app.run.job.is_some()
                && ((self.step == 8 && !self.app.run.log.contains("任务运行中")) || self.step == 26)
            {
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            if self.step == 12 {
                assert!(
                    self.app.run.log.contains("任务运行中"),
                    "{}",
                    self.app.run.log
                );
            }
            if self.step == 48 {
                assert!(self.app.run.cancelled);
                assert_eq!(self.app.notice_kind, NoticeKind::Stopped);
                assert_eq!(self.app.notice, "操作已停止");
            }
        }
        let practice = self.scenario == Scenario::Practice;
        if practice {
            if matches!(self.step, 105 | 154) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(150),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            match self.step {
                28 => {
                    let today = self.app.db.local_date().unwrap();
                    assert!(!self.app.state.practices[ARCHIVE].due(&today));
                    assert!(self.app.state.practices["03-07-processed"].due(&today));
                }
                66 => assert_eq!(self.app.page, Page::Review),
                87 => {
                    assert_eq!(self.app.work.key, "03-08-body");
                    assert!(self.app.work.files[MAIN].contains("rsplit_once"));
                }
                113 => {
                    assert_eq!(self.app.run.cases[0].observed(0), Some(r#""回复""#));
                    assert_eq!(self.app.state.current, 68);
                    assert_eq!(self.app.prog(27).failures, 0);
                }
                166 => {
                    assert!(
                        self.app.state.practices["03-08-body"].progress.passed,
                        "{}",
                        self.app.run.log
                    );
                    assert_eq!(self.app.total(), 3);
                }
                204 => {
                    assert_eq!(self.app.work.key, "07-09");
                    assert_eq!(self.app.state.recent, [68]);
                }
                _ => {}
            }
        }
        let borrowing = matches!(self.scenario, Scenario::Borrow | Scenario::BorrowSmall);
        let conflict = matches!(self.scenario, Scenario::Conflict | Scenario::ConflictSmall);
        if conflict {
            if matches!(self.step, 14 | 138 | 199 | 266) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(150),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            match self.step {
                20 => {
                    assert!(
                        self.app
                            .run
                            .traces
                            .values()
                            .any(|v| matches!(v.as_ref(), runner::Trace::Borrow { .. })),
                        "{}",
                        self.app.run.log
                    );
                    assert!(self.app.run.cases.is_empty());
                }
                35 => assert_eq!(self.app.work.editor.location().0, 2),
                48 => assert_eq!(self.app.work.editor.location().0, 3),
                61 => assert_eq!(self.app.work.editor.location().0, 4),
                82 => assert_eq!((self.app.page, self.app.topic), (Page::Lab, 3)),
                98 => {
                    assert_eq!(self.app.page, Page::Learn);
                    assert_eq!(self.app.work.editor.location().0, 4);
                }
                113 => assert_eq!(self.app.guide, 1),
                155 => {
                    let verdict = &self.app.run.cases[2];
                    assert_eq!(verdict.observed(0), Some("6"));
                    assert_eq!(verdict.observed(1), Some(r#""学习""#));
                    assert!(self.app.prog(CLEAR_TITLE).review());
                }
                216 => assert!(self.app.prog(CLEAR_TITLE).passed, "{}", self.app.run.log),
                236 => assert_eq!(self.app.work.key, "03-07-processed"),
                282 => {
                    assert!(
                        self.app.state.practices["03-07-processed"].progress.passed,
                        "{}",
                        self.app.run.log
                    );
                    assert_eq!(self.app.total(), 1);
                }
                _ => {}
            }
        }
        if borrowing {
            if matches!(self.step, 12 | 116 | 163 | 207 | 266) && self.app.run.job.is_some() {
                assert!(
                    self.started.elapsed() < Duration::from_secs(150),
                    "{}",
                    self.app.run.log
                );
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            match self.step {
                20 => assert!(!self.app.run.traces.is_empty(), "{}", self.app.run.log),
                37 => assert_eq!(self.app.work.editor.location().0, 7),
                50 => assert_eq!(self.app.work.editor.location().0, 8),
                68 => assert_eq!((self.app.page, self.app.topic), (Page::Lab, 1)),
                84 => {
                    assert_eq!(self.app.page, Page::Learn);
                    assert_eq!(self.app.work.editor.location().0, 8);
                }
                96 => assert_eq!(self.app.guide, 1),
                124 => {
                    assert!(
                        self.app.run.log.contains("创建任务：学习 Rust"),
                        "{}",
                        self.app.run.log
                    );
                    assert!(!self.app.prog(BORROWING).passed);
                }
                172 => assert_eq!(
                    self.app.run.cases.get(1).and_then(|v| v.observed(0)),
                    Some("true"),
                    "{}",
                    self.app.run.log
                ),
                216 => assert!(self.app.prog(BORROWING).passed, "{}", self.app.run.log),
                236 => assert_eq!(self.app.mode, Mode::Practice),
                282 => {
                    assert!(
                        self.app.state.practices[ARCHIVE].progress.passed,
                        "{}",
                        self.app.run.log
                    );
                    assert_eq!(self.app.total(), 1);
                }
                _ => {}
            }
        }
        if self.scenario == Scenario::Feedback {
            // Wait for real Cargo results without writing hundreds of identical frames.
            if matches!(self.step, 20 | 124) && self.app.run.job.is_some() {
                ctx.request_repaint_after(Duration::from_millis(30));
                return;
            }
            match self.step {
                28 => assert!(
                    self.app.run.diagnostics.iter().any(|d| d.code == "E0382"),
                    "{}",
                    self.app.run.log
                ),
                50 => assert_eq!(
                    self.app.work.editor.location().0,
                    self.app.run.diagnostics[0].line
                ),
                80 => assert_eq!(self.app.mode, Mode::Task),
                103 => assert_eq!(self.app.work.files[MAIN], self.app.lesson().solution),
                155 => {
                    assert!(self.app.prog(24).passed, "{}", self.app.run.log);
                    assert_eq!(self.app.run.result, Some(true));
                    assert!(self.app.completion.is_some());
                }
                _ => {}
            }
        }
        if self.scenario == Scenario::Appearance {
            self.check_appearance();
        }
        if self.scenario == Scenario::Zoom {
            match self.step {
                8..=41 => {
                    assert_eq!(ctx.zoom_factor(), 1.);
                    assert!(self.app.zoom_preview.is_some());
                    if matches!(self.step, 16 | 29 | 41) {
                        assert_eq!(
                            self.app.zoom_preview,
                            Some(if self.step == 29 { 85 } else { 120 })
                        );
                    }
                }
                45..=66 => assert_eq!(ctx.zoom_factor(), 1.2),
                70..=88 => assert_eq!(ctx.zoom_factor(), 1.),
                _ => {}
            }
        }
        if self.logged != Some(self.app.page) {
            println!("frame {}  {:?}", self.step, self.app.page);
            self.logged = Some(self.app.page);
        }
        let capture = if (sequence || files || cases || batch || regression)
            && std::env::var_os("RUSTLAB_REPLAY_ALL_FRAMES").is_some()
        {
            true
        } else if regression {
            matches!(
                self.step,
                10 | 29
                    | 53
                    | 102
                    | 125
                    | 153
                    | 187
                    | 209
                    | 234
                    | 284
                    | 309
                    | 318
                    | 332
                    | 357
                    | 403
                    | 436
                    | 477
                    | 505
                    | 535
                    | 548
                    | 555
                    | 566
                    | 578
                    | 607
                    | 633
                    | 667
                    | 707
                    | 741
                    | 763
                    | 789
                    | 841
                    | 899
                    | 958
                    | 992
                    | 1036
                    | 1053
                    | 1069
                    | 1089
                    | 1106
                    | 1139
                    | 1159
                    | 1172
                    | 1187
                    | 1220
                    | 1267
                    | 1297
                    | 1325
                    | 1364
                    | 1380
            )
        } else if batch {
            matches!(
                self.step,
                9 | 37
                    | 69
                    | 81
                    | 88
                    | 111
                    | 125
                    | 143
                    | 162
                    | 182
                    | 202
                    | 247
                    | 273
                    | 284
                    | 313
                    | 326
                    | 351
                    | 368
                    | 407
                    | 453
                    | 482
                    | 493
                    | 507
                    | 527
                    | 541
                    | 572
                    | 610
                    | 653
                    | 671
                    | 679
                    | 693
                    | 728
                    | 758
                    | 800
                    | 850
                    | 872
                    | 893
                    | 910
                    | 953
                    | 1008
            )
        } else if cases {
            matches!(
                self.step,
                10 | 26
                    | 40
                    | 47
                    | 55
                    | 63
                    | 80
                    | 101
                    | 121
                    | 135
                    | 139
                    | 144
                    | 150
                    | 157
                    | 164
                    | 174
                    | 198
                    | 211
                    | 221
                    | 239
                    | 250
                    | 290
                    | 332
                    | 349
                    | 401
                    | 425
                    | 444
                    | 456
                    | 465
                    | 483
                    | 512
                    | 535
                    | 555
                    | 570
                    | 590
                    | 602
                    | 610
                    | 636
                    | 700
            )
        } else if files {
            matches!(
                self.step,
                10 | 20
                    | 24
                    | 30
                    | 38
                    | 54
                    | 72
                    | 97
                    | 113
                    | 140
                    | 165
                    | 204
                    | 224
                    | 266
                    | 288
                    | 330
                    | 359
                    | 379
                    | 403
                    | 433
                    | 456
                    | 479
                    | 500
                    | 519
                    | 541
                    | 575
                    | 620
                    | 645
                    | 690
                    | 730
            )
        } else if sequence {
            matches!(
                self.step,
                10 | 20
                    | 24
                    | 30
                    | 38
                    | 54
                    | 72
                    | 105
                    | 126
                    | 144
                    | 181
                    | 196
                    | 200
                    | 206
                    | 213
                    | 228
                    | 265
                    | 283
                    | 318
                    | 358
                    | 429
                    | 460
                    | 480
            )
        } else if practice {
            matches!(self.step, 9 | 28 | 66 | 87 | 113 | 166 | 208)
        } else {
            (!borrowing && !conflict)
                || (conflict && matches!(self.step, 35 | 48 | 61 | 82 | 98 | 113 | 155))
                || matches!(
                    self.step,
                    3 | 21 | 37 | 50 | 68 | 96 | 124 | 172 | 216 | 236 | 288
                )
        };
        if self.step <= self.last && capture {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(self.step)));
        }
        self.step += 1;
        if finished || self.step > self.last + 15 {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else {
            ctx.request_repaint();
        }
    }
}

// Use the last painted control positions instead of fixed logical or desktop coordinates.
fn target(scenario: Scenario, frame: u32) -> Option<(&'static str, u32)> {
    let events: &[(u32, &str)] = if matches!(scenario, Scenario::Editor | Scenario::EditorSmall) {
        &[(40, "全词"), (53, "替换为"), (78, "全部替换")]
    } else if matches!(scenario, Scenario::Regression | Scenario::RegressionSmall) {
        &[
            (12, "删除后再完成"),
            (
                if scenario == Scenario::Regression {
                    34
                } else {
                    1500
                },
                "复制编辑",
            ),
            (56, "删除后再完成 副本"),
            (80, "0"),
            (106, "保存并选用"),
            (130, "保存为回归测试"),
            (166, "保存测试"),
            (196, "← 连续自测"),
            (
                if scenario == Scenario::Regression {
                    215
                } else {
                    1500
                },
                "编辑场景",
            ),
            (238, "删除末项"),
            (262, "2"),
            (289, "保存并选用"),
            (371, "保存为回归测试"),
            (414, "保存测试"),
            (439, "← 连续自测"),
            (
                if scenario == Scenario::Regression {
                    462
                } else {
                    1500
                },
                "重复完成",
            ),
            (483, "保存为回归测试"),
            (510, "保存测试"),
            (541, "运行全部"),
            (616, "下一步"),
            (639, "上一步"),
            (677, "Rust 代码"),
            (715, "我的测试 3"),
            (744, "下一个问题"),
            (797, "▶ 回放"),
            (967, "原始输出"),
            (1000, "我的测试 3"),
            (1020, "回到代码"),
            (1280, "▶ 回放"),
        ]
    } else if matches!(scenario, Scenario::Batch | Scenario::BatchSmall) {
        &[
            (12, "换题练习"),
            (26, "制表符"),
            (42, "开始练习"),
            (58, "应该找到"),
            (74, "检验用例"),
            (130, "样本 B"),
            (168, "保存用例"),
            (185, "确认保存"),
            (208, "设计用例"),
            (222, "换题练习"),
            (236, "空输入"),
            (250, "开始练习"),
            (263, "应该找到"),
            (277, "检验用例"),
            (332, "样本 C"),
            (375, "保存用例"),
            (392, "确认保存"),
            (416, "设计用例"),
            (430, "换题练习"),
            (444, "组合条件"),
            (458, "开始练习"),
            (472, "应该找到"),
            (486, "检验用例"),
            (546, "样本 A"),
            (580, "样本 B"),
            (617, "保存用例"),
            (634, "确认保存"),
            (664, "运行全部"),
            (742, "样本 B  2"),
            (764, "全部  3"),
            (785, "批量输出"),
            (810, "我的测试"),
            (831, "回到代码"),
            (
                if scenario == Scenario::Batch {
                    970
                } else {
                    1100
                },
                "回放结果",
            ),
        ]
    } else if matches!(scenario, Scenario::Cases | Scenario::CasesSmall) {
        &[
            (12, "应该找到"),
            (33, "检验用例"),
            (
                if scenario == Scenario::CasesSmall {
                    90
                } else {
                    900
                },
                "改用例",
            ),
            (107, "rust"),
            (128, "检验用例"),
            (184, "看原因"),
            (
                209,
                if scenario == Scenario::CasesSmall {
                    "改用例"
                } else {
                    "收起原因"
                },
            ),
            (228, "应该找不到"),
            (243, "检验用例"),
            (
                if scenario == Scenario::CasesSmall {
                    303
                } else {
                    920
                },
                "改用例",
            ),
            (320, "手写一行"),
            (352, "检验用例"),
            (405, "保存用例"),
            (428, "确认保存"),
            (439, "设计用例"),
            (449, "测我的代码"),
            (498, "原始输出"),
            (518, "回到代码"),
            (595, "测我的代码"),
            (
                if scenario == Scenario::Cases {
                    650
                } else {
                    940
                },
                "回放",
            ),
        ]
    } else if matches!(scenario, Scenario::Files | Scenario::FilesSmall) {
        &[
            (12, "运行这组操作"),
            (56, "文件内容"),
            (74, "返回对照"),
            (98, "下一步"),
            (116, "上一步"),
            (128, "▶ 回放"),
            (342, "损坏保护"),
            (363, "运行这组操作"),
            (405, "文件内容"),
            (440, "返回对照"),
            (461, "展开提示"),
            (484, "原始输出"),
            (502, "← 返回步骤"),
            (524, "回到代码"),
            (630, "读写清单"),
            (700, "文件内容"),
        ]
    } else if matches!(scenario, Scenario::Sequence | Scenario::SequenceSmall) {
        &[
            (12, "运行这组操作"),
            (56, "上一步"),
            (74, "下一步"),
            (110, "展开提示"),
            (129, "原始输出"),
            (146, "← 返回步骤"),
            (164, "删除后再完成"),
            (184, "运行这组操作"),
            (232, "下一步"),
            (267, "回到代码"),
            (363, "重复完成"),
            (
                if scenario == Scenario::Sequence {
                    434
                } else {
                    800
                },
                "复制编辑",
            ),
        ]
    } else if scenario == Scenario::Practice {
        &[
            (12, "今天跳过"),
            (70, "继续复练"),
            (92, "提交验收"),
            (118, "回到代码"),
            (141, "提交验收"),
            (178, "继续学习"),
        ]
    } else if matches!(scenario, Scenario::Conflict | Scenario::ConflictSmall) {
        &[
            (3, "提交验收"),
            (23, "共享借用 · 第"),
            (36, "可变冲突 · 第"),
            (49, "后续使用 · 第"),
            (62, "看借用演示"),
            (100, "给我一点提示"),
            (126, "提交验收"),
            (186, "提交验收"),
            (221, "立即复练"),
            (252, "提交验收"),
        ]
    } else if matches!(scenario, Scenario::Borrow | Scenario::BorrowSmall) {
        &[
            (23, "移走 · 第"),
            (39, "再次使用 · 第"),
            (51, "看移动演示"),
            (85, "给我一点提示"),
            (126, "进入练习"),
            (150, "提交验收"),
            (193, "提交验收"),
            (221, "立即复练"),
            (252, "提交验收"),
        ]
    } else if scenario == Scenario::Feedback {
        &[(32, "src/main.rs:"), (57, "进入练习"), (109, "提交验收")]
    } else if scenario == Scenario::Stop {
        &[(15, "停止")]
    } else {
        &[
            (70, "Rust 橙"),
            (95, "浅色"),
            (124, "右侧"),
            (328, "冰蓝"),
            (351, "深色"),
            (372, "学习首页"),
        ]
    };
    for &(first, text) in events {
        if (first..=first + 7).contains(&frame) {
            return Some((text, frame - first));
        }
    }
    None
}

impl Replay {
    fn click_target(&self, raw: &mut RawInput) {
        if let Some((label, offset)) = target(self.scenario, self.step) {
            let pos = self.target.unwrap_or_else(|| {
                panic!(
                    "missing {label} on {:?} at frame {}",
                    self.app.page, self.step
                )
            });
            raw.events.push(Event::PointerMoved(pos));
            if offset == 4 || offset == 6 {
                raw.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: offset == 4,
                    modifiers: Modifiers::NONE,
                });
            }
            if offset == 7 {
                raw.events.push(Event::PointerGone);
            }
        }
    }
    fn find_target(&mut self, ctx: &Context) {
        if let Some((label, 0)) = target(self.scenario, self.step + 1) {
            let layer = if matches!(
                self.scenario,
                Scenario::Regression | Scenario::RegressionSmall
            ) {
                ctx.memory(|m| m.top_modal_layer())
                    .unwrap_or(LayerId::background())
            } else {
                LayerId::background()
            };
            self.target = ctx.graphics(|g| {
                g.get(layer)?.all_entries().find_map(|item| {
                    if let Shape::Text(text) = &item.shape
                        && (if matches!(label, "0" | "2") {
                            text.galley.text().trim() == label
                        } else {
                            text.galley.text().trim().starts_with(label)
                        })
                        && item
                            .clip_rect
                            .contains(text.visual_bounding_rect().center())
                    {
                        Some(text.visual_bounding_rect().center())
                    } else {
                        None
                    }
                })
            });
        }
    }
    fn check_appearance(&self) {
        match self.step {
            38 => assert_eq!(self.app.dialog, Some(Dialog::Commands)),
            66 => assert_eq!(self.app.page, Page::Settings),
            90 => assert_eq!(self.app.colors().hue, Accent::Rust),
            119 => assert!(self.app.colors().light),
            145 => assert!(self.app.state.layout.guide_right),
            207 => {
                assert_eq!(self.app.page, Page::Learn);
                assert_eq!(self.app.state.current, 24);
            }
            325 => assert_eq!(self.app.page, Page::Settings),
            398 => {
                assert_eq!(self.app.page, Page::Home);
                assert_eq!(self.app.colors(), Palette::new(false, Accent::Ice));
            }
            _ => {}
        }
    }

    fn save_timings(&self) {
        use std::fmt::Write;
        let mut csv = String::from("frame,page,interval_ms,update_ms\n");
        for (step, page, interval, update) in &self.intervals {
            writeln!(
                csv,
                "{step},{page:?},{:.4},{:.4}",
                interval.as_secs_f64() * 1000.,
                update.as_secs_f64() * 1000.
            )
            .unwrap();
        }
        fs::write(self.frames.join("frame-times.csv"), csv).expect("write timing report");
    }
}
