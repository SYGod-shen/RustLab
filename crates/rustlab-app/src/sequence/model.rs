//! The expected trajectory is independent of the user's implementation.
//! A step compares a return value and an ordered list, never the source code.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub(super) type List = Vec<(String, bool)>;

pub(super) const MAX_ITEMS: usize = 24;
pub(super) const MAX_STEPS: usize = 32;
pub(super) const MAX_TITLE: usize = 128;
pub(super) const MAX_NAME: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Op {
    Add(String),
    Finish(usize),
    Delete(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Scenario {
    pub name: String,
    pub initial: List,
    pub steps: Vec<Op>,
}

pub(super) fn presets() -> [Scenario; 2] {
    [
        Scenario {
            name: "重复完成".into(),
            initial: vec![],
            steps: vec![Op::Add("周报".into()), Op::Finish(0), Op::Finish(0)],
        },
        Scenario {
            name: "删除后再完成".into(),
            initial: ["甲", "乙", "丙"].map(|s| (s.to_owned(), false)).into(),
            steps: vec![Op::Delete(0), Op::Finish(0)],
        },
    ]
}

pub(super) fn title(s: &str) -> String {
    if s.is_empty() || s.trim() != s || s.chars().any(char::is_control) {
        format!("{s:?}")
    } else {
        s.to_string()
    }
}

impl Op {
    pub(super) fn label(&self) -> String {
        match self {
            Self::Add(s) => format!("添加「{}」", title(s)),
            Self::Finish(i) => format!("完成下标 {i}"),
            Self::Delete(i) => format!("删除下标 {i}"),
        }
    }

    pub(super) fn code(&self) -> String {
        match self {
            Self::Add(s) => format!("Add({s:?})"),
            Self::Finish(i) => format!("Finish({i})"),
            Self::Delete(i) => format!("Delete({i})"),
        }
    }

    fn advance(&self, list: &mut List) {
        match self {
            Self::Add(s) => list.push((s.clone(), false)),
            Self::Finish(i) => {
                if let Some(item) = list.get_mut(*i) {
                    item.1 = true;
                }
            }
            Self::Delete(i) if *i < list.len() => {
                list.remove(*i);
            }
            Self::Delete(_) => {}
        }
    }
}

impl Scenario {
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(!self.name.trim().is_empty(), "请给场景起一个名字");
        ensure!(
            self.name.chars().count() <= MAX_NAME && !self.name.chars().any(char::is_control),
            "场景名最多 {MAX_NAME} 个字，不能换行"
        );
        ensure!(
            self.initial.len() <= MAX_ITEMS,
            "初始清单最多 {MAX_ITEMS} 项"
        );
        ensure!(
            (1..=MAX_STEPS).contains(&self.steps.len()),
            "请设置 1 至 {MAX_STEPS} 步操作"
        );
        let titles = self.initial.iter().map(|(s, _)| s).chain(
            self.steps
                .iter()
                .filter_map(|op| if let Op::Add(s) = op { Some(s) } else { None }),
        );
        ensure!(
            titles.into_iter().all(|s| s.chars().count() <= MAX_TITLE),
            "每个标题最多 {MAX_TITLE} 个字"
        );
        Ok(())
    }

    pub(super) fn expected(&self) -> Vec<List> {
        let mut list = self.initial.clone();
        self.steps
            .iter()
            .map(|op| {
                op.advance(&mut list);
                list.clone()
            })
            .collect()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Observation {
    pub returned: usize,
    pub items: List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Titles {
    Same,
    Reordered,
    Different,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Difference {
    pub length: bool,
    pub titles: Titles,
    pub status: bool,
}

pub(super) trait Mismatch: Copy {
    fn any(self) -> bool;
}

impl Mismatch for Difference {
    fn any(self) -> bool {
        self.length || self.titles != Titles::Same || self.status
    }
}

impl Observation {
    pub(super) fn compare(&self, expected: &List) -> Difference {
        let same_order = self
            .items
            .iter()
            .map(|item| &item.0)
            .eq(expected.iter().map(|item| &item.0));
        // Compare flags by title occurrence after a reorder. Equal bool vectors
        // can describe different completed tasks when the order was changed.
        let (titles, status) = if same_order {
            (Titles::Same, self.items != *expected)
        } else {
            let mut actual: Vec<_> = self.items.iter().collect();
            let mut wanted: Vec<_> = expected.iter().collect();
            actual.sort_by_key(|item| &item.0);
            wanted.sort_by_key(|item| &item.0);
            if actual
                .iter()
                .map(|item| &item.0)
                .eq(wanted.iter().map(|item| &item.0))
            {
                (Titles::Reordered, actual != wanted)
            } else {
                // Cannot attribute a flag to a missing or renamed task.
                (Titles::Different, false)
            }
        };
        Difference {
            length: self.returned != expected.len(),
            titles,
            status,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Complete,
    Panic,
    Stopped,
    CompileError,
    Incomplete,
}

/// Both lessons retain the observations and expectations that produced the
/// result. A partial run can explain a mismatch, but can never pass.
#[derive(Debug)]
pub(super) struct Run<S, E, A, D> {
    pub scenario: S,
    pub expected: Vec<E>,
    pub actual: Vec<A>,
    pub differences: Vec<D>,
    pub end: End,
    pub first: Option<usize>,
}

impl<S, E, A, D: Mismatch> Run<S, E, A, D> {
    pub(super) fn compare(
        scenario: S,
        expected: Vec<E>,
        actual: Vec<A>,
        end: End,
        compare: impl Fn(usize, &A, &E) -> D,
    ) -> Self {
        let differences: Vec<_> = actual
            .iter()
            .zip(&expected)
            .enumerate()
            .map(|(i, (a, e))| compare(i, a, e))
            .collect();
        let first = differences.iter().position(|d| d.any());
        let end = if end == End::Complete && actual.len() != expected.len() {
            End::Incomplete
        } else {
            end
        };
        Self {
            scenario,
            expected,
            actual,
            differences,
            end,
            first,
        }
    }

    pub(super) fn passed(&self) -> bool {
        self.end == End::Complete && self.first.is_none()
    }

    pub(super) fn focus(&self) -> usize {
        self.first
            .unwrap_or(self.actual.len())
            .min(self.expected.len().saturating_sub(1))
    }

    pub(super) fn missing(&self, step: usize) -> &'static str {
        match self.end {
            End::CompileError => "未执行",
            End::Panic if step == self.actual.len() => "执行异常 · panic",
            End::Panic => "未执行",
            End::Stopped => "已停止 · 无记录",
            _ => "未获得完整记录",
        }
    }
}

pub(super) type Report = Run<Scenario, List, Observation, Difference>;

impl Report {
    pub(super) fn new(scenario: Scenario, actual: Vec<Observation>, end: End) -> Self {
        let expected = scenario.expected();
        Self::compare(scenario, expected, actual, end, |_, a, b| a.compare(b))
    }

    pub(super) fn before(&self, step: usize) -> Option<&List> {
        if step == 0 {
            Some(&self.scenario.initial)
        } else {
            self.actual.get(step - 1).map(|a| &a.items)
        }
    }
}
