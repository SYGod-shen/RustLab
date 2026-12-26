use super::*;
use crate::tests::{app, close, perform};
use model::{Op, Titles};

const ALL: Action = Action::Regression { selected: false };
const SINGLE: Action = Action::Regression { selected: true };

fn scenes() -> [Scenario; 3] {
    let [repeat, first] = presets();
    let mut last = first.clone();
    last.name = "先删除末项".into();
    last.steps[0] = Op::Delete(2);
    [last, first, repeat]
}

fn example(label: &str) -> Result<App> {
    let mut a = app(label)?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    a.open_sequence_trial()?;
    Ok(a)
}

fn save(a: &mut App, scene: &Scenario) -> Result<u64> {
    let lib = &mut a.run.sequence.regression;
    let mut data = lib.book.data.clone();
    let id = data.put(data.draft(scene), None)?;
    lib.book.commit(&a.db.root, data)?;
    lib.select(Some(id), 1.);
    Ok(id)
}

fn source(a: &mut App, code: &str) {
    a.work.files.insert(MAIN.into(), code.into());
    a.work.dirty = true;
}

fn run(a: &App) -> &Batch {
    &a.run.sequence.regression.batch
}

fn statuses(a: &App) -> Vec<Status> {
    run(a).rows.iter().map(|r| r.status).collect()
}

#[test]
#[ignore = "real 04-10 programs, original eight checks, and saved tests before and after repair"]
fn regression_real_order_repeat_repair_and_independent_grades() -> Result<()> {
    let mut a = example("回归·首项与末项")?;
    let broken = a.work.files[MAIN].clone();
    let fixed = broken
        .replace("v.swap_remove(i)", "v.remove(i)")
        .replace("t.1 = !t.1", "t.1 = true");
    let snapshots = a.db.history("04-10")?;
    let recent = a.state.recent.clone();
    a.current_progress().failures = 2;
    a.current_progress().note = "回归练习".into();
    let [last, first, repeat] = scenes();
    a.run.sequence.book.scenarios.push(last.clone());
    a.run.sequence.choose(2);
    save(&mut a, &last)?;
    save(&mut a, &first)?;
    save(&mut a, &repeat)?;
    let frozen = fs::read(a.db.root.join(book::PATH))?;
    let marked = broken.replace(
        "match cmd",
        r#"println!("执行一次 · test result: ok"); match cmd"#,
    ) + "\n#[test]\nfn unrelated() { panic!(\"不应执行其他测试\") }\n";
    source(&mut a, &marked);
    assert!(!perform(&mut a, ALL)?, "{}", a.run.log);
    assert_eq!(
        statuses(&a),
        [Status::Passed, Status::Failed, Status::Failed],
        "{}",
        a.run.log
    );
    assert_eq!(a.run.log.matches("执行一次").count(), 6, "{}", a.run.log);
    assert!(!a.run.log.contains("不应执行其他测试"));
    assert_eq!(run(&a).rows[0].actual.len(), 2);
    let order = &run(&a).rows[1];
    assert_eq!(order.actual.len(), 1);
    assert_eq!(order.actual[0].returned, 2);
    let diff = order.actual[0].compare(&order.test.expected[0]);
    assert!(!diff.length && !diff.status && diff.titles == Titles::Reordered);
    assert_eq!(
        order.actual[0].items,
        [("丙".into(), false), ("乙".into(), false)]
    );
    assert_eq!(
        order.test.expected[0],
        [("乙".into(), false), ("丙".into(), false)]
    );
    let toggle = &run(&a).rows[2];
    assert_eq!(toggle.focus(), 2);
    assert!(toggle.actual[2].compare(&toggle.test.expected[2]).status);
    assert_eq!(a.run.sequence.regression.selected, Some(order.test.id));
    assert_eq!(a.run.sequence.current(), &last);
    assert!(!a.db.root.join("acceptance").exists());
    assert_eq!(a.db.history("04-10")?, snapshots);
    assert_eq!(a.db.load()?.lessons["04-10"].note, "回归练习");
    assert_eq!(a.prog(LESSON).failures, 2);
    assert_eq!(a.total(), 0);
    assert_eq!(a.state.recent, recent);
    assert!(a.state.practices.is_empty());
    assert_eq!(a.work.files[MAIN], marked);
    assert!(!perform(&mut a, SINGLE)?);
    assert_eq!(statuses(&a), [Status::Failed]);
    assert_eq!(a.run.log.matches("执行一次").count(), 1);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    a.run.sequence.verify_step(1, true);
    a.run.sequence.choose(1);
    assert!(!perform(&mut a, Action::Sequence)?);
    let report = &a.run.sequence.record().unwrap().report;
    assert_eq!(report.actual.len(), 2); // continuous playback still runs past the mismatch
    assert_eq!(report.actual[1].items[0], ("丙".into(), true));
    let raw = a.run.sequence.record().unwrap().raw.clone();
    source(&mut a, &fixed);
    assert_ne!(run(&a).sources, a.work.files);
    assert!(perform(&mut a, ALL)?, "{}", a.run.log);
    assert_eq!(statuses(&a), [Status::Passed; 3]);
    assert_eq!(a.run.sequence.record().unwrap().raw, raw);
    assert!(a.run.sequence.stale(&a.work.files));
    assert_eq!(fs::read(a.db.root.join(book::PATH))?, frozen);
    assert_eq!(a.db.history("04-10")?, snapshots);
    assert_eq!(a.prog(LESSON).failures, 2);
    assert_eq!(a.total(), 0);
    source(&mut a, &broken);
    assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
    assert_eq!(a.run.cases, vec![Verdict::Passed; 8]);
    let graded = a.db.history("04-10")?;
    assert!(!perform(&mut a, ALL)?);
    assert_eq!(a.db.history("04-10")?, graded);
    assert!(a.prog(LESSON).passed && a.prog(LESSON).failures == 0);
    assert_eq!(a.total(), 1);
    assert!(a.state.practices.is_empty());
    close(a)
}

