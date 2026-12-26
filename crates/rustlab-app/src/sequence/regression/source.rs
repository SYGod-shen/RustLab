//! One generator for the copyable test and the private Cargo project. The
//! instrumented version wraps the same call and assertions to record the
//! return value and items before a failing assertion unwinds this one test.
use super::{
    Test,
    model::{List, Op},
};
use std::fmt::Write as _;

fn command(op: &Op) -> String {
    match op {
        Op::Add(title) => format!("Command::Add({title:?}.into())"),
        _ => format!("Command::{}", op.code()),
    }
}

fn list(items: &List, observed: bool) -> String {
    if items.is_empty() {
        return "Vec::<(String, bool)>::new()".into();
    }
    // In a large suite, let rustc compile one conversion for every array
    // instead of tens of thousands of individual allocations in the harness.
    let values = items
        .iter()
        .map(|(title, done)| {
            if observed {
                format!("({title:?}, {done})")
            } else {
                format!("({title:?}.into(), {done})")
            }
        })
        .collect::<Vec<_>>();
    if observed {
        format!("items(&[{}])", values.join(", "))
    } else if items.len() > 3 || values.iter().any(|v| v.chars().count() > 32) {
        format!("vec![\n        {},\n    ]", values.join(",\n        "))
    } else {
        format!("vec![{}]", values.join(", "))
    }
}

impl Test {
    pub fn function(&self) -> String {
        format!("rustlab_0410_{:04}", self.id)
    }

    pub fn code(&self, source: &str) -> String {
        let base = self.function();
        let mut name = base.clone();
        let mut i = 1;
        while source.contains(&name) {
            i += 1;
            name = format!("{base}_{i}");
        }
        self.render(None).replacen(&base, &name, 1)
    }

    pub fn render(&self, target: Option<&str>) -> String {
        let observed = target.is_some();
        let name = target.map_or_else(|| self.function(), str::to_owned);
        let mut source = format!("#[test]\nfn {name}() {{\n");
        if observed {
            writeln!(source, "    let mut record = Record::new(\"{name}.out\");").unwrap();
        }
        writeln!(
            source,
            "    let mut v = {};",
            list(&self.scene.initial, observed)
        )
        .unwrap();
        for (i, (op, wanted)) in self.scene.steps.iter().zip(&self.expected).enumerate() {
            let step = i + 1;
            let call = if observed { "record.apply" } else { "apply" };
            writeln!(
                source,
                "\n    // 第 {step} 步\n    let len = {call}(&mut v, {});",
                command(op)
            )
            .unwrap();
            let indent = if observed {
                source.push_str("    record.check(|| {\n");
                "        "
            } else {
                "    "
            };
            let check = if observed {
                "::std::assert_eq!"
            } else {
                "assert_eq!"
            };
            writeln!(
                source,
                "{indent}{check}(len, {}, \"第 {step} 步 · 返回长度\");",
                wanted.len()
            )
            .unwrap();
            writeln!(
                source,
                "{indent}{check}(v, {}, \"第 {step} 步 · 清单\");",
                list(wanted, observed)
            )
            .unwrap();
            if observed {
                source.push_str("    });\n");
            }
        }
        if observed {
            source.push_str("    record.finish();\n");
        }
        source.push_str("}\n");
        source
    }
}
