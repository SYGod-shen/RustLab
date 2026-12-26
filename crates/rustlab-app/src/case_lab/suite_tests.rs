use super::*;
use batch::Status::*;
use book::KeyId;

fn input(title: &str, key: &str, expected: bool) -> Case {
    Case {
        title: title.into(),
        key: key.into(),
        expected,
    }
}

fn seed(a: &mut App, name: &str, case: Case) -> Result<KeyId> {
    a.run.lab.book.save(&a.db.root, None, name, case)
}
fn statuses(a: &App) -> Vec<batch::Status> {
    a.run.lab.batch.rows.iter().map(|r| r.status()).collect()
}

#[test]
fn legacy_file_is_backed_up_once_and_name_order_and_draft_survive() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let tests = root.join("self-tests");
    fs::create_dir(&tests).unwrap();
    let path = tests.join("07-08.json");
    let old = serde_json::json!({
        "rule":1,"saved":{"name":"原用例","case":{"title":"阅读 Rust 书籍","key":"rust","expected":true}},
        "draft":{"title":"写周报","key":"周","expected":null,"line":"assert!(matches(","name":"未写完"}
    });
    let bytes = serde_json::to_vec_pretty(&old).unwrap();
    fs::write(&path, &bytes).unwrap();
    let mut book = Book::load(root);
    assert!(book.error.is_none());
    assert_eq!(book.data.saved[0].name, "原用例");
    let id = book.data.saved[0].id;
    assert_eq!(book.data.draft.line.as_deref(), Some("assert!(matches("));
    book.flush(root).unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "passive loading never rewrites a v1 file"
    );
    book.rename(root, id, "迁移成功").unwrap();
    let b = book
        .save(root, None, "去空白", input("RustLab", "\tRuSt\t", true))
        .unwrap();
    let c = book
        .save(root, None, "空输入", input("", "", true))
        .unwrap();
    assert!(book.rename(root, b, " 空输入 ").is_err());
    assert!(
        book.save(root, None, "空输入", input("other", "", true))
            .is_err()
    );
    assert!(book.error.is_none());
    book.move_by(root, c, -1).unwrap();
    let mut reverted = Book::load(root);
    let ids = |book: &Book| book.data.saved.iter().map(|v| v.id).collect::<Vec<_>>();
    assert_eq!(ids(&reverted), [id, c, b]);
    assert_eq!(reverted.data.draft.line, book.data.draft.line);
    assert_eq!(reverted.data.item(id).unwrap().name, "迁移成功");
    reverted.remove(root, c).unwrap();
    assert_eq!(reverted.data.editing, None);
    let new = reverted
        .save(root, None, "空输入", input("", "", true))
        .unwrap();
    assert_ne!(new, c);
    let backups = fs::read_dir(&tests)
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("07-08-before-v2-")
        })
        .collect::<Vec<_>>();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read(backups[0].path()).unwrap(), bytes);
    assert_eq!(Book::load(root).data, reverted.data);
}

