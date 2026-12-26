use super::*;

fn trial(name: &str, small: bool) -> Result<Session> {
    let mut s = Session::new(name)?;
    if small {
        s.size = vec2(940., 620.) / 1.2;
        s.app.state.light = true;
        s.app.state.reduce_motion = true;
        set_motion_enabled(&s.ctx, false);
    }
    s.app.open_case_trial()?;
    s.wait(24);
    Ok(s)
}

fn read_notebook(s: &mut Session) -> Result<serde_json::Value> {
    s.app.persist()?;
    Ok(serde_json::from_slice(&fs::read(
        s.app.db.root.join("self-tests/07-08.json"),
    )?)?)
}

fn has(s: &Session, text: &str) -> bool {
    s.labels.iter().any(|(label, _)| label.contains(text))
}

#[test]
fn never_runs_on_edit_or_copy_and_preserves_incomplete_line_on_switch_and_restart() -> Result<()> {
    let mut s = trial("personal-edit", false)?;
    let files = s.app.work.files.clone();
    let history = s.app.db.history("07-08")?;
    assert!(!has(&s, "断言通过") && !has(&s, "命中开头"));
    s.point_and_click("检验用例");
    assert!(s.app.run.job.is_none());
    s.point_and_click("应该找到");
    s.point_and_click("rust");
    s.point_and_click("复制 Rust 测试");
    s.center("已复制完整测试");
    s.point_and_click("手写一行");
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("assert!(matches(");
    s.point_and_click("引导填写");
    s.wait(16);
    s.center("丢弃手写内容");
    s.point_and_click("取消");
    s.wait(16);
    assert_eq!(read_notebook(&mut s)?["draft"]["line"], "assert!(matches(");
    assert_eq!(s.app.work.files, files);
    let mut s = s.restart()?;
    s.app.open_case_trial()?;
    s.wait(20);
    s.center("assert!(matches(");
    s.point_and_click("引导填写");
    s.point_and_click("丢弃手写内容");
    let data = read_notebook(&mut s)?;
    assert!(data["draft"]["line"].is_null());
    assert_eq!(data["draft"]["key"], "rust");
    assert_eq!(data["draft"]["expected"], true);
    s.point_and_click("换题练习");
    s.point_and_click("开始练习");
    let data = read_notebook(&mut s)?;
    assert_eq!(data["draft"]["title"], "写周报");
    assert!(data["draft"]["expected"].is_null());
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    assert_eq!(s.app.db.history("07-08")?, history);
    assert_eq!(s.app.work.files, files);
    close(s.app)
}

#[test]
fn panel_resizes_and_keyboard_restores_the_editor_without_leaking_into_other_lessons() -> Result<()>
{
    let mut s = trial("personal-keys", false)?;
    s.key(Modifiers::NONE, Key::F6);
    s.wait(20);
    assert!(!s.app.case_lab_visible());
    s.app.work.editor.jump(11, 13);
    s.wait(4);
    let location = s.app.work.editor.location();
    s.command("打开写测试");
    assert!(s.app.case_lab_visible());
    let prev = s.panel("personal-tests").height();
    s.size = vec2(940., 620.) / 1.2;
    s.wait(17);
    assert!(s.panel("personal-tests").height() < prev);
    assert!(s.app.editor_area.unwrap().height() >= 110.);
    s.point_and_click("看结果");
    s.wait(30);
    s.center("这条测试能发现错误吗？");
    s.point_and_click("改用例");
    s.wait(30);
    s.center("应该找不到");
    s.point_and_click("回到代码");
    s.wait(22);
    assert_eq!(s.app.work.editor.location(), location);
    s.type_text("X");
    assert!(
        s.app.work.files[MAIN]
            .lines()
            .nth(10)
            .unwrap()
            .contains('X')
    );
    s.app.load_lesson(68, Mode::Task)?;
    s.wait(24);
    s.key(Modifiers::NONE, Key::F6);
    assert!(!s.app.case_lab_visible());
    assert!(!has(&s, "设计用例"));
    close(s.app)
}

#[test]
fn compact_results_do_not_leave_a_clipped_assertion_under_the_tabs() -> Result<()> {
    let mut s = trial("compact-results", true)?;
    s.point_and_click("应该找到");
    let preview = "assert!(matches(\"阅读 Rust 书籍\", \"阅读\"));";
    assert!(has(&s, preview));
    s.point_and_click("看结果");
    s.wait(5);
    s.center("这条测试能发现错误吗？");
    assert!(
        !has(&s, preview),
        "the previous section still peeks through"
    );
    s.point_and_click("改用例");
    s.wait(5);
    assert!(has(&s, preview));
    assert!(s.app.run.job.is_none());
    close(s.app)
}

