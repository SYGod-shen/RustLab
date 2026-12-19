//! Versioned course assets. All lesson text is packaged inside the executable.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path};
mod advanced;
mod checks;
mod intermediate;
pub use checks::{Assessment, Case, CheckSet, Field, Observation, Verdict};

pub const STAGES: [&str; 12] = [
    "初识 Rust 与 Cargo",
    "基础语法",
    "所有权与借用",
    "数据结构与建模",
    "错误处理与文件",
    "泛型与抽象设计",
    "函数式与工程化",
    "智能指针与并发",
    "异步编程",
    "高级 Rust",
    "后端开发",
    "部署与毕业项目",
];
pub const MILESTONES: [&str; 12] = [
    "创建 TaskFlow 项目",
    "录入并展示一条任务",
    "校验标题并保留所有权",
    "实现增删改查和分类",
    "将任务保存至本地",
    "切换任务存储实现",
    "构建可测试的命令行工具",
    "并发处理任务",
    "异步调度任务",
    "掌握框架背后的语言特性",
    "构建 SQLite 任务 API",
    "独立验证并部署 TaskFlow",
];
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Lesson {
    pub stage: u8,
    pub number: u8,
    pub title: String,
    pub goal: String,
    pub explanation: String,
    pub example: String,
    pub starter: String,
    pub solution: String,
    pub tests: String,
    pub assessment: Option<Assessment>,
    #[serde(skip)]
    pub checks: Option<CheckSet>,
    pub hint: String,
    pub deps: String,
    pub files: BTreeMap<String, String>,
}
/// Stable keys keep projects and snapshots separate from course credit.
pub fn practices() -> anyhow::Result<BTreeMap<usize, (&'static str, Lesson)>> {
    let mut result = BTreeMap::new();
    for (key, data) in [
        (
            "03-05-archive",
            include_str!("../../../courses/03-05-archive.json"),
        ),
        (
            "03-07-processed",
            include_str!("../../../courses/03-07-processed.json"),
        ),
        (
            "03-08-body",
            include_str!("../../../courses/03-08-body.json"),
        ),
    ] {
        let mut lesson: Lesson = serde_json::from_str(data)?;
        lesson.prepare_checks()?;
        lesson.validate()?;
        anyhow::ensure!(
            key.starts_with(&format!("{}-", lesson.id())) && lesson.checks.is_some(),
            "复练编号或用例不符"
        );
        let parent = usize::from(lesson.stage - 1) * 10 + usize::from(lesson.number - 1);
        anyhow::ensure!(
            result.insert(parent, (key, lesson)).is_none(),
            "复练编号重复"
        );
    }
    Ok(result)
}
impl Lesson {
    fn prepare_checks(&mut self) -> anyhow::Result<()> {
        if let Some(kind) = self.assessment {
            anyhow::ensure!(self.tests.is_empty(), "重复定义验收用例");
            let spec = kind.build();
            self.tests = spec.source()?;
            self.checks = Some(spec);
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        stage: u8,
        number: u8,
        title: &str,
        goal: &str,
        explanation: &str,
        example: &str,
        starter: &str,
        solution: &str,
        tests: &str,
        hint: &str,
    ) -> Self {
        Self {
            stage,
            number,
            title: title.into(),
            goal: goal.into(),
            explanation: explanation.into(),
            example: example.into(),
            starter: starter.into(),
            solution: solution.into(),
            tests: tests.into(),
            hint: hint.into(),
            ..Default::default()
        }
    }
    pub fn id(&self) -> String {
        format!("{:02}-{:02}", self.stage, self.number)
    }
    pub fn package(&self) -> String {
        format!("taskflow-{}", self.id())
    }
    pub fn manifest(&self) -> String {
        format!(
            "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{}\n\n[workspace]\n",
            self.package(),
            self.deps
        )
    }
    pub fn acceptance(&self) -> String {
        format!(
            "\n#[cfg(test)]\nmod rustlab_acceptance {{\n    #[allow(unused_imports)]\n    use super::*;\n{}\n}}\n",
            self.tests
        )
    }
    pub fn project(&self, main: &str) -> BTreeMap<String, String> {
        let mut files = self.files.clone();
        files.insert("Cargo.toml".into(), self.manifest());
        files.insert("src/main.rs".into(), main.to_owned());
        files
    }
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            (1..=12).contains(&self.stage) && (1..=10).contains(&self.number),
            "无效编号"
        );
        for field in [
            &self.title,
            &self.goal,
            &self.explanation,
            &self.example,
            &self.starter,
            &self.solution,
            &self.tests,
            &self.hint,
        ] {
            anyhow::ensure!(!field.trim().is_empty(), "{} 缺少内容", self.id())
        }
        anyhow::ensure!(
            self.tests.contains("#[test]") || self.tests.contains("#[tokio::test"),
            "{} 缺少测试",
            self.id()
        );
        for file in self.files.keys() {
            anyhow::ensure!(
                !file.is_empty()
                    && Path::new(&file)
                        .components()
                        .all(|c| matches!(c, Component::Normal(_)))
                    && file != "src/main.rs"
                    && file != "Cargo.toml",
                "非法课程路径 {file}"
            )
        }
        Ok(())
    }
}
pub fn catalog() -> anyhow::Result<Vec<Lesson>> {
    let mut all: Vec<Lesson> =
        serde_json::from_str(include_str!("../../../courses/foundation.json"))?;
    all.extend(intermediate::lessons());
    all.extend(advanced::lessons());
    anyhow::ensure!(all.len() == 120, "课程数量不符");
    for (i, l) in all.iter_mut().enumerate() {
        l.prepare_checks()?;
        l.validate()?;
        anyhow::ensure!(
            (l.stage as usize, l.number as usize) == (i / 10 + 1, i % 10 + 1),
            "课程顺序异常 {}",
            l.id()
        )
    }
    Ok(all)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contents() {
        let lessons = catalog().unwrap();
        assert!(lessons.iter().all(|l| l.starter != l.solution));
        assert!(lessons[24].example.contains("is_valid_title"));
    }
    #[test]
    fn deny_escape() {
        let mut lesson = catalog().unwrap().remove(0);
        lesson.files.insert("../oops".into(), "bad".into());
        assert!(lesson.validate().is_err());
    }
}
