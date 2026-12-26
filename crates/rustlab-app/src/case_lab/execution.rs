use super::model::Case;
use crate::{Files, Lesson, MAIN, sequence, store};
use anyhow::{Context, Result, ensure};
use std::{fmt::Write as _, path::Path};
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    WrongExpectation(bool),
    Compared { reference: bool, samples: [bool; 3] },
    Personal(bool),
    Panicked,
    Stopped,
    Timeout,
    Interrupted,
    NoRecord,
    CompileError,
    Incomplete,
}

impl Outcome {
    pub fn samples(self) -> Option<[bool; 3]> {
        match self {
            Self::Compared { samples, .. } => Some(samples),
            _ => None,
        }
    }
    pub fn hits(self) -> [bool; 3] {
        match self {
            Self::Compared { reference, samples } => samples.map(|v| v != reference),
            _ => [false; 3],
        }
    }
    // A valid counterexample is a real failed test from Cargo's perspective.
    fn passed(self, expected: bool) -> bool {
        match self {
            Self::Compared { reference, samples } => samples == [reference; 3],
            Self::Personal(v) => v == expected,
            _ => false,
        }
    }
}

pub struct Record {
    pub case: Case,
    pub outcome: Outcome,
    pub sources: Option<Files>,
    pub raw: String,
}

#[derive(Default, Clone, Copy)]
pub struct End {
    pub success: bool,
    pub stopped: bool,
    pub compile_error: bool,
    pub failure: Option<std::io::ErrorKind>,
}
impl End {
    fn error(self) -> Option<Outcome> {
        if self.stopped {
            Some(Outcome::Stopped)
        } else if let Some(e) = self.failure {
            Some(if e == std::io::ErrorKind::TimedOut {
                Outcome::Timeout
            } else {
                Outcome::Interrupted
            })
        } else if self.compile_error {
            Some(Outcome::CompileError)
        } else {
            None
        }
    }
}

/// Only exact names generated here reach the Cargo filter. User names stay
/// in the notebook and never become Rust identifiers, paths or arguments.
pub struct Project {
    pub dir: TempDir,
    pub targets: Vec<String>,
    compare: bool,
    expected: Vec<bool>,
}

impl Project {
    pub fn build(
        home: &Path,
        lesson: &Lesson,
        files: &Files,
        inputs: &[&Case],
        compare: bool,
        single: bool,
    ) -> Result<Self> {
        ensure!(
            !inputs.is_empty() && inputs.len() <= super::book::LIMIT,
            "没有可运行的用例或数量已超限"
        );
        let mut copy = if compare {
            lesson.project(&lesson.solution)
        } else {
            files.clone()
        };
        let dir = tempfile::Builder::new()
            .prefix("personal-")
            .tempdir_in(home)?;
        let mut harness = format!(
            "\n#[cfg(test)]\nmod rustlab_personal {{\nconst COMPARE: bool = {compare};\n{}\n",
            include_str!("observe.rs")
        );
        let mut targets = Vec::new();
        let mut expected = Vec::new();
        for (position, case) in inputs.iter().enumerate() {
            case.validate()?;
            let name = if single {
                "check".into()
            } else {
                format!("case_{:03}", position + 1)
            };
            let path = Self::path(position);
            writeln!(
                harness,
                "#[test]\nfn {name}() {{ run_case({path:?}, {:?}, {:?}, {}); }}",
                case.title, case.key, case.expected
            )?;
            targets.push(format!("rustlab_personal::{name}"));
            expected.push(case.expected);
        }
        harness.push_str("}\n");
        copy.get_mut(MAIN)
            .context("找不到 src/main.rs")?
            .push_str(&harness);
        copy.insert(
            ".cargo/config.toml".into(),
            "[build]\ntarget-dir = \"../personal-cache\"\n".into(),
        );
        store::write_files(dir.path(), &copy)?;
        Ok(Self {
            dir,
            targets,
            compare,
            expected,
        })
    }
    fn path(index: usize) -> String {
        format!("case-{:03}.out", index + 1)
    }

    pub fn outcomes(&self, end: End) -> Vec<Outcome> {
        let all = |outcome| vec![outcome; self.expected.len()];
        if let Some(error) = end.error() {
            return all(error);
        }
        let outcomes: Vec<_> = self
            .expected
            .iter()
            .enumerate()
            .map(|(i, &expected)| {
                let bytes = sequence::read_records(&self.dir.path().join(Self::path(i)), 4);
                decode(self.compare, expected, &bytes)
            })
            .collect();
        // Cargo reports the group, each file reports an individual assertion.
        // A clean exit with a red test or an abnormal exit with all-green
        // records means the two independent observations disagree.
        let all_passed = outcomes
            .iter()
            .zip(&self.expected)
            .all(|(result, &expected)| result.passed(expected));
        if end.success != all_passed {
            if outcomes.iter().all(|r| *r == Outcome::NoRecord) {
                return all(Outcome::NoRecord);
            }
            return all(Outcome::Incomplete);
        }
        outcomes
    }
}

pub struct Pending {
    project: Project,
    case: Case,
}

impl Pending {
    pub fn prepare(
        home: &Path,
        lesson: &Lesson,
        files: &Files,
        case: Case,
        compare: bool,
    ) -> Result<Self> {
        let project = Project::build(home, lesson, files, &[&case], compare, true)?;
        Ok(Self { project, case })
    }
    pub fn dir(&self) -> &Path {
        self.project.dir.path()
    }
    pub fn finish(self, end: End, sources: &Files, raw: &str) -> Record {
        let outcome = self.project.outcomes(end)[0];
        Record {
            case: self.case,
            sources: (!self.project.compare).then(|| sources.clone()),
            outcome,
            raw: raw.into(),
        }
    }
}

/// Successful reference tests always have all three sample results. A
/// truncated file cannot be counted as a detected fault or a passing test.
fn decode(compare: bool, expected: bool, record: &[u8]) -> Outcome {
    use Outcome::*;
    let bit = |b: u8| b == b'1';
    match (compare, record) {
        (_, []) => NoRecord,
        (_, b"!") => Panicked,
        (true, [r @ (b'0' | b'1')]) if bit(*r) != expected => WrongExpectation(bit(*r)),
        (true, [r, a, b, c])
            if bit(*r) == expected && record.iter().all(|b| matches!(b, b'0' | b'1')) =>
        {
            Compared {
                reference: expected,
                samples: [*a, *b, *c].map(bit),
            }
        }
        (true, [r @ (b'0' | b'1'), rest @ ..])
            if bit(*r) == expected && rest.last() == Some(&b'!') =>
        {
            Panicked
        }
        (false, [v @ (b'0' | b'1')]) => Personal(bit(*v)),
        _ => Incomplete,
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome::*, *};

    #[test]
    fn observations_are_complete_and_do_not_short_circuit_on_a_detected_bug() {
        assert_eq!(decode(true, true, b"1001").hits(), [true, true, false]);
        assert_eq!(decode(true, true, b"1110").hits(), [false, false, true]);
        assert_eq!(decode(true, false, b"0000").hits(), [false; 3]);
        assert_eq!(decode(true, true, b"0"), WrongExpectation(false));
        assert_eq!(decode(true, false, b"0!"), Panicked);
        assert_eq!(decode(false, true, b"0"), Personal(false));
        assert_eq!(decode(false, true, b""), NoRecord);
        for input in [
            b"ok".as_slice(),
            b"1",
            b"10",
            b"101",
            b"101x",
            b"11111",
            b"0001",
        ] {
            assert_eq!(decode(true, true, input), Incomplete);
        }
    }
}
