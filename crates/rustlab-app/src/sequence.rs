//! Continuous observations for 04-10 and 05-10. Only Action::Test can grade.
use super::*;
use model::{End, Mismatch, Report, Scenario, presets};

mod builder;
mod execution;
#[cfg(test)]
mod file_tests;
mod file_view;
mod files;
mod model;
mod panel;
mod readout;
mod regression;
mod states;
#[cfg(test)]
mod tests;
mod timeline;
mod wire;

// Personal tests and continuous self-tests use the same bounded regular-file reader.
pub(crate) use files::read_records;

pub(super) const TAB: u8 = 4;
pub(super) const LESSON: usize = 39;
pub(super) const FILE_LESSON: usize = 49;

enum Pending {
    List(execution::Pending),
    File(files::Pending),
}

impl Pending {
    fn dir(&self) -> &Path {
        match self {
            Self::List(p) => p.dir.path(),
            Self::File(p) => p.dir.path(),
        }
    }
}

struct Record<R = Report> {
    index: usize,
    sources: Files,
    raw: String,
    report: R,
}

#[derive(Default)]
struct View {
    step: usize,
    previous_inputs: bool,
    hint: bool,
    raw: bool,
    file_detail: bool,
    started: Option<f64>,
    next: Option<f64>,
    remaining: Option<f64>,
    reset_scroll: bool,
}

impl View {
    fn select(&mut self, step: usize, now: f64) {
        self.step = step;
        self.started = Some(now);
        self.next = None;
        self.remaining = None;
        self.reset_scroll = true;
    }
}

#[derive(Default)]
pub(super) struct Panel {
    book: builder::Book,
    regression: regression::Library,
    draft: Option<builder::Draft>,
    // 05-10 has only two built-in scenarios. Never read/write the 04-10 book
    // or take a path from the editor to choose the file being observed.
    file_scene: Option<files::Scenario>,
    file_records: Vec<Record<files::Report>>,
    pending: Option<Pending>,
    // Keep the last few scenes available when switching between them, with
    // a bound on retained program output and source snapshots.
    records: std::collections::VecDeque<Record>,
    view: View,
    origin: Option<String>,
}

impl Panel {
    #[cfg(any(test, feature = "ui-replay"))]
    pub(crate) fn verify_step(&self, index: usize, passed: bool) {
        assert_eq!(self.view.step, index);
        if let Some(file) = self.file_record() {
            assert_eq!(file.report.end, End::Complete);
            assert_eq!(file.report.passed(), passed);
        } else {
            let report = &self.record().expect("missing sequence observation").report;
            assert_eq!(report.end, End::Complete);
            assert_eq!(report.passed(), passed);
        }
    }

    pub(crate) fn load_lesson(&mut self, home: &Path, key: &str) {
        match key {
            "04-10" => {
                self.load(home);
                self.regression.load(home);
            }
            "05-10" => self.file_scene = Some(files::Scenario::ReadWrite),
            _ => {}
        }
    }

    fn file_record(&self) -> Option<&Record<files::Report>> {
        let scene = self.file_scene?;
        self.file_records
            .iter()
            .find(|r| r.report.scenario == scene)
    }

    fn select_file(&mut self, scene: files::Scenario) {
        if self.pending.is_none() && self.file_scene.is_some_and(|s| s != scene) {
            self.file_scene = Some(scene);
            self.reset_view();
        }
    }
    pub(super) fn pause(&mut self) {
        self.view.next = None;
        self.view.remaining = None;
        self.regression.pause();
    }

    pub(super) fn suspend_replay(&mut self, now: f64) {
        self.regression.suspend(now);
        if let Some(at) = self.view.next.take() {
            self.view.remaining = Some((at - now).max(0.));
        }
    }

    fn current(&self) -> &Scenario {
        &self.book.scenarios[self.book.index]
    }

    fn record(&self) -> Option<&Record> {
        self.records.iter().find(|r| r.index == self.book.index)
    }

    fn changed_inputs(&self) -> bool {
        self.record().is_some_and(|r| {
            let old = &r.report.scenario;
            old.initial != self.current().initial || old.steps != self.current().steps
        })
    }

    fn stale(&self, files: &Files) -> bool {
        self.file_record().is_some_and(|r| r.sources != *files)
            || self.record().is_some_and(|r| r.sources != *files)
            || self.changed_inputs()
    }

    fn reset_view(&mut self) {
        self.choose_inputs(false);
    }

    fn choose_inputs(&mut self, previous_inputs: bool) {
        let preview = self.changed_inputs() && !previous_inputs;
        self.view = View {
            step: if let Some(record) = self.file_record() {
                record.report.focus()
            } else if preview {
                0
            } else {
                self.record().map_or(0, |r| r.report.focus())
            },
            previous_inputs,
            reset_scroll: true,
            ..Default::default()
        };
    }

    fn prepare(&mut self, home: &Path, files: &Files) -> Result<PathBuf> {
        let pending = if let Some(scene) = self.file_scene {
            let pending = files::Pending::prepare(home, files, scene)?;
            self.file_records.retain(|r| r.report.scenario != scene);
            Pending::File(pending)
        } else {
            let pending = execution::Pending::prepare(home, files, self.current().clone())?;
            self.records.retain(|r| r.index != self.book.index);
            Pending::List(pending)
        };
        let path = pending.dir().to_owned();
        self.pending = Some(pending);
        self.reset_view();
        Ok(path)
    }
}

