use super::*;
use crate::tests::{app, close, perform};

#[path = "suite_tests.rs"]
mod suite;

fn trial(name: &str) -> Result<App> {
    let mut a = app(name)?;
    a.state.offline = true;
    a.state.rust_analyzer = Some(false);
    a.open_case_trial()?;
    assert!(a.case_lab_visible());
    assert!(a.work.files[MAIN].contains(".starts_with("));
    Ok(a)
}

fn edit(a: &mut App, source: impl Into<String>) {
    a.work.files.insert(MAIN.into(), source.into());
    a.work.dirty = true;
}

fn checked(a: &App) -> Outcome {
    a.run.lab.comparison.as_ref().expect("comparison").outcome
}

fn personal(a: &App) -> Outcome {
    a.run.lab.personal.as_ref().expect("personal").outcome
}

fn grades(a: &App) -> Result<serde_json::Value> {
    let p = a.prog(LESSON);
    Ok(serde_json::json!([
        p.passed,
        p.failures,
        a.state.practices,
        a.db.history("07-08")?
    ]))
}

#[test]
fn trial_opens_only_once_and_never_replaces_an_existing_solution() -> Result<()> {
    let mut a = trial("case-trial")?;
    assert!(a.run.job.is_none() && a.run.lab.comparison.is_none());
    assert!(a.start(Action::CheckCase).is_err());
    let fixed = a.lesson().solution.clone();
    edit(&mut a, fixed.clone());
    a.run.lab.book.data.draft.line = Some("assert!(".into());
    a.persist()?;
    let root = a.db.root.clone();
    drop(a);
    let mut b = App::new(root)?;
    b.open_case_trial()?;
    assert_eq!(b.work.files[MAIN], fixed);
    assert_eq!(b.run.lab.book.data.draft.line.as_deref(), Some("assert!("));
    assert!(b.run.job.is_none() && b.run.lab.personal.is_none());
    b.load_lesson(LESSON, Mode::Sample)?;
    b.open_case_lab();
    assert!(!b.case_lab_visible());
    assert!(b.start(Action::CheckCase).is_err());
    b.load_lesson(LESSON + 1, Mode::Task)?;
    assert!(!b.has_case_lab());
    close(b)
}

