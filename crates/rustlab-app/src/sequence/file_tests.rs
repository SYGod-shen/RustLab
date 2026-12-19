use super::*;
use crate::tests::{app, close, perform};
use files::{Scenario::*, Snapshot};

fn trial(label: &str) -> Result<App> {
    let mut a = app(label)?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    a.load_lesson(FILE_LESSON, Mode::Task)?;
    a.open_sequence();
    Ok(a)
}

fn draft(a: &mut App, code: &str) {
    a.work.files.insert(MAIN.into(), code.into());
    a.work.dirty = true;
}

fn report(a: &App) -> &files::Report {
    &a.run
        .sequence
        .file_record()
        .expect("missing 05-10 observation")
        .report
}

#[test]
fn file_demo_only_seeds_a_fresh_profile_and_keeps_later_edits() -> Result<()> {
    let mut a = app("示范草稿")?;
    a.state.rust_analyzer = Some(false);
    a.open_file_trial()?;
    assert!(a.work.files[MAIN].contains("if tasks.len() == 1"));
    assert!(a.work.files[MAIN].contains("let _ = fs::write"));
    assert!(a.run.job.is_none());
    let user = "// 重新打开后仍要保留\nfn main() {}";
    draft(&mut a, user);
    a.persist()?;
    let home = a.db.root.clone();
    drop(a);
    let mut reopened = App::new(home)?;
    reopened.open_file_trial()?;
    assert_eq!(reopened.work.files[MAIN], user);
    assert!(reopened.sequence_visible() && reopened.run.job.is_none());
    close(reopened)
}

#[test]
#[ignore = "real 05-10 sync and file observations"]
fn real_file_sequence_does_not_touch_the_project_file_or_grades() -> Result<()> {
    let mut a = trial("读写清单")?;
    let path = a.work.dir.join("taskflow.json");
    fs::write(&path, "练习文件 · 不能覆盖")?;
    let reference = a.lesson().solution.clone();
    let recent = a.state.recent.clone();
    let snapshots = a.db.history("05-10")?;
    let call = reference.replace(
        "let mut tasks: Vec<Task>",
        r#"println!("调用 sync");
    let mut tasks: Vec<Task>"#,
    );
    draft(&mut a, &format!("#![forbid(unsafe_code)]\n{call}"));
    let manifest = fs::read_to_string(a.work.dir.join("Cargo.toml"))?;
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    let r = report(&a);
    assert_eq!(a.run.log.matches("调用 sync").count(), 4);
    assert_eq!(r.actual.len(), 4);
    assert_eq!(r.actual[0].after, Snapshot::Missing);
    assert_eq!(r.actual[3].returned, ReadWrite.expected(3));
    assert_eq!(r.actual[3].after, r.actual[2].after);
    a.run.sequence.verify_step(3, true);
    a.run.sequence.select_file(Corrupt);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert_eq!(a.run.log.matches("调用 sync").count(), 1);
    let obs = &report(&a).actual[0];
    assert_eq!(obs.after, Corrupt.initial());
    assert_eq!(obs.returned, Err("InvalidData".into()));
    a.run.sequence.verify_step(0, true);
    assert_eq!(fs::read_to_string(path)?, "练习文件 · 不能覆盖");
    assert_eq!(fs::read_to_string(a.work.dir.join("Cargo.toml"))?, manifest);
    assert!(!a.work.dir.join("observer").exists());
    assert_eq!(a.state.recent, recent);
    assert_eq!(a.total(), 0);
    assert_eq!(a.db.history("05-10")?, snapshots);
    // The original end-of-stage test still owns a pass. Failure in the
    // optional damage scenario cannot revoke it or enqueue another review.
    assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
    assert!(a.prog(FILE_LESSON).passed);
    let passed = a.db.history("05-10")?;
    let rewrite = reference.replace(
        ".map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?",
        ".map_err(|e| { let _ = fs::write(path, b\"[]\"); io::Error::new(io::ErrorKind::InvalidData, e) })?",
    );
    draft(&mut a, &rewrite);
    assert!(!perform(&mut a, Action::Sequence)?);
    let d = report(&a).differences[0];
    assert!(!d.returned && d.file);
    assert_eq!(a.db.history("05-10")?, passed);
    assert!(a.db.load()?.lessons["05-10"].passed);
    assert_eq!(a.prog(FILE_LESSON).failures, 0);
    assert!(a.state.practices.is_empty());
    assert_eq!(a.total(), 1);
    close(a)
}

#[test]
#[ignore = "real compiler, panic, incomplete record, cancellation and fresh rerun"]
fn interrupted_file_sequence_never_counts_unobserved_steps() -> Result<()> {
    let mut a = trial("中断读写")?;
    let solution = a.lesson().solution.clone();
    let recent = a.state.recent.clone();
    a.current_progress().failures = 2;
    a.current_progress().note = "保留笔记".into();
    let during_append = |snippet: &str| solution.replace("tasks.push(task);", snippet);
    draft(&mut a, &during_append("tasks.push(123);"));
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(report(&a).end, End::CompileError);
    assert_eq!(a.run.tab, 1);
    assert!(a.run.diagnostics.iter().any(|p| p.code == "E0308"));
    draft(&mut a, &during_append(r#"panic!("停止写入");"#));
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(report(&a).end, End::Panic, "{}", a.run.log);
    assert_eq!(report(&a).actual.len(), 1);
    assert_eq!(report(&a).focus(), 1);
    assert_eq!(report(&a).missing(2), "未执行");
    draft(
        &mut a,
        &during_append(
            r#"println!("test rustlab_sequence::observe ... ok"); std::process::exit(0);"#,
        ),
    );
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(report(&a).actual.len(), 1);
    assert_eq!(report(&a).end, End::Incomplete);
    draft(
        &mut a,
        &during_append(
            r#"println!("准备写入 {}", task.title); std::thread::sleep(std::time::Duration::from_secs(60)); tasks.push(task);"#,
        ),
    );
    a.start(Action::Sequence)?;
    let dir = a.run.sequence.pending.as_ref().unwrap().dir().to_owned();
    let ctx = Context::default();
    let start = Instant::now();
    while a.run.job.is_some() && !a.run.log.contains("准备写入 甲") {
        ensure!(start.elapsed().as_secs() < 55, "{}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(a.run.job.is_some(), "{}", a.run.log);
    assert!(a.load_lesson(LESSON, Mode::Task).is_err());
    a.run.sequence.select_file(Corrupt);
    assert_eq!(a.run.sequence.file_scene, Some(ReadWrite));
    draft(&mut a, &solution);
    a.stop_job();
    while a.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 75, "停止超时");
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(!dir.exists());
    assert!(a.run.result.is_none());
    assert!(a.run.sequence.stale(&a.work.files));
    assert_eq!(report(&a).end, End::Stopped);
    assert_eq!(report(&a).actual.len(), 1);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert!(!a.run.sequence.stale(&a.work.files));
    a.run.sequence.verify_step(3, true);
    assert_eq!(a.state.recent, recent);
    assert_eq!(a.db.load()?.lessons["05-10"].note, "保留笔记");
    assert_eq!(a.prog(FILE_LESSON).failures, 2);
    assert_eq!(a.total(), 0);
    a.load_lesson(LESSON, Mode::Task)?;
    assert!(a.run.sequence.file_scene.is_none());
    assert!(a.run.sequence.record().is_none());
    close(a)
}
