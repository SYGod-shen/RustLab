//! A batch freezes the submitted list and sources. One Cargo invocation checks
//! the expectations on the trusted lesson project. Only a second, separately
//! generated project can compile the learner's frozen code.
use super::{
    book::{KeyId, RULE},
    execution::{End, Project},
    *,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Status {
    Queued,
    Passed,
    Failed,
    Review,
    Wrong,
    Problem,
}

pub(super) struct Row {
    pub saved: Saved,
    pub checked: Option<Outcome>,
    pub personal: Option<Outcome>,
    pub target: Option<usize>,
}

impl Row {
    pub fn status(&self) -> Status {
        if self.saved.rule != RULE {
            return Status::Review;
        }
        match self.checked {
            None => Status::Queued,
            Some(Outcome::WrongExpectation(_)) => Status::Wrong,
            Some(Outcome::Compared { .. }) => match self.personal {
                None => Status::Queued,
                Some(Outcome::Personal(v)) if v == self.saved.case.expected => Status::Passed,
                Some(Outcome::Personal(_)) => Status::Failed,
                Some(_) => Status::Problem,
            },
            Some(_) => Status::Problem,
        }
    }
}

struct Pass {
    project: Project,
    indices: Vec<usize>,
    reference: bool,
}

#[derive(Default)]
pub(super) struct Batch {
    pub rows: Vec<Row>,
    pub only: Option<KeyId>,
    pub sources: Files,
    pass: Option<Pass>,
    pub reference_log: String,
    pub personal_log: String,
    pub completed_at: Option<f64>,
    pub draft_note: String,
}

impl Batch {
    pub fn running(&self) -> bool {
        self.pass.is_some()
    }
    pub fn progress(&self) -> Option<(bool, usize)> {
        self.pass.as_ref().map(|p| (p.reference, p.indices.len()))
    }
    pub fn row(&self, id: KeyId) -> Option<&Row> {
        self.rows.iter().find(|r| r.saved.id == id)
    }
    pub fn first_result(&self) -> Option<KeyId> {
        [
            Status::Failed,
            Status::Problem,
            Status::Wrong,
            Status::Review,
            Status::Passed,
        ]
        .into_iter()
        .find_map(|kind| {
            self.rows
                .iter()
                .find(|r| r.status() == kind)
                .map(|r| r.saved.id)
        })
    }
    pub fn changed(&self, saved: &[Saved]) -> bool {
        // Position and name are presentation only. IDs, rule and inputs define a run.
        let in_scope = |s: &&Saved| self.only.is_none_or(|id| id == s.id);
        self.rows.len() != saved.iter().filter(in_scope).count()
            || saved.iter().filter(in_scope).any(|s| {
                self.row(s.id)
                    .is_none_or(|r| r.saved.rule != s.rule || r.saved.case != s.case)
            })
    }
    fn begin(
        home: &Path,
        lesson: &Lesson,
        files: &Files,
        data: &book::Notebook,
        only: Option<KeyId>,
    ) -> Result<Self> {
        let draft_note = match data.draft.case() {
            Ok(case) if data.saved.iter().any(|s| s.case == case) => String::new(),
            Ok(_) => "未保存的草稿已跳过".into(),
            Err(_) if data.draft == model::Draft::default() => String::new(),
            Err(_) => "草稿未完成，已跳过".into(),
        };
        let mut batch = Self {
            only,
            rows: data
                .saved
                .iter()
                .filter(|s| only.is_none_or(|id| id == s.id))
                .map(|s| Row {
                    saved: s.clone(),
                    checked: None,
                    personal: None,
                    target: None,
                })
                .collect(),
            sources: files.clone(),
            draft_note,
            ..Default::default()
        };
        let indices: Vec<_> = batch
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| (row.saved.rule == RULE).then_some(i))
            .collect();
        ensure!(
            !indices.is_empty(),
            "没有可运行的用例。请先检验并保存，待复核项需重新检验。"
        );
        batch.schedule(home, lesson, indices, true)?;
        Ok(batch)
    }
    fn schedule(
        &mut self,
        home: &Path,
        lesson: &Lesson,
        indices: Vec<usize>,
        reference: bool,
    ) -> Result<()> {
        let cases: Vec<_> = indices.iter().map(|&i| &self.rows[i].saved.case).collect();
        let project = Project::build(home, lesson, &self.sources, &cases, reference, false)?;
        if !reference {
            for (n, &i) in indices.iter().enumerate() {
                self.rows[i].target = Some(n + 1);
            }
        }
        self.pass = Some(Pass {
            project,
            indices,
            reference,
        });
        Ok(())
    }
    fn advance(&mut self, home: &Path, lesson: &Lesson, end: End, raw: &str) {
        let Some(pass) = self.pass.take() else { return };
        let outcomes = pass.project.outcomes(end);
        for (i, outcome) in pass.indices.into_iter().zip(outcomes) {
            if pass.reference {
                self.rows[i].checked = Some(outcome);
            } else {
                self.rows[i].personal = Some(outcome);
            }
        }
        if !pass.reference {
            self.personal_log = raw.into();
            return;
        }
        self.reference_log = raw.into();
        let ready: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| matches!(r.checked, Some(Outcome::Compared { .. })).then_some(i))
            .collect();
        if ready.is_empty() {
            return;
        }
        // Failed infrastructure must not start a new phase. A normal failed
        // assertion is expected, including multiple samples failing in one row.
        if self.rows.iter().any(|row| row.status() == Status::Problem) {
            for i in ready {
                self.rows[i].personal = Some(Outcome::Interrupted);
            }
        } else if let Err(error) = self.schedule(home, lesson, ready, false) {
            self.personal_log = format!("准备临时项目失败  {error:#}");
            for row in &mut self.rows {
                if row.status() == Status::Queued {
                    row.personal = Some(Outcome::Interrupted);
                }
            }
        }
    }
}

