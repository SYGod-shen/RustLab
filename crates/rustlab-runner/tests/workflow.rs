//! Real toolchain smoke tests. Run explicitly on a development machine.
use rustlab_runner::{Action, Event, Request, start};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

fn project(source: &str) -> tempfile::TempDir {
    let tmp = tempfile::Builder::new()
        .prefix("RustLab 练习 ")
        .tempdir()
        .unwrap();
    fs::create_dir(tmp.path().join("src")).unwrap();
    fs::write(
        tmp.path().join("Cargo.toml"),
        "[package]\nname='sample'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
    )
    .unwrap();
    fs::write(tmp.path().join("src/main.rs"), source).unwrap();
    tmp
}

fn execute(path: &Path, action: Action, cancel_when_started: bool) -> (bool, Vec<Event>, String) {
    let mut job = start(Request {
        action,
        cwd: path.to_path_buf(),
        input: "任务一\n".to_owned(),
        args: vec!["两 个".to_owned(), "--debug".to_owned()],
    });
    let mut events = vec![];
    let mut output = String::new();
    let start = Instant::now();
    loop {
        assert!(
            start.elapsed() < Duration::from_secs(90),
            "timeout: {output}"
        );
        for event in job.poll() {
            match event {
                Event::Output(ref s) => {
                    output.push_str(s);
                    if cancel_when_started && s.contains("READY") {
                        job.cancel()
                    }
                }
                Event::Finished {
                    success, cancelled, ..
                } => {
                    assert_eq!(cancelled, cancel_when_started, "{output}");
                    return (success, events, output);
                }
                _ => {}
            }
            events.push(event);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "requires the host's native Rust linker and rustfmt"]
fn compile_run_test_format_and_borrow_diagnostic() {
    let tmp = project(
        r##"fn main(){
        let mut title = String::new();
        std::io::stdin().read_line(&mut title).unwrap();
        println!("{}={}", std::env::args().skip(1).collect::<Vec<_>>().join("/"), title.trim());
        println!(r#"{{"reason":"compiler-artifact"}}"#);
    }
    #[test] fn example() { assert_eq!(1 + 2, 3); }
    "##,
    );
    for action in [
        Action::Probe,
        Action::Format,
        Action::Check,
        Action::Test,
        Action::Run,
    ] {
        let (success, _, output) = execute(tmp.path(), action, false);
        assert!(success, "{action:?}: {output}");
        if action == Action::Run {
            assert!(output.contains("两 个/--debug=任务一"), "{output}");
            assert!(
                output.contains(r#"{"reason":"compiler-artifact"}"#),
                "{output}"
            );
        }
    }
    fs::write(
        tmp.path().join("src/main.rs"),
        "fn main() {\nlet a = String::new();\ndrop(a);\ndrop(a);\n}",
    )
    .unwrap();
    let (success, events, output) = execute(tmp.path(), Action::Check, false);
    assert!(!success);
    assert!(
        events.iter().any(|e| matches!(e,
            Event::Diagnostic { code, line: 4, column: 6, .. } if code == "E0382"
        )),
        "{output}"
    );
}

#[test]
#[ignore = "requires the host's native Rust linker"]
fn stop_a_running_exercise() {
    let tmp = project(
        r#"fn main() {
        println!("READY");
        std::thread::sleep(std::time::Duration::from_secs(2));
        std::fs::write("unexpected.txt", "LATE").unwrap();
        println!("LATE");
    }"#,
    );
    let (success, _, output) = execute(tmp.path(), Action::Run, true);
    assert!(!success);
    assert!(!output.contains("LATE"), "{output}");
    #[cfg(windows)]
    {
        std::thread::sleep(Duration::from_millis(2200));
        assert!(!tmp.path().join("unexpected.txt").exists());
    }
}
