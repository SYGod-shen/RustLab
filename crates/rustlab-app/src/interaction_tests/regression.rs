use super::*;

fn trial() -> Result<Session> {
    let mut s = Session::new("回归交互")?;
    s.app.state.offline = true;
    s.app.open_sequence_trial()?;
    s.wait(20);
    Ok(s)
}

fn saved(s: &Session) -> serde_json::Value {
    serde_json::from_slice(&fs::read(s.app.db.root.join("regression-tests/04-10.json")).unwrap())
        .unwrap()
}

fn replace_field(s: &mut Session, name: &str) {
    s.key(Modifiers::CTRL, Key::A);
    s.type_text(name);
    s.wait(5);
}

fn capture(s: &mut Session) {
    s.point_and_click("保存为回归测试");
    s.wait(16);
    assert_eq!(s.app.dialog, Some(Dialog::Regression));
    s.center("#[test]");
    s.center("复制 Rust 测试");
    s.point_and_click("保存测试");
    s.wait(23);
    assert!(s.app.dialog.is_none());
}

#[test]
fn regression_custom_capture_is_independent_after_edit_delete_and_restart() -> Result<()> {
    let mut s = trial()?;
    let source = s.app.work.files.clone();
    s.point_and_click("删除后再完成");
    s.wait(13);
    s.point_and_click("复制编辑");
    s.wait(15);
    s.point_and_click("删除后再完成 副本");
    replace_field(&mut s, "从头删除");
    s.point_and_click("保存并选用");
    s.wait(16);
    s.center("从头删除");
    let scene_file = s.app.db.root.join("self-tests/04-10.json");
    let scene = fs::read(&scene_file)?;
    capture(&mut s);
    s.center("我的测试 1");
    s.center("第 1 步 · 预期");
    assert_eq!(fs::read(&scene_file)?, scene);
    let original = saved(&s);
    assert_eq!(original["tests"][0]["name"], "从头删除");
    assert_eq!(
        original["tests"][0]["expected"][0],
        serde_json::json!([["乙", false], ["丙", false]])
    );
    s.point_and_click("Rust 代码");
    s.wait(15);
    s.center("fn rustlab_0410_0001() {");
    s.point_and_click("复制 Rust 测试");
    s.wait(10);
    s.point_and_click("← 连续自测");
    s.wait(23);
    s.point_and_click("编辑场景");
    s.wait(15);
    // The selected scene in the toolbar behind the modal has the same label.
    let field = s
        .labels
        .iter()
        .rev()
        .find(|(l, _)| l == "从头删除")
        .unwrap()
        .1
        .center();
    s.button(field, true);
    s.button(field, false);
    replace_field(&mut s, "后来改名");
    s.center("后来改名");
    s.point_and_click("＋ 完成");
    s.wait(4);
    s.key(Modifiers::CTRL, Key::S);
    s.wait(18);
    s.center("后来改名");
    assert_eq!(saved(&s), original);
    assert_ne!(fs::read(&scene_file)?, scene);
    s.point_and_click("编辑场景");
    s.wait(16);
    s.point_and_click("删除场景");
    s.wait(5);
    s.point_and_click("确认删除");
    s.wait(18);
    assert!(!fs::read_to_string(scene_file)?.contains("后来改名"));
    assert_eq!(saved(&s), original);
    let mut s = s.restart()?;
    s.app.open_sequence_trial()?;
    s.wait(24);
    s.key(Modifiers::SHIFT, Key::F8);
    s.wait(23);
    s.center("从头删除");
    s.center("未运行");
    s.key(Modifiers::ALT, Key::PageDown);
    s.wait(14);
    s.center("第 2 步 · 预期");
    assert_eq!(s.app.work.files, source);
    assert_eq!(s.app.total(), 0);
    assert_eq!(s.app.db.history("04-10")?.len(), 1);
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    assert!(!s.app.db.root.join("regression-cache").exists());
    assert_eq!(saved(&s), original);
    close(s.app)
}

