//! Non-blocking frontend for local Rust exercises. The learner's code runs
//! under their own account; a Job Object controls lifetime, not permissions.

mod process;
mod toolchain;

use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Probe,
    Fetch,
    Check,
    Run,
    Test,
    /// Execute only the observation harness. It never invokes the graded tests.
    Sequence,
    /// Compare one 07-08 assertion on the two bundled implementations.
    CheckCase,
    /// Run only that assertion against the learner's working copy.
    TryCase,
    Format,
    Clippy,
}

#[derive(Debug)]
pub struct Request {
    pub action: Action,
    pub cwd: PathBuf,
    pub input: String,
    pub args: Vec<String>,
}

mod trace;
pub use trace::{Conflict, MoveTrace, Site, Trace};

#[derive(Debug)]
pub enum Event {
    Output(String),
    /// One-based source location from the primary rustc span.
    Diagnostic {
        file: String,
        line: usize,
        column: usize,
        end_line: usize,
        end_column: usize,
        error: bool,
        code: String,
        message: String,
        trace: Option<Box<Trace>>,
    },
    Finished {
        success: bool,
        cancelled: bool,
        /// An I/O or execution limit failure is distinct from a test exiting red.
        failure: Option<io::ErrorKind>,
    },
}

pub struct Job {
    cancel: Arc<AtomicBool>,
    events: mpsc::Receiver<Event>,
}

