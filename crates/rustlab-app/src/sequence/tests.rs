use super::*;
use crate::tests::{app, close, perform};
use model::{Observation, Op, Titles};

fn draft(a: &mut App, code: &str) {
    a.work.files.insert(MAIN.into(), code.into());
    a.work.dirty = true;
}

fn report(a: &App) -> &Report {
    &a.run.sequence.record().unwrap().report
}

fn trial(label: &str) -> Result<App> {
    let mut a = app(label)?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    a.load_lesson(LESSON, Mode::Task)?;
    a.open_sequence();
    Ok(a)
}

#[test]
fn expectation_is_independent_and_order_and_flags_are_separate() {
    let [twice, deletion] = presets();
    assert_eq!(twice.expected()[2], [("周报".into(), true)]);
    let expected = deletion.expected();
    assert_eq!(expected[0], [("乙".into(), false), ("丙".into(), false)]);
    let swapped = Observation {
        returned: 2,
        items: vec![("丙".into(), false), ("乙".into(), false)],
    };
    let diff = swapped.compare(&expected[0]);
    assert_eq!(diff.titles, Titles::Reordered);
    assert!(!diff.status && !diff.length);
    let mut done = swapped;
    done.items[0].1 = true;
    assert!(done.compare(&expected[1]).status);
    let wrong_length = Observation {
        returned: 0,
        items: expected[1].clone(),
    };
    let diff = wrong_length.compare(&expected[1]);
    assert!(diff.length && !diff.status && diff.titles == Titles::Same);
}

