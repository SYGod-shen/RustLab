//! A case calls the submitted function once. Its typed comparisons and the
//! values shown in the UI come from that one invocation, including side effects.
use std::fmt::{Debug, Write};

mod examples;
pub use examples::Assessment;

#[derive(Clone, Debug)]
pub struct CheckSet {
    pub function: &'static str,
    pub signature: &'static str,
    pub cases: Vec<Case>,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub input: String,
    pub prompt: &'static str,
    pub fields: Vec<Field>,
    setup: String,
    args: String,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub label: &'static str,
    pub expected: String,
    expression: &'static str,
    compare_to: Option<&'static str>,
    hint: Option<&'static str>,
}

impl Field {
    fn new(label: &'static str, expression: &'static str, expected: impl Debug) -> Self {
        Self {
            label,
            expression,
            expected: format!("{expected:?}"),
            compare_to: None,
            hint: None,
        }
    }
}

impl Case {
    pub fn feedback(&self, verdict: &Verdict) -> &'static str {
        if let Verdict::Mismatch(values) = verdict {
            let mut failed = self.fields.iter().zip(values).filter(|(_, v)| !v.matched);
            if let Some((field, _)) = failed.next()
                && failed.next().is_none()
                && let Some(hint) = field.hint
            {
                return hint;
            }
        }
        self.prompt
    }

    fn new(
        input: impl Into<String>,
        args: impl Into<String>,
        expected: impl Debug,
        prompt: &'static str,
    ) -> Self {
        Self {
            input: input.into(),
            args: args.into(),
            prompt,
            setup: String::new(),
            fields: vec![Field::new("返回值", "actual", expected)],
        }
    }
    fn prepare(mut self, code: impl Into<String>) -> Self {
        self.setup = code.into();
        self
    }
    fn inspect(mut self, label: &'static str, expr: &'static str) -> Self {
        self.fields[0].label = label;
        self.fields[0].expression = expr;
        self
    }
    fn also(mut self, label: &'static str, expr: &'static str, expected: impl Debug) -> Self {
        self.fields.push(Field::new(label, expr, expected));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub matched: bool,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    Mismatch(Vec<Observation>),
    Failed,
    Unreported,
}

impl Verdict {
    pub fn observed(&self, index: usize) -> Option<&str> {
        if let Self::Mismatch(values) = self {
            return values.get(index).map(|v| v.value.as_str());
        }
        None
    }
}

impl CheckSet {
    fn new(
        function: &'static str,
        signature: &'static str,
        cases: impl IntoIterator<Item = Case>,
    ) -> Self {
        Self {
            function,
            signature,
            cases: cases.into_iter().collect(),
        }
    }

    pub(super) fn source(&self) -> anyhow::Result<String> {
        anyhow::ensure!(!self.cases.is_empty(), "缺少验收用例");
        // Keep a single signature constraint. A wrong function name or
        // parameter type should produce one error, not one per test.
        let mut source = format!(
            "    const CHECK: {} = super::{};\n",
            self.signature, self.function
        );
        for (i, case) in self.cases.iter().enumerate() {
            writeln!(source, "    #[test]\n    fn case_{i}() {{")?;
            writeln!(
                source,
                "        {}\n        let actual = CHECK({});",
                case.setup, case.args
            )?;
            for (j, field) in case.fields.iter().enumerate() {
                let expected = field.compare_to.unwrap_or(&field.expected);
                writeln!(
                    source,
                    "        let ok_{j} = ({}) == {expected};",
                    field.expression
                )?;
            }
            let all = (0..case.fields.len())
                .map(|i| format!("ok_{i}"))
                .collect::<Vec<_>>()
                .join(" && ");
            writeln!(source, "        if !({all}) {{")?;
            for (j, field) in case.fields.iter().enumerate() {
                writeln!(
                    source,
                    r#"            ::std::eprintln!("\nRustLab/case/{i}/{j}/{{ok_{j}}}={{:?}}", {});"#,
                    field.expression
                )?;
            }
            writeln!(
                source,
                "            ::std::panic!(\"用例 {} 未通过\");\n        }}\n    }}",
                i + 1
            )?;
        }
        Ok(source)
    }

    /// A marker alone cannot turn learner output into a result. The exact
    /// test must have ended, and every observed field must be unambiguous.
    pub fn results(&self, log: &str) -> Vec<Verdict> {
        self.cases
            .iter()
            .enumerate()
            .map(|(i, case)| {
                let prefix = format!("test rustlab_acceptance::case_{i} ... ");
                let mut matches = log.lines().filter_map(|line| line.strip_prefix(&prefix));
                match (matches.next(), matches.next()) {
                    (Some("ok"), None) => Verdict::Passed,
                    (Some("FAILED"), None) => {
                        let observations: Option<Vec<_>> = (0..case.fields.len())
                            .map(|j| {
                                let key = format!("RustLab/case/{i}/{j}/");
                                let mut lines = log.lines().filter_map(|l| l.strip_prefix(&key));
                                let (ok, value) = lines.next()?.split_once('=')?;
                                if value.is_empty() || lines.next().is_some() {
                                    return None;
                                }
                                Some(Observation {
                                    matched: ok.parse().ok()?,
                                    value: value.to_owned(),
                                })
                            })
                            .collect();
                        match observations {
                            Some(fields) if fields.iter().any(|v| !v.matched) => {
                                Verdict::Mismatch(fields)
                            }
                            _ => Verdict::Failed,
                        }
                    }
                    _ => Verdict::Unreported,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_panics_and_duplicate_reports_never_invent_values() {
        let checks = Assessment::Urgent.build();
        let log = "test rustlab_acceptance::case_0 ... ok\r\n\
                   test rustlab_acceptance::case_1 ... FAILED\r\n\
                   test rustlab_acceptance::case_2 ... FAILED\r\n\
                   RustLab/case/1/0/false=true\r\n\
                   test another_test ... ok\r\n";
        let r = checks.results(log);
        assert_eq!(r[0], Verdict::Passed);
        assert_eq!(r[1].observed(0), Some("true"));
        assert_eq!(r[2], Verdict::Failed);
        assert_eq!(r[3], Verdict::Unreported);
        assert_eq!(checks.results(&log.repeat(2)), vec![Verdict::Unreported; 4]);
        assert_eq!(Assessment::Clear.build().results(log)[1], Verdict::Failed);
    }
    #[test]
    fn all_stage_three_and_four_lessons_and_practices_have_cases() {
        let lessons = crate::catalog().unwrap();
        let practices = crate::practices().unwrap();
        assert_eq!(practices.keys().copied().collect::<Vec<_>>(), [24, 26, 27]);
        for lesson in lessons[20..40]
            .iter()
            .chain(practices.values().map(|(_, l)| l))
        {
            let spec = lesson.checks.as_ref().unwrap();
            assert!(spec.cases.len() >= 2);
            assert_eq!(lesson.tests.matches("#[test]").count(), spec.cases.len());
            assert!(
                spec.cases
                    .iter()
                    .all(|c| !c.prompt.is_empty() && !c.fields.is_empty())
            );
        }
    }
}
