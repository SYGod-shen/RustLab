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

#[test]
#[ignore = "requires real Windows toolchain"]
fn check_save_rename_replay_retest_and_delete_by_real_widgets() -> Result<()> {
    let mut s = trial("personal-saved", false)?;
    s.app.state.offline = true;
    s.point_and_click("rust");
    s.point_and_click("应该找到");
    s.key(Modifiers::CTRL, Key::F6);
    wait_for_rust(&mut s)?;
    s.center("已识别这个错误");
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
    assert_eq!(read_notebook(&mut s)?["saved"]["name"], "中间命中");
    s.point_and_click("中间命中");
    s.key(Modifiers::CTRL, Key::A);
    s.type_text("改名");
    s.point_and_click("确认保存");
    s.point_and_click("取消");
    assert_eq!(read_notebook(&mut s)?["saved"]["name"], "中间命中");
    s.point_and_click("确认保存");
    s.point_and_click("确认覆盖");
    assert_eq!(read_notebook(&mut s)?["saved"]["name"], "改名");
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
    s.center("已识别这个错误");
    s.point_and_click("测我的代码");
    wait_for_rust(&mut s)?;
    s.center("通过");
    s.point_and_click("我的测试");
    s.wait(20);
    s.point_and_click("删除用例");
    s.point_and_click("取消");
    assert_eq!(read_notebook(&mut s)?["saved"]["name"], "改名");
    s.point_and_click("删除用例");
    s.point_and_click("确认删除");
    assert!(read_notebook(&mut s)?["saved"].is_null());
    assert_eq!(s.app.total(), 0);
    assert_eq!(s.app.db.history("07-08")?.len(), 1);
    close(s.app)
}