fn odd_inputs() -> Scenario {
    let value = "读 \"书\"\\\0\n\t\u{202e} 🦀\"); panic!(\"oops\"); //";
    Scenario {
        name: "空白、重复与越界".into(),
        initial: vec![(value.into(), false), (value.into(), true)],
        steps: vec![
            Op::Delete(usize::MAX),
            Op::Finish(999),
            Op::Add(String::new()),
            Op::Delete(1),
            Op::Finish(0),
            Op::Finish(0),
            Op::Add(value.into()),
            Op::Delete(2),
            Op::Delete(1),
            Op::Delete(0),
            Op::Delete(0),
            Op::Add(" 甲 ".into()),
        ],
    }
}

#[test]
#[ignore = "compiles both the preview function and Cargo harness including escaped boundary data"]
fn regression_real_export_and_boundary_inputs() -> Result<()> {
    let mut a = example("回归·转义")?;
    let reference = a.lesson().solution.clone();
    let mut text = reference.clone();
    for scene in scenes().into_iter().chain([odd_inputs()]) {
        save(&mut a, &scene)?;
        let code = a.run.sequence.regression.picked().unwrap().code(&text);
        assert_eq!(code.matches("let len = apply(").count(), scene.steps.len());
        assert_eq!(code.matches("assert_eq!(").count(), scene.steps.len() * 2);
        text.push('\n');
        text.push_str(&code);
    }
    assert!(
        a.run
            .sequence
            .regression
            .picked()
            .unwrap()
            .code(&text)
            .contains("rustlab_0410_0004_2()")
    );
    source(&mut a, &reference);
    assert!(perform(&mut a, ALL)?, "{}", a.run.log);
    assert_eq!(statuses(&a), [Status::Passed; 4]);
    let items = &run(&a).rows[3].actual;
    assert!(items[9].items.is_empty());
    assert_eq!(items[11].items[0].0, " 甲 ");
    // This independent copy executes exactly what the clipboard supplies,
    // with no observer, grading code or extra imports.
    let project = tempfile::tempdir_in(&a.db.root)?;
    store::write_files(project.path(), &a.lesson().project(&text))?;
    let output = std::process::Command::new("cargo")
        .args(["test", "--offline", "--bins"])
        .current_dir(project.path())
        .output()?;
    let log = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{log}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(log.contains("4 passed"), "{log}");
    drop(project);
    close(a)
}