#[test]
fn regression_list_explicit_overwrite_rename_order_delete_and_keyboard_focus() -> Result<()> {
    let mut s = trial()?;
    s.app.work.editor.jump(4, 5);
    s.wait(18);
    let cursor = s.app.work.editor.location();
    capture(&mut s);
    s.point_and_click("← 连续自测");
    s.wait(19);
    s.point_and_click("删除后再完成");
    s.wait(12);
    s.key(Modifiers::ALT, Key::F8);
    s.wait(12);
    replace_field(&mut s, "重复完成");
    s.point_and_click("覆盖同名测试");
    s.wait(8);
    s.center("确认覆盖");
    assert_eq!(saved(&s)["tests"][0]["scene"]["name"], "重复完成");
    s.point_and_click("返回改名");
    s.wait(4);
    replace_field(&mut s, "首项");
    s.key(Modifiers::CTRL, Key::S);
    s.wait(21);
    assert_eq!(saved(&s)["tests"].as_array().unwrap().len(), 2);
    s.point_and_click("上移");
    s.wait(12);
    assert_eq!(saved(&s)["tests"][0]["id"], 2);
    s.point_and_click("改名");
    s.wait(13);
    replace_field(&mut s, "删第一项");
    s.point_and_click("保存名称");
    s.wait(15);
    assert_eq!(saved(&s)["tests"][0]["name"], "删第一项");
    s.key(Modifiers::ALT | Modifiers::SHIFT, Key::PageDown);
    s.wait(18);
    s.center("1  添加 周报");
    s.point_and_click("删除测试");
    s.wait(15);
    s.point_and_click("取消");
    s.wait(14);
    assert_eq!(saved(&s)["tests"][1]["id"], 1);
    s.key(Modifiers::ALT, Key::F8);
    s.wait(17);
    replace_field(&mut s, "重复完成");
    s.point_and_click("覆盖同名测试");
    s.wait(8);
    s.point_and_click("确认覆盖");
    s.wait(16);
    let data = saved(&s);
    assert_eq!(data["tests"][1]["scene"]["name"], "删除后再完成");
    assert_eq!(data["tests"][1]["id"], 1);
    s.point_and_click("删除测试");
    s.wait(14);
    s.point_and_click("确认删除");
    s.wait(11);
    assert_eq!(saved(&s)["tests"].as_array().unwrap().len(), 1);
    s.point_and_click("回到代码");
    s.wait(20);
    assert_eq!(s.app.work.editor.location(), cursor);
    assert!(
        s.ctx
            .memory(|m| m.has_focus(Id::new(("rustlab-code", s.app.work.dir.join(MAIN)))))
    );
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    s.command("我的回归测试");
    s.center("我的测试 1");
    s.key(Modifiers::NONE, Key::F6);
    s.wait(18);
    assert!(!s.app.sequence_visible());
    s.key(Modifiers::NONE, Key::F6);
    s.wait(20);
    s.center("运行这组操作");
    close(s.app)
}

fn compact(s: &mut Session) {
    s.app.state.reduce_motion = true;
    set_motion_enabled(&s.ctx, false);
    s.app.change_colors(&s.ctx, true, Accent::Ice);
    s.size = vec2(940., 620.) / 1.2;
    s.wait(6);
}

fn inside(s: &Session, labels: &[&str]) {
    let mut seen = vec![];
    for name in labels {
        let rect = s
            .labels
            .iter()
            .find(|(l, _)| l.trim() == *name)
            .unwrap_or_else(|| panic!("missing {name} {:?}", s.labels))
            .1;
        assert!(
            Rect::from_min_size(Pos2::ZERO, s.size).contains_rect(rect),
            "{name} at {rect:?}"
        );
        assert!(
            seen.iter().all(|r: &Rect| !r.intersects(rect)),
            "overlap {name} at {rect:?}, previous {seen:?} in {:?}",
            s.size
        );
        seen.push(rect);
    }
}

