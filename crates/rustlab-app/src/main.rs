#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use anyhow::{Context as _, Result, ensure};
use egui::*;
use rustlab_course::{Lesson, MILESTONES, STAGES, Verdict};
use rustlab_editor::{Editor, EditorAction, Problem};
use rustlab_runner::{self as runner, Action, Event as RunEvent, Job, Request};
use rustlab_storage::{self as store, Files, Progress, State, Store};
use rustlab_ui::*;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
mod appearance;
mod case_lab;
mod catalogue;
mod commands;
mod comparison;
mod diagnostics;
mod editor_bar;
mod feedback;
mod home;
mod motion;
mod navigation;
mod overlays;
use navigation::{Intent, Navigation};
use overlays::{Completion, Dialog, NoticeKind, composing};
mod pages;
mod personal;
#[cfg(feature = "ui-replay")]
mod replay;
mod sequence;
mod settings;
mod window;
mod workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Course,
    Learn,
    Lab,
    Project,
    Review,
    Settings,
}
const PAGES: [(Page, &str); 7] = [
    (Page::Home, "学习首页"),
    (Page::Course, "课程中心"),
    (Page::Learn, "学习工作台"),
    (Page::Lab, "实验室"),
    (Page::Project, "我的项目"),
    (Page::Review, "复习中心"),
    (Page::Settings, "环境与设置"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Mode {
    Sample,
    Task,
    Practice,
    Free,
}
impl Mode {
    fn submittable(self) -> bool {
        matches!(self, Self::Task | Self::Practice)
    }
}
const BORROWING: usize = 24;
const CLEAR_TITLE: usize = 26;
#[cfg(any(test, feature = "ui-replay"))]
const ARCHIVE: &str = "03-05-archive";
const MAIN: &str = "src/main.rs";
const FREE: &str = "fn main() {\n    println!(\"Hello, RustLab!\");\n}\n";
#[derive(Default)]
struct Work {
    parent: usize,
    key: String,
    dir: PathBuf,
    files: Files,
    file: String,
    original: String,
    dirty: bool,
    editor: Editor,
}
#[derive(Default)]
struct Console {
    job: Option<(Action, Job)>,
    log: String,
    diagnostics: Vec<Problem>,
    traces: std::collections::BTreeMap<usize, Box<runner::Trace>>,
    details: diagnostics::Details,
    cases: Vec<Verdict>,
    sequence: sequence::Panel,
    lab: case_lab::Panel,
    reset_scroll: bool,
    checked_sources: Files,
    result: Option<bool>,
    input: String,
    args: String,
    tab: u8,
    expanded: bool,
    stopping: bool,
    cancelled: bool,
    last_action: Option<Action>,
}

impl Console {
    fn status(&self) -> &'static str {
        if self.stopping {
            return "正在停止…";
        }
        match self.job {
            Some((Action::Probe, _)) => "正在检测环境…",
            Some((Action::Fetch, _)) => "正在下载依赖…",
            Some((Action::Run, _)) => "正在编译运行…",
            Some((Action::Test, _)) => "正在验收练习…",
            Some((Action::Sequence, _)) => "正在连续自测…",
            Some((Action::CheckCase, _)) => "正在检验用例…",
            Some((Action::TryCase, _)) => "正在测试我的代码…",
            Some((Action::Batch, _)) => "正在运行个人测试…",
            Some((Action::Regression { .. }, _)) => "正在运行回归测试…",
            Some((Action::Format, _)) => "正在格式化…",
            Some((Action::Check | Action::Clippy, _)) => "正在检查代码…",
            None => "",
        }
    }
}

fn activity(ui: &mut Ui) {
    let colors = palette(ui.ctx());
    if motion_enabled(ui.ctx()) {
        ui.add(Spinner::new().size(16.).color(colors.accent));
    }
}

struct App {
    db: Store,
    state: State,
    lessons: Vec<Lesson>,
    practices: std::collections::BTreeMap<usize, (&'static str, Lesson)>,
    page: Page,
    mode: Mode,
    work: Work,
    comparison: Option<comparison::Comparison>,
    run: Console,
    stage: usize,
    search: String,
    search_index: Vec<String>,
    topic: usize,
    step: usize,
    playback: rustlab_visual::Playback,
    environment_tab: bool,
    layout_changed: Option<Instant>,
    guide: u8,
    hint: usize,
    filter: u8,
    env_log: String,
    env_ok: Option<bool>,
    env_result: Option<bool>,
    notice: String,
    notice_kind: NoticeKind,
    notice_at: Option<f64>,
    completion: Option<Completion>,
    editor_area: Option<Rect>,
    save_at: Instant,
    note_dirty: bool,
    tick: Instant,
    snapshots: Vec<(i64, String)>,
    screenshot: Option<PathBuf>,
    frame: usize,
    dialog: Option<Dialog>,
    commands: commands::Menu,
    wide: bool,
    zoom_preview: Option<i32>,
    nav: Navigation,
    motion: motion::Motion,
}
fn root_dir() -> Result<PathBuf> {
    // The standalone preview cannot accidentally open the installed profile,
    // even if launched directly or from a terminal with RUSTLAB_HOME set.
    if cfg!(any(
        feature = "preview-0410",
        feature = "preview-0510",
        feature = "preview-0708",
        feature = "preview-regression"
    )) {
        return Ok(std::env::current_exe()?
            .parent()
            .context("找不到试用版目录")?
            .join("trial-data"));
    }
    if let Some(home) = std::env::var_os("RUSTLAB_HOME").filter(|s| !s.is_empty()) {
        return Ok(home.into());
    }
    Ok(PathBuf::from(
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("HOME"))
            .context("找不到用户数据目录")?,
    )
    .join("RustLab"))
}
fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let mut options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1320., 840.])
            .with_min_inner_size([940., 620.])
            .with_title(if cfg!(feature = "preview-regression") {
                "RustLab  ·  04-10 回归测试  ·  独立试用版"
            } else if cfg!(feature = "preview-0708") {
                "RustLab  ·  07-08 写测试  ·  独立试用版"
            } else if cfg!(feature = "preview-0510") {
                "RustLab  ·  05-10 文件读写  ·  独立试用版"
            } else if cfg!(feature = "preview-0410") {
                "RustLab  ·  04-10 连续自测  ·  独立试用版"
            } else {
                "RustLab  ·  Rust 交互式学习"
            }),
        ..Default::default()
    };
    window::configure(&mut options);
    #[cfg(feature = "ui-replay")]
    if std::env::args().any(|arg| arg == "--replay") {
        return replay::run(options);
    }
    eframe::run_native(
        "RustLab",
        options,
        Box::new(|cc| {
            rustlab_editor::prepare_highlighting(&cc.egui_ctx);
            setup(&cc.egui_ctx);
            let app = App::new(root_dir()?)?;
            #[cfg(any(
                feature = "preview-0410",
                feature = "preview-0510",
                feature = "preview-0708",
                feature = "preview-regression"
            ))]
            let app = {
                let mut preview = app;
                #[cfg(all(feature = "preview-0708", not(feature = "preview-regression")))]
                preview.open_case_trial()?;
                #[cfg(all(
                    feature = "preview-0510",
                    not(any(feature = "preview-0708", feature = "preview-regression"))
                ))]
                preview.open_file_trial()?;
                #[cfg(any(
                    feature = "preview-regression",
                    not(any(feature = "preview-0510", feature = "preview-0708"))
                ))]
                preview.open_sequence_trial()?;
                preview
            };
            set_motion_enabled(&cc.egui_ctx, !app.state.reduce_motion);
            app.colors().install(&cc.egui_ctx);
            window::appearance(
                &cc.egui_ctx,
                #[cfg(windows)]
                cc,
                app.colors(),
            );
            #[cfg(windows)]
            if app.screenshot.is_none() {
                window::restore(cc, app.state.window);
            }
            if app.state.scale > 0. {
                cc.egui_ctx
                    .set_zoom_factor(app.state.scale.clamp(0.85, 1.2));
            }
            Ok(Box::new(app))
        }),
    )
}
impl App {
    fn new(root: PathBuf) -> Result<Self> {
        let db = Store::open(root)?;
        let mut state = db.load()?;
        let lessons = rustlab_course::catalog()?;
        state.current = state.current.min(lessons.len() - 1);
        let stage = state.current / 10;
        let layout = state.layout;
        let mut app = Self {
            db,
            state,
            search_index: catalogue::index(&lessons),
            lessons,
            practices: rustlab_course::practices()?,
            page: Page::Home,
            mode: Mode::Sample,
            work: Default::default(),
            comparison: None,
            run: Default::default(),
            stage,
            search: String::new(),
            topic: 0,
            step: 0,
            playback: Default::default(),
            environment_tab: false,
            layout_changed: None,
            guide: 0,
            hint: 0,
            filter: 0,
            env_log: String::new(),
            env_ok: None,
            env_result: None,
            notice: String::new(),
            notice_kind: NoticeKind::Success,
            notice_at: None,
            completion: None,
            editor_area: None,
            save_at: Instant::now(),
            note_dirty: false,
            tick: Instant::now(),
            snapshots: vec![],
            screenshot: std::env::var_os("RUSTLAB_SCREENSHOT").map(PathBuf::from),
            frame: 0,
            dialog: None,
            commands: Default::default(),
            wide: layout.hide_guide,
            zoom_preview: None,
            nav: Default::default(),
            motion: Default::default(),
        };
        if app.screenshot.is_some() {
            match std::env::var("RUSTLAB_SCREEN").as_deref() {
                Ok("learn") => app.load_lesson(24, Mode::Sample)?,
                Ok("case") => {
                    app.load_lesson(case_lab::LESSON, Mode::Task)?;
                    app.open_case_lab();
                }
                Ok("batch") => {
                    app.load_lesson(case_lab::LESSON, Mode::Task)?;
                    app.open_saved_cases();
                }
                Ok("regression") => {
                    app.load_lesson(sequence::LESSON, Mode::Task)?;
                    app.open_regressions();
                }
                Ok("sequence") => {
                    app.load_lesson(sequence::LESSON, Mode::Task)?;
                    app.open_sequence();
                }
                Ok("files") => {
                    app.load_lesson(sequence::FILE_LESSON, Mode::Task)?;
                    app.open_sequence();
                }
                Ok("lab") => {
                    app.page = Page::Lab;
                    app.topic = 1;
                    app.step = 1;
                }
                Ok("course") => app.page = Page::Course,
                Ok("commands") => app.open_commands(),
                Ok("review") => app.page = Page::Review,
                Ok("settings") => app.page = Page::Settings,
                Ok("environment") => {
                    app.page = Page::Settings;
                    app.environment_tab = true;
                }
                _ => {}
            }
            if let Ok(hue) = std::env::var("RUSTLAB_ACCENT") {
                app.state.accent = hue;
            }
            if let Ok(mode) = std::env::var("RUSTLAB_THEME") {
                app.state.light = mode == "light";
            }
        }
        Ok(app)
    }
    fn active_index(&self) -> usize {
        if self.mode == Mode::Practice {
            self.work.parent
        } else {
            self.state.current
        }
    }
    fn lesson(&self) -> &Lesson {
        if self.mode == Mode::Practice {
            &self.practices[&self.work.parent].1
        } else {
            &self.lessons[self.state.current]
        }
    }
    fn colors(&self) -> Palette {
        Palette::new(self.state.light, Accent::from_key(&self.state.accent))
    }

