//! Use the same ordinary lesson entry points and files as a packaged client.
//! No trial starter, replay flag or learner code execution is needed to reopen.
use super::*;

const NOTEBOOKS: [(&str, &[u8]); 3] = [
    (
        "self-tests/04-10.json",
        include_bytes!("../../../../scripts/fixtures/04-10-scene.json"),
    ),
    (
        "regression-tests/04-10.json",
        include_bytes!("../../../../scripts/fixtures/04-10-regression.json"),
    ),
    (
        "self-tests/07-08.json",
        include_bytes!("../../../../scripts/fixtures/07-08-cases.json"),
    ),
];

fn put_notebooks(root: &Path) -> Result<()> {
    for (path, bytes) in NOTEBOOKS {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, bytes)?;
    }
    Ok(())
}

fn check_notebooks(root: &Path) -> Result<()> {
    for (path, bytes) in NOTEBOOKS {
        assert_eq!(fs::read(root.join(path))?, bytes, "{path}");
    }
    Ok(())
}

#[test]
fn ordinary_client_shares_the_library_shortcut_and_preserves_starters() -> Result<()> {
    let mut s = Session::new("发布配置")?;
    assert_eq!(s.app.page, Page::Home);
    assert_eq!(s.app.lessons.len(), 120);
    assert!(s.app.work.key.is_empty());
    for lesson in [case_lab::LESSON, sequence::LESSON, sequence::FILE_LESSON] {
        s.app.load_lesson(lesson, Mode::Sample)?;
        s.wait(23);
        s.key(Modifiers::SHIFT, Key::F8);
        assert!(!s.app.case_lab_visible() && !s.app.sequence_visible());
        s.app.load_lesson(lesson, Mode::Task)?;
        s.wait(23);
        let original = s.app.lesson().starter.clone();
        assert_eq!(s.app.work.files[MAIN], original);
        s.key(Modifiers::SHIFT, Key::F8);
        s.wait(20);
        if lesson == case_lab::LESSON {
            assert!(s.app.case_list_visible());
            s.key(Modifiers::NONE, Key::F6);
            s.wait(18);
            assert!(!s.app.case_lab_visible());
            s.command("我的测试");
            assert!(s.app.case_list_visible());
        } else if lesson == sequence::LESSON {
            assert!(s.app.sequence_visible());
            s.center("← 连续自测");
        } else {
            assert!(!s.app.sequence_visible());
            s.key(Modifiers::NONE, Key::F6);
            assert!(s.app.sequence_visible());
        }
        assert_eq!(s.app.work.files[MAIN], original);
        assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
        assert_eq!(s.app.db.history(&s.app.work.key)?.len(), 1);
    }
    for (path, _) in NOTEBOOKS {
        assert!(!s.app.db.root.join(path).exists());
    }
    assert_eq!(s.app.total(), 0);
    close(s.app)
}

#[test]
fn reopen_upgraded_libraries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    // The install checks point to a synthetic, closed profile. Never open
    // its SQLite file in-place or run code from an external directory.
    if let Some(path) = std::env::var_os("RUSTLAB_UPGRADE_FIXTURE") {
        let from = PathBuf::from(path);
        ensure!(from.join(".rustlab-upgrade-fixture").is_file());
        check_notebooks(&from)?;
        for file in [
            "rustlab.db",
            "TaskFlow/04-10/src/main.rs",
            "TaskFlow/05-10/src/main.rs",
            "TaskFlow/05-10/taskflow.json",
            "TaskFlow/07-08/src/main.rs",
        ]
        .into_iter()
        .chain(NOTEBOOKS.map(|(path, _)| path))
        {
            let copy = root.join(file);
            fs::create_dir_all(copy.parent().unwrap())?;
            fs::copy(from.join(file), copy)?;
        }
    } else {
        put_notebooks(root)?;
    }
    let ctx = Context::default();
    setup(&ctx);
    let mut app = App::new(root.to_owned())?;
    app.state.rust_analyzer = Some(false);
    let passes = app.total();
    let failures = app.prog(case_lab::LESSON).failures;
    let mut s = Session {
        app,
        ctx,
        time: 1.,
        size: vec2(1320., 840.),
        labels: vec![],
    };
    for small in [false, true] {
        s.app.state.light = small;
        s.app.state.reduce_motion = small;
        s.app.state.scale = if small { 1.2 } else { 1. };
        s = s.restart()?;
        s.app.colors().install(&s.ctx);
        s.ctx.set_zoom_factor(s.app.state.scale);
        if small {
            s.size = vec2(940., 620.) / 1.2;
        }
        assert_eq!(s.app.page, Page::Home);
        for lesson in [sequence::LESSON, sequence::FILE_LESSON, case_lab::LESSON] {
            s.app.load_lesson(lesson, Mode::Task)?;
            s.wait(20);
            let history = s.app.db.history(&s.app.work.key)?;
            s.key(Modifiers::NONE, Key::F6);
            s.wait(23);
            if lesson == sequence::LESSON {
                s.center("删除末项");
            }
            if lesson != sequence::FILE_LESSON {
                s.key(Modifiers::SHIFT, Key::F8);
                s.wait(23);
                let name = if lesson == sequence::LESSON {
                    "删除后完成首项"
                } else {
                    "标题中间"
                };
                assert!(
                    s.labels.iter().any(|(label, _)| label.contains(name)),
                    "{name} not visible: {:?}",
                    s.labels
                );
            }
            assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
            assert_eq!(s.app.db.history(&s.app.work.key)?, history);
            assert_eq!(s.app.total(), passes);
            assert_eq!(s.app.prog(case_lab::LESSON).failures, failures);
        }
        s.app.persist()?;
        check_notebooks(root)?;
        for folder in [
            "acceptance",
            "regression-cache",
            "personal-cache",
            "sequence-cache",
            "sequence-cache-05-10",
        ] {
            assert!(!root.join(folder).exists());
        }
    }
    Ok(())
}

#[test]
#[ignore = "reruns the exact upgrade fixtures with Cargo in an isolated ordinary profile"]
fn recovered_personal_tests_run_without_regrading() -> Result<()> {
    let dir = tempfile::tempdir()?;
    put_notebooks(dir.path())?;
    let mut a = App::new(dir.path().to_owned())?;
    a.state.rust_analyzer = Some(false);
    a.state.offline = true;
    for (idx, action) in [
        (case_lab::LESSON, Action::Batch),
        (sequence::LESSON, Action::Regression { selected: false }),
    ] {
        a.load_lesson(idx, Mode::Task)?;
        let code = a.lesson().solution.clone();
        a.work.files.insert(MAIN.into(), code);
        a.work.dirty = true;
        let progress = a.current_progress();
        progress.passed = true;
        progress.failures = 2;
        let passes = a.total();
        let history = a.db.history(&a.work.key)?;
        assert!(tests::perform(&mut a, action)?, "{}", a.run.log);
        a.persist()?;
        assert_eq!(a.db.history(&a.work.key)?, history);
        assert_eq!(a.db.load()?.lessons[&a.work.key].failures, 2);
        assert_eq!(a.total(), passes);
        assert!(a.state.practices.is_empty());
        assert!(!dir.path().join("acceptance").exists());
        check_notebooks(dir.path())?;
    }
    Ok(())
}
