use super::model::{End, Observation, Op, Report, Scenario};
use super::{files::read_records, wire};
use crate::{Files, MAIN, store};
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;

/// Each launch owns one disposable project, including a fresh result file.
/// No learner input is interpolated into this module.
const HARNESS: &str = concat!(
    "\n#[cfg(test)]\nmod rustlab_sequence {\nmod wire {\n",
    include_str!("wire.rs"),
    "\n}\n",
    include_str!("observe.rs"),
    "\n}\n",
);

pub(super) struct Pending {
    pub dir: TempDir,
    scenario: Scenario,
}

impl Pending {
    pub(super) fn prepare(home: &Path, files: &Files, scenario: Scenario) -> Result<Self> {
        scenario.validate()?;
        let dir = tempfile::Builder::new()
            .prefix("sequence-")
            .tempdir_in(home)?;
        let mut copy = files.clone();
        copy.get_mut(MAIN)
            .context("找不到主程序")?
            .push_str(HARNESS);
        // Keep the test cache out of both the user's workspace and the grader.
        copy.insert(
            ".cargo/config.toml".into(),
            "[build]\ntarget-dir = \"../sequence-cache\"\n".into(),
        );
        store::write_files(dir.path(), &copy)?;

        let mut input = Vec::new();
        wire::put_items(&mut input, &scenario.initial)?;
        wire::put(&mut input, scenario.steps.len())?;
        for step in &scenario.steps {
            match step {
                Op::Add(s) => {
                    input.write_all(b"A")?;
                    wire::put_text(&mut input, s)?;
                }
                Op::Delete(i) | Op::Finish(i) => {
                    input.push(if matches!(step, Op::Delete(_)) {
                        b'D'
                    } else {
                        b'F'
                    });
                    wire::put(&mut input, *i)?;
                }
            }
        }
        std::fs::write(dir.path().join(wire::INPUT), input)?;
        Ok(Self { dir, scenario })
    }

    pub(super) fn finish(self, success: bool, stopped: bool, compile_error: bool) -> Report {
        let bytes = read_records(&self.dir.path().join(wire::OUTPUT), wire::MAX_BYTES);
        decode(self.scenario, &bytes, success, stopped, compile_error)
    }
}

fn decode(
    scenario: Scenario,
    mut bytes: &[u8],
    success: bool,
    stopped: bool,
    compile_error: bool,
) -> Report {
    let mut actual = Vec::new();
    while actual.len() < scenario.steps.len() && bytes.first() == Some(&b'=') {
        // Commit the cursor only at a record boundary. A partial payload
        // ending in '!' must not turn a truncated record into a panic.
        let mut rest = &bytes[1..];
        let Ok(returned) = wire::number(&mut rest) else {
            break;
        };
        let Ok(items) = wire::items(&mut rest) else {
            break;
        };
        if wire::byte(&mut rest).ok() != Some(b';') {
            break;
        }
        bytes = rest;
        actual.push(Observation { returned, items });
    }
    let end = if stopped {
        End::Stopped
    } else if compile_error {
        End::CompileError
    } else if !success && bytes == b"!" && actual.len() < scenario.steps.len() {
        End::Panic
    } else if success && bytes == b"." && actual.len() == scenario.steps.len() {
        End::Complete
    } else {
        End::Incomplete
    };
    Report::new(scenario, actual, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence::presets;

    fn valid_records(scene: &Scenario) -> Result<(Vec<u8>, Vec<usize>)> {
        let mut bytes = Vec::new();
        let mut ends = vec![];
        for items in scene.expected() {
            bytes.push(b'=');
            wire::put(&mut bytes, items.len())?;
            wire::put_items(&mut bytes, &items)?;
            bytes.push(b';');
            ends.push(bytes.len());
        }
        bytes.push(b'.');
        Ok((bytes, ends))
    }

    #[test]
    fn linked_observations_cannot_confirm_a_list_run() -> Result<()> {
        let home = tempfile::tempdir()?;
        let scene = presets()[0].clone();
        let (bytes, _) = valid_records(&scene)?;
        let original = home.path().join("previous.out");
        std::fs::write(&original, &bytes)?;
        let run = Pending::prepare(
            home.path(),
            &Files::from([(MAIN.into(), "fn main() {}".into())]),
            scene,
        )?;
        std::fs::hard_link(&original, run.dir.path().join(wire::OUTPUT))?;
        let report = run.finish(true, false, false);
        assert!(report.actual.is_empty() && report.end == End::Incomplete);
        assert_eq!(std::fs::read(original)?, bytes);
        Ok(())
    }

    #[test]
    fn truncated_invalid_and_extra_records_can_never_confirm_a_run() -> Result<()> {
        let scene = presets()[0].clone();
        let (mut bytes, ends) = valid_records(&scene)?;
        for limit in 0..bytes.len() {
            let report = decode(scene.clone(), &bytes[..limit], true, false, false);
            assert_eq!(report.end, End::Incomplete);
            assert_eq!(
                report.actual.len(),
                ends.iter().filter(|&&n| n <= limit).count()
            );
            assert!(!report.passed());
        }
        assert!(decode(scene.clone(), &bytes, true, false, false).passed());
        assert_eq!(
            decode(scene.clone(), &bytes, true, true, false).end,
            End::Stopped
        );
        assert_eq!(
            decode(scene.clone(), &bytes, false, false, false).end,
            End::Incomplete
        );
        bytes.push(b'.');
        assert!(!decode(scene.clone(), &bytes, true, false, false).passed());
        assert_eq!(
            decode(scene, b"=!", false, false, false).end,
            End::Incomplete
        );
        Ok(())
    }
}
