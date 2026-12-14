//! Run with `mise exec -- cargo run -p rustlab-course --example audit`.
//! Check lesson code in isolated packages and share compiled dependencies.

use anyhow::{Context, Result, ensure};
use rustlab_course::Lesson;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BAD_EXAMPLE: &str = "03-05";

fn prepare(dir: &Path, lessons: &[Lesson]) -> Result<()> {
    let mut members = String::new();
    for lesson in lessons {
        let id = lesson.id();
        members.push_str(&format!("    \"{id}\",\n"));
        let package = dir.join(&id);
        let mut files = lesson.project(&format!("{}\n{}", lesson.solution, lesson.acceptance()));
        let mut manifest = lesson
            .manifest()
            .trim_end()
            .strip_suffix("[workspace]")
            .context("Unexpected lesson manifest")?
            .to_owned();
        // The demo and the tested solution share the same dependencies,
        // sibling modules, fixtures and working directory.
        manifest.push_str(&format!(
            "\n[[bin]]\nname = \"{}\"\npath = \"src/main.rs\"\n\
             \n[[bin]]\nname = \"demo-{id}\"\npath = \"src/rustlab_demo.rs\"\ntest = false\n",
            lesson.package()
        ));
        if id == BAD_EXAMPLE {
            manifest.push_str(
                "required-features = [\"borrow-error\"]\n[features]\nborrow-error = []\n",
            );
        }
        files.insert("Cargo.toml".into(), manifest);
        ensure!(
            files
                .insert("src/rustlab_demo.rs".into(), lesson.example.clone())
                .is_none(),
            "{id} already contains src/rustlab_demo.rs"
        );
        for (relative, content) in files {
            let path = package.join(relative);
            fs::create_dir_all(path.parent().context("missing lesson directory")?)?;
            fs::write(&path, content).with_context(|| path.display().to_string())?;
        }
    }
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[workspace]\nresolver = \"3\"\nmembers = [\n{members}]\n[profile.dev]\ndebug = 0\n"
        ),
    )?;
    Ok(())
}

#[derive(Default)]
struct Build {
    success: bool,
    bins: BTreeSet<String>,
    tests: BTreeMap<String, PathBuf>,
    integrations: BTreeMap<String, PathBuf>,
    errors: Vec<(String, String)>,
}

fn cargo(dir: &Path, target: &Path, args: &[&str], expected_error: bool) -> Result<Build> {
    eprintln!("› cargo {} --keep-going", args.join(" "));
    let mut cmd = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    let mut child = cmd
        .current_dir(dir)
        .args(args)
        .args([
            "--keep-going",
            "--message-format=json",
            "--quiet",
            "--target-dir",
        ])
        .arg(target)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut build = Build::default();
    let lines = BufReader::new(child.stdout.take().context("missing Cargo output")?).lines();
    for line in lines {
        let line = line?;
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            eprintln!("{line}");
            continue;
        };
        let name = msg["target"]["name"].as_str().unwrap_or("unknown");
        match msg["reason"].as_str() {
            Some("compiler-message") if msg["message"]["level"] == "error" => {
                let code = msg["message"]["code"]["code"].as_str().unwrap_or("");
                if code.is_empty()
                    && msg["message"]["message"]
                        .as_str()
                        .is_some_and(|s| s.starts_with("aborting due to "))
                {
                    continue;
                }
                if !expected_error || code != "E0382" {
                    eprintln!(
                        "[{name}] {}",
                        msg["message"]["rendered"]
                            .as_str()
                            .or_else(|| msg["message"]["message"].as_str())
                            .unwrap_or("compilation error")
                    );
                }
                build.errors.push((name.to_owned(), code.to_owned()));
            }
            Some("compiler-artifact") if msg["target"]["kind"][0] == "bin" => {
                build.bins.insert(name.to_owned());
                if msg["profile"]["test"] == true
                    && let Some(path) = msg["executable"].as_str()
                {
                    build.tests.insert(name.to_owned(), PathBuf::from(path));
                }
            }
            Some("compiler-artifact") if msg["target"]["kind"][0] == "test" => {
                if let (Some(src), Some(exe)) = (
                    msg["target"]["src_path"].as_str(),
                    msg["executable"].as_str(),
                ) {
                    // Cargo target names are not unique across packages.
                    let source = Path::new(src);
                    let id = source
                        .parent()
                        .and_then(Path::parent)
                        .and_then(Path::file_name)
                        .context("missing integration test package")?;
                    let file = source
                        .file_name()
                        .context("missing integration test file")?;
                    let key = format!("{}/tests/{}", id.to_string_lossy(), file.to_string_lossy());
                    build.integrations.insert(key, PathBuf::from(exe));
                }
            }
            _ => {}
        }
    }
    build.success = child.wait()?.success();
    Ok(build)
}

