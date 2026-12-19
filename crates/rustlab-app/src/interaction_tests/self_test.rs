use super::*;

fn harness() -> Result<Session> {
    let mut s = Session::new("self-test-ui")?;
    s.app.open_sequence_trial()?;
    s.wait(24);
    Ok(s)
}

#[test]
fn sequence_editor_can_copy_reorder_save_reopen_and_confirm_delete() -> Result<()> {
    let mut s = harness()?;
    let source = s.app.work.files.clone();
    s.point_and_click("删除后再完成");
    s.wait(15);
    s.point_and_click("复制编辑");
    s.wait(15);
    assert_eq!(s.app.dialog, Some(Dialog::Sequence));
    s.point_and_click("删除后再完成 副本");
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("删除第一项");
    let index = s
        .labels
        .iter()
        .filter(|(l, rect)| l == "0" && rect.center().x > 400.)
        .min_by(|a, b| a.1.center().y.total_cmp(&b.1.center().y))
        .expect("first command index field")
        .1
        .center();
    s.button(index, true);
    s.button(index, false);
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("2");
    s.point_and_click("＋ 完成");
    s.wait(3);
    let button_at = |s: &Session, label: &str, n: usize| {
        let mut matches = s
            .labels
            .iter()
            .filter(|(l, _)| l == label)
            .map(|(_, r)| r.center())
            .collect::<Vec<_>>();
        matches.sort_by(|a, b| a.y.total_cmp(&b.y));
        matches[n]
    };
    let up = button_at(&s, "↑", 4);
    s.button(up, true);
    s.button(up, false);
    s.wait(3);
    let del = button_at(&s, "×", 5);
    s.button(del, true);
    s.button(del, false);
    s.wait(3);
    s.point_and_click("保存并选用");
    s.wait(18);
    assert!(s.app.dialog.is_none());
    assert_eq!(s.app.work.files, source);
    let file = s.app.db.root.join("self-tests/04-10.json");
    let saved: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    assert_eq!(saved["selected"], "删除第一项");
    assert_eq!(
        saved["custom"][0]["steps"],
        serde_json::json!([{"Finish":0}, {"Delete":2}])
    );
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    let mut s = s.restart()?;
    s.app.open_sequence_trial()?;
    s.wait(20);
    s.center("删除第一项");
    s.center("Delete(2)");
    s.point_and_click("编辑场景");
    s.wait(16);
    s.point_and_click("删除场景");
    s.wait(5);
    assert_eq!(s.app.dialog, Some(Dialog::Sequence));
    s.point_and_click("保留");
    s.wait(4);
    assert!(fs::read_to_string(&file)?.contains("删除第一项"));
    s.point_and_click("删除场景");
    s.wait(4);
    s.point_and_click("确认删除");
    s.wait(15);
    assert!(s.app.dialog.is_none());
    assert!(!fs::read_to_string(&file)?.contains("删除第一项"));
    assert_eq!(s.app.work.files, source);
    assert_eq!(s.app.db.history("04-10")?.len(), 1);
    assert_eq!(s.app.total(), 0);
    close(s.app)
}

#[test]
fn sequence_a_single_list_operation_never_uses_the_corrupt_file_guide() -> Result<()> {
    let mut s = harness()?;
    s.point_and_click("新建场景");
    s.wait(14);
    s.point_and_click("如「删除第一项」");
    s.type_text("只添加一项");
    s.point_and_click("保存并选用");
    s.wait(18);
    assert!(s.app.dialog.is_none());
    s.center("操作顺序   /   1 步");
    assert!(
        !s.labels
            .iter()
            .any(|(label, _)| label.contains("损坏的 JSON"))
    );
    s.size = vec2(940., 620.) / 1.2;
    s.wait(8);
    s.center("单次操作");
    assert!(
        !s.labels
            .iter()
            .any(|(label, _)| label.contains("损坏的 JSON"))
    );
    assert!(s.app.run.job.is_none());
    close(s.app)
}