    fn change_colors(&mut self, ctx: &Context, light: bool, accent: Accent) {
        if self.state.light == light && Accent::from_key(&self.state.accent) == accent {
            return;
        }
        self.state.light = light;
        self.state.accent = accent.key().to_owned();
        self.attempt(|s| s.db.save(&s.state));
        ctx.request_repaint();
    }
    fn prog(&self, idx: usize) -> Progress {
        self.state
            .lessons
            .get(&self.lessons[idx].id())
            .cloned()
            .unwrap_or_default()
    }
    fn current_progress(&mut self) -> &mut Progress {
        if self.mode == Mode::Practice {
            return &mut self
                .state
                .practices
                .entry(self.work.key.clone())
                .or_default()
                .progress;
        }
        let key = self.lesson().id();
        self.state.lessons.entry(key).or_default()
    }
    fn toast(&mut self, msg: impl Into<String>) {
        self.notify(NoticeKind::Success, msg);
    }
    fn notify(&mut self, kind: NoticeKind, msg: impl Into<String>) {
        self.notice = msg.into();
        self.notice_kind = kind;
        self.notice_at = None;
        self.completion = None;
    }
    fn attempt(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) {
        if let Err(err) = f(self) {
            tracing::error!("{err:#}");
            self.notify(NoticeKind::Error, format!("{err:#}"));
        }
    }
    fn total(&self) -> usize {
        self.state.lessons.values().filter(|p| p.passed).count()
    }
    fn key_for(&self, idx: usize, mode: Mode) -> String {
        let id = self.lessons[idx].id();
        match mode {
            Mode::Sample => format!("{id}-demo"),
            Mode::Task => id,
            Mode::Practice => self.practices[&idx].0.to_owned(),
            Mode::Free => "playground".into(),
        }
    }
    fn defaults(&self, idx: usize, mode: Mode) -> Files {
        let l = &self.lessons[idx];
        match mode {
            Mode::Task => l.project(&l.starter),
            Mode::Sample => l.project(&l.example),
            Mode::Practice => {
                let practice = &self.practices[&idx].1;
                practice.project(&practice.starter)
            },
            Mode::Free => Files::from([
                ("Cargo.toml".into(),"[package]\nname=\"rustlab-free\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[dependencies]\n[workspace]\n".into()),
                (MAIN.into(), FREE.into()),
            ]),
        }
    }
    fn open(&mut self, idx: usize) {
        let p = self.prog(idx);
        let mode = if !p.visited || p.demo {
            Mode::Sample
        } else {
            Mode::Task
        };
        self.attempt(|s| s.load_lesson(idx, mode));
    }
    fn load_lesson(&mut self, idx: usize, mode: Mode) -> Result<()> {
        if mode == Mode::Practice {
            ensure!(
                self.practices.contains_key(&idx) && self.prog(idx).passed,
                "请先通过对应的课程练习"
            );
        }
        let key = self.key_for(idx, mode);
        // A detour through Home or search must not discard a running task,
        // output, unsent input, active file, or the user's editing position.
        if self.work.key == key {
            self.persist()?;
            self.page = Page::Learn;
            return Ok(());
        }
        ensure!(self.run.job.is_none(), "请先停止当前任务");
        self.persist()?;
        let expanded = if self.work.file.is_empty() {
            !self.state.layout.hide_terminal
        } else {
            self.run.expanded
        };
        let dir = self.db.path(&key);
        let files = store::read_or_install(&dir, &self.defaults(idx, mode))?;
        let p = if mode == Mode::Practice {
            self.state
                .practices
                .get(&key)
                .map(|p| p.progress.clone())
                .unwrap_or_default()
        } else {
            self.prog(idx)
        };
        let resume = p.visited && p.demo == (mode == Mode::Sample) && mode != Mode::Free;
        let file = if resume && files.contains_key(&p.last_file) {
            p.last_file
        } else {
            MAIN.into()
        };
        let mut editor = Editor::default();
        editor.open(&dir.join(&file));
        editor.enable_lsp(self.state.analyzer_enabled());
        if resume && p.line > 0 {
            editor.jump(p.line, p.column);
        }
        let original = files[&file].clone();
        if !dir.join(".cargo/config.toml").exists() {
            store::write_file(
                &dir,
                ".cargo/config.toml",
                "[build]\ntarget-dir = \"../../build-cache\"\n",
            )?;
        }
        let changed = self.active_index() != idx || self.mode != mode;
        self.work = Work {
            parent: idx,
            key,
            dir,
            files,
            file,
            original,
            dirty: false,
            editor,
        };
        self.comparison = None;
        if changed {
            self.hint = 0;
            self.guide = 0;
        }
        self.mode = mode;
        if self.completion.take().is_some() {
            self.notice.clear();
        }
        self.page = Page::Learn;
        self.dialog = None;
        self.run = Console {
            expanded,
            ..Default::default()
        };
        if self.has_sequence() {
            self.run.sequence.load_lesson(&self.db.root, &self.work.key);
        }
        if self.has_case_lab() {
            self.run.lab.load(&self.db.root);
        }
        if mode == Mode::Practice {
            self.current_progress().visited = true;
        } else if mode != Mode::Free {
            self.state.current = idx;
            self.stage = idx / 10;
            self.state.recent.retain(|n| *n != idx);
            self.state.recent.insert(0, idx);
            self.state.recent.truncate(6);
            let progress = self.current_progress();
            progress.visited = true;
            progress.demo = mode == Mode::Sample;
        }
        self.db
            .opened(&self.state, &self.work.key, &self.work.files)
    }
    fn switch_file(&mut self, name: String) -> Result<()> {
        self.flush()?;
        self.comparison = None;
        self.work.original = self.work.files[&name].clone();
        self.work.editor.open(&self.work.dir.join(&name));
        self.work.editor.focus();
        self.work.file = name;
        Ok(())
    }
    fn flush(&mut self) -> Result<()> {
        let w = &mut self.work;
        if !w.dirty {
            return Ok(());
        }
        let path = w.dir.join(&w.file);
        if fs::read_to_string(&path).ok().as_ref() != Some(&w.original) {
            self.db.snapshot(&w.key, "外部变更前的编辑缓冲", &w.files)?;
            w.dirty = false;
            anyhow::bail!("磁盘文件已变更，本次编辑存为快照。请在我的项目中重新加载或恢复。")
        }
        let source = &w.files[&w.file];
        store::write_file(&w.dir, &w.file, source)?;
        w.original = source.clone();
        w.dirty = false;
        Ok(())
    }
    fn persist(&mut self) -> Result<()> {
        self.flush()?;
        if self.has_case_lab() {
            self.run.lab.flush(&self.db.root)?;
        }
        if self.mode != Mode::Free && !self.work.file.is_empty() {
            let name = self.work.file.clone();
            let (line, col) = self.work.editor.location();
            let p = self.current_progress();
            p.last_file = name;
            p.line = line;
            p.column = col;
        }
        self.db.save(&self.state)?;
        self.layout_changed = None;
        self.note_dirty = false;
        self.save_at = Instant::now();
        Ok(())
    }
    fn reload(&mut self) -> Result<()> {
        self.comparison = None;
        let w = &mut self.work;
        w.files = store::read_or_install(&w.dir, &w.files)?;
        w.original = w.files[&w.file].clone();
        w.dirty = false;
        Ok(())
    }
    fn replace(&mut self, id: Option<i64>) -> Result<()> {
        ensure!(self.run.job.is_none(), "请先停止当前任务");
        self.flush()?;
        self.reload()?;
        self.db
            .snapshot(&self.work.key, "恢复前自动备份", &self.work.files)?;
        let f = if let Some(id) = id {
            self.db.recover(&self.work.key, id)?
        } else {
            self.defaults(self.active_index(), self.mode)
        };
        store::write_files(&self.work.dir, &f)?;
        self.reload()?;
        self.show_files()?;
        self.page = Page::Learn;
        self.dialog = None;
        self.toast("已恢复，之前的代码已自动备份");
        Ok(())
    }
    fn inherit_taskflow(&mut self) -> Result<()> {
        ensure!(self.run.job.is_none(), "请先停止当前任务");
        let lesson = self.lesson();
        ensure!(
            self.mode == Mode::Task && lesson.stage == 12 && lesson.number > 1,
            "仅适用于毕业项目的后续练习"
        );
        let key = self.lessons[self.state.current - 1].id();
        let version = self
            .db
            .history(&key)?
            .into_iter()
            .find(|(_, s)| s.ends_with("验收通过"))
            .context("上一课还没有通过验收的快照")?;
        let previous = self.db.recover(&key, version.0)?;
        let path = "src/tasks.rs";
        let source = previous.get(MAIN).context("上节课缺少入口文件")?;
        let body = source
            .split_once("use tasks::*;")
            .and_then(|(_, s)| s.split_once("#[tokio::main]"))
            .map(|(code, _)| code.trim())
            .filter(|code| code.contains("pub ") && !code.contains("fn main("))
            .context("入口文件结构已改变，请手动合并要复用的函数")?;
        let merged = format!(
            "{}\n\n{body}\n",
            previous.get(path).context("上节课缺少任务模块")?.trim_end()
        );
        self.persist()?;
        self.reload()?;
        self.db
            .snapshot(&self.work.key, "沿用上节代码前", &self.work.files)?;
        store::write_file(&self.work.dir, path, &merged)?;
        self.reload()?;
        self.toast("已将上节通过验收的函数合入 src/tasks.rs，原版本已备份。");
        Ok(())
    }
    fn show_files(&mut self) -> Result<()> {
        if self.work.file.is_empty() {
            self.load_lesson(self.state.current, Mode::Task)?;
        }
        self.persist()?;
        self.snapshots = self.db.history(&self.work.key)?;
        self.page = Page::Project;
        Ok(())
    }
    fn navigate(&mut self, p: Page) {
        self.attempt(|s| {
            match p {
                Page::Project => s.show_files()?,
                Page::Learn if s.work.file.is_empty() => s.open(s.state.current),
                _ => {
                    s.persist()?;
                    s.page = p;
                }
            }
            Ok(())
        });
    }
    fn start(&mut self, action: Action) -> Result<()> {
        ensure!(self.run.job.is_none(), "已有任务在运行");
        // In the saved list, the single-test command acts on the selected
        // snapshot without replacing the independently autosaved draft.
        let selected = action == Action::TryCase && self.case_list_visible();
        let action = if selected { Action::Batch } else { action };
        self.persist()?;
        let dir = match action {
            Action::Probe => self.db.root.clone(),
            Action::Fetch => self.prepare_cache()?,
            Action::Sequence => self.prepare_sequence()?,
            Action::Regression { selected } => self.prepare_regressions(selected)?,
            Action::Batch => self.prepare_batch(selected)?,
            Action::CheckCase | Action::TryCase => {
                self.prepare_case(action == Action::CheckCase)?
            }
            Action::Test => {
                ensure!(self.mode.submittable(), "请先进入练习");
                self.reload()?;
                let check = self.db.root.join("acceptance").join(&self.work.key);
                let mut files = self.work.files.clone();
                files
                    .get_mut(MAIN)
                    .context("找不到主程序")?
                    .push_str(&self.lesson().acceptance());
                files.insert(
                    ".cargo/config.toml".into(),
                    "[build]\ntarget-dir = \"../../build-cache\"\n".into(),
                );
                store::write_files(&check, &files)?;
                check
            }
            _ => self.work.dir.clone(),
        };
        if action == Action::Format {
            self.comparison = None;
            self.reload()?;
            self.db
                .snapshot(&self.work.key, "格式化前", &self.work.files)?;
        }
        if matches!(action, Action::Probe | Action::Fetch) {
            self.env_log.clear();
            self.env_result = None;
        } else {
            self.run.log.clear();
            self.work.editor.clear_diagnostic();
            self.run.diagnostics.clear();
            self.run.traces.clear();
            self.run.details = diagnostics::Details::First;
            self.run.cases.clear();
            self.run.reset_scroll = true;
            if matches!(action, Action::CheckCase | Action::Batch) {
                self.run.checked_sources.clear();
            } else {
                self.run.checked_sources.clone_from(&self.work.files);
            }
            self.run.result = None;
            self.run.last_action = Some(action);
            self.run.cancelled = false;
            self.run.tab = if matches!(action, Action::Sequence | Action::Regression { .. }) {
                sequence::TAB
            } else if matches!(action, Action::CheckCase | Action::TryCase | Action::Batch) {
                case_lab::TAB
            } else {
                0
            };
            self.run.sequence.pause();
            self.run.expanded = true;
        }
        self.run.stopping = false;
        let req = Request {
            action,
            cwd: dir,
            input: self.run.input.clone(),
            args: if matches!(action, Action::Regression { .. }) {
                self.run.sequence.regression_targets()
            } else if action == Action::Batch {
                self.run.lab.batch_targets()
            } else {
                self.run
                    .args
                    .lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect()
            },
        };
        self.run.job = Some((action, runner::start_with_mode(req, self.state.offline)));
        Ok(())
    }
    /// Resolve only bundled manifests, never a student's custom dependencies.
    fn prepare_cache(&self) -> Result<PathBuf> {
        let cache = self.db.root.join("offline-manifests");
        let mut members = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for l in &self.lessons {
            if l.deps.is_empty() || !seen.insert(&l.deps) {
                continue;
            }
            let dir = cache.join(l.id());
            let manifest = l.manifest();
            let contents = manifest
                .trim_end()
                .strip_suffix("[workspace]")
                .context("课程配置错误")?;
            store::write_file(&dir, "Cargo.toml", contents)?;
            store::write_file(&dir, MAIN, "fn main() {}")?;
            for (name, source) in &l.files {
                if name.starts_with("support/") {
                    store::write_file(&dir, name, source)?;
                }
            }
            members.push(format!("\"{}\"", l.id()));
        }
        store::write_file(
            &cache,
            "Cargo.toml",
            &format!(
                "[workspace]\nresolver = \"3\"\nmembers = [{}]\n",
                members.join(",")
            ),
        )?;
        Ok(cache)
    }
    fn poll(&mut self, ctx: &Context) {
        let Some((action, job)) = &mut self.run.job else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(55));
        let a = *action;
        let environment = matches!(a, Action::Probe | Action::Fetch);
        for event in job.poll() {
            match event {
                RunEvent::Output(s) if environment => self.env_log.push_str(&s),
                RunEvent::Diagnostic { message, .. } if environment => {
                    self.env_log.push_str(&message);
                    self.env_log.push('\n');
                }
                RunEvent::Output(s) => self.run.log.push_str(&s),
                RunEvent::Diagnostic {
                    file,
                    line,
                    column,
                    end_line,
                    end_column,
                    error,
                    code,
                    message,
                    trace,
                } => {
                    let file = file.replace('\\', "/");
                    if let Some(trace) = trace
                        && self
                            .run
                            .checked_sources
                            .get(&file)
                            .is_some_and(|s| trace.matches_source(s))
                    {
                        self.run.traces.insert(self.run.diagnostics.len(), trace);
                    }
                    self.run.diagnostics.push(Problem {
                        file,
                        line,
                        column,
                        end_line,
                        end_column,
                        error,
                        code,
                        message,
                    });
                }
                RunEvent::Finished {
                    success,
                    cancelled,
                    failure,
                } => {
                    // A stop can be requested between process exit and this frame.
                    let cancelled = cancelled
                        || (matches!(
                            a,
                            Action::Sequence
                                | Action::CheckCase
                                | Action::TryCase
                                | Action::Batch
                                | Action::Regression { .. }
                        ) && self.run.stopping);
                    self.run.job = None;
                    self.run.stopping = false;
                    if cancelled {
                        self.notify(NoticeKind::Stopped, "操作已停止");
                    }
                    // Checking the local compiler must never overwrite a learner's
                    // last program output, diagnostics or selected console tab.
                    if environment {
                        self.env_result = (!cancelled).then_some(success);
                        if cancelled {
                            self.env_log = "操作已停止。".into();
                        } else if a == Action::Probe {
                            self.env_ok = Some(success);
                        } else if success {
                            self.env_log = "已缓存课程依赖。现在可以启用离线构建。".into();
                        }
                        continue;
                    }
                    self.run.cancelled = cancelled;
                    self.run.result = (!cancelled).then_some(success);
                    if matches!(a, Action::Regression { .. }) {
                        self.finish_regressions(ctx, success, cancelled, failure);
                        continue;
                    }
                    if matches!(a, Action::CheckCase | Action::TryCase | Action::Batch) {
                        self.finish_case(ctx, a, success, cancelled, failure);
                        continue;
                    }
                    if a == Action::Sequence {
                        self.finish_sequence(ctx, success, cancelled);
                        continue;
                    }
                    if a == Action::Format {
                        self.attempt(|s| {
                            let before = s.work.original.clone();
                            s.reload()?;
                            s.work.editor.formatted(&before, &s.work.original);
                            // TextEdit is disabled while rustfmt owns the project.
                            // Restore keyboard editing unless the user moved on.
                            if s.page == Page::Learn
                                && s.dialog.is_none()
                                && ctx.memory(|m| m.focused().is_none())
                            {
                                s.work.editor.focus();
                            }
                            Ok(())
                        });
                    }
                    if cancelled {
                        continue;
                    }
                    if !success && !self.run.diagnostics.is_empty() {
                        self.run.tab = 1;
                        self.run.reset_scroll = true;
                    }
                    if a == Action::Test {
                        self.attempt(|s| s.finish_test(success));
                    }
                }
            }
        }
    }
    fn launch(&mut self, a: Action) {
        self.attempt(|s| s.start(a));
    }
    fn stop_job(&mut self) {
        if let Some((_, job)) = &mut self.run.job {
            self.run.stopping = true;
            job.cancel();
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.screenshot.is_none() {
            window::remember(ctx, &mut self.state.window);
        }
        if palette(ctx) != self.colors() {
            window::appearance(
                ctx,
                #[cfg(windows)]
                _frame,
                self.colors(),
            );
        }
        self.poll(ctx);
        let seconds = self.tick.elapsed().as_secs();
        if seconds > 0 {
            if self.page == Page::Learn && ctx.input(|i| i.focused) {
                self.state.seconds += seconds.min(5);
            }
            self.tick = Instant::now();
        }
        if (self.work.dirty || self.note_dirty || self.run.lab.dirty())
            && self.save_at.elapsed() > Duration::from_millis(650)
            || self
                .layout_changed
                .is_some_and(|at| at.elapsed() >= Duration::from_millis(420))
            || self.save_at.elapsed().as_secs() >= 15
        {
            self.attempt(|s| s.persist());
        }
        if self.page == Page::Learn {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        self.shell(ctx);
        self.show_notice(ctx);
        if let Some(path) = &self.screenshot {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame == 10 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let saved = ctx.input(|i| {
                for e in &i.events {
                    if let Event::Screenshot { image, .. } = e {
                        let data: Vec<u8> =
                            image.pixels.iter().flat_map(|c| c.to_array()).collect();
                        image::save_buffer(
                            path,
                            &data,
                            image.width() as u32,
                            image.height() as u32,
                            image::ColorType::Rgba8,
                        )
                        .expect("write screenshot");
                        return true;
                    }
                }
                false
            });
            if saved || self.frame > 500 {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Err(err) = self.persist() {
            tracing::error!("{err:#}");
        }
    }
}
#[cfg(windows)]
fn show_folder(path: &Path) -> Result<()> {
    ensure!(path.is_dir(), "目录不存在");
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()?;
    Ok(())
}
#[cfg(not(windows))]
fn show_folder(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod acceptance_tests;
#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn app(name: &str) -> Result<App> {
        // Parallel UI sessions can start on the same Windows clock tick.
        // Reserve a unique directory instead of racing on a timestamp.
        let home = tempfile::Builder::new()
            .prefix(&format!("RustLab-{name}-"))
            .tempdir()?
            .keep();
        App::new(home)
    }
    pub(super) fn close(a: App) -> Result<()> {
        let dir = a.db.root.clone();
        drop(a);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn learner_files_and_history_survive() -> Result<()> {
        let mut a = app("history")?;
        a.load_lesson(24, Mode::Task)?;
        let default = a.work.files[MAIN].clone();
        let sol = a.lesson().solution.clone();
        a.work.files.insert(MAIN.into(), sol.clone());
        a.work.dirty = true;
        a.current_progress().note = "引用".into();
        a.load_lesson(24, Mode::Sample)?;
        assert!(a.work.files[MAIN].contains("is_valid_title"));
        a.load_lesson(24, Mode::Task)?;
        assert_eq!(a.work.files[MAIN], sol);
        a.replace(None)?;
        assert_eq!(a.work.files[MAIN], default);
        a.replace(Some(a.snapshots[0].0))?;
        assert_eq!(a.work.files[MAIN], sol);
        a.persist()?;
        let root = a.db.root.clone();
        drop(a);
        let mut b = App::new(root)?;
        b.open(24);
        assert_eq!(b.work.files[MAIN], sol);
        assert_eq!(b.prog(24).note, "引用");
        close(b)
    }
    #[test]
    fn graduation_continuity() -> Result<()> {
        let mut a = app("continuity")?;
        for index in 110..120 {
            a.load_lesson(index, Mode::Task)?;
            if index > 110 {
                a.inherit_taskflow()?;
                assert_eq!(
                    a.work.files["src/tasks.rs"].trim(),
                    a.lesson().files["src/tasks.rs"].trim()
                );
            }
            let mut files = a.work.files.clone();
            files.insert(MAIN.into(), a.lesson().solution.clone());
            a.db.snapshot(&a.work.key, "验收通过", &files)?;
        }
        close(a)
    }
    #[test]
    fn zoom_drag_previews_without_reflow_and_commits_once_on_release() -> Result<()> {
        let mut a = app("zoom")?;
        let ctx = egui::Context::default();
        setup(&ctx);
        // Older releases allowed arbitrary percentages between the new steps.
        a.state.scale = 1.03;
        ctx.set_zoom_factor(a.state.scale);
        a.persist()?;
        let draw = |a: &mut App, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(480., 120.))),
                events,
                ..Default::default()
            };
            let mut rect = Rect::NOTHING;
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| rect = a.zoom_control(ui).rect);
                });
            });
            rect
        };
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        draw(&mut a, vec![]);
        let slider = draw(&mut a, vec![]);
        assert_eq!(a.db.load()?.scale, 1.03);
        let start = slider.center();
        draw(&mut a, vec![Event::PointerMoved(start), press(start, true)]);
        let low = slider.left_center() - vec2(25., 0.);
        let high = slider.right_center() + vec2(25., 0.);
        for (point, percent) in [(low, 85), (high, 120), (low, 85), (high, 120)] {
            assert_eq!(draw(&mut a, vec![Event::PointerMoved(point)]), slider);
            assert_eq!(a.zoom_preview, Some(percent));
            assert_eq!(ctx.zoom_factor(), 1.03);
            assert_eq!(a.state.scale, 1.03);
            assert_eq!(a.db.load()?.scale, 1.03);
        }
        draw(&mut a, vec![press(high, false)]);
        assert_eq!(a.zoom_preview, None);
        assert_eq!(a.db.load()?.scale, 1.2);
        for _ in 0..5 {
            draw(&mut a, vec![]);
            assert_eq!(ctx.zoom_factor(), 1.2);
        }
        // A short click without any move after pressing must also commit.
        let point = draw(&mut a, vec![]).left_center() + vec2(2., 0.);
        draw(&mut a, vec![Event::PointerMoved(point), press(point, true)]);
        assert_eq!(a.db.load()?.scale, 1.2);
        draw(&mut a, vec![press(point, false)]);
        draw(&mut a, vec![]);
        assert_eq!(ctx.zoom_factor(), 0.85);
        assert_eq!(a.db.load()?.scale, 0.85);
        // Escape while still holding the mouse button must not commit on release.
        let next = draw(&mut a, vec![]).right_center() - vec2(2., 0.);
        draw(&mut a, vec![Event::PointerMoved(next), press(next, true)]);
        assert_eq!(a.zoom_preview, Some(120));
        draw(
            &mut a,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(a.zoom_preview.is_none());
        draw(&mut a, vec![Event::PointerMoved(start)]);
        draw(&mut a, vec![press(start, false)]);
        draw(&mut a, vec![]);
        assert_eq!(ctx.zoom_factor(), 0.85);
        assert_eq!(a.db.load()?.scale, 0.85);
        close(a)
    }
    #[test]
    fn navigation_motion_stops_and_does_not_restart_on_zoom() -> Result<()> {
        let mut a = app("motion")?;
        let ctx = egui::Context::default();
        setup(&ctx);
        let frame = |a: &mut App, time, size| {
            let input = RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| a.shell(ctx));
            // A previous window width can leave empty scrollbar commands.
            // Compare what actually reaches the renderer.
            ctx.tessellate(out.shapes, out.pixels_per_point)
                .into_iter()
                .filter_map(|item| match item.primitive {
                    epaint::Primitive::Mesh(mesh) => Some((item.clip_rect, mesh)),
                    epaint::Primitive::Callback(_) => None,
                })
                .collect::<Vec<_>>()
        };
        let size = vec2(1320., 840.);
        let start = frame(&mut a, 0., size);
        let first = a.motion.entered;
        let idle = frame(&mut a, 1., size);
        let stopped = frame(&mut a, 1.1, size);
        assert!(start != idle, "the entrance should visibly change");
        assert!(idle == stopped, "idle frames must be stable");
        ctx.set_zoom_factor(1.2);
        frame(&mut a, 1.2, vec2(940., 620.));
        assert_eq!(a.motion.entered, first);
        a.navigate(Page::Course);
        frame(&mut a, 2., size);
        assert_eq!(a.motion.entered, Some((Page::Course, 2.)));
        a.state.reduce_motion = true;
        a.persist()?;
        set_motion_enabled(&ctx, !a.db.load()?.reduce_motion);
        assert!(!motion_enabled(&ctx));
        a.navigate(Page::Home);
        let instant = frame(&mut a, 2.1, size);
        let next = frame(&mut a, 2.2, size);
        assert!(instant == next, "motion disabled");
        close(a)
    }

    #[test]
    fn render_pages() -> Result<()> {
        let mut a = app("pages")?;
        a.state.rust_analyzer = Some(false);
        let ctx = egui::Context::default();
        setup(&ctx);
        a.load_lesson(24, Mode::Sample)?;
        for (size, zoom) in [(vec2(1220., 760.), 1.), (vec2(940., 620.) / 1.2, 1.2)] {
            ctx.set_zoom_factor(zoom);
            for (p, _) in PAGES {
                a.navigate(p);
                for _ in 0..2 {
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let out = ctx.run(input, |ctx| a.shell(ctx));
                    assert!(!out.shapes.is_empty());
                }
            }
        }
        close(a)
    }
    pub(super) fn perform(a: &mut App, action: Action) -> Result<bool> {
        let ctx = egui::Context::default();
        a.start(action)?;
        let start = Instant::now();
        while a.run.job.is_some() {
            ensure!(start.elapsed().as_secs() < 150, "超时 {}", a.run.log);
            a.poll(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        let result = if matches!(action, Action::Probe | Action::Fetch) {
            a.env_result
        } else {
            a.run.result
        };
        result.context("任务未返回结果")
    }
    #[test]
    #[ignore = "requires real Windows toolchain"]
    fn full_workspace_flow() -> Result<()> {
        let mut a = app("验收")?;
        a.load_lesson(24, Mode::Sample)?;
        assert!(!perform(&mut a, Action::Check)?);
        assert!(
            a.run.diagnostics.iter().any(|d| d.code == "E0382"),
            "{}",
            a.run.log
        );
        let Some(runner::Trace::Move(movement)) = a.run.traces.get(&0).map(Box::as_ref) else {
            anyhow::bail!("missing E0382 trace: {}", a.run.log);
        };
        assert_eq!(movement.binding.as_ref().unwrap().line, 6);
        assert_eq!((movement.moved.line, movement.reused.line), (7, 8));
        let renamed = format!("\n\n{}", a.lesson().example.replace("title", "heading"));
        a.work.files.insert(MAIN.into(), renamed);
        a.work.dirty = true;
        assert!(!perform(&mut a, Action::Check)?);
        let runner::Trace::Move(trace) = a.run.traces[&0].as_ref() else {
            panic!()
        };
        assert_eq!((trace.moved.line, trace.reused.line), (9, 10));
        assert!(trace.moved.source.contains("is_valid_heading(heading)"));
        // Repair the actual demonstration before opening the separate exercise.
        let repaired = a
            .lesson()
            .example
            .replace("title: String", "title: &str")
            .replace("is_valid_title(title)", "is_valid_title(&title)");
        a.work.files.insert(MAIN.into(), repaired.clone());
        a.work.dirty = true;
        assert!(perform(&mut a, Action::Run)?, "{}", a.run.log);
        assert!(a.run.log.contains("创建任务：学习 Rust"), "{}", a.run.log);
        assert!(!a.run.diagnostics.iter().any(|d| d.code == "E0382"));
        assert!(!a.prog(24).passed);
        assert_eq!(fs::read_to_string(a.work.dir.join(MAIN))?, repaired);
        a.load_lesson(24, Mode::Task)?;
        assert_eq!(a.work.files[MAIN], a.lesson().starter);
        assert!(!perform(&mut a, Action::Test)?);
        assert!(!a.prog(24).passed);
        assert_eq!(a.run.cases, vec![Verdict::Failed; 4], "{}", a.run.log);
        let solution = a.lesson().solution.clone();
        let mistaken = solution.replace("starts_with", "contains");
        a.work.files.insert(MAIN.into(), mistaken.clone());
        a.work.dirty = true;
        assert!(perform(&mut a, Action::Run)?);
        assert!(a.run.log.contains("true"));
        assert!(a.run.cases.is_empty());
        assert!(!perform(&mut a, Action::Test)?);
        assert_eq!(a.run.cases[1].observed(0), Some("true"), "{}", a.run.log);
        assert_eq!(
            a.run
                .cases
                .iter()
                .filter(|v| **v == Verdict::Passed)
                .count(),
            3
        );
        assert_eq!(a.run.tab, feedback::RESULTS);
        assert!(a.prog(BORROWING).review());
        assert_eq!(fs::read_to_string(a.work.dir.join(MAIN))?, mistaken);
        a.work.files.insert(MAIN.into(), solution.clone());
        a.work.dirty = true;
        assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
        assert!(a.prog(24).passed);
        assert!(!a.prog(24).review());
        assert_eq!(a.run.cases, vec![Verdict::Passed; 4]);
        assert_eq!(
            a.state.practices[ARCHIVE].assigned_on,
            Some(a.db.local_date()?)
        );
        assert_eq!(fs::read_to_string(a.work.dir.join(MAIN))?, solution);
        let task_dir = a.work.dir.clone();
        let snapshots = a.db.history("03-05")?;
        a.load_lesson(BORROWING, Mode::Practice)?;
        assert_ne!(a.work.dir, task_dir);
        let archive = a.lesson().solution.clone();
        a.work
            .files
            .insert(MAIN.into(), archive.replace("ends_with", "contains"));
        a.work.dirty = true;
        assert!(!perform(&mut a, Action::Test)?);
        assert_eq!(a.run.cases[1].observed(0), Some("true"));
        assert_eq!(a.prog(BORROWING).failures, 0);
        a.work.files.insert(MAIN.into(), archive);
        a.work.dirty = true;
        assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
        assert_eq!(a.run.cases, vec![Verdict::Passed; 5]);
        assert!(a.db.load()?.practices[ARCHIVE].progress.passed);
        assert_eq!(a.total(), 1);
        assert_eq!(a.db.history("03-05")?, snapshots);
        a.load_lesson(BORROWING, Mode::Task)?;
        assert_eq!(a.work.files[MAIN], solution);
        assert!(perform(&mut a, Action::Run)?, "{}", a.run.log);
        assert!(a.run.log.contains("true"));
        let output = a.run.log.clone();
        assert!(perform(&mut a, Action::Fetch)?, "{}", a.env_log);
        assert_eq!(a.run.log, output);
        a.state.offline = true;
        a.load_lesson(119, Mode::Task)?;
        let solution = a.lesson().solution.clone();
        a.work.files.insert(MAIN.into(), solution);
        a.work.dirty = true;
        assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
        assert!(
            a.run.log.contains("separate_users_and_search"),
            "{}",
            a.run.log
        );
        assert!(perform(&mut a, Action::Run)?, "{}", a.run.log);
        assert!(a.run.log.contains("自检通过"), "{}", a.run.log);
        close(a)
    }
}
