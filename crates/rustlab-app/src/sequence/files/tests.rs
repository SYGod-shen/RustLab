use super::execution::decode;
use super::protocol::{MAX_FILE, read_regular};
use super::*;
use Scenario::{Corrupt, ReadWrite};

fn normal() -> Vec<Observation> {
    let a = Snapshot::Bytes(r#"[{"title":"甲","done":true}]"#.as_bytes().to_vec());
    // Pretty output, changed property order and a defaulted false are valid.
    let ab = Snapshot::Bytes(
        r#"[ { "done":true, "title":"甲" }, {"title":"乙"} ]"#
            .as_bytes()
            .to_vec(),
    );
    let mut before = Snapshot::Missing;
    [Snapshot::Missing, a, ab.clone(), ab]
        .into_iter()
        .enumerate()
        .map(|(step, after)| Observation {
            returned: ReadWrite.expected(step),
            before: std::mem::replace(&mut before, after.clone()),
            after,
        })
        .collect()
}

fn record(scenario: Scenario, index: usize, observed: &Observation) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(&(scenario, index, observed)).unwrap();
    bytes.push(b'\n');
    bytes
}

#[test]
fn returning_the_right_tasks_is_not_proof_of_persistence() {
    let report = Report::new(ReadWrite, normal(), End::Complete);
    assert!(report.passed());
    assert_eq!(report.focus(), 3);
    let mut ops = normal();
    ops[0].after = Snapshot::Bytes(b"[]".to_vec());
    ops[1].after = Snapshot::Missing;
    ops[2].returned.as_mut().unwrap().reverse();
    if let Snapshot::Bytes(bytes) = &mut ops[3].after {
        bytes.push(b'\n');
    }
    let report = Report::new(ReadWrite, ops, End::Complete);
    assert_eq!(report.first, Some(0));
    assert_eq!(report.focus(), 0);
    assert_eq!(
        report
            .differences
            .iter()
            .map(|d| (d.returned, d.file))
            .collect::<Vec<_>>(),
        [(false, true), (false, true), (true, false), (false, true)]
    );
}

#[test]
fn check_order_flags_missing_and_invalid_contents() {
    for raw in [
        r#"[{"title":"乙"},{"title":"甲","done":true}]"#,
        r#"[{"title":"甲"},{"title":"乙"}]"#,
        r#"[{"title":"甲","done":true}]"#,
        r#"[{"title":"甲","done":true},{"title":"乙","done":2}]"#,
        "{坏文件",
    ] {
        let mut ops = normal();
        ops[2].after = Snapshot::Bytes(raw.as_bytes().to_vec());
        let report = Report::new(ReadWrite, ops, End::Complete);
        assert_eq!(report.first, Some(2));
        assert!(report.differences[2].file && !report.differences[2].returned);
    }
}

#[test]
fn invalid_data_and_original_bytes_are_independent() {
    let observe = |kind: &str, after| {
        let call = Observation {
            returned: Err(kind.into()),
            before: Corrupt.initial(),
            after,
        };
        let mut data = record(Corrupt, 0, &call);
        data.push(b'.');
        decode(Corrupt, &data, true, false, false)
    };
    assert!(observe("InvalidData", Corrupt.initial()).passed());
    let report = observe("PermissionDenied", Corrupt.initial());
    assert!(report.differences[0].returned && !report.differences[0].file);
    for bad in [
        Snapshot::Missing,
        Snapshot::Bytes("{错文件".as_bytes().to_vec()),
        Snapshot::Bytes(vec![0xff]),
        Snapshot::Unreadable("读取失败".into()),
    ] {
        let report = observe("InvalidData", bad);
        assert!(!report.passed());
        assert!(report.differences[0].file && !report.differences[0].returned);
    }
}

