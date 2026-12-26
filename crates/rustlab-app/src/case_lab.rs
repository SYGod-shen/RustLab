//! 07-08 · design a counterexample, then try it on the current solution.
//! All checks run in disposable projects. Only Action::Test can award credit.
use super::*;
use book::{Book, Saved};
use execution::{Outcome, Pending, Record};
use model::Case;

mod batch;
mod book;
mod execution;
mod inputs;
mod library;
mod model;
mod panel;
mod results;
#[cfg(test)]
mod tests;

pub(super) const TAB: u8 = 5;
pub(super) const LESSON: usize = 67;

#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
enum View {
    #[default]
    Write,
    Saved,
    Save,
    Rename,
    Code,
    Raw,
    Hint,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    DiscardLine,
    Replace(book::KeyId),
    Restore(book::KeyId),
    Delete(book::KeyId),
    Challenge,
    New,
}

#[derive(Default)]
pub(super) struct Panel {
    book: Book,
    batch: batch::Batch,
    library: library::Library,
    sample: usize,
    preset: usize,
    pending: Option<Pending>,
    comparison: Option<Record>,
    personal: Option<Record>,
    view: View,
    confirm: Option<Confirm>,
    hint: u8,
    why: bool,
    explain_at: Option<f64>,
    raw_mine: bool,
    animating_mine: bool,
    completed_at: Option<f64>,
    message: String,
    origin: Option<String>,
    focus_line: bool,
    focus_name: bool,
    scroll_to_result: Option<bool>,
    looking_at_results: bool,
}

impl Panel {
    pub(super) fn load(&mut self, home: &Path) {
        self.book = Book::load(home);
        self.library.selected = self.book.data.saved.first().map(|s| s.id);
    }
    pub(super) fn dirty(&self) -> bool {
        self.book.dirty()
    }
    pub(super) fn flush(&mut self, home: &Path) -> Result<()> {
        self.book.flush(home)
    }
    fn valid(&self, case: &Case) -> bool {
        self.comparison
            .as_ref()
            .is_some_and(|r| r.case == *case && matches!(r.outcome, Outcome::Compared { .. }))
    }
    fn reset_view(&mut self) {
        self.scroll_to_result = Some(false);
        self.confirm = None;
        self.why = false;
        self.explain_at = None;
        self.hint = 0;
        self.view = View::Write;
        self.message.clear();
        self.completed_at = None;
    }
    fn prepare(
        &mut self,
        home: &Path,
        lesson: &Lesson,
        files: &Files,
        compare: bool,
    ) -> Result<PathBuf> {
        let case = self.book.data.draft.case()?;
        ensure!(
            compare || self.valid(&case),
            "请先检验当前用例，确认预期正确"
        );
        let pending = Pending::prepare(home, lesson, files, case, compare)?;
        let dir = pending.dir().to_owned();
        self.reset_view();
        if compare {
            self.comparison = None;
        } else {
            self.personal = None;
        }
        self.raw_mine = !compare;
        self.animating_mine = !compare;
        self.pending = Some(pending);
        Ok(dir)
    }
}

impl App {
    #[cfg(feature = "ui-replay")]
    pub(super) fn check_case_frame(&self, step: u32) {
        let lab = &self.run.lab;
        let comparison = lab.comparison.as_ref().map(|r| r.outcome);
        let personal = lab.personal.as_ref().map(|r| r.outcome);
        match step {
            10 => assert!(
                self.case_lab_visible()
                    && self.run.job.is_none()
                    && lab.book.data.draft.case().is_err()
            ),
            80 => assert_eq!(
                comparison,
                Some(Outcome::Compared {
                    reference: true,
                    samples: [true; 3]
                }),
                "{}",
                self.run.log
            ),
            121 => assert_eq!(lab.book.data.draft.key, "rust"),
            174 | 401 => assert_eq!(
                comparison,
                Some(Outcome::Compared {
                    reference: true,
                    samples: [false, true, true]
                }),
                "{}",
                self.run.log
            ),
            198 => assert!(lab.why),
            290 => assert_eq!(comparison, Some(Outcome::WrongExpectation(true))),
            349 => assert_eq!(lab.book.data.draft.line.as_deref(), Some(model::EXAMPLE)),
            444 => assert!(!lab.book.data.saved.is_empty()),
            483 => assert_eq!(personal, Some(Outcome::Personal(false)), "{}", self.run.log),
            512 => assert!(lab.view == View::Raw && lab.raw_mine),
            535 => assert!(!self.case_lab_visible()),
            555 => assert_eq!(self.work.editor.selection(), "starts_with"),
            570 => assert_eq!(self.work.files[MAIN], self.lesson().solution),
            636 | 700 => {
                assert_eq!(personal, Some(Outcome::Personal(true)), "{}", self.run.log);
                assert_eq!(self.total(), 0);
                assert_eq!(self.prog(LESSON).failures, 0);
                assert_eq!(self.db.history("07-08").unwrap().len(), 1);
                assert!(!self.db.root.join("acceptance").exists());
            }
            _ => {}
        }
    }

