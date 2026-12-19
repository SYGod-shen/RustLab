//! End-to-end checks use the same project, Cargo job, grading and storage as
//! the native workbench. No analyzer or network is involved.
use super::{
    tests::{app, close, perform},
    *,
};

fn submit(a: &mut App, source: String) -> Result<bool> {
    a.work.files.insert(MAIN.into(), source);
    a.work.dirty = true;
    perform(a, Action::Test)
}

fn with_body(a: &App, body: &str) -> String {
    let starter = &a.lesson().starter;
    let start = starter.find("todo!(").unwrap();
    let end = start + starter[start..].find(')').unwrap() + 1;
    format!("{}{body}{}", &starter[..start], &starter[end..])
}

fn verify_pair(a: &mut App, wrong: &str) -> Result<()> {
    let key = a.work.key.clone();
    let count = a.lesson().checks.as_ref().unwrap().cases.len();
    let answer = with_body(a, wrong);
    assert!(!submit(a, answer.clone())?, "{key}");
    assert_eq!(a.run.tab, feedback::RESULTS, "{key} {}", a.run.log);
    assert_eq!(a.run.cases.len(), count);
    assert!(
        a.run
            .cases
            .iter()
            .all(|r| matches!(r, Verdict::Passed | Verdict::Mismatch(_))),
        "{key} {}",
        a.run.log
    );
    assert!(
        a.run.cases.iter().any(|r| r.observed(0).is_some()),
        "{key} {}",
        a.run.log
    );
    assert!(!a.current_progress().passed);
    assert_eq!(fs::read_to_string(a.work.dir.join(MAIN))?, answer);
    assert!(
        submit(a, a.lesson().solution.clone())?,
        "{key} {}",
        a.run.log
    );
    assert_eq!(a.run.cases, vec![Verdict::Passed; count]);
    assert!(a.current_progress().passed);
    assert_eq!(a.current_progress().failures, 0);
    println!("{key} 反例与正确实现均已验证，{count} 个用例");
    Ok(())
}

#[test]
#[ignore = "compiles and runs 46 real submissions via Cargo"]
fn every_structured_exercise_checks_actual_behavior() -> Result<()> {
    let mut a = app("反馈验收")?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    let wrong = [
        "t.chars().count()",
        r#"format!("草稿:{title}")"#,
        "vec![title.clone(), title]",
        "(s.clone(), s)",
        r#"title.contains("[紧急]")"#,
        "let old = t.len(); t.push('!'); old",
        "t.len()",
        "t.rsplit_once(':').map_or(t, |(first, _)| first)",
        "if a.len() > b.len() { a } else { b }",
        "Some(t.trim())",
        "Task { title: t.into(), done: true }",
        "true",
        r#""待办""#,
        "tasks.first().copied()",
        r#"if p == 0 { "低" } else if p < 3 { "中" } else { "高" }"#,
        r#"t.unwrap_or("未找到")"#,
        "v.push(id); v.len()",
        "tags.len()",
        "tags.len()",
        "v.len()",
    ];
    for (idx, body) in (20..40).zip(wrong) {
        a.load_lesson(idx, Mode::Task)?;
        verify_pair(&mut a, body)?;
    }
    assert_eq!(a.total(), 20);
    assert_eq!(a.state.practices.len(), 3);
    let original = a.state.recent.clone();
    for (parent, body) in [
        (24, r#"title.contains("[归档]")"#),
        (26, "title.len()"),
        (27, "title.rsplit_once(':').map_or(title, |(_, rest)| rest)"),
    ] {
        a.load_lesson(parent, Mode::Practice)?;
        verify_pair(&mut a, body)?;
        assert_eq!(a.state.current, 39);
        assert_eq!(a.state.recent, original);
        assert_eq!(a.total(), 20);
        assert_eq!(a.prog(parent).failures, 0);
    }
    assert!(
        a.db.load()?
            .practices
            .values()
            .all(|p| p.progress.passed && !p.due("2099-12-31"))
    );
    close(a)
}

fn trace<'a>(a: &'a App, code: &str) -> Result<&'a runner::Trace> {
    let index = a
        .run
        .diagnostics
        .iter()
        .position(|p| p.code == code)
        .with_context(|| format!("missing {code} {}", a.run.log))?;
    a.run
        .traces
        .get(&index)
        .map(Box::as_ref)
        .with_context(|| format!("missing {code} trace {}", a.run.log))
}

