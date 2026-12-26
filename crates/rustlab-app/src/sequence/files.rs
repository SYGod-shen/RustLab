//! Both observers leave their records in a private output file. 05-10
//! additionally checks the learner's return and sample file independently.
use super::model::{End, List, Mismatch, Run};
use serde::Deserialize;

mod execution;
mod protocol;
#[cfg(test)]
mod tests;
pub(super) use execution::Pending;
pub(super) use protocol::{Observation, Returned, Scenario, Snapshot};

/// Never follow a substituted link when collecting either lesson's results.
pub(crate) fn read_records(path: &std::path::Path, max: usize) -> Vec<u8> {
    match protocol::read_regular(path, max) {
        Ok(Snapshot::Bytes(bytes)) => bytes,
        _ => Vec::new(),
    }
}

impl Scenario {
    pub(super) fn count(self) -> usize {
        match self {
            Self::ReadWrite => 4,
            Self::Corrupt => 1,
        }
    }

    pub(super) fn expected(self, step: usize) -> Returned {
        match self {
            Self::Corrupt => Err("InvalidData".into()),
            Self::ReadWrite => Ok([("甲".to_owned(), true), ("乙".to_owned(), false)]
                .into_iter()
                .take(step)
                .collect()),
        }
    }
}

impl Snapshot {
    /// Same schema as the 05-10 lesson, including defaulting a missing done.
    pub(super) fn items(&self) -> Option<List> {
        #[derive(Deserialize)]
        struct Task {
            title: String,
            #[serde(default)]
            done: bool,
        }
        let Self::Bytes(raw) = self else { return None };
        let tasks: Vec<Task> = serde_json::from_slice(raw).ok()?;
        Some(tasks.into_iter().map(|t| (t.title, t.done)).collect())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Difference {
    /// True when the returned list or error kind differs.
    pub returned: bool,
    /// True when the file differs or cannot be verified.
    pub file: bool,
}

impl Mismatch for Difference {
    fn any(self) -> bool {
        self.returned || self.file
    }
}

pub(super) type Report = Run<Scenario, Returned, Observation, Difference>;

impl Report {
    fn new(scenario: Scenario, actual: Vec<Observation>, end: End) -> Self {
        let expected = (0..scenario.count())
            .map(|step| scenario.expected(step))
            .collect();
        Self::compare(scenario, expected, actual, end, |step, obs, expected| {
            let intact = match scenario {
                Scenario::Corrupt => obs.before == scenario.initial() && obs.after == obs.before,
                Scenario::ReadWrite if step == 0 => {
                    obs.before == Snapshot::Missing && obs.after == Snapshot::Missing
                }
                Scenario::ReadWrite => {
                    let correct = obs.after.items().as_ref() == expected.as_ref().ok();
                    correct && (step != 3 || obs.after == obs.before)
                }
            };
            Difference {
                returned: &obs.returned != expected,
                file: !intact,
            }
        })
    }
}
