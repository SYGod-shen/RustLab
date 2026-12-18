//! Disposable installer fixture. Write the v0.3.3 schema independently of
//! Store, then reopen it through the candidate version's production API.
use anyhow::{Result, ensure};
use rusqlite::Connection;
use rustlab_storage::Store;
use std::{fs, path::PathBuf};

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let mode = args.next().expect("seed or check");
    let root = PathBuf::from(args.next().expect("disposable profile path"));
    let source = root.join("TaskFlow/03-09/src/main.rs");
    let db = root.join("rustlab.db");
    let code = "fn main() { /* 我的练习 */ }\n";
    if mode == "seed" {
        // Never overwrite an existing learner profile.
        fs::create_dir(&root)?;
        fs::create_dir_all(source.parent().unwrap())?;
        fs::write(source, code)?;
        Connection::open(db)?.execute_batch(r#"
            CREATE TABLE state(id INTEGER PRIMARY KEY, data TEXT NOT NULL);
            CREATE TABLE history(id INTEGER PRIMARY KEY, lesson TEXT NOT NULL, label TEXT NOT NULL,
              created TEXT NOT NULL DEFAULT (datetime('now','localtime')), data TEXT NOT NULL);
            INSERT INTO state VALUES(1,'{"current":28,"seconds":321,"lessons":{"03-09":{"visited":true,"passed":true,"bookmarked":true,"note":"生命周期"}}}');
            INSERT INTO history(lesson,label,data) VALUES('03-09','手动保存','{"src/main.rs":"fn main() {}"}');
        "#)?;
    } else {
        ensure!(mode == "check" && db.is_file());
        let store = Store::open(root)?;
        let state = store.load()?;
        let p = &state.lessons["03-09"];
        ensure!(state.current == 28 && state.seconds == 321);
        ensure!(p.visited && p.passed && p.bookmarked && p.note == "生命周期");
        ensure!(fs::read_to_string(source)? == code);
        let history = store.history("03-09")?;
        ensure!(history.len() == 1 && history[0].1.contains("手动保存"));
        ensure!(store.recover("03-09", history[0].0)?["src/main.rs"] == "fn main() {}");
    }
    Ok(())
}