#[test]
#[ignore = "requires local Cargo diagnostics"]
fn real_conflicts_and_independent_mutation_results() -> Result<()> {
    use runner::{Conflict, Trace};
    let mut a = app("借用关系")?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    a.load_lesson(CLEAR_TITLE, Mode::Task)?;
    for (offset, name) in [(0, "view"), (3, "标题")] {
        let source = format!(
            "{}{}",
            "\n".repeat(offset),
            with_body(
                &a,
                &format!("let {name} = t.as_str();\n    t.clear();\n    {name}.len()")
            )
        );
        assert!(!submit(&mut a, source)?);
        assert_eq!(a.run.tab, 1);
        assert!(a.run.cases.is_empty());
        let Trace::Borrow {
            kind,
            first,
            conflict,
            later,
        } = trace(&a, "E0502")?
        else {
            panic!()
        };
        assert_eq!(*kind, Conflict::SharedThenMutable);
        assert_eq!(
            (first.line, conflict.line, later.line),
            (offset + 2, offset + 3, offset + 4)
        );
        assert!(first.source.contains(name));
        assert_eq!(later.column, 5);
    }
    assert!(a.prog(CLEAR_TITLE).review());
    for (body, returned, changed, matched) in [
        ("t.len()", "6", r#""学习""#, [true, false]),
        ("t.clear(); t.len()", "0", r#""""#, [false, true]),
        ("t.push('!'); 1", "1", r#""学习!""#, [false, false]),
    ] {
        let wrong = with_body(&a, body);
        assert!(!submit(&mut a, wrong)?);
        let result = &a.run.cases[2];
        assert_eq!(result.observed(0), Some(returned));
        assert_eq!(result.observed(1), Some(changed));
        let Verdict::Mismatch(fields) = result else {
            panic!()
        };
        assert_eq!([fields[0].matched, fields[1].matched], matched);
    }
    let correct = with_body(&a, "std::mem::take(t).len()");
    assert!(submit(&mut a, correct)?);
    assert!(!a.prog(CLEAR_TITLE).review());
    a.load_lesson(CLEAR_TITLE, Mode::Practice)?;
    let broken = with_body(
        &a,
        "let text = title.as_str();\n    title.clear();\n    text.len()",
    );
    assert!(!submit(&mut a, broken)?);
    assert!(matches!(trace(&a, "E0502")?, Trace::Borrow { .. }));
    assert_eq!(a.prog(CLEAR_TITLE).failures, 0);
    a.load_lesson(0, Mode::Free)?;
    for (stmt, code, expected) in [
        ("let b=&n;", "E0502", Conflict::MutableThenShared),
        ("let b=&mut n;", "E0499", Conflict::TwoMutable),
    ] {
        let source = format!(
            "fn main() {{\n    let mut n = 0;\n    let a=&mut n;\n    {stmt}\n    *a += *b;\n}}\n"
        );
        a.work.files.insert(MAIN.into(), source);
        a.work.dirty = true;
        assert!(!perform(&mut a, Action::Check)?);
        let Trace::Borrow {
            kind,
            first,
            conflict,
            later,
        } = trace(&a, code)?
        else {
            panic!()
        };
        assert_eq!(*kind, expected);
        assert_eq!((first.line, conflict.line, later.line), (3, 4, 5));
    }
    a.work.files.insert(
        MAIN.into(),
        "fn main() {\n  let bytes: usize =\n   \"学习\";\n}\n".into(),
    );
    a.work.dirty = true;
    assert!(!perform(&mut a, Action::Run)?);
    let Trace::Types {
        origin,
        value,
        expected,
        found,
    } = trace(&a, "E0308")?
    else {
        panic!()
    };
    assert_eq!((expected.as_str(), found.as_str()), ("usize", "&str"));
    assert_eq!(origin.as_ref().map(|s| s.line), Some(2));
    assert_eq!(value.line, 3);
    close(a)
}

#[test]
#[ignore = "requires local Cargo and task cancellation"]
fn cancelled_test_and_missing_dependency_do_not_count_as_wrong() -> Result<()> {
    let mut a = app("取消提交")?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    a.load_lesson(CLEAR_TITLE, Mode::Task)?;
    let waiting = with_body(
        &a,
        "std::thread::sleep(std::time::Duration::from_secs(30)); t.len()",
    );
    a.work.files.insert(MAIN.into(), waiting);
    a.work.dirty = true;
    let ctx = Context::default();
    let start = Instant::now();
    a.start(Action::Test)?;
    while a.run.job.is_some() && !a.run.log.contains("running 4 tests") {
        ensure!(
            start.elapsed() < Duration::from_secs(90),
            "timeout: {}",
            a.run.log
        );
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(a.run.job.is_some(), "{}", a.run.log);
    a.stop_job();
    let stop = Instant::now();
    while a.run.job.is_some() {
        ensure!(stop.elapsed() < Duration::from_secs(15), "cancel timed out");
        a.poll(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(a.run.cancelled);
    assert!(a.run.result.is_none());
    assert!(a.run.cases.is_empty());
    assert_eq!(a.prog(CLEAR_TITLE).failures, 0);

    a.switch_file("Cargo.toml".into())?;
    a.work
        .files
        .get_mut("Cargo.toml")
        .unwrap()
        .push_str("\n[dependencies.missing_fixture]\npath=\"missing_dependency_05\"\n");
    a.work.dirty = true;
    assert!(!perform(&mut a, Action::Test)?);
    assert!(a.run.log.contains("missing_dependency_05"), "{}", a.run.log);
    assert!(a.run.cases.is_empty());
    assert_eq!(a.db.load()?.lessons["03-07"].failures, 0);
    assert!(a.state.practices.is_empty());
    close(a)
}

#[test]
#[ignore = "requires the Cargo test harness"]
fn harness_reports_signature_panics_and_learner_output_separately() -> Result<()> {
    let mut a = app("缺失结果")?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    a.load_lesson(27, Mode::Task)?;
    let wrong_sig = a
        .lesson()
        .solution
        .replace("fn category", "fn typo")
        .replace("category(", "typo(");
    assert!(!submit(&mut a, wrong_sig)?);
    assert_eq!(a.run.tab, 1);
    assert!(a.run.cases.is_empty());
    assert_eq!(
        a.run.diagnostics.iter().filter(|d| d.error).count(),
        1,
        "{}",
        a.run.log
    );
    let wrong = with_body(
        &a,
        r#"print!("自定义输出"); if t.is_empty() { panic!("空标题") } t"#,
    );
    assert!(!submit(&mut a, wrong)?);
    assert!(a.run.log.contains("自定义输出"));
    assert!(a.run.log.contains("空标题"));
    assert_eq!(a.run.cases[0].observed(0), Some(r#""工作:邮件""#));
    assert_eq!(a.run.cases[1], Verdict::Passed);
    assert_eq!(a.run.cases[4], Verdict::Failed);
    assert!(a.prog(27).review());
    let alternative = with_body(&a, "t.split(':').next().unwrap_or(t)");
    assert!(submit(&mut a, alternative)?);
    assert!(!a.prog(27).review());
    close(a)
}
