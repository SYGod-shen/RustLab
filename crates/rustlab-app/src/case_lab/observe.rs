// Appended inside a private #[cfg(test)] module. The function under test is
// evaluated once. Cargo receives the original assertion panic after recording
// the other independent samples, even when more than one implementation fails.
fn run_case(path: &str, title: &str, key: &str, expected: bool) {
    use ::std::io::Write as _;
    let mut file = ::std::fs::File::create_new(path).unwrap();
    let mut observe = |label: &str, f: fn(&str, &str) -> bool| {
        let actual = match ::std::panic::catch_unwind(|| f(title, key)) {
            Ok(value) => value,
            Err(reason) => {
                file.write_all(b"!").unwrap();
                ::std::panic::resume_unwind(reason);
            }
        };
        let result = ::std::panic::catch_unwind(|| {
            if expected {
                ::std::assert!(actual, "{label}：预期 true，实际 false");
            } else {
                ::std::assert!(!actual, "{label}：预期 false，实际 true");
            }
        });
        file.write_all(if actual { b"1" } else { b"0" }).unwrap();
        result
    };
    let mut result = observe(
        if COMPARE {
            "参考实现"
        } else {
            "我的实现"
        },
        super::matches,
    );
    // A wrong expectation stops before any sample. Result::and evaluates
    // all three arguments, retaining the first panic for the test harness.
    if COMPARE && result.is_ok() {
        let a = observe("样本 A", |title, key| {
            title
                .to_ascii_lowercase()
                .starts_with(&key.trim().to_ascii_lowercase())
        });
        let b = observe("样本 B", |title, key| {
            title
                .to_ascii_lowercase()
                .contains(&key.trim_matches(' ').to_ascii_lowercase())
        });
        let c = observe("样本 C", |title, key| {
            !title.is_empty()
                && title
                    .to_ascii_lowercase()
                    .contains(&key.trim().to_ascii_lowercase())
        });
        result = a.and(b).and(c);
    }
    if let Err(reason) = result {
        ::std::panic::resume_unwind(reason);
    }
}
