//! Only link sites explicitly related by rustc in the same source file.
//! A changed diagnostic format should leave an ordinary diagnostic intact.
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub line: usize,
    pub column: usize,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTrace {
    pub binding: Option<Site>,
    pub moved: Site,
    pub reused: Site,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    SharedThenMutable,
    MutableThenShared,
    TwoMutable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trace {
    Move(MoveTrace),
    Borrow {
        kind: Conflict,
        first: Site,
        conflict: Site,
        later: Site,
    },
    Types {
        origin: Option<Site>,
        value: Site,
        expected: String,
        found: String,
    },
}

impl Trace {
    pub(super) fn parse(code: &str, spans: &[Value], primary: &Value) -> Option<Self> {
        if spans.iter().filter(|s| s["is_primary"] == true).count() != 1 {
            return None;
        }
        let file = primary["file_name"].as_str()?;
        let site = |span: &Value| {
            if span["file_name"].as_str()? != file || span["line_start"] != span["line_end"] {
                return None;
            }
            let line = usize::try_from(span["line_start"].as_u64()?).ok()?;
            let column = usize::try_from(span["column_start"].as_u64()?).ok()?;
            let source = span["text"][0]["text"].as_str()?.to_owned();
            (line > 0 && column > 0 && column <= source.chars().count()).then_some(Site {
                line,
                column,
                source,
            })
        };
        let secondary = |label: &str| {
            let mut candidates = spans
                .iter()
                .filter(|s| s["is_primary"] == false && s["label"] == label);
            let only = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            site(only)
        };
        let label = primary["label"].as_str()?;
        let value = site(primary)?;
        let (kind, first, later) = match (code, label) {
            ("E0382", label) if label.ends_with("after move") => {
                let mut bindings = spans.iter().filter(|s| {
                    s["label"]
                        .as_str()
                        .is_some_and(|l| l.starts_with("move occurs because "))
                });
                let binding = bindings.next().and_then(site);
                return Some(Self::Move(MoveTrace {
                    binding: binding.filter(|_| bindings.next().is_none()),
                    moved: secondary("value moved here")?,
                    reused: value,
                }));
            }
            ("E0502", "mutable borrow occurs here") => (
                Conflict::SharedThenMutable,
                "immutable borrow occurs here",
                "immutable borrow later used here",
            ),
            ("E0502", "immutable borrow occurs here") => (
                Conflict::MutableThenShared,
                "mutable borrow occurs here",
                "mutable borrow later used here",
            ),
            ("E0499", "second mutable borrow occurs here") => (
                Conflict::TwoMutable,
                "first mutable borrow occurs here",
                "first borrow later used here",
            ),
            ("E0308", label) => {
                let (expected, found) = label.strip_prefix("expected ")?.split_once(", found ")?;
                if expected.is_empty() || found.is_empty() || found.contains(", found ") {
                    return None;
                }
                return Some(Self::Types {
                    origin: secondary("expected due to this"),
                    value,
                    expected: expected.trim_matches('`').to_owned(),
                    found: found.trim_matches('`').to_owned(),
                });
            }
            _ => return None,
        };
        Some(Self::Borrow {
            kind,
            first: secondary(first)?,
            conflict: value,
            later: secondary(later)?,
        })
    }

    pub fn matches_source(&self, source: &str) -> bool {
        let matches = |site: &Site| {
            site.line
                .checked_sub(1)
                .and_then(|index| source.lines().nth(index))
                == Some(site.source.as_str())
        };
        match self {
            Self::Move(m) => m.binding.iter().chain([&m.moved, &m.reused]).all(matches),
            Self::Borrow {
                first,
                conflict,
                later,
                ..
            } => [first, conflict, later].into_iter().all(matches),
            Self::Types { origin, value, .. } => origin.iter().chain([value]).all(matches),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn span(primary: bool, line: usize, label: &str) -> Value {
        json!({
            "is_primary":primary, "file_name":"src/main.rs",
            "line_start":line, "line_end": line, "column_start":1,
            "text":[{"text":format!("第{line}行")}], "label":label
        })
    }

    #[test]
    fn ambiguous_missing_or_unrelated_sites_do_not_produce_a_borrow_story() {
        let primary = span(true, 4, "mutable borrow occurs here");
        let first = span(false, 2, "immutable borrow occurs here");
        let last = span(false, 5, "immutable borrow later used here");
        let valid = [primary.clone(), last.clone(), first.clone()];
        let trace = Trace::parse("E0502", &valid, &primary).unwrap();
        assert!(trace.matches_source("一\n第2行\n三\n第4行\n第5行"));
        assert!(!trace.matches_source("一\n其他\n三\n第4行\n第5行"));
        assert!(Trace::parse("E0502", &valid[..2], &primary).is_none());
        for (key, value) in [
            ("file_name", json!("src/other.rs")),
            ("line_end", json!(3)),
            ("column_start", json!(0)),
            ("is_primary", json!(true)),
        ] {
            let mut invalid = valid.clone();
            invalid[2][key] = value;
            assert!(Trace::parse("E0502", &invalid, &primary).is_none());
        }
        let duplicate = [first.clone(), first, last, primary.clone()];
        assert!(Trace::parse("E0502", &duplicate, &primary).is_none());
    }

    #[test]
    fn types_only_come_from_an_explicit_expected_found_label() {
        let invalid = span(true, 1, "mismatched types");
        assert!(Trace::parse("E0308", std::slice::from_ref(&invalid), &invalid).is_none());
        let value = span(true, 1, "expected `usize`, found `&str`");
        let Some(Trace::Types {
            expected,
            found,
            origin,
            ..
        }) = Trace::parse("E0308", std::slice::from_ref(&value), &value)
        else {
            panic!()
        };
        assert_eq!(expected, "usize");
        assert_eq!(found, "&str");
        assert!(origin.is_none());
    }
}
