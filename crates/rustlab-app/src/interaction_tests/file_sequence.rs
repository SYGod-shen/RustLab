use super::*;

fn harness() -> Result<Session> {
    let mut s = Session::new("文件连续自测")?;
    s.app.state.offline = true;
    s.app.open_file_trial()?;
    s.wait(25);
    Ok(s)
}

fn check_controls(s: &Session, labels: &[&str]) {
    let screen = Rect::from_min_size(Pos2::ZERO, s.size);
    let mut controls = vec![];
    for name in labels {
        let rect = s
            .labels
            .iter()
            .find(|(text, _)| text.trim() == *name)
            .unwrap_or_else(|| panic!("missing {name}: {:?}", s.labels))
            .1;
        assert!(screen.contains_rect(rect), "{name}: {rect:?}");
        assert!(
            controls.iter().all(|r: &Rect| !rect.intersects(*r)),
            "{name}: {rect:?} over {controls:?}"
        );
        controls.push(rect);
    }
}

#[test]
fn file_scene_preview_uses_no_user_book_and_cannot_start_implicitly() -> Result<()> {
    let mut s = harness()?;
    let book = s.app.db.root.join("self-tests/04-10.json");
    fs::create_dir_all(book.parent().unwrap())?;
    fs::write(&book, "04-10 保留的损坏场景")?;
    let initial = s.app.work.files.clone();
    s.app.edit_scene(true);
    assert!(s.app.dialog.is_none());
    assert!(
        !s.labels
            .iter()
            .any(|(label, _)| label == "复制编辑" || label == "新建场景")
    );
    s.point_and_click("损坏保护");
    s.wait(18);
    s.center("Err(InvalidData)");
    s.key(Modifiers::ALT, Key::PageDown);
    s.wait(10);
    s.center("操作预览  ·  第 1 步");
    s.point_and_click("读写清单");
    s.wait(12);
    for _ in 0..5 {
        s.key(Modifiers::ALT, Key::PageDown);
    }
    s.wait(25);
    s.center("操作预览  ·  第 4 步");
    s.app.change_colors(&s.ctx, true, Accent::Ice);
    s.app.state.reduce_motion = true;
    set_motion_enabled(&s.ctx, false);
    s.size = vec2(940., 620.) / 1.2;
    s.wait(6);
    check_controls(
        &s,
        &[
            "读写清单",
            "损坏保护",
            "运行这组操作",
            "回到代码",
            "上一步",
            "下一步",
            "预计调用前",
            "预期结果",
            "你的结果",
        ],
    );
    s.point_and_click("上一步");
    s.wait(6);
    s.center("操作预览  ·  第 3 步");
    s.point_and_click("回到代码");
    s.wait(4);
    assert!(!s.app.sequence_visible());
    s.command("打开连续自测");
    s.wait(12);
    assert!(s.app.sequence_visible());
    s.center("操作预览  ·  第 3 步");
    s.point_and_click("损坏保护");
    s.wait(3);
    check_controls(
        &s,
        &[
            "读写清单",
            "损坏保护",
            "调用前",
            "预期结果",
            "你的结果",
            "Err(InvalidData)",
        ],
    );
    assert_eq!(s.app.work.files, initial);
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    assert_eq!(fs::read_to_string(&book)?, "04-10 保留的损坏场景");
    s.app.load_lesson(sequence::FILE_LESSON, Mode::Sample)?;
    s.wait(10);
    s.key(Modifiers::NONE, Key::F6);
    assert!(!s.app.sequence_visible());
    close(s.app)
}

fn wait_for_run(s: &mut Session) -> Result<()> {
    assert!(s.app.run.job.is_some());
    let start = Instant::now();
    while s.app.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 150, "{}", s.app.run.log);
        s.app.poll(&s.ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    s.wait(40);
    Ok(())
}

#[test]
#[ignore = "real file operations, replay and recovery with Cargo"]
fn file_scene_exposes_independent_errors_and_replays_without_running() -> Result<()> {
    let mut s = harness()?;
    let project = s.app.work.dir.join("taskflow.json");
    fs::write(&project, "这是真实练习目录中的模拟文件")?;
    let before = s.app.db.history("05-10")?;
    s.point_and_click("运行这组操作");
    wait_for_run(&mut s)?;
    s.app.run.sequence.verify_step(2, false);
    s.center("第 3 步首次出现差异");
    s.center("返回正确");
    s.center("文件内容不同");
    s.point_and_click("文件内容");
    s.wait(14);
    s.center("taskflow.json");
    assert!(s.labels.iter().any(|(s, _)| s.ends_with("字节完全相同")));
    s.point_and_click("返回对照");
    s.wait(12);
    s.point_and_click("下一步");
    s.wait(10);
    s.center("返回值不同");
    s.point_and_click("回到第 3 步");
    s.wait(15);
    s.app.run.sequence.verify_step(2, false);
    let log = s.app.run.log.clone();
    s.point_and_click("▶ 回放");
    s.tick_after(vec![], 1.7);
    s.app.run.sequence.verify_step(1, false);
    s.key(Modifiers::NONE, Key::F1);
    s.wait(20);
    s.tick_after(vec![], 7.);
    s.app.run.sequence.verify_step(1, false);
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(20);
    s.point_and_click("▶ 继续");
    s.tick_after(vec![], 1.8);
    s.app.run.sequence.verify_step(2, false);
    assert_eq!(s.app.run.log, log);
    assert!(s.app.run.job.is_none());
    s.point_and_click("损坏保护");
    s.wait(14);
    s.key(Modifiers::CTRL, Key::F6);
    wait_for_run(&mut s)?;
    s.app.run.sequence.verify_step(0, false);
    s.center("错误类型正确");
    s.center("原文件被改写");
    s.size = vec2(940., 620.) / 1.2;
    s.wait(14);
    check_controls(
        &s,
        &[
            "文件内容",
            "展开提示",
            "原始输出",
            "重新运行",
            "错误类型正确",
            "原文件被改写",
        ],
    );
    s.point_and_click("文件内容");
    s.wait(14);
    s.center("{坏文件");
    s.center("[]");
    s.center("7B");
    s.center("5B");
    assert!(s.labels.iter().any(|(s, _)| s.contains("0x7B → 0x5B")));
    s.point_and_click("原始输出");
    s.wait(15);
    s.center("复制输出");
    s.point_and_click("← 返回步骤");
    s.wait(14);
    s.center("{坏文件");
    s.point_and_click("回到代码");
    s.wait(23);
    s.key(Modifiers::CTRL, Key::A);
    s.tick(vec![Event::Paste(s.app.lesson().solution.clone())]);
    s.wait(4);
    assert_eq!(s.app.work.files[MAIN], s.app.lesson().solution);
    s.key(Modifiers::NONE, Key::F6);
    s.wait(21);
    s.center("上次结果  ·  第 1 步");
    s.key(Modifiers::CTRL, Key::F6);
    wait_for_run(&mut s)?;
    s.center("原字节保留");
    s.app.run.sequence.verify_step(0, true);
    s.point_and_click("读写清单");
    s.wait(14);
    s.center("上次结果  ·  第 3 步");
    s.point_and_click("重新运行");
    wait_for_run(&mut s)?;
    s.app.run.sequence.verify_step(3, true);
    s.center("这组自测通过");
    s.center("文件未变");
    assert_eq!(s.app.db.history("05-10")?, before);
    assert_eq!(s.app.total(), 0);
    assert_eq!(fs::read_to_string(project)?, "这是真实练习目录中的模拟文件");
    close(s.app)
}
