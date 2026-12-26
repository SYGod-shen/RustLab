use super::model::Case;
use crate::{Files, Lesson, MAIN, sequence, store};
use anyhow::{Context, Result};
use std::path::Path;
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    WrongExpectation(bool),
    Compared { reference: bool, sample: bool },
    Personal(bool),
    Panicked,
    Stopped,
    Timeout,
    Interrupted,
    NoRecord,
    CompileError,
    Incomplete,
}

pub struct Record {
    pub case: Case,
    pub outcome: Outcome,
    pub sources: Option<Files>,
    pub raw: String,
}

pub struct Pending {
    pub dir: TempDir,
    case: Case,
    compare: bool,
}

impl Pending {
    pub fn prepare(
        home: &Path,
        lesson: &Lesson,
        files: &Files,
        case: Case,
        compare: bool,
    ) -> Result<Self> {
        case.validate()?;
        // Never include a learner's manifest, code or tests in a sample run.
        let mut copy = if compare {
            lesson.project(&lesson.solution)
        } else {
            files.clone()
        };
        let dir = tempfile::Builder::new()
            .prefix("personal-")
            .tempdir_in(home)?;
        // Render parsed literals only. Handwritten input is never executable text.
        let harness = format!(
            "\n#[cfg(test)]\nmod rustlab_personal {{\n\
             const TITLE: &str = {:?};\nconst KEY: &str = {:?};\n\
             const EXPECTED: bool = {};\nconst COMPARE: bool = {};\n{}\n}}\n",
            case.title,
            case.key,
            case.expected,
            compare,
            include_str!("observe.rs")
        );
        copy.get_mut(MAIN)
            .context("找不到 src/main.rs")?
            .push_str(&harness);
        copy.insert(
            ".cargo/config.toml".into(),
            "[build]\ntarget-dir = \"../personal-cache\"\n".into(),
        );
        store::write_files(dir.path(), &copy)?;
        Ok(Self { dir, case, compare })
    }

    pub fn finish(
        self,
        success: bool,
        stopped: bool,
        compile_error: bool,
        failure: Option<std::io::ErrorKind>,
        sources: &Files,
        raw: &str,
    ) -> Record {
        let bytes = sequence::read_records(&self.dir.path().join("case.out"), 2);
        let outcome = if stopped {
            Outcome::Stopped
        } else if let Some(error) = failure {
            if error == std::io::ErrorKind::TimedOut {
                Outcome::Timeout
            } else {
                Outcome::Interrupted
            }
        } else if compile_error {
            Outcome::CompileError
        } else if success && bytes.is_empty() {
            Outcome::NoRecord
        } else {
            decode(self.compare, self.case.expected, &bytes, success)
        };
        Record {
            case: self.case,
            sources: (!self.compare).then(|| sources.clone()),
            outcome,
            raw: raw.into(),
        }
    }
}

/// Each completed assertion writes exactly one byte. Cargo exit status must
/// agree with the observation. No matching test, early exit or a partial file
/// cannot produce a passing result.
fn decode(compare: bool, expected: bool, record: &[u8], success: bool) -> Outcome {
    use Outcome::*;
    let bit = |b: u8| b == b'1';
    match (compare, record) {
        (_, b"!") if !success => Panicked,
        (true, [r @ (b'0' | b'1'), b'!']) if !success && bit(*r) == expected => Panicked,
        (true, [r @ (b'0' | b'1')]) if !success && bit(*r) != expected => WrongExpectation(bit(*r)),
        (true, [r @ (b'0' | b'1'), s @ (b'0' | b'1')])
            if bit(*r) == expected && (bit(*s) == expected) == success =>
        {
            Compared {
                reference: bit(*r),
                sample: bit(*s),
            }
        }
        (false, [v @ (b'0' | b'1')]) if (bit(*v) == expected) == success => Personal(bit(*v)),
        _ => Incomplete,
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome::*, *};

    #[test]
    fn a_test_failure_and_a_failed_process_have_distinct_outcomes() {
        assert_eq!(
            decode(true, true, b"10", false),
            Compared {
                reference: true,
                sample: false
            }
        );
        assert_eq!(decode(true, true, b"1", false), Incomplete);
        assert_eq!(decode(true, true, b"0", false), WrongExpectation(false));
        assert_eq!(decode(true, false, b"11", true), Incomplete);
        assert_eq!(decode(true, false, b"0!", false), Panicked);
        assert_eq!(decode(false, true, b"0", false), Personal(false));
        for input in [b"".as_slice(), b"!", b"ok", b"0", b"111", b"10", b"1!"] {
            assert_eq!(decode(true, true, input, true), Incomplete);
        }
        for input in [b"".as_slice(), b"!", b"11", b"0", b"1.", b"ok"] {
            assert_eq!(decode(false, true, input, true), Incomplete);
        }
        assert_eq!(decode(false, true, b"1", false), Incomplete);
    }
}
