//! The rendered examples and the actual Cargo tests share a single case list.
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TitleChecks {
    pub function: String,
    pub cases: Vec<(String, bool)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Passed,
    Mismatch(bool),
    Failed,
    Unreported,
}

impl TitleChecks {
    pub(super) fn source(&self) -> anyhow::Result<String> {
        anyhow::ensure!(
            !self.cases.is_empty() && !self.function.is_empty(),
            "标题用例不完整"
        );
        let mut source = String::new();
        for (i, (input, expected)) in self.cases.iter().enumerate() {
            writeln!(
                source,
                r#"    #[test]
    fn title_case_{i}() {{
        let title = String::from({input:?});
        let check: fn(&str) -> bool = {function};
        let actual = check(&title);
        std::assert_eq!(title, {input:?});
        std::assert!(actual == {expected}, "RustLab/title/{i}={{actual}}");
    }}"#,
                function = self.function
            )?;
        }
        Ok(source)
    }

    /// Only a finished, named libtest case can supply a verdict. The assertion
    /// records the actual value only after the learner's function returned.
    /// A panic inside the function must never be presented as a boolean.
    pub fn results(&self, log: &str) -> Vec<Verdict> {
        self.cases
            .iter()
            .enumerate()
            .map(|(i, (_, expected))| {
                let status = format!("test rustlab_acceptance::title_case_{i} ... ");
                let mut outcomes = log.lines().filter_map(|l| l.strip_prefix(&status));
                match (outcomes.next(), outcomes.next()) {
                    (Some("ok"), None) => Verdict::Passed,
                    (Some("FAILED"), None) => {
                        let marker = format!("RustLab/title/{i}=");
                        let mut values = log.lines().filter_map(|l| l.strip_prefix(&marker));
                        match (
                            values.next().and_then(|s| s.parse::<bool>().ok()),
                            values.next(),
                        ) {
                            (Some(v), None) if v != *expected => Verdict::Mismatch(v),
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
    fn missing_tests_panics_and_duplicate_results_never_invent_outputs() {
        let lessons = crate::catalog().unwrap();
        let checks = lessons[24].title_checks.as_ref().unwrap();
        let log = "test rustlab_acceptance::title_case_0 ... ok\r\n\
                   test rustlab_acceptance::title_case_1 ... FAILED\r\n\
                   test rustlab_acceptance::title_case_2 ... FAILED\r\n\
                   RustLab/title/1=true\r\n\
                   test another_test ... ok\r\n";
        assert_eq!(
            checks.results(log),
            [
                Verdict::Passed,
                Verdict::Mismatch(true),
                Verdict::Failed,
                Verdict::Unreported
            ]
        );
        assert_eq!(checks.results(&log.repeat(2)), [Verdict::Unreported; 4]);
        assert_eq!(
            crate::archive_practice()
                .unwrap()
                .title_checks
                .unwrap()
                .cases
                .len(),
            5
        );
    }
}