#[test]
fn small_window_hints_never_fill_an_answer_and_tabs_keep_raw_string_literals() -> Result<()> {
    let mut s = trial("personal-small", true)?;
    s.point_and_click("提示");
    assert!(!has(&s, "03   assert!"));
    s.point_and_click("下一条提示");
    s.point_and_click("看示范断言");
    assert!(has(&s, "03   assert!"));
    s.point_and_click("继续填写");
    s.point_and_click("手写一行");
    let line = r##"assert!(!matches(r#"今天的"周报""#, "\tRust\t"));"##;
    s.type_text(line);
    s.point_and_click("引导填写");
    let data = read_notebook(&mut s)?;
    assert_eq!(data["draft"]["title"], "今天的\"周报\"");
    assert_eq!(data["draft"]["key"], "\tRust\t");
    assert_eq!(data["draft"]["expected"], false);
    s.point_and_click("Rust 代码");
    assert!(has(
        &s,
        r#"assert!(!matches("今天的\"周报\"", "\tRust\t"));"#
    ));
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    close(s.app)
}

fn wait_for_rust(s: &mut Session) -> Result<()> {
    let started = Instant::now();
    assert!(s.app.run.job.is_some());
    while s.app.run.job.is_some() {
        ensure!(
            started.elapsed() < Duration::from_secs(90),
            "{}",
            s.app.run.log
        );
        s.app.poll(&s.ctx);
        std::thread::sleep(Duration::from_millis(15));
    }
    s.wait(60);
    Ok(())
}

fn seed_list(count: usize, small: bool) -> Result<Session> {
    let mut s = Session::new("saved-tests-list")?;
    s.app.state.offline = true;
    if small {
        s.size = vec2(940., 620.) / 1.2;
        s.app.state.light = true;
        s.app.state.reduce_motion = true;
        set_motion_enabled(&s.ctx, false);
    }
    let rows: Vec<_> = (1..=count)
        .map(|id| {
            let (title, key) = match id {
                1 => ("RustLab", "\tRust\t"),
                2 => ("", ""),
                _ if id == count - 1 || id == count => ("阅读 Rust 书籍", "\tRust\t"),
                _ => ("练习", "练习"),
            };
            serde_json::json!({"id":id,"name":format!("测试用例 {id:02}"),"rule":1,
            "case":{"title":title,"key":key,"expected":true}})
        })
        .collect();
    let data = serde_json::json!({"format":2,"next_id":count+1,"editing":null,"saved":rows,
        "draft":{"title":"暂存","key":"关键词","expected":null,"line":"assert!(","name":"草稿"}});
    let folder = s.app.db.root.join("self-tests");
    fs::create_dir_all(&folder)?;
    fs::write(folder.join("07-08.json"), serde_json::to_vec_pretty(&data)?)?;
    s.app.open_case_trial()?;
    s.wait(20);
    s.point_and_click("我的测试");
    s.wait(20);
    Ok(s)
}

