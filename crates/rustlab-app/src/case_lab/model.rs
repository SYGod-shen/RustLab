//! A personal test is data. Even handwritten assertions are parsed and
//! re-emitted as string literals, never spliced into the learner's project.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Token, parenthesized};

pub const MAX_FIELD: usize = 128;
pub const MAX_LINE: usize = 3072;
pub const MAX_NAME: usize = 32;
pub const DEFAULT_TITLE: &str = "阅读 Rust 书籍";
pub const EXAMPLE: &str = r#"assert!(matches("阅读 Rust 书籍", "rust"));"#;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub title: String,
    pub key: String,
    pub expected: bool,
}

impl Case {
    pub fn assertion(&self) -> String {
        format!(
            "assert!({}matches({:?}, {:?}));",
            if self.expected { "" } else { "!" },
            self.title,
            self.key
        )
    }

    pub fn fn_name(source: &str) -> String {
        let mut name = "search_inside_title".to_owned();
        let mut index = 1;
        while source.contains(&name) {
            index += 1;
            name = format!("search_inside_title_{index}");
        }
        name
    }

    pub fn function(&self, source: &str) -> String {
        format!(
            "#[test]\nfn {}() {{\n    {}\n}}\n",
            Self::fn_name(source),
            self.assertion()
        )
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.title.chars().count() <= MAX_FIELD && self.key.chars().count() <= MAX_FIELD,
            "标题和关键词分别最多 {MAX_FIELD} 个字符"
        );
        Ok(())
    }

    /// Only used to paint a match after a reference test has succeeded.
    /// ASCII folding leaves UTF-8 byte offsets unchanged.
    pub fn hit(&self) -> Option<std::ops::Range<usize>> {
        let key = self.key.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        let start = self.title.to_ascii_lowercase().find(&key)?;
        Some(start..start + key.len())
    }
}

fn string(input: ParseStream<'_>) -> syn::Result<String> {
    let value = input.parse::<LitStr>()?;
    if !value.suffix().is_empty() {
        return Err(input.error("字符串字面量不能有后缀"));
    }
    Ok(value.value())
}

impl Parse for Case {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        if input.parse::<Ident>()? != "assert" {
            return Err(input.error("请用 assert!"));
        }
        input.parse::<Token![!]>()?;
        let expression;
        parenthesized!(expression in input);
        let expected = expression.parse::<Option<Token![!]>>()?.is_none();
        if expression.parse::<Ident>()? != "matches" {
            return Err(expression.error("请调用 matches"));
        }
        let args;
        parenthesized!(args in expression);
        let title = string(&args)?;
        args.parse::<Token![,]>()?;
        let key = string(&args)?;
        args.parse::<Option<Token![,]>>()?;
        expression.parse::<Option<Token![,]>>()?;
        if !args.is_empty() || !expression.is_empty() {
            return Err(input.error("只支持两个字符串参数"));
        }
        input.parse::<Token![;]>()?;
        Ok(Self {
            title,
            key,
            expected,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub title: String,
    pub key: String,
    pub expected: Option<bool>,
    pub line: Option<String>,
    pub name: String,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            title: DEFAULT_TITLE.into(),
            key: "阅读".into(),
            expected: None,
            line: None,
            name: "标题搜索".into(),
        }
    }
}

impl Draft {
    pub fn case(&self) -> Result<Case> {
        let case =
            if let Some(line) = &self.line {
                ensure!(
                    line.len() <= MAX_LINE * 4 && line.chars().count() <= MAX_LINE,
                    "断言过长"
                );
                ensure!(
                    !line.trim().is_empty(),
                    "写一条 assert! 断言，找不到时在 matches 前加 !"
                );
                syn::parse_str::<Case>(line).map_err(|_|anyhow::anyhow!(
                "只支持一条 assert!(matches(标题, 关键词)); 或其取反。两个参数都要用字符串。"
            ))?
            } else {
                Case {
                    title: self.title.clone(),
                    key: self.key.clone(),
                    expected: self
                        .expected
                        .ok_or_else(|| anyhow::anyhow!("先选一个预期结果"))?,
                }
            };
        case.validate()?;
        Ok(case)
    }

    pub fn start_writing(&mut self) {
        if self.line.is_none() {
            self.line = Some(self.case().map(|v| v.assertion()).unwrap_or_default());
        }
    }

    /// Returning to the form cannot silently erase malformed input.
    pub fn switch_to_form(&mut self) -> Result<()> {
        if self.line.as_ref().is_some_and(|s| s.trim().is_empty()) {
            self.line = None;
        } else {
            self.use_case(self.case()?);
        }
        Ok(())
    }

    pub fn use_case(&mut self, case: Case) {
        self.title = case.title;
        self.key = case.key;
        self.expected = Some(case.expected);
        self.line = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_literal_assertion_can_be_run() -> Result<()> {
        let mut d = Draft::default();
        assert!(d.case().is_err());
        d.start_writing();
        assert!(d.case().is_err());
        for rejected in [
            "assert!(true);",
            "assert!(other(\"foo\", \"bar\"));",
            "assert!(matches(x, \"\"));",
            "assert!(matches(\"x\", \"x\")); panic!();",
            "assert!(matches(\"a\", \"a\") || true);",
            r#"assert!(matches("a"foo, "b"));"#,
            r#"assert!(matches("a", "x", "b"));"#,
            r#"assert!(matches("a", "x"), "note");"#,
            r#"assert!!(matches("a", "a"));"#,
            r#"assert!(matches("a", "a"))"#,
        ] {
            d.line = Some(rejected.into());
            assert!(d.switch_to_form().is_err(), "{rejected}");
            assert_eq!(d.line.as_deref(), Some(rejected));
        }
        d.line = Some(r##" assert! ( ! matches( r#"写"周报"#, "\t\u{7532}\"\\", ) ); "##.into());
        d.switch_to_form()?;
        assert_eq!(d.title, "写\"周报");
        assert_eq!(d.key, "\t甲\"\\");
        assert_eq!(d.expected, Some(false));
        d.start_writing();
        let case = d.case()?;
        assert_eq!(case.title, d.title);
        assert_eq!(case.key, d.key);
        assert!(!case.expected);
        assert!(
            case.function("fn search_inside_title(){}")
                .contains("search_inside_title_2()")
        );
        Ok(())
    }

    #[test]
    fn matching_preserves_raw_input_and_unicode_offsets() {
        let mut c = syn::parse_str::<Case>(EXAMPLE).unwrap();
        c.key = "\tRuSt  ".into();
        assert_eq!(&c.title[c.hit().unwrap()], "Rust");
        c.key.clear();
        assert_eq!(c.hit(), None);
        assert!(c.validate().is_ok());
        c.title = "学".repeat(MAX_FIELD + 1);
        assert!(c.validate().is_err());
    }
}
