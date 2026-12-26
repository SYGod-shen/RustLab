//! 04-10 personal regressions. The continuous scene, its playback cursor,
//! its records and its existing data file stay owned by the parent panel.
use super::*;
use book::{Book, RULE, Test};
use execution::{Batch, Row, Status};

mod book;
mod detail;
mod dialog;
mod execution;
mod library;
mod source;
#[cfg(test)]
mod tests;

#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    #[default]
    Steps,
    Rust,
    Output,
}

#[derive(Default)]
pub(super) struct Library {
    pub(super) open: bool,
    book: Book,
    selected: Option<u64>,
    batch: Batch,
    page: Page,
    view: View,
    scroll: bool,
    edit: Option<dialog::Edit>,
    copied: Option<PathBuf>,
}

impl Library {
    pub(super) fn load(&mut self, home: &Path) {
        self.book = Book::load(home);
        self.selected = self.book.data.tests.first().map(|t| t.id);
    }

    pub(super) fn count(&self) -> usize {
        self.book.data.tests.len()
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        self.pause();
    }

    pub(super) fn pause(&mut self) {
        self.view.next = None;
        self.view.remaining = None;
    }

    pub(super) fn suspend(&mut self, now: f64) {
        if let Some(at) = self.view.next.take() {
            self.view.remaining = Some((at - now).max(0.));
        }
    }

    fn picked(&self) -> Option<&Test> {
        self.selected.and_then(|id| self.book.data.get(id))
    }

    fn select(&mut self, id: Option<u64>, now: f64) {
        self.selected = id;
        let focus = self
            .picked()
            .and_then(|t| self.batch.row(t))
            .map_or(0, Row::focus);
        self.view = View::default();
        self.view.select(focus, now);
        self.scroll = true;
    }

    fn change_test(&mut self, by: isize, now: f64) {
        if let Some(index) = self
            .selected
            .and_then(|id| self.book.data.position(id).ok())
        {
            let ix = index.saturating_add_signed(by).min(self.count() - 1);
            self.select(Some(self.book.data.tests[ix].id), now);
        }
    }

    fn prepare(&mut self, home: &Path, files: &Files, selected: bool) -> Result<PathBuf> {
        let only = if selected {
            Some(self.selected.context("先选择一条回归测试")?)
        } else {
            None
        };
        let batch = Batch::begin(home, files, &self.book.data, only)?;
        let path = batch
            .pending
            .as_ref()
            .context("未创建回归项目")?
            .path()
            .to_owned();
        self.batch = batch;
        self.page = Page::Steps;
        self.view = View::default();
        self.selected = self
            .batch
            .rows
            .iter()
            .find(|r| r.target.is_some())
            .map(|r| r.test.id);
        self.scroll = true;
        Ok(path)
    }
}

impl Panel {
    pub(crate) fn regression_targets(&self) -> Vec<String> {
        self.regression.batch.targets()
    }
}

impl App {
    pub(crate) fn has_regressions(&self) -> bool {
        self.has_sequence() && self.work.key == "04-10"
    }

    pub(crate) fn open_regressions(&mut self) {
        if !self.has_regressions() {
            return;
        }
        self.open_sequence();
        let panel = &mut self.run.sequence;
        panel.pause();
        panel.regression.open = true;
        panel.regression.page = Page::Steps;
        panel.regression.scroll = true;
    }

    pub(crate) fn prepare_regressions(&mut self, selected: bool) -> Result<PathBuf> {
        ensure!(self.has_regressions(), "请先进入 04-10 练习");
        self.open_regressions();
        self.run
            .sequence
            .regression
            .prepare(&self.db.root, &self.work.files, selected)
    }

    pub(crate) fn finish_regressions(
        &mut self,
        ctx: &Context,
        success: bool,
        stopped: bool,
        failure: Option<std::io::ErrorKind>,
    ) {
        let lib = &mut self.run.sequence.regression;
        let compile = self.run.diagnostics.iter().any(|d| d.error);
        let batch = &mut lib.batch;
        batch.finish(success, stopped, compile, failure);
        batch.log.clone_from(&self.run.log);
        let now = ctx.input(|i| i.time);
        batch.completed = Some(now);
        self.run.result = (!stopped).then_some(
            !batch.rows.is_empty() && batch.rows.iter().all(|r| r.status == Status::Passed),
        );
        let focus = batch.focus();
        lib.select(focus, now);
        ctx.request_repaint();
    }