#[test]
fn regression_snapshot_integrity_tampering_and_sidecar_recovery() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let home = dir.path();
    let mut book = Book::load(home);
    let mut data = book.data.clone();
    let [last, first, _] = scenes();
    let id = data.put(data.draft(&last), None)?;
    book.commit(home, data.clone())?;
    let file = home.join(book::PATH);
    let raw = fs::read(&file)?;
    assert!(!String::from_utf8_lossy(&raw).contains("src/main.rs"));
    let mut forged = data.clone();
    forged.tests[0].expected[0].swap(0, 1);
    assert!(book.commit(home, forged.clone()).is_err());
    assert_eq!(fs::read(&file)?, raw);
    assert_eq!(book.data, data);
    fs::write(&file, serde_json::to_vec(&forged)?)?;
    assert!(Book::load(home).error.is_some());
    let mut bad_name = data.clone();
    bad_name.tests[0].name = "\n".into();
    assert!(bad_name.validate().is_err());
    let mut duplicate = data.clone();
    duplicate.tests.push(duplicate.tests[0].clone());
    assert!(duplicate.validate().is_err());
    let mut newer = data.clone();
    newer.put(newer.draft(&first), None)?;
    assert!(book.commit(home, newer.clone()).is_err());
    assert_eq!(book.data.get(id), data.get(id));
    assert_eq!(fs::read(&file)?, serde_json::to_vec(&forged)?);
    let copy = newer.copy_to(home)?;
    assert_eq!(
        serde_json::from_slice::<book::Notebook>(&fs::read(copy)?)?,
        newer
    );
    for value in ["", "{", r#"{"format":5,"next_id":1,"tests":[]}"#] {
        fs::write(&file, value)?;
        let mut book = Book::load(home);
        assert!(book.error.is_some());
        assert!(book.commit(home, data.clone()).is_err());
        assert_eq!(fs::read_to_string(&file)?, value);
    }
    fs::write(&file, &raw)?;
    fs::hard_link(&file, home.join("linked.json"))?;
    assert!(Book::load(home).error.is_some());
    assert_eq!(fs::read(&file)?, raw);
    Ok(())
}

#[test]
fn regression_names_cannot_become_rust_or_cargo_arguments_and_review_is_skipped() -> Result<()> {
    let mut a = example("回归·版本")?;
    assert!(a.start(ALL).is_err());
    assert!(a.run.job.is_none());
    let [last, first, repeat] = scenes();
    let mut data = book::Notebook::default();
    let mut old = data.draft(&last);
    old.rule = RULE + 1;
    old.expected[0].swap(0, 1);
    let old_id = data.put(old, None)?;
    let mut named = data.draft(&first);
    named.name = "注入\"; ..\\ --ignored 乙 }".into();
    let id = data.put(named, None)?;
    let next = data.put(data.draft(&repeat), None)?;
    let function = data.get(id).unwrap().function();
    data.move_by(id, -1)?;
    assert_eq!(data.tests[0].function(), function);
    assert!(data.move_by(id, -1).is_err());
    let mut book = Book::load(&a.db.root);
    book.commit(&a.db.root, data.clone())?;
    let restored = Book::load(&a.db.root);
    assert_eq!(restored.data, data);
    let start = |only| Batch::begin(&a.db.root, &a.work.files, &data, only);
    assert!(start(Some(old_id)).is_err());
    let b = start(None)?;
    assert_eq!(
        b.targets(),
        ["rustlab_personal::case_001", "rustlab_personal::case_002"]
    );
    assert_eq!(b.rows[1].status, Status::Review);
    let code = fs::read_to_string(b.pending.as_ref().unwrap().path().join(MAIN))?;
    assert!(!code.contains("--ignored") && !code.contains("Delete(2)"));
    assert!(code.contains("fn case_001()") && code.contains("fn case_002()"));
    assert_eq!(start(Some(next))?.targets(), ["rustlab_personal::case_001"]);
    assert!(!b.changed(&data.tests));
    let mut new = data.clone();
    new.tests[0].name = "另一个名称".into();
    new.move_by(id, 1)?;
    assert!(!b.changed(&new.tests));
    new.put(new.draft(&repeat), Some(id))?;
    assert!(b.changed(&new.tests));
    drop(b);
    a.load_lesson(FILE_LESSON, Mode::Task)?;
    assert!(a.start(ALL).is_err());
    assert!(a.start(SINGLE).is_err());
    a.load_lesson(LESSON, Mode::Sample)?;
    assert!(!a.has_regressions());
    assert!(a.start(ALL).is_err());
    assert_eq!(a.total(), 0);
    close(a)
}