#[test]
fn incomplete_malformed_or_cancelled_records_do_not_pass() {
    let ops = normal();
    let mut data = Vec::new();
    let mut ends = vec![];
    for (i, op) in ops.iter().enumerate() {
        data.extend(record(ReadWrite, i, op));
        ends.push(data.len());
    }
    data.push(b'.');
    for n in 0..data.len() {
        let report = decode(ReadWrite, &data[..n], true, false, false);
        assert_eq!(report.end, End::Incomplete);
        assert_eq!(
            report.actual.len(),
            ends.iter().filter(|&&end| end <= n).count()
        );
        assert!(!report.passed());
    }
    assert!(decode(ReadWrite, &data, true, false, false).passed());
    assert!(!decode(ReadWrite, &data, false, false, false).passed());
    assert_eq!(
        decode(ReadWrite, &data, true, true, false).end,
        End::Stopped
    );
    assert_eq!(
        decode(ReadWrite, b"", false, false, true).end,
        End::CompileError
    );
    assert!(decode(Corrupt, &data, true, false, false).actual.is_empty());
    data.push(b'!');
    assert!(!decode(ReadWrite, &data, true, false, false).passed());
    let mut panic = record(ReadWrite, 0, &ops[0]);
    panic.push(b'!');
    let report = decode(ReadWrite, &panic, false, false, false);
    assert_eq!(report.end, End::Panic);
    assert_eq!(report.focus(), 1);
    assert_eq!(report.missing(1), "执行异常 · panic");
    assert_eq!(report.missing(2), "未执行");
    assert_eq!(
        decode(ReadWrite, &panic, true, false, false).end,
        End::Incomplete
    );
    let mut gap = record(ReadWrite, 0, &ops[0]);
    gap.extend(record(ReadWrite, 1, &ops[2]));
    assert_eq!(decode(ReadWrite, &gap, true, false, false).actual.len(), 1);
    assert!(
        decode(
            ReadWrite,
            &record(ReadWrite, 1, &ops[0]),
            true,
            false,
            false
        )
        .actual
        .is_empty()
    );
}

#[test]
fn pending_projects_never_reuse_task_data_or_previous_records() -> anyhow::Result<()> {
    let home = tempfile::tempdir()?;
    let original = home.path().join("taskflow.json");
    std::fs::write(&original, "保留")?;
    let sources = crate::Files::from([
        (crate::MAIN.into(), "fn main() {}".into()),
        ("Cargo.toml".into(), "[package]".into()),
        ("taskflow.json".into(), "旧内容".into()),
        (protocol::OUTPUT.into(), "旧记录".into()),
    ]);
    let first = Pending::prepare(home.path(), &sources, ReadWrite)?;
    let second = Pending::prepare(home.path(), &sources, Corrupt)?;
    assert_ne!(first.dir.path(), second.dir.path());
    for (run, case) in [(first, ReadWrite), (second, Corrupt)] {
        let path = run.dir.path().to_path_buf();
        assert_eq!(
            std::fs::read(path.join(protocol::INPUT))?,
            serde_json::to_vec(&case)?
        );
        assert!(!path.join("taskflow.json").exists());
        assert!(!path.join(protocol::OUTPUT).exists());
        assert_eq!(run.finish(true, false, false).end, End::Incomplete);
        assert!(!path.exists());
    }
    assert_eq!(std::fs::read_to_string(&original)?, "保留");
    Ok(())
}

#[test]
fn observation_does_not_follow_a_substituted_file() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("taskflow.json");
    assert_eq!(read_regular(&path, MAX_FILE)?, Snapshot::Missing);
    std::fs::write(&path, vec![0xff; MAX_FILE + 1])?;
    assert!(read_regular(&path, MAX_FILE).is_err());
    let dir = tmp.path().join("folder");
    std::fs::create_dir(&dir)?;
    assert!(read_regular(&dir, MAX_FILE).is_err());
    let hard_link = tmp.path().join("hard-link.json");
    std::fs::hard_link(&path, &hard_link)?;
    assert!(read_regular(&hard_link, MAX_FILE + 1).is_err());
    let clean = tmp.path().join("normal.json");
    std::fs::write(&clean, "[]")?;
    assert_eq!(
        read_regular(&clean, MAX_FILE)?,
        Snapshot::Bytes(b"[]".to_vec())
    );
    let linked = tmp.path().join("link.json");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&clean, &linked)?;
    #[cfg(windows)]
    if let Err(e) = std::os::windows::fs::symlink_file(&clean, &linked) {
        // Creating symlinks requires developer mode on some Windows hosts.
        if e.raw_os_error() == Some(1314) {
            return Ok(());
        }
        return Err(e.into());
    }
    assert!(read_regular(&linked, MAX_FILE + 1).is_err());
    Ok(())
}