#[test]
fn regression_compact_light_and_conflicting_file_preserve_both_copies() -> Result<()> {
    let mut s = trial()?;
    compact(&mut s);
    inside(
        &s,
        &[
            "场景",
            "保存为回归测试",
            "我的测试 0",
            "运行这组操作",
            "回到代码",
        ],
    );
    capture(&mut s);
    inside(
        &s,
        &[
            "← 连续自测",
            "我的测试 1",
            "Rust 代码",
            "复制 Rust 测试",
            "回到代码",
            "改名",
            "上移",
            "下移",
            "删除测试",
            "只测这条",
            "运行全部",
            "保存的预期",
            "你的结果",
        ],
    );
    let file = s.app.db.root.join("regression-tests/04-10.json");
    fs::write(&file, b"external")?;
    s.point_and_click("← 连续自测");
    s.wait(6);
    s.point_and_click("删除后再完成");
    s.point_and_click("保存为回归测试");
    s.wait(6);
    s.point_and_click("保存测试");
    s.wait(6);
    assert_eq!(s.app.dialog, Some(Dialog::Regression));
    s.point_and_click("另存副本");
    s.wait(6);
    let path = fs::read_dir(&s.app.db.root)?
        .filter_map(|x| x.ok().map(|e| e.path()))
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("04-10-regression-copy-")
        })
        .unwrap();
    let data: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    assert_eq!(data["tests"].as_array().unwrap().len(), 2);
    assert_eq!(fs::read(file)?, b"external");
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    close(s.app)
}

fn wait_job(s: &mut Session) -> Result<()> {
    let start = Instant::now();
    assert!(s.app.run.job.is_some());
    while s.app.run.job.is_some() {
        ensure!(start.elapsed().as_secs() < 65, "{}", s.app.run.log);
        s.app.poll(&s.ctx);
        std::thread::sleep(Duration::from_millis(10));
    }
    s.wait(48);
    Ok(())
}

#[test]
#[ignore = "real egui regression playback, keyboard and stale result handling with Cargo"]
fn regression_real_interaction_run_replay_switch_repair_and_continuous_shortcuts() -> Result<()> {
    let mut s = trial()?;
    s.point_and_click("删除后再完成");
    s.wait(15);
    capture(&mut s);
    s.point_and_click("← 连续自测");
    s.wait(18);
    s.point_and_click("重复完成");
    s.wait(12);
    capture(&mut s);
    s.key(Modifiers::NONE, Key::F8);
    wait_job(&mut s)?;
    s.center("第 1 步断言失败");
    s.center("顺序不同");
    s.center("长度正确");
    let raw = s.app.run.log.clone();
    s.point_and_click("回放结果");
    s.wait(30);
    assert_eq!(s.app.run.log, raw);
    assert!(s.app.run.job.is_none());
    s.point_and_click("Rust 代码");
    s.wait(17);
    s.center("第 1 步 · 清单断言失败");
    s.point_and_click("我的测试 2");
    s.wait(16);
    s.point_and_click("下一步");
    s.wait(14);
    s.center("第 2 步 · 未验证");
    s.center("未验证");
    s.point_and_click("下一个问题");
    s.wait(30);
    s.center("第 3 步断言失败");
    s.center("完成状态不同");
    s.point_and_click("▶ 回放");
    s.wait(15);
    s.center("第 1 步符合预期");
    s.tick_after(vec![], 1.6);
    s.wait(4);
    s.center("第 2 步符合预期");
    s.point_and_click("暂停");
    s.tick_after(vec![], 4.);
    s.center("第 2 步符合预期");
    s.point_and_click("▶ 继续");
    s.tick_after(vec![], 1.6);
    s.wait(9);
    s.center("第 3 步断言失败");
    s.point_and_click("原始输出");
    s.wait(19);
    s.center("复制输出");
    assert!(s.app.run.job.is_none());
    assert_eq!(s.app.run.log, raw);
    s.point_and_click("case_002    重复完成    3 步");
    s.wait(15);
    s.center("第 3 步断言失败");
    s.key(Modifiers::CTRL | Modifiers::SHIFT, Key::F6);
    wait_job(&mut s)?;
    s.center("第 3 步断言失败");
    assert!(s.app.run.log.contains("running 1 test"));
    s.key(Modifiers::CTRL, Key::F6);
    wait_job(&mut s)?;
    s.center("第 3 步首次出现差异");
    s.app.run.sequence.verify_step(2, false);
    s.point_and_click("我的测试 2");
    s.wait(15);
    s.point_and_click("回到代码");
    s.wait(16);
    s.key(Modifiers::CTRL, Key::A);
    s.tick(vec![Event::Paste(s.app.lesson().solution.clone())]);
    s.wait(13);
    s.key(Modifiers::SHIFT, Key::F8);
    s.wait(18);
    s.center("上次结果 · 第 3 步");
    compact(&mut s);
    s.point_and_click("运行全部");
    wait_job(&mut s)?;
    s.center("第 2 步符合预期");
    s.center("2 条测试    通过 2    未通过 0");
    s.center("你的结果");
    assert_eq!(s.app.total(), 0);
    assert_eq!(s.app.prog(sequence::LESSON).failures, 0);
    assert_eq!(s.app.db.history("04-10")?.len(), 1);
    let mut s = s.restart()?;
    s.app.open_sequence_trial()?;
    s.wait(12);
    s.key(Modifiers::SHIFT, Key::F8);
    s.wait(12);
    assert!(s.app.run.result.is_none());
    assert!(!s.labels.iter().any(|(l, _)| l.contains("通过 2")));
    close(s.app)
}