    #[cfg(any(test, feature = "preview-0708", feature = "ui-replay"))]
    pub(super) fn open_case_trial(&mut self) -> Result<()> {
        let dir = self.db.path("07-08");
        if !dir.join(MAIN).exists() && !self.prog(LESSON).visited {
            let original = &self.lessons[LESSON].solution;
            let broken = original.replacen(".contains(", ".starts_with(", 1);
            ensure!(broken != *original, "课程搜索函数已变更，请检查试用示例");
            store::read_or_install(&dir, &Files::from([(MAIN.into(), broken)]))?;
        }
        self.load_lesson(LESSON, Mode::Task)?;
        self.open_case_lab();
        Ok(())
    }

    pub(super) fn has_case_lab(&self) -> bool {
        self.mode == Mode::Task && self.work.key == "07-08"
    }
    pub(super) fn case_lab_visible(&self) -> bool {
        self.has_case_lab() && self.run.tab == TAB && self.run.expanded
    }
    pub(super) fn open_case_lab(&mut self) {
        if !self.has_case_lab() {
            return;
        }
        if !self.case_lab_visible() {
            self.run.lab.origin = Some(self.work.file.clone());
            self.run.lab.view = View::Write;
            self.run.lab.confirm = None;
        }
        self.run.tab = TAB;
        self.run.expanded = true;
    }
    pub(super) fn open_saved_cases(&mut self) {
        if !self.has_case_lab() || self.run.lab.confirm.is_some() {
            return;
        }
        self.open_case_lab();
        let lab = &mut self.run.lab;
        lab.view = View::Saved;
        lab.library.scroll = true;
        lab.message.clear();
    }
    pub(super) fn toggle_case_lab(&mut self) {
        if !self.case_lab_visible() {
            self.open_case_lab();
            return;
        }
        self.run.expanded = false;
        self.comparison = None;
        if let Some(file) = self.run.lab.origin.take()
            && file != self.work.file
            && self.work.files.contains_key(&file)
        {
            self.attempt(|s| s.switch_file(file));
        }
        self.work.editor.focus();
    }

    pub(super) fn case_keys(&mut self, ctx: &Context) {
        if !self.has_case_lab() {
            return;
        }
        if self.case_lab_visible() && self.run.lab.confirm.is_some() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.run.lab.confirm = None;
            }
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F8)) {
            self.open_saved_cases();
            return;
        }
        if self.run.job.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F8)) {
            self.launch(Action::Batch);
            return;
        }
        let mine = Modifiers::CTRL | Modifiers::SHIFT;
        if self.run.job.is_none() && ctx.input_mut(|i| i.consume_key(mine, Key::F6)) {
            self.launch(Action::TryCase);
        } else if self.run.job.is_none()
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F6))
        {
            self.launch(Action::CheckCase);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F6)) {
            self.toggle_case_lab();
        }
    }

    pub(super) fn prepare_case(&mut self, compare: bool) -> Result<PathBuf> {
        ensure!(self.has_case_lab(), "请先打开 07-08 练习");
        self.open_case_lab();
        self.run.lab.prepare(
            &self.db.root,
            &self.lessons[LESSON],
            &self.work.files,
            compare,
        )
    }

    pub(super) fn finish_case(
        &mut self,
        ctx: &Context,
        action: Action,
        success: bool,
        stopped: bool,
        failure: Option<std::io::ErrorKind>,
    ) {
        let end = execution::End {
            success,
            stopped,
            compile_error: self.run.diagnostics.iter().any(|p| p.error),
            failure,
        };
        if action == Action::Batch {
            self.finish_batch(ctx, end);
            return;
        }
        let Some(pending) = self.run.lab.pending.take() else {
            return;
        };
        let record = pending.finish(end, &self.run.checked_sources, &self.run.log);
        self.run.result = (!stopped).then_some(match record.outcome {
            Outcome::Compared { .. } => true,
            Outcome::Personal(value) => value == record.case.expected,
            _ => false,
        });
        if action == Action::CheckCase {
            self.run.lab.sample = record.outcome.hits().iter().position(|&v| v).unwrap_or(0);
            self.run
                .lab
                .remember_observation(&record.case, record.outcome);
            self.run.lab.library.show_batch = false;
            self.run.lab.comparison = Some(record);
        } else {
            self.run.lab.library.show_batch = false;
            self.run.lab.personal = Some(record);
        }
        self.run.lab.completed_at = Some(ctx.input(|i| i.time));
        self.run.lab.scroll_to_result = Some(true);
        ctx.request_repaint();
    }
}
