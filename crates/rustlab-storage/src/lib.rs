//! Only app state and snapshots are in SQLite. The live work is ordinary Cargo source.
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
    time::Duration,
};
pub type Files = BTreeMap<String, String>;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Progress {
    pub visited: bool,
    pub passed: bool,
    pub failures: usize,
    pub bookmarked: bool,
    pub note: String,
    pub last_file: String,
    pub demo: bool,
    pub line: usize,
    pub column: usize,
}
impl Progress {
    pub fn review(&self) -> bool {
        self.failures >= 2
    }
    pub fn mark(&mut self, success: bool) {
        if success {
            self.passed = true;
            self.failures = 0
        } else {
            self.failures += 1
        }
    }
    pub fn status(&self) -> &'static str {
        if self.review() {
            "待复习"
        } else if self.passed {
            "已通过"
        } else if self.visited {
            "学习中"
        } else {
            "未开始"
        }
    }
}
/// Follow-up work never contributes to the 120 course credits or wrong answers.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Practice {
    pub progress: Progress,
    pub assigned_on: Option<String>,
    pub skipped_on: Option<String>,
}

impl Practice {
    pub fn due(&self, today: &str) -> bool {
        !self.progress.passed
            && self.assigned_on.as_deref().is_some_and(|date| date < today)
            && self.skipped_on.as_deref() != Some(today)
    }
}