impl Panel {
    pub(crate) fn batch_targets(&self) -> Vec<String> {
        self.batch
            .pass
            .as_ref()
            .map(|p| p.project.targets.clone())
            .unwrap_or_default()
    }
    fn batch_dir(&self) -> PathBuf {
        self.batch
            .pass
            .as_ref()
            .expect("active batch")
            .project
            .dir
            .path()
            .to_owned()
    }

    pub(super) fn remember_observation(&mut self, case: &Case, outcome: Outcome) {
        for saved in &self.book.data.saved {
            if saved.rule == RULE && saved.case == *case && outcome.samples().is_some() {
                self.library
                    .proofs
                    .insert(saved.id, (saved.case.clone(), outcome));
            }
        }
    }
}

impl App {
    #[cfg(feature = "ui-replay")]
    pub(crate) fn check_batch_frame(&self, step: u32) {
        let lab = &self.run.lab;
        let results = || lab.batch.rows.iter().map(Row::status).collect::<Vec<_>>();
        let hits = || lab.comparison.as_ref().expect("comparison").outcome.hits();
        match step {
            9 => assert!(lab.book.data.saved.is_empty() && self.run.job.is_none()),
            125 => assert_eq!(hits(), [false, true, false]),
            162 | 610 => assert!(lab.sample == 1 && lab.why),
            202 => assert_eq!(lab.book.data.saved.len(), 1),
            326 => assert_eq!(hits(), [false, false, true]),
            368 => assert!(lab.sample == 2 && lab.why),
            407 => assert_eq!(lab.book.data.saved.len(), 2),
            541 => assert_eq!(hits(), [true, true, false]),
            572 => assert!(lab.sample == 0 && lab.why),
            653 => assert_eq!(lab.book.data.saved.len(), 3),
            728 => {
                assert_eq!(
                    results(),
                    [Status::Passed, Status::Passed, Status::Failed],
                    "{}",
                    self.run.log
                );
                assert_eq!(lab.library.selected, Some(lab.book.data.saved[2].id));
            }
            758 => assert_eq!(lab.library.filter, Some(1)),
            800 => assert!(lab.view == View::Raw && lab.library.show_batch),
            850 => assert!(!self.case_lab_visible()),
            872 => assert_eq!(self.work.editor.selection(), "starts_with"),
            893 => assert_eq!(self.work.files[MAIN], self.lesson().solution),
            953 | 1008 => {
                assert_eq!(results(), [Status::Passed; 3], "{}", self.run.log);
                assert_eq!(self.total(), 0);
                assert_eq!(self.prog(LESSON).failures, 0);
                assert_eq!(self.db.history("07-08").unwrap().len(), 1);
                assert!(self.run.job.is_none());
            }
            _ => {}
        }
    }

    pub(crate) fn case_list_visible(&self) -> bool {
        self.case_lab_visible() && self.run.lab.view == View::Saved
    }

    pub(crate) fn prepare_batch(&mut self, selected: bool) -> Result<PathBuf> {
        ensure!(self.has_case_lab(), "请先打开 07-08 练习");
        self.open_case_lab();
        let lab = &mut self.run.lab;
        let only = if selected {
            Some(lab.library.selected.context("请先选中一条已保存的测试")?)
        } else {
            None
        };
        lab.view = View::Saved;
        lab.confirm = None;
        lab.message.clear();
        lab.library.filter = None;
        lab.batch = Batch::begin(
            &self.db.root,
            &self.lessons[LESSON],
            &self.work.files,
            &lab.book.data,
            only,
        )?;
        lab.library.selected = lab.batch.rows.first().map(|r| r.saved.id);
        lab.library.scroll = true;
        lab.library.show_batch = true;
        Ok(lab.batch_dir())
    }

    pub(super) fn finish_batch(&mut self, ctx: &Context, end: End) {
        let lab = &mut self.run.lab;
        lab.batch
            .advance(&self.db.root, &self.lessons[LESSON], end, &self.run.log);
        for row in &lab.batch.rows {
            if let Some(checked) = row.checked
                && checked.samples().is_some()
            {
                lab.library
                    .proofs
                    .insert(row.saved.id, (row.saved.case.clone(), checked));
            } else if matches!(row.checked, Some(Outcome::WrongExpectation(_))) {
                lab.library.proofs.remove(&row.saved.id);
            }
        }
        if lab.batch.running() {
            let req = Request {
                cwd: lab.batch_dir(),
                action: Action::Batch,
                input: String::new(),
                args: lab.batch_targets(),
            };
            self.run.checked_sources.clone_from(&lab.batch.sources);
            self.run.log.clear();
            self.run.diagnostics.clear();
            self.run.traces.clear();
            self.run.result = None;
            self.run.job = Some((
                Action::Batch,
                runner::start_with_mode(req, self.state.offline),
            ));
        } else {
            lab.batch.completed_at = Some(ctx.input(|i| i.time));
            lab.library.filter = None;
            lab.library.selected = lab.batch.first_result();
            lab.library.scroll = true;
            lab.library.batch_phase = lab.batch.personal_log.is_empty();
            self.run.result = (!end.stopped)
                .then_some(lab.batch.rows.iter().all(|r| r.status() == Status::Passed));
        }
        ctx.request_repaint();
    }
}