#[test]
fn regression_partial_zero_linked_oversized_and_contradictory_records_never_pass() -> Result<()> {
    use std::io::ErrorKind;
    let dir = tempfile::tempdir()?;
    let home = dir.path();
    let source = Files::from([(MAIN.into(), "fn main() {}".into())]);
    let test = Test::capture(1, &presets()[1]);
    let mut data = book::Notebook::default();
    data.put(test.clone(), None)?;
    let start = || Batch::begin(home, &source, &data, None);
    let check = |raw: &[u8], success, stopped, error| -> Result<Status> {
        let mut b = start()?;
        let root = b.pending.as_ref().unwrap().path().to_owned();
        fs::write(root.join("case_001.out"), raw)?;
        b.finish(success, stopped, false, error);
        assert!(!root.exists());
        Ok(b.rows[0].status)
    };
    let mut valid = vec![];
    for items in &test.expected {
        valid.push(b'=');
        wire::put(&mut valid, items.len())?;
        wire::put_items(&mut valid, items)?;
        valid.push(b';');
    }
    valid.push(b'.');
    assert_eq!(check(&valid, true, false, None)?, Status::Passed);
    assert_eq!(check(&valid, false, false, None)?, Status::Incomplete);
    assert_eq!(check(&valid, true, true, None)?, Status::Stopped);
    assert_eq!(
        check(&valid, true, false, Some(ErrorKind::TimedOut))?,
        Status::Timeout
    );
    assert_eq!(
        check(&valid, true, false, Some(ErrorKind::NotFound))?,
        Status::Interrupted
    );
    for n in 0..valid.len() {
        assert_ne!(check(&valid[..n], true, false, None)?, Status::Passed);
    }
    for invalid in [
        &b".!"[..],
        b"=!",
        b"x",
        b".",
        b"test result: ok",
        b"=;;;;;;;;",
    ] {
        assert_eq!(check(invalid, true, false, None)?, Status::Incomplete);
    }
    assert_eq!(check(b"!", false, false, None)?, Status::Panic);
    assert_eq!(check(b"!", true, false, None)?, Status::Incomplete);
    assert_eq!(
        check(&vec![0; wire::MAX_BYTES + 1], true, false, None)?,
        Status::Missing
    );
    let mut b = start()?;
    b.finish(true, false, false, None);
    assert_eq!(b.rows[0].status, Status::Missing);
    let mut b = start()?;
    let outside = home.join("outside");
    fs::write(&outside, &valid)?;
    fs::hard_link(
        &outside,
        b.pending.as_ref().unwrap().path().join("case_001.out"),
    )?;
    b.finish(true, false, false, None);
    assert_eq!(b.rows[0].status, Status::Missing);
    assert_eq!(fs::read(&outside)?, valid);
    Ok(())
}

