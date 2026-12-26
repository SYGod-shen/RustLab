//! A single Cargo invocation, exact filters in list order and one fresh
//! observation file per selected test. Never parse learner stdout as evidence.
use super::{model::Observation, *};
use std::io::ErrorKind;
use tempfile::TempDir;

const HARNESS: &str = concat!(
    "\n#[cfg(test)]\n#[allow(dead_code)]\nmod rustlab_personal {\nmod wire {\n",
    include_str!("../wire.rs"),
    "\n}\n",
    include_str!("observe.rs"),
    "\n",
);

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    #[default]
    Waiting,
    Review,
    Passed,
    Failed,
    Panic,
    Stopped,
    Timeout,
    Compile,
    Interrupted,
    Missing,
    Incomplete,
}

impl Status {
    pub fn problem(self) -> bool {
        !matches!(self, Self::Passed | Self::Waiting | Self::Review)
    }

    pub fn reason(self) -> &'static str {
        match self {
            Self::Panic => "apply 发生 panic，未取得这一步的返回值。可查看原始输出。",
            Self::Stopped => "已停止，本轮未验证。修好代码后再运行。",
            Self::Timeout => "运行超时，未验证。检查是否有死循环。",
            Self::Compile => "编译失败，未执行断言。请查看编译诊断。",
            Self::Interrupted => "执行中断，未验证。请检查 Rust 环境和原始输出。",
            Self::Missing => "没有目标测试记录，未验证。请检查是否运行了 0 条测试。",
            Self::Incomplete => "记录不完整或与 Cargo 退出状态不符，本轮未验证。",
            Self::Review => "题目规则已更新。请复核预期，确认后再运行。",
            _ => "",
        }
    }
}

pub(super) struct Row {
    pub test: Test,
    pub target: Option<String>,
    pub status: Status,
    pub actual: Vec<Observation>,
}

impl Row {
    pub fn focus(&self) -> usize {
        match self.status {
            Status::Failed | Status::Passed => self.actual.len().saturating_sub(1),
            _ => self.actual.len().min(self.test.scene.steps.len() - 1),
        }
    }

    // Only fully framed records can become a result. A crash after apply
    // without the assertion marker does not prove a failed or passing test.
    fn decode(&mut self, mut bytes: &[u8]) -> Status {
        let expected = &self.test.expected;
        if bytes.is_empty() {
            return Status::Missing;
        }
        while self.actual.len() < expected.len() && bytes.first() == Some(&b'=') {
            bytes = &bytes[1..];
            let Ok(returned) = wire::number(&mut bytes) else {
                return Status::Incomplete;
            };
            let Ok(items) = wire::items(&mut bytes) else {
                return Status::Incomplete;
            };
            if wire::byte(&mut bytes).ok() != Some(b';') {
                return Status::Incomplete;
            }
            let step = Observation { returned, items };
            let failed = step.compare(&expected[self.actual.len()]).any();
            self.actual.push(step);
            if failed {
                return if bytes == b"x" {
                    Status::Failed
                } else {
                    Status::Incomplete
                };
            }
        }
        match bytes {
            b"!" if self.actual.len() < expected.len() => Status::Panic,
            b"." if self.actual.len() == expected.len() => Status::Passed,
            _ => Status::Incomplete,
        }
    }
}

#[derive(Default)]
pub(super) struct Batch {
    pub rows: Vec<Row>,
    pub pending: Option<TempDir>,
    pub only: Option<u64>,
    pub sources: Files,
    pub log: String,
    pub completed: Option<f64>,
}

impl Batch {
    pub fn focus(&self) -> Option<u64> {
        self.rows
            .iter()
            .find(|r| r.status == Status::Failed)
            .or_else(|| self.rows.iter().find(|r| r.status.problem()))
            .or_else(|| self.rows.iter().find(|r| r.status == Status::Review))
            .or_else(|| self.rows.first())
            .map(|r| r.test.id)
    }

    pub fn row(&self, test: &Test) -> Option<&Row> {
        self.rows.iter().find(|r| r.test.same_check(test))
    }

    pub fn changed(&self, tests: &[Test]) -> bool {
        let mut scope = tests
            .iter()
            .filter(|t| self.only.is_none_or(|id| t.id == id));
        scope.clone().count() != self.rows.len() || scope.any(|t| self.row(t).is_none())
    }

    pub fn targets(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter_map(|r| r.target.as_ref().map(|s| format!("rustlab_personal::{s}")))
            .collect()
    }

    pub fn begin(
        home: &Path,
        files: &Files,
        data: &book::Notebook,
        only: Option<u64>,
    ) -> Result<Self> {
        data.validate()?;
        let mut harness = HARNESS.to_owned();
        let mut rows = vec![];
        let mut n = 0;
        for test in data
            .tests
            .iter()
            .filter(|t| only.is_none_or(|id| id == t.id))
        {
            let (status, target) = if test.rule == RULE {
                n += 1;
                let name = format!("case_{n:03}");
                harness.push_str(&test.render(Some(&name)));
                (Status::Waiting, Some(name))
            } else {
                (Status::Review, None)
            };
            rows.push(Row {
                test: test.clone(),
                target,
                status,
                actual: vec![],
            });
        }
        ensure!(n > 0, "没有可运行的回归测试。请先保存场景或复核预期。");
        harness.push_str("}\n");
        let dir = tempfile::Builder::new()
            .prefix("regression-")
            .tempdir_in(home)?;
        let mut copy = files.clone();
        copy.get_mut(MAIN)
            .context("找不到 src/main.rs")?
            .push_str(&harness);
        copy.insert(
            ".cargo/config.toml".into(),
            "[build]\ntarget-dir = \"../regression-cache\"\n".into(),
        );
        store::write_files(dir.path(), &copy)?;
        Ok(Self {
            pending: Some(dir),
            rows,
            only,
            sources: files.clone(),
            ..Default::default()
        })
    }

    pub fn finish(
        &mut self,
        success: bool,
        stopped: bool,
        compile: bool,
        failure: Option<ErrorKind>,
    ) {
        let Some(dir) = self.pending.take() else {
            return;
        };
        let problem = if stopped {
            Some(Status::Stopped)
        } else if failure == Some(ErrorKind::TimedOut) {
            Some(Status::Timeout)
        } else if failure.is_some() {
            Some(Status::Interrupted)
        } else if compile {
            Some(Status::Compile)
        } else {
            None
        };
        for row in &mut self.rows {
            let Some(name) = &row.target else { continue };
            if let Some(issue) = problem {
                row.status = issue;
                continue;
            }
            let path = dir.path().join(format!("{name}.out"));
            row.status = row.decode(&read_records(&path, wire::MAX_BYTES));
        }
        // A clean process cannot report a genuine failed assertion. A failing
        // process with all green markers cannot confirm any case either.
        let passed = self
            .rows
            .iter()
            .filter(|r| r.target.is_some())
            .all(|r| r.status == Status::Passed);
        if problem.is_none() && success != passed {
            for row in &mut self.rows {
                if row.target.is_some() && row.status != Status::Missing {
                    row.status = Status::Incomplete;
                }
            }
        }
    }
}
