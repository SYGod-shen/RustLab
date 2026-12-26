//! Build known pre-v0.7 profiles from raw SQLite, then check compatibility
//! with the same storage API as the client. Only seed a fresh directory.
use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use rustlab_storage::{Files, Store, write_files};
use std::{
    fs,
    path::{Path, PathBuf},
};

const LESSON: &str = "03-09";
const CODE: &str = "fn main() { /* 我的练习 */ }\n";
const KEY: &str = "03-07-processed";
const DRAFT: &str = "fn mark_processed(title: &mut String) -> usize {\n    let before = title.len();\n    todo!()\n}\nfn main() {}\n";
const MARKER: &str = ".rustlab-upgrade-fixture";
fn graded(version: &str) -> &'static [&'static str] {
    if version == "06" {
        &["04-10", "05-10", "07-08"]
    } else {
        &["04-10", "05-10"]
    }
}

fn seed(root: &Path, version: &str) -> Result<()> {
    fs::create_dir(root)?;
    fs::write(root.join(MARKER), version)?;
    let source = root.join("TaskFlow/03-09/src/main.rs");
    fs::create_dir_all(source.parent().unwrap())?;
    fs::write(source, CODE)?;
    let mut state = serde_json::json!({
        "current":28, "seconds":321, "recent":[28,26],
        "lessons":{
            "03-09":{"visited":true,"passed":true,"bookmarked":true,"note":"生命周期"},
            "03-07":{"visited":true,"passed":true,"last_file":"src/main.rs","line":3,"column":5}
        }
    });
    for &lesson in graded(version) {
        state["lessons"][lesson] = serde_json::json!({
            "visited": true, "passed": true, "failures": 0, "note": format!("旧版已通过 {lesson}")
        });
    }
    if version == "06" {
        // A passed lesson can still be in review after later failed attempts.
        state["lessons"]["07-08"]["failures"] = serde_json::json!(2);
    }
    if version != "03" {
        state["lessons"]["03-05"] = serde_json::json!({"visited":true,"passed":true});
        state["lessons"]["03-08"] = serde_json::json!({"visited":true,"passed":true});
        state["scale"] = serde_json::json!(1.2);
        state["light"] = serde_json::json!(true);
        state["reduce_motion"] = serde_json::json!(true);
        state["accent"] = serde_json::json!("ice");
        state["rust_analyzer"] = serde_json::json!(false);
        state["layout"] = serde_json::json!({"guide_right":true,"guide_width":364.0});
    }
    let connection = Connection::open(root.join("rustlab.db"))?;
    connection.execute_batch(r#"
        CREATE TABLE state(id INTEGER PRIMARY KEY, data TEXT NOT NULL);
        CREATE TABLE history(id INTEGER PRIMARY KEY, lesson TEXT NOT NULL, label TEXT NOT NULL,
          created TEXT NOT NULL DEFAULT (datetime('now','localtime')), data TEXT NOT NULL);
        INSERT INTO history(lesson,label,data) VALUES('03-09','手动保存','{"src/main.rs":"fn main() {}"}');
    "#)?;
    for &lesson in graded(version) {
        let snapshot = serde_json::json!({"src/main.rs": format!("// {lesson} 旧版快照")});
        connection.execute(
            "INSERT INTO history(lesson,label,data) VALUES(?1,'验收通过',?2)",
            params![lesson, snapshot.to_string()],
        )?;
    }
    connection.execute(
        "INSERT INTO state VALUES (1,?1)",
        params![state.to_string()],
    )?;
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().expect("fixture mode");
    let mode = mode.to_str().expect("expected an ASCII fixture mode");
    let root = PathBuf::from(args.next().expect("disposable profile path"));
    match mode {
        "seed" => return seed(&root, "03"),
        "seed04" => return seed(&root, "04"),
        "seed06" => return seed(&root, "06"),
        _ => {}
    }
    ensure!(
        matches!(mode, "check" | "draft" | "checkdraft" | "checkreopen"),
        "unknown fixture mode"
    );
    ensure!(root.join("rustlab.db").is_file());
    let marker = fs::read_to_string(root.join(MARKER))?;
    ensure!(
        matches!(marker.as_str(), "03" | "04" | "06"),
        "not a test profile"
    );
    let store = Store::open(root)?;
    let mut state = store.load()?;
    let p = &state.lessons[LESSON];
    if mode == "checkreopen" {
        // Opening 04-10 twice, 05-10 and 07-08 must not duplicate recent entries.
        ensure!(
            state.current == 67 && state.seconds >= 321 && state.recent == [67, 49, 39, 28, 26]
        );
    } else {
        ensure!(state.current == 28 && state.seconds == 321 && state.recent == [28, 26]);
    }
    let expected_passes = match marker.as_str() {
        "03" => 4,
        "04" => 6,
        _ => 7,
    };
    ensure!(state.lessons.values().filter(|p| p.passed).count() == expected_passes);
    ensure!(state.lessons.values().filter(|p| p.review()).count() == usize::from(marker == "06"));
    for &lesson in graded(&marker) {
        let previous = &state.lessons[lesson];
        let failures = if lesson == "07-08" { 2 } else { 0 };
        ensure!(previous.visited && previous.passed && previous.failures == failures);
        ensure!(previous.note == format!("旧版已通过 {lesson}"));
        let passes = store.history(lesson)?;
        ensure!(passes.len() == 1 && passes[0].1.ends_with("验收通过"));
        ensure!(
            store.recover(lesson, passes[0].0)?["src/main.rs"] == format!("// {lesson} 旧版快照")
        );
    }
    ensure!(p.visited && p.passed && p.bookmarked && p.note == "生命周期");
    let parent = &state.lessons["03-07"];
    ensure!(
        parent.passed
            && parent.last_file == "src/main.rs"
            && (parent.line, parent.column) == (3, 5)
    );
    ensure!(fs::read_to_string(store.path(LESSON).join("src/main.rs"))? == CODE);
    let history = store.history(LESSON)?;
    ensure!(history.len() == 1 && history[0].1.contains("手动保存"));
    ensure!(store.recover(LESSON, history[0].0)?["src/main.rs"] == "fn main() {}");
    if marker != "03" {
        ensure!(state.lessons["03-05"].passed && state.lessons["03-08"].passed);
        ensure!(state.scale == 1.2 && state.light && state.reduce_motion && state.accent == "ice");
        ensure!(
            !state.analyzer_enabled()
                && state.layout.guide_right
                && state.layout.guide_width == Some(364.)
        );
    }
    if mode == "checkdraft" || mode == "checkreopen" {
        let practice = &state.practices[KEY];
        let p = &practice.progress;
        ensure!(state.practices.len() == 1 && !practice.due("2099-01-01"));
        ensure!(p.visited && !p.passed && p.note == "先记录原长度" && (p.line, p.column) == (2, 5));
        ensure!(p.failures == 0 && p.last_file == "src/main.rs");
        ensure!(fs::read_to_string(store.path(KEY).join("src/main.rs"))? == DRAFT);
        let history = store.history(KEY)?;
        ensure!(history.len() == 1 && store.recover(KEY, history[0].0)?["src/main.rs"] == DRAFT);
    } else {
        ensure!(
            state.practices.is_empty(),
            "existing passes must not schedule reminders"
        );
        if mode == "draft" {
            ensure!(!store.path(KEY).exists());
            let p = &mut state.practices.entry(KEY.into()).or_default().progress;
            p.visited = true;
            p.note = "先记录原长度".into();
            p.line = 2;
            p.column = 5;
            p.last_file = "src/main.rs".into();
            let files=Files::from([
                ("src/main.rs".into(),DRAFT.into()),
                ("Cargo.toml".into(),"[package]\nname=\"taskflow-03-07\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[workspace]\n".into())
            ]);
            write_files(&store.path(KEY), &files)?;
            store.opened(&state, KEY, &files)?;
        }
    }
    println!(
        "Verified {mode} profile v{marker}: {expected_passes}/120 passes, history, review, settings and sources."
    );
    Ok(())
}
