//! Ordered named tests and an independent draft. Never persist
//! learner source, compiled code, verdicts or logs with the inputs.
use super::model::{Case, Draft, MAX_FIELD, MAX_LINE, MAX_NAME};
use crate::sequence;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const PATH: &str = "self-tests/07-08.json";
const MAX_BYTES: usize = 256 * 1024;
pub const RULE: u32 = 1;
const FORMAT: u32 = 2;
pub const LIMIT: usize = 64;
pub type KeyId = u64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub id: KeyId,
    pub name: String,
    pub case: Case,
    pub rule: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notebook {
    format: u32,
    next_id: KeyId,
    pub draft: Draft,
    pub editing: Option<KeyId>,
    pub saved: Vec<Saved>,
}

impl Default for Notebook {
    fn default() -> Self {
        Self {
            format: FORMAT,
            next_id: 1,
            draft: Draft::default(),
            editing: None,
            saved: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Legacy {
    rule: u32,
    draft: Draft,
    saved: Option<LegacySlot>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySlot {
    name: String,
    case: Case,
}

impl Notebook {
    fn decode(bytes: &[u8]) -> Result<(Self, bool)> {
        if let Ok(old) = serde_json::from_slice::<Legacy>(bytes) {
            let mut data = Self {
                draft: old.draft,
                ..Self::default()
            };
            if let Some(slot) = old.saved {
                data.saved.push(Saved {
                    id: 1,
                    name: slot.name,
                    case: slot.case,
                    rule: old.rule,
                });
                data.next_id = 2;
            }
            return Ok((data, true));
        }
        Ok((
            serde_json::from_slice(bytes).context("个人测试文件内容损坏")?,
            false,
        ))
    }

    pub fn item(&self, id: KeyId) -> Option<&Saved> {
        self.saved.iter().find(|s| s.id == id)
    }

    pub fn named(&self, name: &str) -> Option<KeyId> {
        self.saved
            .iter()
            .find(|s| s.name.trim() == name.trim())
            .map(|s| s.id)
    }

    pub fn unique_name(&self, base: &str) -> String {
        if self.named(base).is_none() {
            return base.into();
        }
        let short = base.chars().take(MAX_NAME - 4).collect::<String>();
        (2..)
            .map(|n| format!("{short} {n}"))
            .find(|v| self.named(v).is_none())
            .unwrap()
    }

    fn validate(&self) -> Result<()> {
        ensure!(self.format == FORMAT, "个人测试文件版本不支持");
        ensure!(
            self.next_id > 0 && self.next_id < u64::MAX && self.saved.len() <= LIMIT,
            "测试编号或数量超出范围"
        );
        ensure!(
            self.editing.is_none_or(|id| self.item(id).is_some()),
            "找不到正在编辑的测试"
        );
        let d = &self.draft;
        ensure!(
            d.title.chars().count() <= MAX_FIELD
                && d.key.chars().count() <= MAX_FIELD
                && d.name.chars().count() <= MAX_NAME
                && d.line
                    .as_ref()
                    .is_none_or(|line| line.chars().count() <= MAX_LINE),
            "草稿超出长度限制"
        );
        let mut ids = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        for saved in &self.saved {
            ensure!(
                saved.id > 0 && saved.id < self.next_id && ids.insert(saved.id),
                "用例编号重复或无效"
            );
            ensure!(
                !saved.name.trim().is_empty()
                    && saved.name.chars().count() <= MAX_NAME
                    && names.insert(saved.name.trim()),
                "用例名称重复或无效"
            );
            saved.case.validate()?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Book {
    pub data: Notebook,
    previous: Notebook,
    bytes: Option<Vec<u8>>,
    legacy: bool,
    pub error: Option<String>,
    pub copy: Option<PathBuf>,
}

fn read(root: &Path) -> Result<Option<Vec<u8>>> {
    let path = root.join(PATH);
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            let bytes = sequence::read_records(&path, MAX_BYTES);
            ensure!(!bytes.is_empty(), "个人测试文件不可读取或为空");
            Ok(Some(bytes))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Book {
    pub fn load(root: &Path) -> Self {
        let load = || -> Result<Self> {
            let bytes = read(root)?;
            let (data, legacy) = match &bytes {
                Some(raw) => Notebook::decode(raw)?,
                None => (Notebook::default(), false),
            };
            data.validate()?;
            Ok(Self {
                previous: data.clone(),
                data,
                bytes,
                legacy,
                ..Default::default()
            })
        };
        load().unwrap_or_else(|e| Self {
            error: Some(format!("{e}，原文件已保留")),
            ..Default::default()
        })
    }

    pub fn dirty(&self) -> bool {
        self.data != self.previous
    }

    // Commit list changes and their related draft metadata as a single unit.
    // A failed save leaves the selection and the in-memory list usable.
    fn update<T>(
        &mut self,
        root: &Path,
        edit: impl FnOnce(&mut Notebook) -> Result<T>,
    ) -> Result<T> {
        let mut data = self.data.clone();
        let result = edit(&mut data)?;
        data.validate()?;
        let old = std::mem::replace(&mut self.data, data);
        if let Err(err) = self.write(root) {
            self.data = old;
            self.error.get_or_insert_with(|| err.to_string());
            return Err(err);
        }
        Ok(result)
    }

    pub fn save(
        &mut self,
        root: &Path,
        replace: Option<KeyId>,
        name: &str,
        case: Case,
    ) -> Result<KeyId> {
        let name = name.trim().to_owned();
        self.update(root, |data| {
            ensure!(
                data.named(&name).is_none_or(|id| Some(id) == replace),
                "名称已占用，请换个名字"
            );
            let id = if let Some(id) = replace {
                let saved = data
                    .saved
                    .iter_mut()
                    .find(|s| s.id == id)
                    .context("要更新的用例已不存在")?;
                saved.name.clone_from(&name);
                saved.case = case;
                saved.rule = RULE;
                id
            } else {
                ensure!(
                    data.saved.len() < LIMIT,
                    "最多保存 {LIMIT} 条测试，请先删除不用的用例"
                );
                let id = data.next_id;
                data.next_id += 1;
                data.saved.push(Saved {
                    id,
                    name: name.clone(),
                    case,
                    rule: RULE,
                });
                id
            };
            data.draft.name = name;
            data.editing = Some(id);
            Ok(id)
        })
    }

    pub fn rename(&mut self, root: &Path, id: KeyId, name: &str) -> Result<()> {
        let name = name.trim().to_owned();
        self.update(root, |data| {
            ensure!(
                data.named(&name).is_none_or(|existing| existing == id),
                "已存在同名测试，请换个名称"
            );
            let saved = data
                .saved
                .iter_mut()
                .find(|s| s.id == id)
                .context("找不到用例")?;
            if data.editing == Some(id) && data.draft.name == saved.name {
                data.draft.name.clone_from(&name);
            }
            saved.name = name;
            Ok(())
        })
    }

    pub fn remove(&mut self, root: &Path, id: KeyId) -> Result<()> {
        self.update(root, |data| {
            ensure!(data.item(id).is_some(), "找不到用例");
            data.saved.retain(|s| s.id != id);
            if data.editing == Some(id) {
                data.editing = None;
            }
            Ok(())
        })
    }

    pub fn move_by(&mut self, root: &Path, id: KeyId, delta: isize) -> Result<()> {
        self.update(root, |data| {
            let from = data
                .saved
                .iter()
                .position(|s| s.id == id)
                .context("找不到用例")?;
            let to = from
                .checked_add_signed(delta)
                .filter(|i| *i < data.saved.len())
                .context("已到列表边界")?;
            data.saved.swap(from, to);
            Ok(())
        })
    }

    pub fn flush(&mut self, root: &Path) -> Result<()> {
        if !self.dirty() {
            return Ok(());
        }
        if let Err(e) = self.write(root) {
            self.error.get_or_insert_with(|| e.to_string());
            // A damaged or externally changed file must never block the normal
            // editor. Preserve even incomplete manual input in a distinct file.
            if let Some(path) = &self.copy {
                let prev = serde_json::to_vec_pretty(&self.previous)?;
                let mut temp = NamedTempFile::new_in(root)?;
                temp.write_all(&serde_json::to_vec_pretty(&self.data)?)?;
                if sequence::read_records(path, MAX_BYTES) == prev {
                    temp.persist(path)?;
                    self.previous = self.data.clone();
                    return Ok(());
                }
            }
            self.save_copy(root)?;
        }
        Ok(())
    }

    fn write(&mut self, root: &Path) -> Result<()> {
        ensure!(self.error.is_none(), "个人测试文件有冲突，原件已保留");
        self.data.validate()?;
        let file = root.join(PATH);
        let parent = file.parent().context("个人测试目录无效")?;
        fs::create_dir_all(parent)?;
        let raw = serde_json::to_vec_pretty(&self.data)?;
        let mut temp = NamedTempFile::new_in(parent)?;
        temp.write_all(&raw)?;
        ensure!(read(root)? == self.bytes, "文件已在外部修改，原件已保留");
        if self.legacy
            && let Some(original) = &self.bytes
        {
            let mut backup = tempfile::Builder::new()
                .prefix("07-08-before-v2-")
                .suffix(".json")
                .tempfile_in(parent)?;
            backup.write_all(original)?;
            backup.keep()?;
            ensure!(
                read(root)? == self.bytes,
                "迁移过程中原文件已改变，已停止写入"
            );
        }
        if self.bytes.is_none() {
            temp.persist_noclobber(&file)?;
        } else {
            temp.persist(&file)?;
        }
        self.previous = self.data.clone();
        self.legacy = false;
        self.bytes = Some(raw);
        Ok(())
    }

    pub fn save_copy(&mut self, root: &Path) -> Result<()> {
        let raw = serde_json::to_vec_pretty(&self.data)?;
        let mut copy = tempfile::Builder::new()
            .prefix("07-08-copy-")
            .suffix(".json")
            .tempfile_in(root)?;
        copy.write_all(&raw)?;
        let (_, path) = copy.keep()?;
        self.copy = Some(path);
        self.previous = self.data.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_changes_and_invalid_json_preserve_the_original_and_unfinished_draft() -> Result<()>
    {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut book = Book::load(root);
        book.data.draft.line = Some("assert!(matches(".into());
        book.flush(root)?;
        let original = Book::load(root);
        assert_eq!(original.data, book.data);
        fs::write(root.join(PATH), b"external")?;
        book.data.draft.line = Some("assert!(matches(\"".into());
        book.flush(root)?;
        assert!(book.error.is_some());
        let path = book.copy.clone().unwrap();
        let copy = fs::read(&path)?;
        assert_eq!(serde_json::from_slice::<Notebook>(&copy)?, book.data);
        book.data.draft.key = "改过".into();
        book.flush(root)?;
        assert_eq!(book.copy.as_deref(), Some(path.as_path()));
        assert_eq!(
            serde_json::from_slice::<Notebook>(&fs::read(&path)?)?,
            book.data
        );
        fs::write(&path, b"edited elsewhere")?;
        book.data.draft.key = "再改".into();
        book.flush(root)?;
        assert_ne!(book.copy.as_deref(), Some(path.as_path()));
        assert_eq!(fs::read(&path)?, b"edited elsewhere");
        let mut broken = Book::load(root);
        assert!(broken.error.is_some());
        assert!(broken.remove(root, 1).is_err());
        assert_eq!(fs::read(root.join(PATH))?, b"external");
        Ok(())
    }
}