impl App {
    /// Seed only a fresh, isolated demonstration. Never reset a learner's
    /// existing draft, even if the app was closed before the first run.
    #[cfg(any(test, feature = "preview-0510", feature = "ui-replay"))]
    pub(super) fn open_file_trial(&mut self) -> Result<()> {
        let dir = self.db.path("05-10");
        if !dir.join(MAIN).exists() && !self.prog(FILE_LESSON).visited {
            let broken = self.lessons[FILE_LESSON].solution
            .replace("fs::write(path, json)?;", "if tasks.len() == 1 { fs::write(path, json)?; }")
            .replace(
                ".map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?",
                ".map_err(|e| {\n            let _ = fs::write(path, b\"[]\");\n            io::Error::new(io::ErrorKind::InvalidData, e)\n        })?",
            );
            store::read_or_install(&dir, &Files::from([(MAIN.into(), broken)]))?;
        }
        self.load_lesson(FILE_LESSON, Mode::Task)?;
        self.open_sequence();
        Ok(())
    }

    #[cfg(any(
        test,
        feature = "preview-0410",
        feature = "preview-regression",
        feature = "ui-replay"
    ))]
    pub(super) fn open_sequence_trial(&mut self) -> Result<()> {
        // Seed an intentionally imperfect draft ONCE. The ordinary starter,
        // example, solution and acceptance criteria all remain the course's.
        let dir = self.db.path("04-10");
        if !dir.join(MAIN).exists() && !self.prog(LESSON).visited {
            store::read_or_install(
                &dir,
                &Files::from([(MAIN.into(), include_str!("sequence/trial.rs").into())]),
            )?;
        }
        self.load_lesson(LESSON, Mode::Task)?;
        self.open_sequence();
        Ok(())
    }

    pub(super) fn has_sequence(&self) -> bool {
        self.mode == Mode::Task && matches!(self.work.key.as_str(), "04-10" | "05-10")
    }

    pub(super) fn sequence_visible(&self) -> bool {
        self.has_sequence() && self.run.tab == TAB && self.run.expanded
    }

    pub(super) fn toggle_sequence(&mut self) {
        if self.sequence_visible() {
            self.back_to_code();
        } else {
            self.open_sequence();
        }
    }

    pub(super) fn open_sequence(&mut self) {
        if !self.has_sequence() {
            return;
        }
        self.run.sequence.regression.close();
        if !self.sequence_visible() {
            self.run.sequence.origin = Some(self.work.file.clone());
            self.run.sequence.view.raw = false;
        }
        self.run.tab = TAB;
        self.run.expanded = true;
    }

    pub(super) fn back_to_code(&mut self) {
        self.run.sequence.pause();
        self.run.expanded = false;
        self.comparison = None;
        if let Some(file) = self.run.sequence.origin.take()
            && file != self.work.file
            && self.work.files.contains_key(&file)
        {
            self.attempt(|s| s.switch_file(file));
        }
        self.work.editor.focus();
    }

    pub(super) fn prepare_sequence(&mut self) -> Result<PathBuf> {
        ensure!(self.has_sequence(), "连续自测仅适用于 04-10 和 05-10 练习");
        self.run.sequence.regression.close();
        self.run.sequence.prepare(&self.db.root, &self.work.files)
    }

    pub(super) fn finish_sequence(&mut self, ctx: &Context, success: bool, stopped: bool) {
        let Some(pending) = self.run.sequence.pending.take() else {
            return;
        };
        let compile_error = self.run.diagnostics.iter().any(|p| p.error);
        let panel = &mut self.run.sequence;
        let sources = self.run.checked_sources.clone();
        let raw = self.run.log.clone();
        let (end, focus, passed) = match pending {
            Pending::List(run) => {
                let report = run.finish(success, stopped, compile_error);
                let outcome = (report.end, report.focus(), report.passed());
                panel.records.push_front(Record {
                    index: panel.book.index,
                    sources,
                    raw,
                    report,
                });
                panel.records.truncate(4);
                outcome
            }
            Pending::File(run) => {
                let report = run.finish(success, stopped, compile_error);
                let outcome = (report.end, report.focus(), report.passed());
                panel.file_records.push(Record {
                    index: report.scenario as usize,
                    sources,
                    raw,
                    report,
                });
                outcome
            }
        };
        panel.view.select(focus, ctx.input(|i| i.time));
        self.run.result = (!stopped).then_some(passed);
        if end == End::Incomplete {
            self.run
                .log
                .push_str("\n未取得完整的连续自测记录，请查看上方输出。\n");
        }
        if compile_error && !stopped && self.run.tab == TAB && self.run.expanded {
            self.run.tab = 1;
            self.run.reset_scroll = true;
        }
    }

    pub(super) fn sequence_keys(&mut self, ctx: &Context) {
        if !self.has_sequence() {
            return;
        }
        if self.has_regressions() && self.regression_keys(ctx) {
            return;
        }
        if self.run.job.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F6)) {
            self.open_sequence();
            self.launch(Action::Sequence);
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F6)) {
            self.toggle_sequence();
        }
        if !self.sequence_visible() {
            self.run.sequence.pause();
            return;
        }
        if self.run.sequence.regression.open {
            return;
        }
        let panel = &mut self.run.sequence;
        if panel.pending.is_none() && !panel.view.raw {
            let last = if let Some(scene) = panel.file_scene {
                scene.count()
            } else if panel.view.previous_inputs {
                panel.record().map_or(1, |r| r.report.scenario.steps.len())
            } else {
                panel.current().steps.len()
            } - 1;
            ctx.input_mut(|i| {
                if i.consume_key(Modifiers::ALT, Key::PageUp) {
                    panel.view.select(panel.view.step.saturating_sub(1), i.time);
                } else if i.consume_key(Modifiers::ALT, Key::PageDown) {
                    panel.view.select((panel.view.step + 1).min(last), i.time);
                }
            });
        }
    }
}