fn harness(package: &Path, binary: &Path, acceptance: bool) -> Result<bool> {
    // A file keeps both streams drained even for a failing test with a large
    // assertion diff. No background reader can outlive the timeout.
    let log_path = package
        .join(binary.file_name().context("missing test executable name")?)
        .with_extension("log");
    let log = fs::File::create(&log_path)?;
    let mut command = Command::new(binary);
    let mut child = command
        .args(["--test-threads=1", "--format=pretty", "--color=never"])
        .current_dir(package)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()
        .with_context(|| format!("launch {}", binary.display()))?;
    drop(command);
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() >= Duration::from_secs(30) {
            let _ = child.kill();
            child.wait()?;
            eprintln!("Timed out after 30s: {}", binary.display());
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let output = fs::read_to_string(log_path)?;
    let prefix = if acceptance {
        "test rustlab_acceptance::"
    } else {
        "test "
    };
    let passed = status.success()
        && output
            .lines()
            .any(|s| s.starts_with(prefix) && s.ends_with(" ... ok"));
    if !passed {
        eprintln!("{}: {output}", binary.display());
    }
    Ok(passed)
}

fn verify(dir: &Path, target: &Path, lessons: &[Lesson]) -> Result<()> {
    let checked = cargo(dir, target, &["check", "--workspace", "--bins"], false)?;
    eprintln!("[{BAD_EXAMPLE}] Intentional borrow error: checking for E0382.");
    let broken = cargo(
        dir,
        target,
        &[
            "check",
            "-p",
            "taskflow-03-05",
            "--features",
            "borrow-error",
            "--bin",
            "demo-03-05",
        ],
        true,
    )?;
    let expected = !broken.success
        && !broken.errors.is_empty()
        && broken
            .errors
            .iter()
            .all(|(name, code)| name == "demo-03-05" && code == "E0382");
    if !expected {
        eprintln!("[03-05] expected E0382 only, got {:?}", broken.errors);
    } else {
        eprintln!("[03-05] E0382 confirmed.");
    }
    // Building in one invocation avoids paying Cargo startup and dependency
    // resolution costs for every lesson. Execute each harness in its own cwd.
    let compiled = cargo(dir, target, &["build", "--workspace", "--tests"], false)?;
    let mut failed = Vec::new();
    for lesson in lessons {
        if lesson.number == 1 {
            eprintln!("Running stage {:02} acceptance tests…", lesson.stage);
        }
        let id = lesson.id();
        let name = lesson.package();
        let demo = if id == BAD_EXAMPLE {
            expected
        } else {
            checked.bins.contains(&format!("demo-{id}"))
        };
        let solution = checked.bins.contains(&name);
        let mut passed = false;
        if let Some(binary) = compiled.tests.get(&name) {
            passed = harness(&dir.join(&id), binary, true)?;
        }
        let mut integrations = true;
        for file in lesson
            .files
            .keys()
            .filter(|file| file.starts_with("tests/") && file.ends_with(".rs"))
        {
            let key = format!("{id}/{file}");
            let ok = match compiled.integrations.get(&key) {
                Some(binary) => harness(&dir.join(&id), binary, false)?,
                None => false,
            };
            eprintln!("[{key}] integration={ok}");
            integrations &= ok;
        }
        if !demo || !solution || !passed || !integrations {
            eprintln!(
                "[{id}] {}: example={demo}, solution={solution}, acceptance={passed}, integration={integrations}",
                lesson.title
            );
            failed.push(id);
        }
    }
    eprintln!(
        "Lessons passed: {}/{}",
        lessons.len() - failed.len(),
        lessons.len()
    );
    ensure!(
        failed.is_empty() && checked.success && compiled.success,
        "course audit failed: {}",
        failed.join(", ")
    );
    Ok(())
}

fn main() -> Result<()> {
    let lessons = rustlab_course::catalog()?;
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .context("workspace root")?;
    let audit = project.join("target/rustlab-audit");
    fs::create_dir_all(&audit)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let dir = audit.join(format!("run-{}-{now}", std::process::id()));
    fs::create_dir(&dir)?;
    eprintln!("Audit workspace: {}", dir.display());
    prepare(&dir, &lessons)?;
    verify(&dir, &audit.join("build"), &lessons)?;
    // Only remove this invocation's fresh source tree. Keep failed builds
    // available for inspection and share the binary cache across runs.
    ensure!(
        dir.canonicalize()?.parent() == Some(audit.canonicalize()?.as_path()),
        "invalid audit workspace"
    );
    fs::remove_dir_all(dir)?;
    Ok(())
}