impl Job {
    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }

    /// Bound the work a frame can spend draining a busy program's output.
    pub fn poll(&mut self) -> Vec<Event> {
        self.events.try_iter().take(128).collect()
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub fn start(request: Request) -> Job {
    start_with_mode(request, false)
}

pub fn start_with_mode(request: Request, offline: bool) -> Job {
    let (tx, events) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker = Worker {
        offline,
        tx,
        cancel: cancel.clone(),
        request,
    };
    std::thread::spawn(move || {
        let result = worker.run();
        let cancelled = worker.cancelled();
        if cancelled {
            worker.output("已停止。\n");
        } else if let Err(error) = &result {
            worker.output(format!("执行失败：{error}\n"));
        }
        let _ = worker.tx.send(Event::Finished {
            success: matches!(result, Ok(true)) && !cancelled,
            cancelled,
            failure: result.err().map(|e| e.kind()),
        });
    });
    Job { cancel, events }
}

struct Worker {
    offline: bool,
    tx: mpsc::Sender<Event>,
    cancel: Arc<AtomicBool>,
    request: Request,
}

impl Worker {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    fn output(&self, text: impl Into<String>) {
        let _ = self.tx.send(Event::Output(text.into()));
    }

    fn run(&self) -> io::Result<bool> {
        let toolchain = self.detect()?;
        if self.request.action == Action::Probe {
            return self.probe(&toolchain);
        }

        let mut command = toolchain.command("cargo", &self.request.cwd);
        if self.offline && self.request.action != Action::Fetch {
            command.env("CARGO_NET_OFFLINE", "true");
        }
        let (name, args) = match self.request.action {
            Action::Fetch => ("fetch", &["--target", "x86_64-pc-windows-msvc"][..]),
            Action::Check => ("check", &["--message-format=json"][..]),
            Action::Run => ("run", &["--message-format=json", "--"][..]),
            Action::Test => ("test", &["--message-format=json"][..]),
            Action::CheckCase | Action::TryCase => (
                "test",
                &[
                    "--bins",
                    "--message-format=json",
                    "--",
                    "--exact",
                    "rustlab_personal::check",
                    "--nocapture",
                ][..],
            ),
            Action::Sequence => (
                "test",
                &[
                    "--bins",
                    "--message-format=json",
                    "--",
                    "--exact",
                    "rustlab_sequence::observe",
                    "--nocapture",
                ][..],
            ),
            Action::Format => ("fmt", &["--all"][..]),
            Action::Clippy => (
                "clippy",
                &["--message-format=json", "--", "-D", "warnings"][..],
            ),
            Action::Probe => unreachable!(),
        };
        command.arg(name).args(args);
        let input = if self.request.action == Action::Run {
            command.args(&self.request.args);
            self.request.input.as_str()
        } else {
            ""
        };
        self.output(format!("› cargo {name}\n"));
        self.stream(command, input)
    }

    fn stream(&self, command: Command, input: &str) -> io::Result<bool> {
        let mut parsing = self.request.action != Action::Format;
        let mut bytes = 0;
        let mut lines = 0;
        let status = self.execute(command, input, Duration::from_secs(300), |stdout, line| {
            let (diagnostic, text) = if stdout
                && parsing
                && let Some(message) = cargo_message(line)
            {
                match message {
                    Message::Finished => {
                        parsing = false;
                        return Ok(());
                    }
                    Message::Hidden => return Ok(()),
                    Message::Compiler(diagnostic, rendered) => (diagnostic, rendered),
                }
            } else {
                (None, line.to_owned())
            };
            bytes += text.len();
            lines += text.lines().count();
            if bytes > process::MAX_OUTPUT || lines > 5_000 {
                return Err(io::Error::other("输出超过 1 MiB 或 5000 行，已停止执行。"));
            }
            if let Some(event) = diagnostic {
                let _ = self.tx.send(event);
            }
            self.output(text);
            Ok(())
        })?;
        if !status.success() {
            self.output(format!("\n进程退出：{status}\n"));
        }
        Ok(status.success())
    }
}

enum Message {
    Compiler(Option<Event>, String),
    Hidden,
    Finished,
}

// Only consume known Cargo JSON messages. After build-finished all stdout
// belongs to the user's binary or test harness, including JSON output.
fn cargo_message(line: &str) -> Option<Message> {
    let data = serde_json::from_str::<serde_json::Value>(line).ok()?;
    match data["reason"].as_str()? {
        "compiler-artifact" | "build-script-executed" => Some(Message::Hidden),
        "build-finished" => Some(Message::Finished),
        "compiler-message" => {
            let msg = &data["message"];
            let title = msg["message"].as_str()?;
            let rendered = msg["rendered"]
                .as_str()
                .map_or_else(|| format!("{title}\n"), str::to_owned);
            let diagnostic = msg["spans"].as_array().and_then(|spans| {
                let span = spans.iter().find(|s| s["is_primary"] == true)?;
                let line = span["line_start"].as_u64()? as usize;
                let column = span["column_start"].as_u64()? as usize;
                let code = msg["code"]["code"].as_str().unwrap_or_default();
                Some(Event::Diagnostic {
                    file: span["file_name"].as_str()?.to_owned(),
                    line,
                    column,
                    end_line: span["line_end"].as_u64().map_or(line, |v| v as usize),
                    end_column: span["column_end"]
                        .as_u64()
                        .map_or(column.saturating_add(1), |v| v as usize),
                    error: msg["level"] == "error",
                    code: code.to_owned(),
                    message: title.to_owned(),
                    trace: Trace::parse(code, spans, span).map(Box::new),
                })
            });
            Some(Message::Compiler(diagnostic, rendered))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_uses_primary_span_and_preserves_rendering() {
        let sample = serde_json::json!({
            "reason": "compiler-message",
            "message": {
                "code": {"code": "E0382"},
                "message": "value moved",
                "level": "error",
                "rendered": "error[E0382]: value moved\n",
                "spans": [
                    {"is_primary": false, "line_start": 1},
                    {"is_primary": true, "file_name": "src/main.rs", "line_start": 4, "column_start": 13,"line_end":4,"column_end":18}
                ]
            }
        });
        let Some(Message::Compiler(
            Some(Event::Diagnostic {
                file,
                line,
                column,
                end_line: 4,
                end_column: 18,
                error: true,
                code,
                ..
            }),
            output,
        )) = cargo_message(&sample.to_string())
        else {
            panic!("expected diagnostic")
        };
        assert_eq!(
            (file.as_str(), line, column, code.as_str()),
            ("src/main.rs", 4, 13, "E0382")
        );
        assert!(output.contains("error[E0382]"));
    }

    #[test]
    fn unknown_messages_are_not_swallowed() {
        assert!(cargo_message("hello").is_none());
        assert!(cargo_message(r#"{"reason":"日程"}"#).is_none());
        assert!(matches!(
            cargo_message(r#"{"reason":"build-finished"}"#),
            Some(Message::Finished)
        ));
    }
}
