//! Continuous, ungraded observations of 04-10. Only Action::Test can grade.
use super::*;
use execution::Pending;
use model::{End, Report, Scenario, presets};

mod builder;
mod execution;
mod model;
mod panel;
mod readout;
mod states;
#[cfg(test)]
mod tests;
mod timeline;
mod wire;

pub(super) const TAB: u8 = 4;
pub(super) const LESSON: usize = 39;

struct Record {
    index: usize,
    sources: Files,
    raw: String,
    report: Report,
}

#[derive(Default)]
struct View {
    step: usize,
    previous_inputs: bool,
    hint: bool,
    raw: bool,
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
    draft: Option<builder::Draft>,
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
        let report = &self.record().expect("missing sequence observation").report;
        assert_eq!(self.view.step, index);
        assert_eq!(report.end, End::Complete);
        assert_eq!(report.passed(), passed);
    }
    pub(super) fn pause(&mut self) {
        self.view.next = None;
        self.view.remaining = None;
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
        self.record().is_some_and(|r| r.sources != *files) || self.changed_inputs()
    }

    fn reset_view(&mut self) {
        self.choose_inputs(false);
    }

    fn choose_inputs(&mut self, previous_inputs: bool) {
        let preview = self.changed_inputs() && !previous_inputs;
        self.view = View {
            step: if preview {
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
        let pending = Pending::prepare(home, files, self.current().clone())?;
        let path = pending.dir.path().to_owned();
        self.pending = Some(pending);
        self.records.retain(|r| r.index != self.book.index);
        self.reset_view();
        Ok(path)
    }
}

impl App {
    #[cfg(any(test, feature = "preview-0410", feature = "ui-replay"))]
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
        self.mode == Mode::Task && self.work.key == "04-10"
    }

    pub(super) fn sequence_visible(&self) -> bool {
        self.has_sequence() && self.run.tab == TAB && self.run.expanded
    }

    pub(super) fn open_sequence(&mut self) {
        if !self.has_sequence() {
            return;
        }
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
        ensure!(self.has_sequence(), "连续自测仅适用于 04-10 练习");
        self.run.sequence.prepare(&self.db.root, &self.work.files)
    }

    pub(super) fn finish_sequence(&mut self, ctx: &Context, success: bool, stopped: bool) {
        let Some(pending) = self.run.sequence.pending.take() else {
            return;
        };
        let compile_error = self.run.diagnostics.iter().any(|p| p.error);
        let report = pending.finish(success, stopped, compile_error);
        self.run.result = (!stopped).then_some(report.passed());
        if report.end == End::Incomplete {
            self.run
                .log
                .push_str("\n未取得完整的连续自测记录，请查看上方输出。\n");
        }
        let panel = &mut self.run.sequence;
        panel.view.select(report.focus(), ctx.input(|i| i.time));
        panel.records.push_front(Record {
            index: panel.book.index,
            sources: self.run.checked_sources.clone(),
            raw: self.run.log.clone(),
            report,
        });
        panel.records.truncate(4);
        if compile_error && !stopped && self.run.tab == TAB && self.run.expanded {
            self.run.tab = 1;
            self.run.reset_scroll = true;
        }
    }

    pub(super) fn sequence_keys(&mut self, ctx: &Context) {
        if !self.has_sequence() {
            return;
        }
        if self.run.job.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F6)) {
            self.open_sequence();
            self.launch(Action::Sequence);
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F6)) {
            if self.sequence_visible() {
                self.back_to_code();
            } else {
                self.open_sequence();
            }
        }
        if !self.sequence_visible() {
            self.run.sequence.pause();
            return;
        }
        let panel = &mut self.run.sequence;
        if panel.pending.is_none() && !panel.view.raw {
            let last = if panel.view.previous_inputs {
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