#[test]
#[ignore = "real compiler diagnostics, panic isolation, missing results and cancellation"]
fn regression_real_panic_zero_tests_stop_stale_and_retry() -> Result<()> {
    let mut a = example("回归·中断")?;
    let reference = a.lesson().solution.clone();
    let [_, mut first, repeat] = scenes();
    first.steps.truncate(1);
    save(&mut a, &repeat)?;
    save(&mut a, &first)?;
    let raw = fs::read(a.db.root.join(book::PATH))?;
    let snapshots = a.db.history("04-10")?;
    source(
        &mut a,
        &reference.replace("t.1=true", r#"panic!("完成时异常")"#),
    );
    assert!(!perform(&mut a, ALL)?);
    assert_eq!(
        statuses(&a),
        [Status::Panic, Status::Passed],
        "{}",
        a.run.log
    );
    assert_eq!(run(&a).rows[0].actual.len(), 1);
    assert_eq!(run(&a).rows[0].focus(), 1);
    assert!(a.run.log.contains("完成时异常"));
    source(&mut a, &reference.replace("t.1=true", "t.1=123"));
    assert!(!perform(&mut a, ALL)?);
    assert_eq!(statuses(&a), [Status::Compile; 2], "{}", a.run.log);
    assert!(a.run.diagnostics.iter().any(|d| d.code == "E0308"));
    source(&mut a, &format!("#![cfg(not(test))]\n{reference}"));
    assert!(!perform(&mut a, ALL)?);
    assert!(a.run.log.contains("running 0 tests"), "{}", a.run.log);
    assert_eq!(statuses(&a), [Status::Missing; 2]);
    let exit = reference.replace(
        "t.1=true",
        r#"println!("test rustlab_personal::case_001 ... ok");std::process::exit(0)"#,
    );
    source(&mut a, &exit);
    assert!(!perform(&mut a, ALL)?);
    assert_eq!(
        statuses(&a),
        [Status::Incomplete, Status::Missing],
        "{}",
        a.run.log
    );
    source(
        &mut a,
        &reference.replace("match cmd", "if !v.is_empty() {return 41;} match cmd"),
    );
    assert!(!perform(&mut a, ALL)?);
    assert_eq!(statuses(&a), [Status::Failed; 2], "{}", a.run.log);
    let order = &run(&a).rows[1];
    assert!(order.actual[0].compare(&order.test.expected[0]).length);
    assert_eq!(order.actual[0].returned, 41);
    let wait = reference.replace("t.1=true",r#"let _=t;println!("暂停测试{}", 42);std::thread::sleep(std::time::Duration::from_secs(60))"#);
    source(&mut a, &wait);
    let ctx = egui::Context::default();
    let start = Instant::now();
    a.start(ALL)?;
    assert!(a.start(Action::Sequence).is_err() && a.start(ALL).is_err());
    assert!(a.load_lesson(FILE_LESSON, Mode::Task).is_err());
    while !a.run.log.contains("暂停测试42") {
        ensure!(
            a.run.job.is_some() && start.elapsed().as_secs() < 40,
            "{}",
            a.run.log
        );
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(12));
    }
    let root = run(&a).pending.as_ref().unwrap().path().to_owned();
    assert!(root.join("case_001.out").metadata()?.len() > 0);
    source(&mut a, &reference);
    a.stop_job();
    while a.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 50, "{}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(12));
    }
    assert!(!root.exists());
    assert_eq!(a.run.result, None);
    assert_eq!(statuses(&a), [Status::Stopped; 2]);
    assert_ne!(run(&a).sources, a.work.files);
    // Even a successful late reply belongs to the original source.
    a.start(ALL)?;
    source(&mut a, &wait);
    while a.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 70, "{}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(12));
    }
    assert_eq!(statuses(&a), [Status::Passed; 2]);
    assert_ne!(run(&a).sources, a.work.files);
    source(&mut a, &reference);
    assert!(perform(&mut a, ALL)?, "{}", a.run.log);
    assert_eq!(run(&a).sources, a.work.files);
    assert_eq!(fs::read(a.db.root.join(book::PATH))?, raw);
    assert_eq!(a.db.history("04-10")?, snapshots);
    assert!(!a.db.root.join("acceptance").exists());
    assert_eq!(a.total(), 0);
    assert_eq!(a.prog(LESSON).failures, 0);
    close(a)
}

#[test]
#[ignore = "real 64-case suite with maximum initial list, command count and multibyte titles"]
fn regression_real_full_batch_maximum_scene_and_review() -> Result<()> {
    let mut a = example("回归·满载")?;
    let solution = a.lesson().solution.clone();
    source(&mut a, &solution);
    let title = "🦀".repeat(model::MAX_TITLE);
    let big = Scenario {
        name: "最大清单".into(),
        initial: vec![(title.clone(), true); model::MAX_ITEMS],
        steps: vec![Op::Add(title); model::MAX_STEPS],
    };
    let mut data = book::Notebook::default();
    let scenes = scenes();
    for i in 0..63 {
        data.put(data.draft(&scenes[i % 3]), None)?;
    }
    let id = data.put(data.draft(&big), None)?;
    assert_eq!(id, 64);
    a.run
        .sequence
        .regression
        .book
        .commit(&a.db.root, data.clone())?;
    assert!(perform(&mut a, ALL)?, "{}", a.run.log);
    assert_eq!(statuses(&a), [Status::Passed; 64]);
    assert_eq!(run(&a).rows[63].actual.len(), 32);
    assert_eq!(run(&a).rows[63].actual[31].items.len(), 56);
    assert!(a.run.log.contains("64 passed"));
    let mut changed = data;
    changed.tests[1].rule += 1;
    a.run.sequence.regression.book.commit(&a.db.root, changed)?;
    assert!(!perform(&mut a, ALL)?);
    assert!(a.run.log.contains("63 passed"));
    assert_eq!(run(&a).rows[1].status, Status::Review);
    assert_eq!(run(&a).rows[1].target, None);
    assert_eq!(run(&a).rows[2].target.as_deref(), Some("case_002"));
    assert_eq!(a.total(), 0);
    close(a)
}