#[test]
fn regression_wide_compact_toolbar_and_long_keyboard_list_never_start_a_job() -> Result<()> {
    let mut s = trial()?;
    s.point_and_click("删除后再完成");
    s.wait(14);
    s.point_and_click("复制编辑");
    s.wait(11);
    s.point_and_click("保存并选用");
    s.wait(12);
    capture(&mut s);
    let mut data = saved(&s);
    let base = data["tests"][0].clone();
    for i in 2..=64 {
        let mut t = base.clone();
        t["id"] = serde_json::json!(i);
        t["name"] = format!("第{i:02}条很长的自编回归测试名称，用键盘也能定位到这条").into();
        data["tests"].as_array_mut().unwrap().push(t);
    }
    data["next_id"] = 65.into();
    fs::write(
        s.app.db.root.join("regression-tests/04-10.json"),
        serde_json::to_vec(&data)?,
    )?;
    let mut s = s.restart()?;
    s.app.open_sequence_trial()?;
    s.wait(20);
    for width in [
        1320., 1280., 1240., 1200., 1130., 1090., 1060., 1040., 1020., 1000., 980., 950., 940.,
        880., 830., 784.,
    ] {
        s.size = vec2(width, 690.);
        s.wait(4);
        inside(
            &s,
            &["保存为回归测试", "我的测试 64", "运行这组操作", "回到代码"],
        );
    }
    compact(&mut s);
    s.key(Modifiers::SHIFT, Key::F8);
    s.wait(8);
    for _ in 1..64 {
        s.key(Modifiers::ALT | Modifiers::SHIFT, Key::PageDown);
    }
    s.wait(12);
    assert!(s.labels.iter().any(|(l, _)| l.starts_with("64  第64")));
    s.point_and_click("上移");
    s.wait(6);
    assert_eq!(saved(&s)["tests"][62]["id"], 64);
    s.key(Modifiers::ALT, Key::F8);
    s.wait(9);
    s.point_and_click("保存测试");
    s.wait(6);
    assert_eq!(s.app.dialog, Some(Dialog::Regression));
    assert!(s.labels.iter().any(|(l, _)| l.contains("最多可保存 64")));
    s.key(Modifiers::NONE, Key::Escape);
    s.wait(14);
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    close(s.app)
}

#[test]
fn regression_rule_review_recomputes_only_on_explicit_confirmation() -> Result<()> {
    let mut s = trial()?;
    capture(&mut s);
    let mut data = saved(&s);
    data["tests"][0]["rule"] = 9.into();
    data["tests"][0]["expected"][2][0][1] = false.into();
    fs::write(
        s.app.db.root.join("regression-tests/04-10.json"),
        serde_json::to_vec(&data)?,
    )?;
    let mut s = s.restart()?;
    s.app.open_sequence_trial()?;
    s.wait(16);
    s.key(Modifiers::SHIFT, Key::F8);
    s.wait(18);
    s.center("待复核");
    s.key(Modifiers::NONE, Key::F8);
    assert!(s.app.run.job.is_none());
    s.wait(20);
    s.point_and_click("复核预期");
    s.wait(16);
    s.point_and_click("取消");
    s.wait(18);
    assert_eq!(saved(&s), data);
    s.point_and_click("复核预期");
    s.wait(18);
    s.point_and_click("确认新预期");
    s.wait(18);
    s.center("未运行");
    let reviewed = saved(&s);
    assert_eq!(reviewed["tests"][0]["rule"], 1);
    assert_eq!(reviewed["tests"][0]["expected"][2][0][1], true);
    assert_eq!(reviewed["tests"][0]["scene"], data["tests"][0]["scene"]);
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    close(s.app)
}
