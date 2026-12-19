// Compiled only in the disposable project. Always use one absolute path,
// including when learner code changes the process's working directory.
#[test]
fn observe() -> std::io::Result<()> {
    use super::Task;
    use protocol::{
        INPUT, MAX_FILE, MAX_RECORDS, OUTPUT, Observation, Scenario, Snapshot, read_regular,
    };
    use std::fs::File;
    use std::io::{Error, Write};
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

    let root = std::env::current_dir()?;
    if root.file_name() != std::path::Path::new(env!("CARGO_MANIFEST_DIR")).file_name() {
        return Err(Error::other("自测项目已变化，请重新运行"));
    }
    let Snapshot::Bytes(input) = read_regular(&root.join(INPUT), 64)? else {
        return Err(Error::other("缺少场景"));
    };
    let scenario: Scenario = serde_json::from_slice(&input)?;
    let mut output = File::create_new(root.join(OUTPUT))?;
    let dir = root.join("sample");
    std::fs::create_dir(&dir)?;
    let path = dir.join("taskflow.json");
    if let Snapshot::Bytes(raw) = scenario.initial() {
        File::create_new(&path)?.write_all(&raw)?;
    }
    let operations: &[Option<(&str, bool)>] = match scenario {
        Scenario::ReadWrite => &[None, Some(("甲", true)), Some(("乙", false)), None],
        Scenario::Corrupt => &[Some(("丙", false))],
    };
    let mut size = 0;
    for (step, op) in operations.iter().enumerate() {
        let before = read_regular(&path, MAX_FILE)?;
        let task = op.map(|(title, done)| Task {
            title: title.into(),
            done,
        });
        let returned = match catch_unwind(AssertUnwindSafe(|| super::sync(&path, task))) {
            Ok(Ok(tasks)) => Ok(tasks.into_iter().map(|t| (t.title, t.done)).collect()),
            Ok(Err(e)) => Err(format!("{:?}", e.kind())),
            Err(error) => {
                output.write_all(b"!")?;
                resume_unwind(error);
            }
        };
        let after =
            read_regular(&path, MAX_FILE).unwrap_or_else(|e| Snapshot::Unreadable(e.to_string()));
        let observed = Observation {
            returned,
            before,
            after,
        };
        if !observed.bounded() {
            return Err(Error::other("单步自测记录超过上限"));
        }
        let mut record = serde_json::to_vec(&(scenario, step, observed))?;
        record.push(b'\n');
        size += record.len();
        if size >= MAX_RECORDS {
            return Err(Error::other("自测记录超过 1 MiB"));
        }
        output.write_all(&record)?;
    }
    output.write_all(b".")
}