#[test]
fn review_only_and_ambiguous_files_never_run_or_overwrite() -> Result<()> {
    let mut a = trial("case-review")?;
    assert!(a.start(Action::Batch).is_err());
    seed(&mut a, "旧规则", input("", "", true))?;
    a.run.lab.book.data.saved[0].rule = 0;
    a.persist()?;
    assert!(a.start(Action::Batch).is_err());
    assert!(a.run.job.is_none());
    let root = &a.db.root;
    let path = root.join("self-tests/07-08.json");
    let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    let first = doc["saved"][0].clone();
    doc["saved"].as_array_mut().unwrap().push(first);
    let invalid = serde_json::to_vec_pretty(&doc)?;
    fs::write(&path, &invalid)?;
    let mut bad = Book::load(root);
    assert!(bad.error.is_some() && bad.data.saved.is_empty());
    bad.data.draft.line = Some("assert!(".into());
    bad.flush(root)?;
    assert!(bad.copy.as_ref().unwrap().exists());
    assert_eq!(fs::read(&path)?, invalid);
    close(a)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn all_three_samples_and_a_combined_counterexample_are_real_and_independent() -> Result<()> {
    let mut a = trial("case-all-samples")?;
    let before = grades(&a)?;
    for (case, hits) in [
        (input("阅读 Rust 书籍", "rust", true), [true, false, false]),
        (input("RustLab", "\tRuSt\t", true), [false, true, false]),
        (input("", "", true), [false, false, true]),
        (
            input("阅读 Rust 书籍", "\tRuSt\t", true),
            [true, true, false],
        ),
        (input("", "\u{3000}", true), [false, true, true]),
        (input("读 Rust", "Go", false), [false; 3]),
        (input("读 Rust", "", true), [false; 3]),
    ] {
        a.run.lab.book.data.draft.line = Some(case.assertion());
        assert!(perform(&mut a, Action::CheckCase)?, "{}", a.run.log);
        assert_eq!(checked(&a).hits(), hits, "{case:?} {}", a.run.log);
        for (i, label) in ["样本 A", "样本 B", "样本 C"].iter().enumerate() {
            assert_eq!(a.run.log.contains(label), hits[i], "{}", a.run.log);
        }
    }
    a.run.lab.book.data.draft.use_case(input("", "", false));
    assert!(!perform(&mut a, Action::CheckCase)?);
    assert_eq!(checked(&a), Outcome::WrongExpectation(true));
    assert!(!a.run.log.contains("样本"));
    assert_eq!(grades(&a)?, before);
    close(a)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn batch_checks_valid_rows_in_order_skips_drafts_and_stale_rules_and_preserves_grades() -> Result<()>
{
    let mut a = trial("batch-valid")?;
    a.current_progress().failures = 2;
    let before = grades(&a)?;
    let b = seed(&mut a, "两端有 Tab", input("RustLab", "\tRust\t", true))?;
    let ab = seed(
        &mut a,
        "标题中间",
        input("阅读 Rust 书籍", "\tRuSt\t", true),
    )?;
    let c = seed(&mut a, "空标题", input("", "", true))?;
    let bad = seed(&mut a, "外部写反", input("不得执行", "不得", false))?;
    let legacy = seed(&mut a, "过期规则", input("旧规则不得执行", "旧", true))?;
    a.run.lab.book.data.saved.last_mut().unwrap().rule = 0;
    a.run.lab.book.data.draft.line = Some("assert!(matches(".into());
    a.run.input = "输入框里的伪参数".into();
    a.run.args = "--ignored\n--skip\nrustlab_personal".into();
    let original = a.work.files[MAIN].clone();
    let noisy = original.replace(
        "    title.to_ascii_lowercase()",
        "    println!(\"调用一次={title}\");\n    title.to_ascii_lowercase()",
    ) + "\n#[test]\nfn unrelated(){panic!(\"别的测试被运行了\");}\n";
    edit(&mut a, noisy.clone());
    assert!(!perform(&mut a, Action::Batch)?, "{}", a.run.log);
    let batch = &a.run.lab.batch;
    assert_eq!(
        statuses(&a),
        [Passed, Failed, Passed, Wrong, Review],
        "{}\n{}",
        batch.reference_log,
        batch.personal_log
    );
    assert_eq!(a.run.lab.library.selected, Some(ab));
    assert_eq!(
        batch.row(b).unwrap().checked.unwrap().hits(),
        [false, true, false]
    );
    assert_eq!(
        batch.row(ab).unwrap().checked.unwrap().hits(),
        [true, true, false]
    );
    assert_eq!(
        batch.row(c).unwrap().checked.unwrap().hits(),
        [false, false, true]
    );
    assert_eq!(batch.row(bad).unwrap().target, None);
    assert_eq!(batch.row(legacy).unwrap().checked, None);
    assert!(batch.draft_note.contains("未完成"));
    assert!(
        batch.reference_log.contains("running 4 tests"),
        "{}",
        batch.reference_log
    );
    assert!(
        batch.personal_log.contains("running 3 tests")
            && batch.personal_log.contains("2 passed; 1 failed"),
        "{}",
        batch.personal_log
    );
    assert_eq!(batch.personal_log.matches("调用一次=").count(), 3);
    assert!(!batch.personal_log.contains("不得执行"));
    assert!(!batch.personal_log.contains("unrelated"));
    assert!(!batch.personal_log.contains("rustlab_acceptance"));
    assert!(batch.personal_log.find("case_001") < batch.personal_log.find("case_002"));
    assert!(batch.personal_log.find("case_002") < batch.personal_log.find("case_003"));
    assert_eq!(a.work.files[MAIN], noisy);
    assert_eq!(fs::read_to_string(a.work.dir.join(MAIN))?, noisy);
    a.run.lab.book.remove(&a.db.root, legacy)?;
    a.run.lab.book.remove(&a.db.root, bad)?;
    a.run.lab.book.move_by(&a.db.root, ab, -1)?;
    assert!(a.run.lab.batch.changed(&a.run.lab.book.data.saved));
    let fixed = a.lesson().solution.clone();
    edit(&mut a, fixed);
    a.persist()?;
    let root = a.db.root.clone();
    drop(a);
    let mut a = App::new(root)?;
    a.open_case_trial()?;
    assert!(a.run.lab.batch.rows.is_empty() && a.run.lab.library.proofs.is_empty());
    assert!(a.run.job.is_none());
    assert_eq!(
        a.run.lab.book.data.draft.line.as_deref(),
        Some("assert!(matches(")
    );
    assert!(perform(&mut a, Action::Batch)?, "{}", a.run.log);
    assert_eq!(statuses(&a), [Passed, Passed, Passed]);
    assert_eq!(a.run.lab.batch.rows[0].saved.id, ab);
    assert_eq!(grades(&a)?, before);
    assert!(!a.db.root.join("acceptance").exists());
    close(a)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn batch_panics_are_per_test_and_edits_stops_and_missing_records_never_pass() -> Result<()> {
    let mut a = trial("batch-issues")?;
    let before = grades(&a)?;
    seed(&mut a, "正常", input("RustLab", "RUST", true))?;
    seed(&mut a, "异常", input("panic", "", true))?;
    seed(&mut a, "末项", input("", "", true))?;
    let noisy = r#"fn main(){}
fn matches(title:&str,_:&str)->bool {
    if title=="panic" {panic!("有问题");}
    true
}"#;
    edit(&mut a, noisy);
    let ctx = Context::default();
    a.start(Action::Batch)?;
    assert!(a.start(Action::TryCase).is_err());
    let fixed = a.lesson().solution.clone();
    edit(&mut a, fixed);
    let wait = |a: &mut App, stop_at: Option<&str>| -> Result<()> {
        let start = Instant::now();
        while a.run.job.is_some() {
            ensure!(start.elapsed().as_secs() < 80, "{}", a.run.log);
            a.poll(&ctx);
            if stop_at.is_some_and(|s| a.run.log.contains(s)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    };
    wait(&mut a, None)?;
    assert_eq!(statuses(&a), [Passed, Problem, Passed], "{}", a.run.log);
    assert_eq!(a.run.lab.batch.rows[1].personal, Some(Outcome::Panicked));
    assert_ne!(a.run.lab.batch.sources, a.work.files);
    assert_eq!(a.run.lab.batch.sources[MAIN], noisy);
    edit(
        &mut a,
        "fn main(){let x:bool = 42;}\nfn matches(_: &str,_:&str)->bool {true}",
    );
    assert!(!perform(&mut a, Action::Batch)?);
    assert!(
        a.run
            .lab
            .batch
            .rows
            .iter()
            .all(|r| r.personal == Some(Outcome::CompileError))
    );
    assert!(a.run.diagnostics.iter().any(|p| p.code == "E0308"));
    edit(
        &mut a,
        r#"fn main(){} fn matches(_: &str,_:&str)->bool {println!("test result: ok. 3 passed");std::process::exit(0)}"#,
    );
    assert!(!perform(&mut a, Action::Batch)?);
    assert!(
        a.run
            .lab
            .batch
            .rows
            .iter()
            .all(|r| r.personal == Some(Outcome::NoRecord))
    );
    edit(
        &mut a,
        r#"fn main(){} fn matches(_: &str,_:&str)->bool{println!("batch-start");loop {std::thread::sleep(std::time::Duration::from_millis(100));}}"#,
    );
    a.start(Action::Batch)?;
    wait(&mut a, Some("batch-start"))?;
    assert!(a.run.log.contains("batch-start"));
    a.stop_job();
    wait(&mut a, None)?;
    assert_eq!(a.run.result, None);
    assert!(
        a.run
            .lab
            .batch
            .rows
            .iter()
            .all(|r| r.personal == Some(Outcome::Stopped))
    );
    a.start(Action::Batch)?;
    a.stop_job();
    wait(&mut a, None)?;
    assert!(a.run.lab.batch.personal_log.is_empty());
    assert!(
        a.run
            .lab
            .batch
            .rows
            .iter()
            .all(|r| r.checked == Some(Outcome::Stopped))
    );
    assert_eq!(grades(&a)?, before);
    close(a)
}