#[test]
#[ignore = "executes real 04-10 programs and verifies the original eight graded checks"]
fn real_counterexamples_are_never_graded_as_submissions() -> Result<()> {
    let mut a = trial("连续操作")?;
    let reference = a.lesson().solution.clone();
    let toggle = reference.replace("t.1=true", "t.1=!t.1");
    let swap = reference.replace("v.remove(i)", "v.swap_remove(i)");
    let recent = a.state.recent.clone();
    let snapshots = a.db.history("04-10")?;
    a.current_progress().failures = 2;
    a.current_progress().note = "保留".into();
    draft(&mut a, &toggle);
    assert!(!perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert_eq!(a.run.tab, TAB);
    assert_eq!(report(&a).first, Some(2), "{}", a.run.log);
    a.run.sequence.verify_step(2, false);
    assert_eq!(a.run.sequence.view.step, 2);
    let last = &report(&a).actual[2];
    assert_eq!(last.returned, 1);
    assert_eq!(last.items, [("周报".into(), false)]);
    assert_eq!(report(&a).before(2).unwrap(), &[("周报".into(), true)]);
    assert_eq!(fs::read_to_string(a.work.dir.join(MAIN))?, toggle);
    assert!(!a.run.sequence.stale(&a.work.files));
    draft(&mut a, &reference);
    assert!(a.run.sequence.stale(&a.work.files));
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert!(report(&a).passed());
    assert_eq!(report(&a).actual.len(), 3);
    assert!(!a.run.sequence.stale(&a.work.files));
    a.run.sequence.choose(1);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    draft(&mut a, &swap);
    assert!(!perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert_eq!(report(&a).first, Some(0));
    assert_eq!(
        report(&a).actual[1].items,
        [("丙".into(), true), ("乙".into(), false)]
    );
    assert_eq!(
        report(&a).expected[1],
        [("乙".into(), true), ("丙".into(), false)]
    );
    let mut last = presets()[1].clone();
    last.steps[0] = Op::Delete(2);
    a.run.sequence.book.scenarios.push(last);
    a.run.sequence.choose(2);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert_eq!(
        report(&a).actual[1].items,
        [("甲".into(), true), ("乙".into(), false)]
    );
    assert_eq!(a.total(), 0);
    assert!(a.state.practices.is_empty());
    assert_eq!(a.state.recent, recent);
    assert_eq!(a.prog(LESSON).failures, 2);
    assert_eq!(a.db.load()?.lessons["04-10"].note, "保留");
    assert_eq!(a.db.history("04-10")?, snapshots);
    for code in [
        toggle.as_str(),
        swap.as_str(),
        reference.as_str(),
        include_str!("trial.rs"),
    ] {
        draft(&mut a, code);
        assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
        assert_eq!(a.run.cases, vec![Verdict::Passed; 8]);
    }
    let before = a.db.history("04-10")?;
    draft(&mut a, &toggle);
    a.run.sequence.choose(0);
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(a.total(), 1);
    assert_eq!(a.prog(LESSON).failures, 0);
    assert_eq!(a.db.history("04-10")?, before);
    assert_eq!(a.state.recent, recent);
    close(a)
}

#[test]
#[ignore = "real compiler, interrupted execution and non-ASCII sequence data"]
fn real_input_once_panic_compile_stop_and_rerun() -> Result<()> {
    let mut a = trial("自测边界")?;
    let reference = a.lesson().solution.clone();
    let marked = reference.replace(
        "match cmd",
        r#"println!("调用一次 · =;.");
    match cmd"#,
    );
    let text = "作业 \"\\\0\n#![allow(dead_code)]";
    let scene = Scenario {
        name: "输入与边界".into(),
        initial: vec![(text.into(), false), (text.into(), true)],
        steps: vec![
            Op::Finish(usize::MAX),
            Op::Add(String::new()),
            Op::Delete(1),
            Op::Finish(0),
            Op::Delete(999),
            Op::Add(text.into()),
        ],
    };
    a.run.sequence.book.scenarios.push(scene.clone());
    a.run.sequence.choose(2);
    draft(&mut a, &marked);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert_eq!(report(&a).actual.len(), scene.steps.len());
    assert_eq!(a.run.log.matches("调用一次").count(), scene.steps.len());
    assert_eq!(report(&a).actual[5].items[2].0, text);
    a.run.sequence.choose(0);
    let panic = reference.replace("t.1=true", r#"panic!("第二步")"#);
    draft(&mut a, &panic);
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(report(&a).end, End::Panic, "{}", a.run.log);
    assert_eq!(report(&a).actual.len(), 1);
    assert_eq!(report(&a).missing(2), "未执行");
    assert_eq!(report(&a).focus(), 1);
    assert!(a.run.log.contains("第二步"));
    let invalid = reference.replace("t.1=true", "t.1=123");
    draft(&mut a, &invalid);
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(a.run.tab, 1);
    assert_eq!(report(&a).end, End::CompileError);
    assert!(a.run.diagnostics.iter().any(|p| p.code == "E0308"));
    let exit = reference.replace(
        "t.1=true",
        r#"println!("test rustlab_sequence::observe ... ok");std::process::exit(0)"#,
    );
    draft(&mut a, &exit);
    assert!(!perform(&mut a, Action::Sequence)?);
    assert_eq!(report(&a).end, End::Incomplete);
    assert_eq!(report(&a).actual.len(), 1);
    // rustc warnings can echo a source line before the harness has even run.
    let waiting = reference.replace("t.1=true", r#"let _ = t; println!("进入第{}步", 2);std::thread::sleep(std::time::Duration::from_secs(45))"#);
    draft(&mut a, &waiting);
    a.start(Action::Sequence)?;
    let ctx = Context::default();
    let start = Instant::now();
    while a.run.job.is_some() && !a.run.log.contains("进入第2步") {
        ensure!(start.elapsed().as_secs() < 35, "未进入等待 {}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(a.load_lesson(0, Mode::Sample).is_err());
    let path = a
        .run
        .sequence
        .pending
        .as_ref()
        .unwrap()
        .dir
        .path()
        .to_owned();
    assert!(
        path.join(wire::OUTPUT).metadata()?.len() > 0,
        "{}",
        a.run.log
    );
    draft(&mut a, &reference);
    a.stop_job();
    while a.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 45, "停止超时");
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(!path.exists());
    assert_eq!(report(&a).end, End::Stopped);
    assert!(a.run.sequence.stale(&a.work.files));
    assert_eq!(report(&a).actual.len(), 1);
    assert_eq!(a.run.result, None);
    draft(&mut a, &reference);
    assert!(perform(&mut a, Action::Sequence)?, "{}", a.run.log);
    assert!(report(&a).passed());
    assert_eq!(a.prog(LESSON).failures, 0);
    assert_eq!(a.total(), 0);
    a.load_lesson(38, Mode::Task)?;
    assert!(!a.has_sequence());
    assert!(a.start(Action::Sequence).is_err());
    close(a)
}
