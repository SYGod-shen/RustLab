// Appended inside a private #[cfg(test)] module in a fresh project. A real
// assert fails the Cargo test. The client never reads a verdict from stdout.
fn observe(file: &mut ::std::fs::File, label: &str, f: fn(&str, &str) -> bool) {
    use ::std::io::Write as _;
    let actual = match ::std::panic::catch_unwind(|| f(TITLE, KEY)) {
        Ok(value) => value,
        Err(reason) => {
            file.write_all(b"!").unwrap();
            ::std::panic::resume_unwind(reason);
        }
    };
    let assertion = ::std::panic::catch_unwind(|| {
        if EXPECTED {
            ::std::assert!(actual, "{label}：预期 true，实际 false");
        } else {
            ::std::assert!(!actual, "{label}：预期 false，实际 true");
        }
    });
    file.write_all(if actual { b"1" } else { b"0" }).unwrap();
    if let Err(reason) = assertion {
        ::std::panic::resume_unwind(reason);
    }
}

#[test]
fn check() {
    let mut result = ::std::fs::File::create_new("case.out").unwrap();
    if COMPARE {
        // If the reference fails, control unwinds here. There is no credit for
        // an assertion that is inconsistent with the exercise specification.
        observe(&mut result, "参考实现", super::matches);
        observe(&mut result, "样本 A", |title, key| {
            title
                .to_ascii_lowercase()
                .starts_with(&key.trim().to_ascii_lowercase())
        });
    } else {
        observe(&mut result, "我的实现", super::matches);
    }
}