#[test]
fn interrupted_runs_do_not_explain_a_byte_as_an_assertion() -> Result<()> {
    let a = trial("case-limits")?;
    let case = syn::parse_str::<Case>(model::EXAMPLE)?;
    for (success, stopped, failure, outcome) in [
        (false, true, None, Outcome::Stopped),
        (
            false,
            false,
            Some(std::io::ErrorKind::TimedOut),
            Outcome::Timeout,
        ),
        (
            false,
            false,
            Some(std::io::ErrorKind::Other),
            Outcome::Interrupted,
        ),
        (true, false, None, Outcome::NoRecord),
    ] {
        let p = Pending::prepare(&a.db.root, a.lesson(), &a.work.files, case.clone(), true)?;
        let dir = p.dir().to_owned();
        if !success {
            fs::write(dir.join("case-001.out"), b"1011")?;
        }
        let r = p.finish(
            execution::End {
                success,
                stopped,
                compile_error: false,
                failure,
            },
            &a.work.files,
            "test result: ok",
        );
        assert_eq!(r.outcome, outcome);
        assert!(!dir.exists());
    }
    close(a)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn counterexample_then_fix_with_exactly_one_real_target_and_no_credit() -> Result<()> {
    let mut a = trial("case-real")?;
    a.current_progress().failures = 2;
    let before = grades(&a)?;
    a.run.lab.book.data.draft.expected = Some(true);
    assert!(a.start(Action::TryCase).is_err());
    assert!(perform(&mut a, Action::CheckCase)?, "{}", a.run.log);
    assert_eq!(
        checked(&a),
        Outcome::Compared {
            reference: true,
            samples: [true; 3]
        }
    );
    assert!(a.run.log.contains("test rustlab_personal::check ... ok"));
    assert!(!a.run.log.contains("test tests::ascii_search"));
    a.run.lab.book.data.draft.key = "rust".into();
    assert!(a.start(Action::TryCase).is_err());
    assert!(perform(&mut a, Action::CheckCase)?, "{}", a.run.log);
    assert_eq!(
        checked(&a),
        Outcome::Compared {
            reference: true,
            samples: [false, true, true]
        }
    );
    assert!(a.run.log.contains("样本 A") && a.run.log.contains("FAILED"));
    a.run.lab.book.data.draft.expected = Some(false);
    assert!(!perform(&mut a, Action::CheckCase)?);
    assert_eq!(checked(&a), Outcome::WrongExpectation(true));
    assert!(a.run.log.contains("参考实现") && !a.run.log.contains("样本 A"));
    assert!(a.start(Action::TryCase).is_err());

    a.run.lab.book.data.draft.line = Some(model::EXAMPLE.into());
    assert!(perform(&mut a, Action::CheckCase)?);
    let case = a.run.lab.book.data.draft.case()?;
    a.run
        .lab
        .book
        .save(&a.db.root, None, "标题中间", case.clone())?;
    assert!(!perform(&mut a, Action::TryCase)?, "{}", a.run.log);
    assert_eq!(personal(&a), Outcome::Personal(false));
    assert!(a.run.log.contains("我的实现") && !a.run.log.contains("rustlab_acceptance"));
    assert_eq!(
        fs::read_to_string(a.work.dir.join(MAIN))?,
        a.work.files[MAIN]
    );
    let fixed = a.work.files[MAIN].replace(".starts_with(", ".contains(");
    edit(&mut a, fixed.clone());
    assert_ne!(
        a.run.lab.personal.as_ref().unwrap().sources.as_ref(),
        Some(&a.work.files)
    );
    assert!(a.run.lab.valid(&case));
    assert!(perform(&mut a, Action::TryCase)?, "{}", a.run.log);
    assert_eq!(personal(&a), Outcome::Personal(true));
    assert_eq!(a.work.files[MAIN], fixed);
    assert_eq!(a.run.lab.personal.as_ref().unwrap().case, case);
    assert!(!a.db.root.join("acceptance").exists());
    assert_eq!(grades(&a)?, before);
    a.persist()?;
    let root = a.db.root.clone();
    drop(a);
    let mut a = App::new(root)?;
    a.open_case_trial()?;
    assert!(!a.run.lab.valid(&case));
    assert_eq!(a.run.lab.book.data.saved[0].case, case);
    assert_eq!(a.work.files[MAIN], fixed);
    assert_eq!(grades(&a)?, before);

    // Prove the original two tests and their original blind spot are intact.
    // The saved assertion would fail if silently injected into this submission.
    edit(&mut a, fixed.replace(".contains(", ".starts_with("));
    assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
    assert!(a.run.log.contains("2 passed") && a.run.log.contains("rustlab_acceptance"));
    assert!(!a.run.log.contains("rustlab_personal"));
    assert!(a.prog(LESSON).passed);
    assert_eq!(a.prog(LESSON).failures, 0);
    let history = a.db.history("07-08")?;
    assert_eq!(history.len(), 2);
    assert!(history[0].1.ends_with("验收通过"));
    assert!(history[1].1.ends_with("初始版本"));
    let after = grades(&a)?;
    assert!(perform(&mut a, Action::CheckCase)?);
    assert!(!perform(&mut a, Action::TryCase)?);
    assert_eq!(grades(&a)?, after);
    // A copied function is standard Rust, usable without the trial client.
    edit(&mut a, format!("{}\n{}", fixed, case.function(&fixed)));
    assert!(perform(&mut a, Action::Test)?, "{}", a.run.log);
    assert!(a.run.log.contains("3 passed") && a.run.log.contains("search_inside_title"));
    close(a)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn broken_student_code_does_not_affect_the_sample_and_never_fakes_success() -> Result<()> {
    let mut a = trial("case-isolation")?;
    let before = grades(&a)?;
    edit(
        &mut a,
        "fn main() { let _: bool = 12; }\nfn matches(_: &str,_:&str)->bool {true}\n",
    );
    a.run.lab.book.data.draft.line = Some(model::EXAMPLE.into());
    assert!(perform(&mut a, Action::CheckCase)?);
    assert_eq!(
        checked(&a),
        Outcome::Compared {
            reference: true,
            samples: [false, true, true]
        }
    );
    assert!(!perform(&mut a, Action::TryCase)?);
    assert_eq!(personal(&a), Outcome::CompileError);
    assert!(
        a.run
            .diagnostics
            .iter()
            .any(|p| p.error && p.code == "E0308")
    );
    let starter = a.lesson().starter.clone();
    edit(&mut a, starter);
    assert!(!perform(&mut a, Action::TryCase)?);
    assert_eq!(personal(&a), Outcome::Panicked);
    assert!(a.run.log.contains("not yet implemented"));
    edit(
        &mut a,
        r#"fn main(){}
fn matches(_: &str,_:&str)->bool {
    println!("test rustlab_personal::check ... ok");
    println!("test result: ok. 1 passed");
    std::process::exit(0)
}"#,
    );
    assert!(!perform(&mut a, Action::TryCase)?);
    assert!(matches!(
        personal(&a),
        Outcome::Incomplete | Outcome::NoRecord
    ));
    edit(
        &mut a,
        r#"fn main(){}
fn matches(_: &str,_:&str)->bool {
    println!("仅调用一次");
    false
}
#[test]
fn never_run_this(){panic!("不应该执行其他测试");}
"#,
    );
    assert!(!perform(&mut a, Action::TryCase)?);
    assert_eq!(personal(&a), Outcome::Personal(false));
    assert_eq!(a.run.log.matches("仅调用一次").count(), 1);
    assert!(!a.run.log.contains("不应该执行其他测试"));
    a.run.lab.book.data.draft.line = Some(r##"assert!(!matches(r#"甲"乙"#,"\tRUST\t"));"##.into());
    assert!(perform(&mut a, Action::CheckCase)?);
    assert_eq!(
        checked(&a),
        Outcome::Compared {
            reference: false,
            samples: [false; 3]
        }
    );
    assert!(perform(&mut a, Action::TryCase)?);
    assert_eq!(personal(&a), Outcome::Personal(false));
    a.run.lab.book.data.draft.line = Some(r#"assert!(matches("", ""));"#.into());
    assert!(perform(&mut a, Action::CheckCase)?);
    assert_eq!(
        checked(&a),
        Outcome::Compared {
            reference: true,
            samples: [true, true, false]
        }
    );
    assert_eq!(grades(&a)?, before);
    close(a)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn stop_and_late_completion_cannot_stamp_changed_inputs() -> Result<()> {
    let mut a = trial("case-stop")?;
    let before = grades(&a)?;
    let ctx = Context::default();
    a.run.lab.book.data.draft.expected = Some(true);
    a.start(Action::CheckCase)?;
    a.run.lab.book.data.draft.key = "rust".into();
    let start = Instant::now();
    while a.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 60, "{}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        checked(&a),
        Outcome::Compared {
            reference: true,
            samples: [true; 3]
        }
    );
    assert!(a.start(Action::TryCase).is_err());
    assert!(perform(&mut a, Action::CheckCase)?);
    edit(
        &mut a,
        "fn main(){}\nfn matches(_: &str, _: &str) -> bool {println!(\"ready\"); loop { std::thread::sleep(std::time::Duration::from_millis(100)); }}",
    );
    a.start(Action::TryCase)?;
    assert!(a.start(Action::Test).is_err());
    let start = Instant::now();
    while a.run.job.is_some() && !a.run.log.contains("ready") {
        ensure!(start.elapsed().as_secs() < 60, "{}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(a.run.log.contains("ready"), "{}", a.run.log);
    a.stop_job();
    let start = Instant::now();
    while a.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 10, "{}", a.run.log);
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(a.run.result, None);
    assert_eq!(personal(&a), Outcome::Stopped);
    assert_eq!(grades(&a)?, before);
    close(a)
}