#[test]
fn long_list_reorders_by_id_and_preserves_an_unrelated_unfinished_draft() -> Result<()> {
    let mut s = seed_list(32, true)?;
    s.center("全部  32");
    s.center("样本 C  0");
    for _ in 0..11 {
        s.key(Modifiers::ALT, Key::PageDown);
    }
    s.wait(12);
    s.center("测试用例 12");
    s.point_and_click("上移");
    assert_eq!(read_notebook(&mut s)?["saved"][10]["id"], 12);
    s.point_and_click("改名");
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("测试用例 01");
    s.point_and_click("确认改名");
    assert!(has(&s, "已存在同名"));
    s.point_and_click("取消");
    s.wait(8);
    s.point_and_click("删除用例");
    s.point_and_click("确认删除");
    let data = read_notebook(&mut s)?;
    assert_eq!(data["draft"]["line"], "assert!(");
    assert_eq!(data["saved"].as_array().unwrap().len(), 31);
    assert!(
        !data["saved"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == 12)
    );
    assert!(s.app.run.job.is_none() && s.app.run.result.is_none());
    close(s.app)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn filter_and_failure_navigation_use_live_evidence_and_never_grade() -> Result<()> {
    let mut s = seed_list(12, false)?;
    s.key(Modifiers::NONE, Key::F8);
    wait_for_rust(&mut s)?;
    s.center("样本 A  2");
    s.center("样本 B  3");
    s.center("样本 C  1");
    s.center("已识别 3 种错误");
    assert!(has(&s, "未通过 2") && has(&s, "草稿未完成"));
    assert!(
        s.labels
            .iter()
            .any(|(value, r)| value == "测试用例 11" && r.center().x > 700.)
    );
    s.point_and_click("下一个问题");
    s.wait(16);
    assert!(
        s.labels
            .iter()
            .any(|(value, r)| value == "测试用例 12" && r.center().x > 700.)
    );
    s.point_and_click("回放结果");
    s.wait(80);
    assert!(s.app.run.job.is_none());
    s.point_and_click("样本 C  1");
    s.wait(18);
    assert!(has(&s, "1 条用例能识别它"));
    s.point_and_click("只测这条");
    wait_for_rust(&mut s)?;
    assert!(s.app.run.log.contains("running 1 test") && !s.app.run.log.contains("case_002"));
    assert!(has(&s, "本轮只测「测试用例 02」"));
    assert_eq!(read_notebook(&mut s)?["draft"]["line"], "assert!(");
    s.point_and_click("样本 C  1");
    s.wait(12);
    s.point_and_click("运行全部");
    wait_for_rust(&mut s)?;
    assert!(
        s.app.run.log.contains("running 12 tests"),
        "{}",
        s.app.run.log
    );
    s.center("样本 A  2");
    for count in [1, 0] {
        s.point_and_click("删除用例");
        s.point_and_click("确认删除");
        s.wait(18);
        s.center(&format!("样本 A  {count}"));
        s.center(&format!("样本 B  {}", count + 1));
        assert!(has(&s, "上次结果已过期"));
    }
    s.center("已识别 2 种错误");
    s.point_and_click("样本 B  1");
    s.wait(14);
    s.point_and_click("载入编辑");
    s.point_and_click("确认载入");
    s.wait(20);
    s.point_and_click("去掉 Tab");
    s.point_and_click("检验用例");
    wait_for_rust(&mut s)?;
    s.center("用例有效，暂未发现差异");
    s.point_and_click("保存用例");
    s.wait(14);
    s.point_and_click("确认保存");
    s.point_and_click("取消");
    assert_eq!(
        read_notebook(&mut s)?["saved"][0]["case"]["key"],
        "\tRust\t"
    );
    s.point_and_click("确认保存");
    s.point_and_click("确认覆盖");
    s.wait(18);
    s.center("样本 B  0");
    s.center("已识别 1 种错误");
    assert_eq!(read_notebook(&mut s)?["saved"][0]["case"]["key"], "Rust");
    assert_eq!(s.app.total(), 0);
    assert_eq!(s.app.prog(case_lab::LESSON).failures, 0);
    assert_eq!(s.app.db.history("07-08")?.len(), 1);
    close(s.app)
}

#[test]
#[ignore = "requires real Windows toolchain"]
fn check_save_rename_replay_retest_and_delete_by_real_widgets() -> Result<()> {
    let mut s = trial("personal-saved", false)?;
    s.app.state.offline = true;
    s.point_and_click("rust");
    s.point_and_click("应该找到");
    s.key(Modifiers::CTRL, Key::F6);
    wait_for_rust(&mut s)?;
    s.center("已识别样本 A");
    let log = s.app.run.log.clone();
    s.point_and_click("回放");
    s.wait(65);
    assert!(s.app.run.job.is_none());
    assert_eq!(s.app.run.log, log);
    s.point_and_click("保存用例");
    s.wait(20);
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("中间命中");
    s.point_and_click("确认保存");
    assert_eq!(read_notebook(&mut s)?["saved"][0]["name"], "中间命中");
    s.wait(16);
    s.point_and_click("改名");
    s.wait(15);
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("换名");
    s.point_and_click("取消");
    s.wait(16);
    assert_eq!(read_notebook(&mut s)?["saved"][0]["name"], "中间命中");
    s.point_and_click("改名");
    s.wait(15);
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("改名");
    s.point_and_click("确认改名");
    s.wait(16);
    assert_eq!(read_notebook(&mut s)?["saved"][0]["name"], "改名");
    s.point_and_click("设计用例");
    s.wait(15);
    s.point_and_click("Go");
    s.center("输入或预期已改动");
    s.point_and_click("测我的代码");
    assert!(s.app.run.job.is_none());
    s.point_and_click("我的测试");
    s.wait(15);
    s.point_and_click("载入编辑");
    s.point_and_click("确认载入");
    s.wait(15);
    assert_eq!(read_notebook(&mut s)?["draft"]["key"], "rust");
    s.key(Modifiers::CTRL | Modifiers::SHIFT, Key::F6);
    wait_for_rust(&mut s)?;
    s.center("未通过");
    s.point_and_click("回到代码");
    s.wait(18);
    s.key(Modifiers::CTRL, Key::A);
    let correct = s.app.lesson().solution.clone();
    s.tick(vec![Event::Paste(correct)]);
    s.key(Modifiers::NONE, Key::F6);
    s.wait(18);
    s.center("上次结果已过期，请重测");
    s.center("已识别样本 A");
    s.point_and_click("测我的代码");
    wait_for_rust(&mut s)?;
    s.center("通过");
    s.point_and_click("我的测试");
    s.wait(20);
    s.point_and_click("删除用例");
    s.point_and_click("取消");
    assert_eq!(read_notebook(&mut s)?["saved"][0]["name"], "改名");
    s.point_and_click("删除用例");
    s.point_and_click("确认删除");
    assert_eq!(read_notebook(&mut s)?["saved"], serde_json::json!([]));
    assert_eq!(s.app.total(), 0);
    assert_eq!(s.app.db.history("07-08")?.len(), 1);
    close(s.app)
}