/// The preferred sizes, independent of temporary constraints on a small screen.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct WorkspaceLayout {
    pub guide_width: Option<f32>,
    pub terminal_height: Option<f32>,
    pub hide_guide: bool,
    pub hide_terminal: bool,
    pub compact_nav: bool,
    pub guide_right: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct WindowPlacement {
    /// Outer bounds in desktop pixels. Negative positions are valid on a second monitor.
    pub bounds: Option<[i32; 4]>,
    pub maximized: bool,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct State {
    pub current: usize,
    pub lessons: BTreeMap<String, Progress>,
    pub practices: BTreeMap<String, Practice>,
    pub seconds: u64,
    /// Unlike the old always-serialized `lsp: false`, this records an
    /// explicit override. Existing profiles use the new default once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rust_analyzer: Option<bool>,
    pub manual_completion_only: bool,
    pub offline: bool,
    pub scale: f32,
    pub reduce_motion: bool,
    pub light: bool,
    pub accent: String,
    pub layout: WorkspaceLayout,
    pub window: WindowPlacement,
    pub recent: Vec<usize>,
}
impl State {
    pub fn analyzer_enabled(&self) -> bool {
        self.rust_analyzer.unwrap_or(true)
    }
}
pub struct Store {
    db: Connection,
    pub root: PathBuf,
}
impl Store {
    /// Local ISO calendar dates compare lexicographically, including at DST boundaries.
    pub fn local_date(&self) -> Result<String> {
        Ok(self
            .db
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?)
    }

    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let db = Connection::open(root.join("rustlab.db"))?;
        db.busy_timeout(Duration::from_secs(2))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS state(id INTEGER PRIMARY KEY, data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY, lesson TEXT NOT NULL, label TEXT NOT NULL, created TEXT NOT NULL DEFAULT (datetime('now','localtime')), data TEXT NOT NULL);")?;
        Ok(Self { db, root })
    }
    pub fn load(&self) -> Result<State> {
        let value: Option<String> = self
            .db
            .query_row("SELECT data FROM state WHERE id=1", [], |r| r.get(0))
            .optional()?;
        match value {
            Some(s) => Ok(serde_json::from_str(&s)?),
            None => Ok(State::default()),
        }
    }
    pub fn save(&self, state: &State) -> Result<()> {
        self.db.execute(
            "INSERT INTO state VALUES (1,?1) ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE state.data<>excluded.data",
            params![serde_json::to_string(state)?],
        )?;
        Ok(())
    }
    /// First visit and its recovery point share one commit. Do not load the
    /// complete snapshot history just to find out if the project is new.
    pub fn opened(&self, state: &State, key: &str, files: &Files) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM history WHERE lesson=?1)",
            [key],
            |r| r.get(0),
        )?;
        if !exists {
            self.snapshot(key, "初始版本", files)?;
        }
        self.save(state)?;
        tx.commit()?;
        Ok(())
    }
    pub fn snapshot(&self, key: &str, label: &str, files: &Files) -> Result<()> {
        self.db.execute(
            "INSERT INTO history (lesson,label,data) VALUES (?1,?2,?3)",
            params![key, label, serde_json::to_string(files)?],
        )?;
        Ok(())
    }
    pub fn history(&self, key: &str) -> Result<Vec<(i64, String)>> {
        let mut q = self.db.prepare(
            "SELECT id, created || '    ' || label FROM history WHERE lesson=?1 ORDER BY id DESC",
        )?;
        let rows = q.query_map([key], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn recover(&self, key: &str, id: i64) -> Result<Files> {
        let s: String = self.db.query_row(
            "SELECT data FROM history WHERE lesson=?1 AND id=?2",
            params![key, id],
            |r| r.get(0),
        )?;
        Ok(serde_json::from_str(&s)?)
    }
    pub fn path(&self, key: &str) -> PathBuf {
        self.root.join("TaskFlow").join(key)
    }
    pub fn export(&self, key: &str, files: &Files) -> Result<PathBuf> {
        let dir = self.root.join("exports");
        fs::create_dir_all(&dir)?;
        let dest = dir.join(format!(
            "taskflow-{key}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        ));
        fs::create_dir(&dest)?;
        write_files(&dest, files)?;
        Ok(dest)
    }
}
fn checked(base: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty()
            && Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "无效路径 {name}"
    );
    Ok(base.join(name))
}
pub fn write_files(base: &Path, files: &Files) -> Result<()> {
    for (name, data) in files {
        write_file(base, name, data)?;
    }
    Ok(())
}
pub fn write_file(base: &Path, name: &str, data: &str) -> Result<()> {
    let file = checked(base, name)?;
    fs::create_dir_all(file.parent().context("无效目录")?)?;
    let pending = file.with_extension(format!("pending-{}", std::process::id()));
    fs::write(&pending, data)?;
    fs::rename(&pending, &file).with_context(|| format!("保存失败 {}", file.display()))?;
    Ok(())
}
pub fn read_or_install(base: &Path, defaults: &Files) -> Result<Files> {
    let mut files = Files::new();
    for (name, initial) in defaults {
        let path = checked(base, name)?;
        let text = match fs::read_to_string(path) {
            Ok(existing) => existing,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                write_file(base, name, initial)?;
                initial.clone()
            }
            Err(e) => return Err(e.into()),
        };
        files.insert(name.clone(), text);
    }
    Ok(files)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn semantic_default_migrates_legacy_profiles_and_remembers_opt_out() -> Result<()> {
        assert!(State::default().analyzer_enabled());
        for old in [r#"{}"#, r#"{"lsp":false,"current":12}"#, r#"{"lsp":true}"#] {
            let mut state: State = serde_json::from_str(old)?;
            assert!(state.analyzer_enabled());
            state.rust_analyzer = Some(false);
            let stored: State = serde_json::from_str(&serde_json::to_string(&state)?)?;
            assert!(!stored.analyzer_enabled());
            assert_eq!(stored.current, state.current);
        }
        Ok(())
    }
    #[test]
    fn preferences_preserve_earlier_learning_data() -> Result<()> {
        let json =
            r#"{"current":24,"scale":1.05,"lessons":{"03-05":{"note":"借用","passed":true}}}"#;
        let mut state: State = serde_json::from_str(json)?;
        assert_eq!(state.layout, WorkspaceLayout::default());
        assert_eq!(state.window, WindowPlacement::default());
        assert!(!state.light);
        state.light = true;
        state.accent = "rust".into();
        state.layout.guide_width = Some(412.);
        state.layout.guide_right = true;
        state.window.bounds = Some([-1600, 40, -480, 720]);
        let restored: State = serde_json::from_str(&serde_json::to_string(&state)?)?;
        assert_eq!(restored.window, state.window);
        assert_eq!(restored.layout, state.layout);
        assert!(restored.light && restored.accent == "rust");
        assert_eq!(restored.current, 24);
        assert!(restored.lessons["03-05"].passed);
        assert_eq!(restored.lessons["03-05"].note, "借用");
        Ok(())
    }
    #[test]
    fn followups_are_calendar_based_and_never_retroactive() {
        for (today, tomorrow, after) in [
            ("2028-02-28", "2028-02-29", "2028-03-01"),
            ("2026-12-31", "2027-01-01", "2027-01-02"),
        ] {
            let mut practice = Practice::default();
            assert!(!practice.due(today));
            practice.assigned_on = Some(today.into());
            assert!(!practice.due(today));
            assert!(practice.due(tomorrow));
            practice.skipped_on = Some(tomorrow.into());
            assert!(!practice.due(tomorrow));
            assert!(practice.due(after));
            practice.progress.mark(true);
            assert!(!practice.due(after));
        }
    }
    #[test]
    fn round_trip() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("rustlab-测试-{}", std::process::id()));
        let store = Store::open(dir.clone())?;
        let mut s = State::default();
        let p = s.lessons.entry("a".into()).or_default();
        p.note = "hello中文".into();
        p.mark(false);
        p.mark(false);
        assert!(p.review());
        p.mark(true);
        assert!(p.passed && !p.review());
        store.save(&s)?;
        assert_eq!(store.load()?.lessons["a"].note, "hello中文");
        let mut f = Files::from([("src/main.rs".into(), "old".into())]);
        let folder = store.path("a");
        read_or_install(&folder, &f)?;
        store.opened(&s, "a", &f)?;
        assert_eq!(store.history("a")?.len(), 1);
        f.insert("src/main.rs".into(), "new".into());
        store.opened(&s, "a", &f)?;
        assert_eq!(store.history("a")?.len(), 1);
        store.save(&s)?;
        assert_eq!(store.db.changes(), 0);
        assert_eq!(read_or_install(&folder, &f)?["src/main.rs"], "old");
        write_files(&folder, &f)?;
        assert_eq!(
            store.recover("a", store.history("a")?[0].0)?["src/main.rs"],
            "old"
        );
        assert!(write_file(&folder, "../bad", "").is_err());
        assert_eq!(
            fs::read_to_string(store.export("a", &f)?.join("src/main.rs"))?,
            "new"
        );
        drop(store);
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