#[test]
fn sequence_new_scene_keeps_quoted_duplicates_and_requires_a_valid_index() -> Result<()> {
    let mut s = harness()?;
    let file = s.app.db.root.join("self-tests/04-10.json");
    let title = r#"读 "Rust""#;
    s.point_and_click("新建场景");
    s.wait(15);
    s.point_and_click("如「删除第一项」");
    s.type_text("边界输入");
    for _ in 0..2 {
        s.point_and_click("＋ 任务");
        s.wait(2);
        s.type_text(title);
    }
    s.point_and_click("＋ 删除");
    s.wait(2);
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("-1");
    s.key(Modifiers::CTRL, Key::S);
    s.wait(5);
    s.center("第 2 步的下标需要填写非负整数");
    assert_eq!(s.app.dialog, Some(Dialog::Sequence));
    assert!(!file.exists());
    s.point_and_click("-1");
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("999");
    s.key(Modifiers::CTRL, Key::S);
    s.wait(15);
    assert!(s.app.dialog.is_none());
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&file)?)?;
    assert_eq!(saved["selected"], "边界输入");
    assert_eq!(
        saved["custom"][0]["initial"],
        serde_json::json!([[title, false], [title, false]])
    );
    assert_eq!(
        saved["custom"][0]["steps"],
        serde_json::json!([{"Add":""}, {"Delete":999}])
    );
    assert!(s.labels.iter().filter(|(l, _)| l == title).count() >= 2);
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    close(s.app)
}

#[test]
fn sequence_shortcuts_return_to_original_file_cursor_and_do_not_run() -> Result<()> {
    let mut s = Session::new("self-test-focus")?;
    s.app.load_lesson(sequence::LESSON, Mode::Task)?;
    s.app.work.editor.jump(4, 6);
    s.wait(30);
    let cursor = s.app.work.editor.location();
    let source = s.app.work.files.clone();
    s.key(Modifiers::NONE, Key::F6);
    s.wait(20);
    assert!(s.app.sequence_visible());
    s.key(Modifiers::ALT, Key::PageDown);
    s.wait(8);
    s.center("操作预览  ·  第 2 步");
    s.key(Modifiers::ALT, Key::PageUp);
    s.wait(8);
    s.center("操作预览  ·  第 1 步");
    s.point_and_click("Cargo.toml");
    s.wait(6);
    assert_eq!(s.app.work.file, "Cargo.toml");
    s.point_and_click("回到代码");
    s.wait(18);
    assert_eq!(s.app.work.file, MAIN);
    assert_eq!(s.app.work.editor.location(), cursor);
    assert!(
        s.ctx
            .memory(|m| m.has_focus(Id::new(("rustlab-code", s.app.work.dir.join(MAIN)))))
    );
    assert_eq!(s.app.work.files, source);
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    s.app.load_lesson(sequence::LESSON, Mode::Sample)?;
    s.wait(15);
    s.key(Modifiers::NONE, Key::F6);
    assert!(!s.app.sequence_visible());
    assert!(!s.labels.iter().any(|(s, _)| s == "连续自测"));
    close(s.app)
}

