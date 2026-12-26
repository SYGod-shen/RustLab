//! A regression is an independent copy. The only input to capture is a
//! validated scenario, never a previous run or the contents of the log.
use super::super::{
    Scenario,
    model::{self, List},
    read_records,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub(super) const RULE: u32 = 1;
const FORMAT: u32 = 1;
const LIMIT: usize = 64;
pub(super) const NAME: usize = 32;
pub(super) const PATH: &str = "regression-tests/04-10.json";
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Test {
    pub id: u64,
    pub name: String,
    pub rule: u32,
    pub scene: Scenario,
    // A list also encodes the required return value, its length.
    pub expected: Vec<List>,
}

impl Test {
    pub fn capture(id: u64, scene: &Scenario) -> Self {
        Self {
            id,
            name: scene.name.clone(),
            rule: RULE,
            scene: scene.clone(),
            expected: scene.expected(),
        }
    }

    pub fn same_check(&self, other: &Self) -> bool {
        self.id == other.id
            && self.rule == other.rule
            && self.scene.initial == other.scene.initial
            && self.scene.steps == other.scene.steps
            && self.expected == other.expected
    }

    pub fn validate(&self) -> Result<()> {
        self.scene.validate()?;
        ensure!(self.id > 0 && self.rule > 0, "测试编号或规则版本无效");
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= NAME
                && !self.name.chars().any(char::is_control),
            "名称需要 1 至 {NAME} 个字，不能换行"
        );
        ensure!(
            self.expected.len() == self.scene.steps.len()
                && self.expected.iter().all(|list| list.len()
                    <= model::MAX_ITEMS + model::MAX_STEPS
                    && list
                        .iter()
                        .all(|(s, _)| s.chars().count() <= model::MAX_TITLE)),
            "保存的预期清单不完整或超出限制"
        );
        if self.rule == RULE {
            ensure!(
                self.expected == self.scene.expected(),
                "保存的预期与题意不符，已停止使用这份文件"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Notebook {
    format: u32,
    pub next_id: u64,
    pub tests: Vec<Test>,
}

impl Default for Notebook {
    fn default() -> Self {
        Self {
            format: FORMAT,
            next_id: 1,
            tests: vec![],
        }
    }
}

impl Notebook {
    pub fn get(&self, id: u64) -> Option<&Test> {
        self.tests.iter().find(|t| t.id == id)
    }

    pub fn position(&self, id: u64) -> Result<usize> {
        self.tests
            .iter()
            .position(|t| t.id == id)
            .context("未找到这条回归测试")
    }

    pub fn named(&self, name: &str) -> Option<&Test> {
        self.tests.iter().find(|t| t.name.trim() == name.trim())
    }

    pub fn draft(&self, scene: &Scenario) -> Test {
        let mut test = Test::capture(self.next_id, scene);
        if self.named(&test.name).is_some() {
            test.name = (2..)
                .map(|n| format!("{} {n}", scene.name))
                .find(|s| self.named(s).is_none())
                .unwrap();
        }
        test
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(self.format == FORMAT, "回归测试文件版本不支持");
        ensure!(self.next_id > 0 && self.next_id < u64::MAX, "测试编号无效");
        ensure!(self.tests.len() <= LIMIT, "最多可保存 {LIMIT} 条回归测试");
        let mut ids = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        for t in &self.tests {
            t.validate()?;
            ensure!(
                t.id < self.next_id && ids.insert(t.id),
                "测试编号无效或重复"
            );
            ensure!(names.insert(t.name.trim()), "测试名称重复，请换个名字");
        }
        Ok(())
    }

    pub fn put(&mut self, mut item: Test, replace: Option<u64>) -> Result<u64> {
        item.name = item.name.trim().into();
        ensure!(
            self.named(&item.name).is_none_or(|t| Some(t.id) == replace),
            "已有同名测试"
        );
        if let Some(id) = replace {
            let index = self.position(id)?;
            item.id = id;
            self.tests[index] = item;
            Ok(id)
        } else {
            ensure!(
                self.tests.len() < LIMIT,
                "最多可保存 {LIMIT} 条回归测试，请先删除不用的测试"
            );
            let id = self.next_id;
            item.id = id;
            self.next_id = id.checked_add(1).context("测试编号已用尽")?;
            self.tests.push(item);
            Ok(id)
        }
    }

    pub fn remove(&mut self, id: u64) -> Result<Option<u64>> {
        let from = self.position(id)?;
        self.tests.remove(from);
        Ok(self
            .tests
            .get(from)
            .or_else(|| self.tests.last())
            .map(|t| t.id))
    }

    pub fn move_by(&mut self, id: u64, by: isize) -> Result<()> {
        let from = self.position(id)?;
        let to = from
            .checked_add_signed(by)
            .filter(|i| *i < self.tests.len())
            .context("已到列表边界")?;
        self.tests.swap(from, to);
        Ok(())
    }

    fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let raw = serde_json::to_vec(self)?;
        ensure!(
            raw.len() <= MAX_BYTES,
            "回归测试文件超过 8 MiB，请减少测试数量"
        );
        Ok(raw)
    }

    pub fn copy_to(&self, home: &Path) -> Result<PathBuf> {
        let bytes = self.encode()?;
        let mut file = tempfile::Builder::new()
            .prefix("04-10-regression-copy-")
            .suffix(".json")
            .tempfile_in(home)?;
        file.write_all(&bytes)?;
        Ok(file.keep()?.1)
    }
}

#[derive(Default)]
pub(super) struct Book {
    pub data: Notebook,
    previous: Option<Vec<u8>>,
    pub error: Option<String>,
}

fn read(home: &Path) -> Result<Option<Vec<u8>>> {
    let path = home.join(PATH);
    let parent = path.parent().context("回归测试目录无效")?;
    match fs::symlink_metadata(parent) {
        Ok(meta) => {
            ensure!(meta.is_dir() && !meta.is_symlink(), "回归测试目录无效");
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(
                    meta.file_attributes() & 0x400 == 0,
                    "回归测试目录不能为链接"
                );
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            let bytes = read_records(&path, MAX_BYTES);
            ensure!(!bytes.is_empty(), "无法读取回归测试文件或文件为空");
            Ok(Some(bytes))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Book {
    pub fn load(home: &Path) -> Self {
        let load = || -> Result<Self> {
            let Some(raw) = read(home)? else {
                return Ok(Self::default());
            };
            let data: Notebook = serde_json::from_slice(&raw).context("回归测试文件损坏")?;
            data.validate()?;
            Ok(Self {
                previous: Some(raw),
                data,
                error: None,
            })
        };
        load().unwrap_or_else(|e| Self {
            error: Some(format!("{e}，原文件已保留")),
            ..Default::default()
        })
    }

    // Construct the prospective file separately, so neither a rejected
    // overwrite nor a failed rename can change the current selection or list.
    pub fn commit(&mut self, home: &Path, next: Notebook) -> Result<()> {
        let raw = next.encode()?;
        let write = || -> Result<()> {
            ensure!(self.error.is_none(), "请另存副本，原文件已保留");
            let path = home.join(PATH);
            let parent = path.parent().context("回归测试目录无效")?;
            fs::create_dir_all(parent)?;
            ensure!(
                read(home)? == self.previous,
                "回归测试已在别处修改，原文件已保留"
            );
            let mut temp = NamedTempFile::new_in(parent)?;
            temp.write_all(&raw)?;
            temp.as_file().sync_all()?;
            if self.previous.is_none() {
                temp.persist_noclobber(path)?;
            } else {
                ensure!(
                    read(home)? == self.previous,
                    "回归测试已在别处修改，原文件已保留"
                );
                temp.persist(path)?;
            }
            Ok(())
        };
        if let Err(e) = write() {
            self.error.get_or_insert_with(|| e.to_string());
            return Err(e);
        }
        self.data = next;
        self.previous = Some(raw);
        Ok(())
    }
}