    // Match the more specific shortcut before the existing Ctrl + F6 handler.
    pub(super) fn regression_keys(&mut self, ctx: &Context) -> bool {
        let idle = self.run.job.is_none();
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F8)) {
            self.open_regressions();
            return true;
        }
        if idle && ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::F8)) {
            self.capture_regression();
            return true;
        }
        let selected =
            ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::F6));
        if selected || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F8)) {
            if idle {
                self.launch(Action::Regression { selected });
            }
            return true;
        }
        if !self.sequence_visible() || !self.run.sequence.regression.open {
            return false;
        }
        let library = &mut self.run.sequence.regression;
        ctx.input_mut(|i| {
            for (key, delta) in [(Key::PageUp, -1), (Key::PageDown, 1)] {
                if i.consume_key(Modifiers::SHIFT | Modifiers::ALT, key) {
                    library.change_test(delta, i.time);
                    return true;
                }
                if library.page == Page::Steps && i.consume_key(Modifiers::ALT, key) {
                    if let Some(t) = library.picked() {
                        let step = library
                            .view
                            .step
                            .saturating_add_signed(delta)
                            .min(t.scene.steps.len() - 1);
                        library.view.select(step, i.time);
                    }
                    return true;
                }
            }
            false
        })
    }
}

#[cfg(feature = "ui-replay")]
impl App {
    pub(crate) fn replay_repeat_scene(&mut self) {
        self.run.sequence.choose(0);
    }

    pub(crate) fn check_regression_frame(&self, step: u32) {
        let panel = &self.run.sequence;
        let lib = &panel.regression;
        let statuses = || lib.batch.rows.iter().map(|r| r.status).collect::<Vec<_>>();
        match step {
            10 => assert!(self.sequence_visible() && !lib.open && lib.count() == 0),
            53 | 102 | 234 | 284 => assert_eq!(self.dialog, Some(Dialog::Sequence)),
            125 => {
                assert_eq!(panel.current().name, "删除末项");
                assert_eq!(panel.current().steps[0], model::Op::Delete(2));
            }
            153 | 403 | 505 => assert_eq!(self.dialog, Some(Dialog::Regression)),
            187 => assert!(lib.open && lib.count() == 1),
            309 => {
                assert_eq!(panel.current().name, "删除首项");
                assert_eq!(panel.current().steps[0], model::Op::Delete(0));
                assert_eq!(lib.book.data.tests[0].scene.steps[0], model::Op::Delete(2));
            }
            357 => panel.verify_step(0, false),
            436 => assert!(lib.open && lib.count() == 2),
            477 => assert_eq!(panel.current().name, "重复完成"),
            535 => assert!(lib.open && lib.count() == 3 && self.run.job.is_none()),
            607 => {
                assert_eq!(
                    statuses(),
                    [Status::Passed, Status::Failed, Status::Failed],
                    "{}",
                    self.run.log
                );
                assert_eq!(lib.selected, Some(2));
                assert_eq!(lib.batch.rows[1].actual.len(), 1);
                assert_eq!(lib.view.step, 0);
            }
            633 => assert_eq!(lib.view.step, 1),
            707 => assert!(lib.page == Page::Rust),
            789 | 958 => {
                assert_eq!(lib.selected, Some(3));
                assert_eq!(lib.view.step, 2);
            }
            841 => assert_eq!(lib.view.step, 0),
            899 => assert_eq!(lib.view.step, 1),
            992 => assert!(lib.page == Page::Output && self.run.job.is_none()),
            1036 => assert!(!self.sequence_visible()),
            1053 => assert_eq!(self.work.editor.selection(), "swap_remove"),
            1089 => assert_eq!(self.work.editor.selection(), "!t.1"),
            1106 | 1139 => {
                assert!(
                    self.work.files[MAIN].contains("v.remove(i)")
                        && self.work.files[MAIN].contains("t.1 = true")
                );
                assert_ne!(lib.batch.sources, self.work.files);
            }
            1220 | 1380 => {
                assert_eq!(statuses(), [Status::Passed; 3], "{}", self.run.log);
                assert_eq!(self.total(), 0);
                assert_eq!(self.prog(LESSON).failures, 0);
                assert_eq!(self.db.history("04-10").unwrap().len(), 1);
                assert!(!self.db.root.join("acceptance").exists());
                assert_eq!(lib.selected, if step == 1220 { Some(1) } else { Some(2) });
                assert!(self.run.job.is_none());
            }
            _ => {}
        }
    }
}