#[test]
fn sequence_narrow_toolbar_keeps_every_action_reachable_without_motion() -> Result<()> {
    let mut s = harness()?;
    s.app.state.reduce_motion = true;
    set_motion_enabled(&s.ctx, false);
    s.app.change_colors(&s.ctx, true, Accent::Ice);
    s.size = vec2(940., 620.) / 1.2;
    s.wait(5);
    let inside = |s: &Session, names: &[&str]| {
        let screen = Rect::from_min_size(Pos2::ZERO, s.size);
        let mut controls = Vec::new();
        for name in names {
            let r = s
                .labels
                .iter()
                .find(|(l, _)| l.trim() == *name)
                .unwrap_or_else(|| panic!("missing {name}"))
                .1;
            assert!(screen.contains_rect(r), "{name} at {r:?}");
            assert!(
                controls.iter().all(|rect: &Rect| !rect.intersects(r)),
                "{name} overlaps another control"
            );
            controls.push(r);
        }
    };
    inside(
        &s,
        &[
            "显示讲解",
            "重复完成",
            "删除后再完成",
            "场景",
            "运行这组操作",
            "回到代码",
            "上一步",
            "下一步",
            "初始清单",
            "预期结果",
            "你的结果",
        ],
    );
    assert!(!s.labels.iter().any(|(l, _)| l == "← 上一节"));
    s.point_and_click("场景");
    s.wait(3);
    s.point_and_click("复制编辑");
    s.wait(4);
    assert_eq!(s.app.dialog, Some(Dialog::Sequence));
    s.point_and_click("保存并选用");
    s.wait(6);
    inside(&s, &["重复完成 副本", "场景", "运行这组操作", "回到代码"]);
    s.point_and_click("显示讲解");
    s.wait(3);
    assert!(!s.app.sequence_visible());
    s.center("← 上一节");
    s.key(Modifiers::NONE, Key::F6);
    s.wait(2);
    assert!(s.app.sequence_visible());
    s.center("你的结果");
    assert!(s.app.run.job.is_none());
    close(s.app)
}

#[test]
#[ignore = "requires Cargo and a local Windows toolchain"]
fn sequence_real_replay_pause_resume_raw_and_quick_changes() -> Result<()> {
    let mut s = harness()?;
    s.point_and_click("运行这组操作");
    assert!(s.app.run.job.is_some());
    let start = Instant::now();
    while s.app.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 60, "{}", s.app.run.log);
        s.app.poll(&s.ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    s.wait(45);
    s.app.run.sequence.verify_step(2, false);
    let output = s.app.run.log.clone();
    s.center("第 3 步首次出现差异");
    s.center("长度正确");
    s.center("完成状态不同");
    s.point_and_click("▶ 回放");
    s.app.run.sequence.verify_step(0, false);
    s.tick_after(vec![], 1.6);
    s.app.run.sequence.verify_step(1, false);
    s.point_and_click("暂停");
    s.tick_after(vec![], 5.);
    s.app.run.sequence.verify_step(1, false);
    s.point_and_click("▶ 继续");
    s.tick_after(vec![], 1.6);
    s.app.run.sequence.verify_step(2, false);
    s.point_and_click("展开提示");
    s.wait(14);
    assert!(s.labels.iter().any(|(l, _)| l.contains("取反")));
    s.point_and_click("原始输出");
    s.wait(14);
    s.center("复制输出");
    s.point_and_click("← 返回步骤");
    s.wait(14);
    for _ in 0..3 {
        s.key(Modifiers::ALT, Key::PageUp);
        s.key(Modifiers::ALT, Key::PageDown);
    }
    s.app.run.sequence.verify_step(2, false);
    s.point_and_click("删除后再完成");
    s.wait(16);
    s.point_and_click("重复完成");
    s.wait(16);
    s.app.run.sequence.verify_step(2, false);
    assert_eq!(s.app.run.log, output);
    s.point_and_click("复制编辑");
    s.wait(15);
    s.key(Modifiers::CTRL, Key::S);
    s.wait(15);
    s.key(Modifiers::CTRL, Key::F6);
    assert!(s.app.run.job.is_some());
    while s.app.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 100, "{}", s.app.run.log);
        s.app.poll(&s.ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    s.wait(30);
    s.app.run.sequence.verify_step(2, false);
    s.point_and_click("编辑场景");
    s.wait(15);
    s.point_and_click("＋ 完成");
    s.key(Modifiers::CTRL, Key::S);
    s.wait(15);
    s.center("操作顺序   /   4 步");
    s.center("操作预览  ·  第 1 步");
    s.point_and_click("上次结果");
    s.wait(15);
    s.center("操作顺序   /   3 步");
    s.center("上次结果  ·  第 3 步");
    s.point_and_click("查看新操作");
    s.wait(15);
    s.center("操作顺序   /   4 步");
    assert_eq!(s.app.total(), 0);
    assert!(!s.app.work.dirty);
    assert!(s.app.run.job.is_none());
    close(s.app)
}
