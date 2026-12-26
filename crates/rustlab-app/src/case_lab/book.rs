//! The trial has one named test and a separate ungraded draft. Never persist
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
const MAX_BYTES: usize = 64 * 1024;
const RULE: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub name: String,
    pub case: Case,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notebook {
    rule: u8,
    pub draft: Draft,
    pub saved: Option<Saved>,
}

impl Default for Notebook {
    fn default() -> Self {
        Self {
            rule: RULE,
            draft: Draft::default(),
            saved: None,
        }
    }
}

impl Notebook {
    fn validate(&self) -> Result<()> {
        ensure!(self.rule == RULE, "用例规则版本不同，请另存后复核");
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
        if let Some(saved) = &self.saved {
            ensure!(
                !saved.name.trim().is_empty() && saved.name.chars().count() <= MAX_NAME,
                "用例名称无效"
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
            let data: Notebook = match &bytes {
                Some(raw) => serde_json::from_slice(raw).context("个人测试文件内容损坏")?,
                None => Notebook::default(),
            };
            data.validate()?;
            Ok(Self {
                previous: data.clone(),
                data,
                bytes,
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

    pub fn remember(&mut self, root: &Path, slot: Option<Saved>) -> Result<()> {
        let old = std::mem::replace(&mut self.data.saved, slot);
        if let Err(err) = self.write(root) {
            self.data.saved = old;
            self.error = Some(err.to_string());
            return Err(err);
        }
        Ok(())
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
        if self.bytes.is_none() {
            temp.persist_noclobber(&file)?;
        } else {
            temp.persist(&file)?;
        }
        self.previous = self.data.clone();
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
        assert!(broken.remember(root, None).is_err());
        assert_eq!(fs::read(root.join(PATH))?, b"external");
        Ok(())
    }
}
