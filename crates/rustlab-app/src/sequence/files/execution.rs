use super::protocol::{INPUT, MAX_RECORDS, OUTPUT};
use super::{End, Observation, Report, Scenario, read_records};
use crate::{Files, MAIN, store};
use anyhow::{Context, Result};
use std::path::Path;
use tempfile::TempDir;

// Keep native handle checks outside the learner's crate: even a solution
// declaring #![forbid(unsafe_code)] can use this test-only dependency.
const PROTOCOL_MANIFEST: &str = r#"[package]
name = "rustlab-sequence-protocol"
version = "0.0.0"
edition = "2024"
publish = false
[dependencies]
serde = { version = "1", features = ["derive"] }
"#;

// The same test binary handles both scenarios. Inputs live in the fresh
// project, never in the Rust source or the shared dependency cache.
const HARNESS: &str = concat!(
    "\n#[cfg(test)]\nmod rustlab_sequence {\nuse rustlab_sequence_protocol as protocol;\n",
    include_str!("observe.rs"),
    "\n}\n",
);

pub(in crate::sequence) struct Pending {
    pub dir: TempDir,
    scenario: Scenario,
}

impl Pending {
    pub(in crate::sequence) fn prepare(
        home: &Path,
        files: &Files,
        scenario: Scenario,
    ) -> Result<Self> {
        let dir = tempfile::Builder::new()
            .prefix("sequence-05-10-")
            .tempdir_in(home)?;
        // 05-10 only needs the Cargo project and its sources. Never copy
        // taskflow.json or a previous run's records into the new project.
        let mut copy = files.clone();
        copy.retain(|name, _| {
            matches!(name.as_str(), "Cargo.toml" | "Cargo.lock") || name.starts_with("src/")
        });
        copy.get_mut(MAIN)
            .context("找不到主程序")?
            .push_str(HARNESS);
        copy.get_mut("Cargo.toml")
            .context("缺少练习清单 Cargo.toml")?
            .push_str("\n[dev-dependencies.rustlab-sequence-protocol]\npath = \"observer\"\n");
        copy.insert("observer/Cargo.toml".into(), PROTOCOL_MANIFEST.into());
        copy.insert(
            "observer/src/lib.rs".into(),
            include_str!("protocol.rs").into(),
        );
        copy.insert(
            ".cargo/config.toml".into(),
            "[build]\ntarget-dir = \"../sequence-cache-05-10\"\n".into(),
        );
        store::write_files(dir.path(), &copy)?;
        std::fs::write(dir.path().join(INPUT), serde_json::to_vec(&scenario)?)?;
        Ok(Self { dir, scenario })
    }

    pub(in crate::sequence) fn finish(
        self,
        success: bool,
        stopped: bool,
        compile_error: bool,
    ) -> Report {
        let bytes = read_records(&self.dir.path().join(OUTPUT), MAX_RECORDS);
        decode(self.scenario, &bytes, success, stopped, compile_error)
    }
}

pub(super) fn decode(
    scenario: Scenario,
    mut bytes: &[u8],
    success: bool,
    stopped: bool,
    compile_error: bool,
) -> Report {
    let mut actual: Vec<Observation> = Vec::new();
    while actual.len() < scenario.count() {
        let Some(n) = bytes.iter().position(|b| *b == b'\n') else {
            break;
        };
        let Ok((case, step, record)) =
            serde_json::from_slice::<(Scenario, usize, Observation)>(&bytes[..n])
        else {
            break;
        };
        if case != scenario || step != actual.len() || !record.bounded() {
            break;
        }
        // A stale or spliced record cannot claim a different starting file.
        if actual.last().map_or_else(
            || record.before != scenario.initial(),
            |previous| previous.after != record.before,
        ) {
            break;
        }
        actual.push(record);
        bytes = &bytes[n + 1..];
    }
    let end = if stopped {
        End::Stopped
    } else if compile_error {
        End::CompileError
    } else if !success && bytes == b"!" && actual.len() < scenario.count() {
        End::Panic
    } else if success && bytes == b"." && actual.len() == scenario.count() {
        End::Complete
    } else {
        End::Incomplete
    };
    Report::new(scenario, actual, end)
}
