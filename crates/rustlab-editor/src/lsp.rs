//! Each open Rust source has at most one optional analyzer. I/O never
//! blocks the UI. Document versions and source positions guard against
//! applying stale results after edits or switching files.
use std::{
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use url::Url;

pub(super) struct Diagnostic {
    pub range: std::ops::Range<usize>,
    pub error: bool,
    pub message: String,
}
impl Diagnostic {
    pub fn transient(&self, token: &Option<std::ops::Range<usize>>) -> bool {
        self.error
            && token
                .as_ref()
                .is_some_and(|r| r.start <= self.range.start && self.range.end <= r.end)
    }
}

#[derive(Clone, Debug)]
pub(super) struct Completion {
    pub kind: u32,
    pub semantic: bool,
    pub preselect: bool,
    pub sort_text: String,
    stops: Vec<super::Selection>,
    pub label: String,
    pub detail: String,
    pub docs: String,
    text: String,
    filter: Option<String>,
    range: Option<Value>,
}

impl Completion {
    pub fn local(name: &str, detail: &str, docs: &str) -> Self {
        Self {
            kind: 0,
            semantic: false,
            preselect: false,
            sort_text: String::new(),
            stops: Vec::new(),
            label: name.into(),
            text: name.into(),
            detail: detail.into(),
            docs: docs.into(),
            filter: None,
            range: None,
        }
    }
    pub(super) fn parse(item: &Value) -> Option<Self> {
        let label = item["label"].as_str()?.to_owned();
        // Never silently apply imports or edits outside the requested range.
        if item["additionalTextEdits"]
            .as_array()
            .is_some_and(|edits| !edits.is_empty())
        {
            return None;
        }
        let edit = &item["textEdit"];
        let raw = edit["newText"]
            .as_str()
            .or_else(|| item["insertText"].as_str())
            .unwrap_or(&label);
        let (text, stops) = if item["insertTextFormat"] == 2 {
            super::snippet::parse(raw)?
        } else {
            (raw.to_owned(), Vec::new())
        };
        let range = edit
            .get("range")
            .or_else(|| edit.get("replace"))
            .or_else(|| edit.get("insert"))
            .cloned();
        Some(Self {
            label,
            text,
            stops,
            range,
            semantic: true,
            kind: item["kind"].as_u64().unwrap_or_default() as u32,
            preselect: item["preselect"] == true,
            sort_text: item["sortText"].as_str().unwrap_or_default().into(),
            filter: item["filterText"].as_str().map(str::to_owned),
            detail: item["detail"]
                .as_str()
                .or_else(|| item["labelDetails"]["description"].as_str())
                .unwrap_or("")
                .to_owned(),
            docs: markup(&item["documentation"]),
        })
    }

    pub fn name(&self) -> &str {
        self.label
            .split(['(', '[', '{', ' ', '<'])
            .next()
            .unwrap_or(&self.label)
    }

    pub fn score(&self, token: &str) -> Option<u8> {
        super::completion::rank(self.filter.as_deref().unwrap_or(self.name()), token)
            .or_else(|| super::completion::rank(self.name(), token))
    }

    pub fn redundant(&self, token: &str) -> bool {
        self.text == token && !token.is_empty()
    }
    /// Keep call parentheses, type and docs when refining the same prefix.
    /// Never carry an edit range over to another document revision.
    pub fn reusable(&self, start: &Value, end: &Value) -> bool {
        self.range
            .as_ref()
            .is_none_or(|range| range["start"] == *start && range["end"] == *end)
            && self.text.starts_with(self.name())
            && !self.text.contains('\n')
    }
    pub fn without_range(mut self) -> Self {
        self.range = None;
        self
    }
    pub fn same_symbol(&self, other: &Self) -> bool {
        self.name() == other.name()
            && (self.kind == other.kind || !self.semantic || !other.semantic)
    }
    pub fn apply(&self, code: &mut String, caret: usize) -> Option<Vec<super::Selection>> {
        let caret = super::byte_at(code, caret);
        let (start, end) = if let Some(range) = &self.range {
            (
                byte_position(code, &range["start"])?,
                byte_position(code, &range["end"])?,
            )
        } else {
            let prefix = &code[..caret];
            let start = prefix.trim_end_matches(super::structure::word).len();
            let trailing = &code[caret..];
            let end = code.len() - trailing.trim_start_matches(super::structure::word).len();
            let replace_end = if start < caret && self.text.starts_with(&code[start..end]) {
                end
            } else {
                caret
            };
            (start, replace_end)
        };
        if start > caret || caret > end {
            return None;
        }
        let tail = &code[end..];
        let mut insert = self.text.as_str();
        // Complete the name before an existing call without adding a second
        // argument list. Keep the user's arguments untouched.
        if let Some(open) = insert.find(['(', '[', '{'])
            && tail
                .trim_start()
                .starts_with(insert[open..].chars().next()?)
        {
            insert = &insert[..open];
        }
        if let Some(mark) = insert.find('!')
            && tail.starts_with('!')
        {
            insert = &insert[..mark];
        }
        if let Some(module) = insert.strip_suffix("::")
            && tail.starts_with("::")
        {
            insert = module;
        }
        // A macro completion prepares the argument list in one undo step.
        // Reusing existing punctuation is important when fixing a prefix.
        let mut suffix = "";
        if !self.semantic
            && let Some(name) = insert.strip_suffix('!')
        {
            if code[end..].starts_with('!') {
                insert = name;
            } else if !code[end..].trim_start().starts_with(['(', '[', '{']) {
                suffix = if name == "vec" { "[]" } else { "()" };
            }
        }
        if insert == self.text && !self.stops.is_empty() {
            let (body, places) = super::snippet::place(insert, &self.stops, code, start);
            code.replace_range(start..end, &body);
            return Some(places);
        }
        let cursor = code[..start].chars().count()
            + insert.chars().count()
            + usize::from(!suffix.is_empty());
        code.replace_range(start..end, &format!("{insert}{suffix}"));
        Some(vec![super::Selection::at(cursor)])
    }
}

// The default LSP encoding is UTF-16. Neither Rust byte offsets nor egui
// character offsets are valid columns for non-ASCII source in general.
fn byte_position(code: &str, pos: &Value) -> Option<usize> {
    let row = pos["line"].as_u64()? as usize;
    let mut col = pos["character"].as_u64()? as usize;
    let mut lines = code.split('\n');
    let mut offset = 0;
    for _ in 0..row {
        offset += lines.next()?.len() + 1;
    }
    let line = lines.next()?.trim_end_matches('\r');
    for ch in line.chars() {
        if col == 0 {
            break;
        }
        col = col.checked_sub(ch.len_utf16())?;
        offset += ch.len_utf8();
    }
    (col == 0).then_some(offset)
}

pub(super) fn position(prefix: &str) -> Value {
    let row = prefix.bytes().filter(|&b| b == b'\n').count();
    let col = prefix
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .encode_utf16()
        .count();
    json!({"line":row,"character":col})
}

/// Language servers return plain strings, marked strings or MarkupContent.
/// Render text locally without executing embedded links or html.
fn markup(value: &Value) -> String {
    if let Some(array) = value.as_array() {
        array
            .iter()
            .map(markup)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        value
            .as_str()
            .or_else(|| value["value"].as_str())
            .unwrap_or("")
            .lines()
            .filter(|s| !s.trim().starts_with("```"))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .chars()
            .take(1200)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Signature {
    pub label: String,
    pub parameter: Option<String>,
    pub docs: String,
}

impl Signature {
    fn parse(value: &Value) -> Option<Self> {
        let signatures = value["signatures"].as_array()?;
        let index = value["activeSignature"].as_u64().unwrap_or_default() as usize;
        let item = signatures.get(index).or_else(|| signatures.first())?;
        let label = item["label"].as_str()?.to_owned();
        let index = item["activeParameter"]
            .as_u64()
            .or_else(|| value["activeParameter"].as_u64())
            .unwrap_or_default() as usize;
        let arg = &item["parameters"][index];
        let parameter = if let Some(range) = arg["label"].as_array() {
            let arg_text = || {
                let a = byte_position(&label, &json!({"line":0,"character":range.first()?}))?;
                let b = byte_position(&label, &json!({"line":0,"character":range.get(1)?}))?;
                label.get(a..b).map(str::to_owned)
            };
            arg_text()
        } else {
            arg["label"].as_str().map(str::to_owned)
        };
        let docs = if arg["documentation"].is_null() {
            markup(&item["documentation"])
        } else {
            markup(&arg["documentation"])
        };
        Some(Self {
            label,
            parameter,
            docs,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Query {
    Complete,
    Hover,
    Signature,
}
impl Query {
    fn method(self) -> &'static str {
        match self {
            Self::Complete => "textDocument/completion",
            Self::Hover => "textDocument/hover",
            Self::Signature => "textDocument/signatureHelp",
        }
    }
}
enum Input {
    Switch(String),
    Change(i64, String),
    Ask(Query, i64, usize, Value),
    Packet(Value),
    Eof,
    Stop,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AnalyzerStatus {
    #[default]
    Starting,
    Indexing,
    Ready,
    Unavailable,
}
impl AnalyzerStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Starting => "正在启动分析器…",
            Self::Indexing => "正在索引项目…",
            Self::Ready => "语义补全就绪",
            Self::Unavailable => "分析器不可用 · 基础补全",
        }
    }
}

pub(super) enum Update {
    Status(AnalyzerStatus),
    Retry(i64, usize),
    Diagnostics(i64, Vec<Diagnostic>),
    Suggestions(i64, usize, Vec<Completion>),
    Hover(i64, usize, String),
    Signature(i64, usize, Option<Signature>),
}

pub(super) struct Client {
    pub updates: Receiver<Update>,
    input: Sender<Input>,
    root: PathBuf,
}

fn project(file: &Path) -> Option<&Path> {
    let parent = file.parent()?;
    Some(
        parent
            .ancestors()
            .find(|dir| dir.join("Cargo.toml").is_file())
            .unwrap_or(parent),
    )
}

impl Client {
    pub fn spawn(file: PathBuf, ctx: egui::Context) -> Self {
        let root = project(&file).unwrap_or(&file).to_owned();
        let (input, incoming) = mpsc::channel();
        let (output, updates) = mpsc::channel();
        let back = input.clone();
        thread::spawn(move || {
            let emit = |event| {
                let _ = output.send(event);
                ctx.request_repaint();
            };
            if run(file, incoming, back, &emit).is_err() {
                emit(Update::Status(AnalyzerStatus::Unavailable));
            }
        });
        Self {
            updates,
            input,
            root,
        }
    }

    pub fn switch(&self, file: &Path) -> bool {
        if project(file) != Some(self.root.as_path()) {
            return false;
        }
        if !super::is_rust(file) {
            return true;
        }
        let Ok(path) = std::path::absolute(file) else {
            return false;
        };
        let Ok(uri) = Url::from_file_path(path) else {
            return false;
        };
        self.input.send(Input::Switch(uri.into())).is_ok()
    }

    pub fn sync(&self, revision: i64, text: String) {
        let _ = self.input.send(Input::Change(revision, text));
    }

    pub fn ask(&self, kind: Query, revision: i64, caret: usize, prefix: &str) {
        let _ = self
            .input
            .send(Input::Ask(kind, revision, caret, position(prefix)));
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.input.send(Input::Stop);
    }
}

fn analyzer(root: &Path, mise: bool) -> Command {
    let mut cmd = if mise {
        let mut cmd = Command::new("mise");
        cmd.args(["exec", "--", "rust-analyzer"]);
        cmd
    } else {
        Command::new("rust-analyzer")
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.current_dir(root)
        .env("MISE_AUTO_INSTALL", "false")
        .env("MISE_OFFLINE", "true")
        .env("CARGO_NET_OFFLINE", "true")
        .stderr(Stdio::null());
    cmd
}

fn spawn_analyzer(root: &Path) -> io::Result<Child> {
    for mise in [true, false] {
        // A rustup proxy may exist while the component itself is missing.
        let Ok(mut probe) = analyzer(root, mise)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
        else {
            continue;
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(exit) = probe.try_wait()? {
                if exit.success() {
                    return analyzer(root, mise)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn();
                }
                break;
            }
            if Instant::now() > deadline {
                let _ = probe.kill();
                let _ = probe.wait();
                break;
            }
            thread::sleep(Duration::from_millis(35));
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

fn receive(input: &mut impl BufRead) -> io::Result<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("Content-Length")
        {
            length = v.trim().parse::<usize>().ok();
        }
    }
    let len = length
        .filter(|&n| n <= 16 * 1024 * 1024)
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut body = vec![0; len];
    input.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

fn send(out: &mut impl Write, msg: Value) -> io::Result<()> {
    let body = serde_json::to_vec(&msg)?;
    write!(out, "Content-Length: {}\r\n\r\n", body.len())?;
    out.write_all(&body)?;
    out.flush()
}

fn run(
    file: PathBuf,
    incoming: Receiver<Input>,
    back: Sender<Input>,
    emit: &dyn Fn(Update),
) -> io::Result<()> {
    let file = std::path::absolute(file)?;
    let root = project(&file).ok_or(io::ErrorKind::InvalidInput)?;
    let uri = Url::from_file_path(&file)
        .map_err(|_| io::ErrorKind::InvalidInput)?
        .to_string();
    let root_uri = Url::from_directory_path(root)
        .map_err(|_| io::ErrorKind::InvalidInput)?
        .to_string();
    let mut child = spawn_analyzer(root)?;
    let mut stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
    thread::spawn(move || {
        while let Ok(packet) = receive(&mut stdout) {
            if back.send(Input::Packet(packet)).is_err() {
                return;
            }
        }
        let _ = back.send(Input::Eof);
    });
    let result = session(
        child.stdin.take().expect("piped stdin"),
        incoming,
        &uri,
        &root_uri,
        emit,
    );
    // Closing stdin normally terminates the language server. Bound the wait
    // so teardown never depends on a stalled child.
    for _ in 0..20 {
        if child.try_wait()?.is_some() {
            return result;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn completion_items(items: &[Value], prefix: &str) -> Vec<Completion> {
    let token = super::completion::typed(prefix);
    let member = super::completion::member_access(prefix);
    let bare_dot = member && token.is_empty();
    let mut matching = items
        .iter()
        .filter_map(|item| {
            let label = item["label"].as_str()?;
            let score =
                super::completion::rank(item["filterText"].as_str().unwrap_or(label), token)
                    .or_else(|| super::completion::rank(label, token))?;
            let kind = item["kind"].as_u64();
            let group = match kind {
                Some(5 | 6) => 0,
                Some(2..=4) => 1,
                _ => 2,
            };
            // On a bare dot surface fields and simple borrowing calls first.
            // Use the server's actual signature, never a list of method names.
            let access = if !bare_dot || kind == Some(5) {
                0
            } else if kind == Some(2)
                && item["detail"]
                    .as_str()
                    .is_some_and(|s| s.contains("(&self)"))
            {
                1
            } else {
                2
            };
            let key = (
                score,
                access,
                item["preselect"] != true,
                item["sortText"].as_str(),
                group,
                if bare_dot { "" } else { label },
            );
            Some((key, item))
        })
        .collect::<Vec<_>>();
    // Stable ties keep related methods in the order returned by the server.
    matching.sort_by_key(|(key, _)| *key);
    // Broad scope queries can include thousands of unrelated items. A
    // receiver's members must stay reachable even beyond the first page.
    matching
        .into_iter()
        .filter_map(|(_, item)| Completion::parse(item))
        .take(if member { usize::MAX } else { 48 })
        .collect()
}

fn session(
    mut out: impl Write,
    incoming: Receiver<Input>,
    uri: &str,
    root: &str,
    emit: &dyn Fn(Update),
) -> io::Result<()> {
    send(
        &mut out,
        json!({
            "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "processId":std::process::id(),"rootUri":root,
                "workspaceFolders":[{"uri":root,"name":"RustLab"}],
                "capabilities":{
                    "experimental":{"serverStatusNotification":true},
                    "general":{"positionEncodings":["utf-16"]},
                    "textDocument":{
                        "publishDiagnostics":{"versionSupport":true},
                        "hover":{"contentFormat":["markdown","plaintext"]},
                        "signatureHelp":{"signatureInformation":{"documentationFormat":["plaintext","markdown"],"parameterInformation":{"labelOffsetSupport":true},"activeParameterSupport":true}},
                        "completion":{"completionItem":{"snippetSupport":true,"insertReplaceSupport":true,"labelDetailsSupport":true,"documentationFormat":["plaintext","markdown"]}}
                    }
                },
                "initializationOptions":{
                    "checkOnSave":false,
                    "cargo":{"buildScripts":{"enable":false},"noDeps":false},
                    "procMacro":{"enable":false},
                    "completion":{"autoimport":{"enable":false},"callable":{"snippets":"add_parentheses"},"addSemicolonToUnit":false,"postfix":{"enable":false}}
                }
            }
        }),
    )?;
    let deadline = Instant::now() + Duration::from_secs(25);
    let mut ready = false;
    let mut uri = uri.to_owned();
    let mut opened = false;
    let mut rev = 0;
    let mut pending = None;
    let mut requests = std::collections::BTreeMap::new();
    let mut document = String::new();
    let mut id = 1;
    let mut inflight = std::collections::BTreeMap::<Query, (i64, usize)>::new();
    loop {
        let msg = if ready {
            incoming.recv().map_err(|_| io::ErrorKind::BrokenPipe)?
        } else {
            incoming
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .map_err(|_| io::ErrorKind::TimedOut)?
        };
        match msg {
            Input::Switch(next) => {
                if opened {
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","method":"textDocument/didClose","params":{"textDocument":{"uri":uri}}}),
                    )?;
                }
                uri = next;
                opened = false;
                document.clear();
                requests.clear();
                inflight.clear();
                pending = None;
                rev = -1;
            }
            Input::Change(version, text) => {
                rev = version;
                pending = Some(text);
                requests.clear();
                for (request, _) in inflight.values() {
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":request}}),
                    )?;
                }
                inflight.clear();
            }
            Input::Ask(kind, version, caret, pos) if version == rev => {
                requests.insert(kind, (caret, pos));
            }
            Input::Ask(..) => {}
            Input::Stop => {
                if ready {
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","id":id+1,"method":"shutdown","params":null}),
                    )?;
                    send(&mut out, json!({"jsonrpc":"2.0","method":"exit"}))?;
                }
                return Ok(());
            }
            Input::Eof => return Err(io::ErrorKind::UnexpectedEof.into()),
            Input::Packet(packet) => {
                let method = packet["method"].as_str();
                if let Some(method) = method {
                    if !packet["id"].is_null() {
                        let answer = match method {
                            "workspace/configuration" => {
                                let n = packet["params"]["items"].as_array().map_or(0, Vec::len);
                                Value::Array(vec![Value::Null; n])
                            }
                            "workspace/workspaceFolders" => json!([{"uri":root,"name":"RustLab"}]),
                            _ => Value::Null,
                        };
                        send(
                            &mut out,
                            json!({"jsonrpc":"2.0","id":packet["id"],"result":answer}),
                        )?;
                    } else if method == "experimental/serverStatus" {
                        let complete = packet["params"]["quiescent"] == true;
                        emit(Update::Status(if complete {
                            AnalyzerStatus::Ready
                        } else {
                            AnalyzerStatus::Indexing
                        }));
                    } else if method == "textDocument/publishDiagnostics" {
                        let params = &packet["params"];
                        if same_file(params["uri"].as_str().unwrap_or_default(), &uri)
                            && params["version"].as_i64().is_none_or(|v| v == rev)
                        {
                            let diagnostics = params["diagnostics"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|d| {
                                    let start = byte_position(&document, &d["range"]["start"])?;
                                    let end = byte_position(&document, &d["range"]["end"])?;
                                    let a = document[..start].chars().count();
                                    let b = document[..end].chars().count();
                                    Some(Diagnostic {
                                        range: a..b.max(a + 1),
                                        error: d["severity"] == 1,
                                        message: d["message"].as_str()?.to_owned(),
                                    })
                                })
                                .collect();
                            emit(Update::Diagnostics(rev, diagnostics));
                        }
                    }
                } else if packet["id"] == 1 {
                    if !packet["error"].is_null() {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
                    )?;
                    ready = true;
                    emit(Update::Status(AnalyzerStatus::Indexing));
                } else if let Some(reply) = packet["id"].as_i64()
                    && let Some(kind) = inflight
                        .iter()
                        .find_map(|(kind, (n, _))| (*n == reply).then_some(*kind))
                    && let Some((_, caret)) = inflight.remove(&kind)
                {
                    let result = &packet["result"];
                    match kind {
                        Query::Complete => {
                            let prefix = &document[..super::byte_at(&document, caret)];
                            let raw = result
                                .as_array()
                                .or_else(|| result["items"].as_array())
                                .map(Vec::as_slice)
                                .unwrap_or_default();
                            // During startup a dot request can return a successful
                            // empty response. A nonempty response with no prefix
                            // matches is conclusive and should never be retried.
                            if !packet["error"].is_null()
                                || (raw.is_empty() && super::completion::member_access(prefix))
                            {
                                emit(Update::Retry(rev, caret));
                                continue;
                            }
                            let items = completion_items(raw, prefix);
                            emit(Update::Suggestions(rev, caret, items));
                        }
                        Query::Hover => {
                            emit(Update::Hover(rev, caret, markup(&result["contents"])))
                        }
                        Query::Signature => {
                            emit(Update::Signature(rev, caret, Signature::parse(result)))
                        }
                    }
                }
            }
        }
        if !ready {
            continue;
        }
        if let Some(code) = pending.take() {
            document = code;
            let code = &document;
            let packet = if opened {
                json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                    "textDocument":{"uri":uri,"version":rev},"contentChanges":[{"text":code}]
                }})
            } else {
                opened = true;
                json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{
                    "textDocument":{"uri":uri,"languageId":"rust","version":rev,"text":code}
                }})
            };
            send(&mut out, packet)?;
        }
        for (kind, (caret, pos)) in std::mem::take(&mut requests) {
            id += 1;
            if let Some((old, _)) = inflight.insert(kind, (id, caret)) {
                send(
                    &mut out,
                    json!({"jsonrpc":"2.0","method":"$/cancelRequest","params":{"id":old}}),
                )?;
            }
            send(
                &mut out,
                json!({"jsonrpc":"2.0","id":id,"method":kind.method(),"params":{
                    "textDocument":{"uri":uri},"position":pos
                }}),
            )?;
        }
    }
}

fn same_file(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let convert = |s: &str| Url::parse(s).ok()?.to_file_path().ok();
    match (convert(a), convert(b)) {
        (Some(a), Some(b)) if cfg!(windows) => a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod member_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callable_edits_place_the_cursor_and_keep_existing_arguments() {
        for (insert, source, expected, at) in [
            ("rename_title($0)", "任务.re", "任务.rename_title()", 16),
            (
                "rename_title($0)",
                "任务.re(old)",
                "任务.rename_title(old)",
                15,
            ),
            ("rebuild()$0", "任务.re", "任务.rebuild()", 12),
            ("rename_title(${0})", "任务.re", "任务.rename_title()", 16),
        ] {
            let start = position("任务.");
            let end = position("任务.re");
            let item=Completion::parse(&json!({"label":"rename_title(…)","kind":2,"insertTextFormat":2,
                "textEdit":{"newText":insert,"insert":{"start":start,"end":end},"replace":{"start":start,"end":end}}})).unwrap();
            let mut text = source.to_owned();
            assert_eq!(
                item.apply(&mut text, 5).map(|fields| fields[0].caret),
                Some(at)
            );
            assert_eq!(text, expected);
        }
        assert!(
            Completion::parse(&json!({"label":"unsafe edits", "additionalTextEdits":[{}]}))
                .is_none()
        );
        assert!(
            Completion::parse(
                &json!({"label":"complex", "insertTextFormat":2, "insertText":"call($VARIABLE)"})
            )
            .is_none()
        );
    }

    #[test]
    fn switching_documents_discards_old_requests_and_uses_the_new_uri() {
        let (tx, rx) = mpsc::channel();
        let first = "file:///C:/local/src/main.rs";
        let second = "file:///C:/local/src/tasks.rs";
        for msg in [
            Input::Change(1, "first".into()),
            Input::Packet(json!({"id":1,"result":{}})),
            Input::Ask(Query::Complete, 1, 5, position("first")),
            Input::Switch(second.into()),
            Input::Change(2, "item.".into()),
            Input::Ask(Query::Complete, 2, 5, position("item.")),
            Input::Packet(json!({"id":2,"result":[{"label":"first_wrong"}]})),
            Input::Packet(json!({"id":3,"result":[
                {"label":"alpha","sortText":"4"},{"label":"zulu","sortText":"1"},
                {"label":"preferred","preselect":true,"sortText":"2"}]})),
            Input::Stop,
        ] {
            tx.send(msg).unwrap();
        }
        let names = std::cell::RefCell::new(Vec::new());
        let mut wire = Vec::new();
        session(&mut wire, rx, first, "file:///C:/local/", &|event| {
            if let Update::Suggestions(rev, _, items) = event {
                assert_eq!(rev, 2);
                names
                    .borrow_mut()
                    .extend(items.into_iter().map(|i| i.label));
            }
        })
        .unwrap();
        assert_eq!(names.into_inner(), ["preferred", "zulu", "alpha"]);
        let wire = String::from_utf8(wire).unwrap();
        assert!(wire.contains("textDocument/didClose"));
        assert_eq!(wire.matches("textDocument/didOpen").count(), 2);
        assert!(wire.contains(second));
    }

    #[test]
    #[ignore = "requires a local rust-analyzer and Rust source"]
    fn live_analyzer_follows_unsaved_types_scope_and_a_path_dependency() {
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "RustLab-semantic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("model/src")).unwrap();
        fs::write(root.join("Cargo.toml"),"[package]\nname='study'\nversion='0.1.0'\nedition='2024'\n[dependencies]\nmodel={path='model'}\n[workspace]\n").unwrap();
        fs::write(
            root.join("model/Cargo.toml"),
            "[package]\nname='model'\nversion='0.1.0'\nedition='2024'\n",
        )
        .unwrap();
        fs::write(root.join("model/src/lib.rs"),"pub struct Badge { pub points: usize, secret: usize }\nimpl Badge { pub fn earned() -> Self { Self { points: 5, secret: 0 } } pub fn record_score(&mut self, n: usize) {self.points+=n;} }").unwrap();
        let file = root.join("src/main.rs");
        fs::write(&file, "mod other;\nfn main() {}").unwrap();
        let other = root.join("src/other.rs");
        fs::write(&other, "pub fn demo() {}").unwrap();
        let ctx = egui::Context::default();
        let mut editor = crate::Editor::default();
        editor.open(&file);
        editor.enable_lsp(true);
        let mut time = 0.;
        let query =
            |editor: &mut crate::Editor, start: &str, add: &str, required: &str, time: &mut f64| {
                let mut code = format!("{start}\n}}");
                editor.jump(
                    start.split('\n').count(),
                    start.rsplit('\n').next().unwrap().chars().count() + 1,
                );
                let deadline = Instant::now() + Duration::from_secs(25);
                let mut frame = 0;
                loop {
                    *time += 0.02;
                    let raw = egui::RawInput {
                        time: Some(*time),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1350., 760.),
                        )),
                        events: if frame == 1 {
                            vec![egui::Event::Text(add.into())]
                        } else {
                            vec![]
                        },
                        ..Default::default()
                    };
                    let _ = ctx.run(raw, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            editor.show(ui, &mut code);
                        });
                    });
                    let names: Vec<_> = editor.semantic_candidates().map(str::to_owned).collect();
                    if editor.analyzer_ready() && names.iter().any(|name| name == required) {
                        return names;
                    }
                    assert!(
                        Instant::now() < deadline,
                        "missing {required}: {names:?} {} {code}",
                        editor.status()
                    );
                    frame += 1;
                    thread::sleep(Duration::from_millis(18));
                }
            };
        // First keystroke in a cold workspace. There must be no need to type
        // an extra character or invoke completion manually after indexing.
        let owned = query(
            &mut editor,
            "fn main() {\n    let mut title = String::from(\"你好 Rust\");\n    title",
            ".",
            "as_str",
            &mut time,
        );
        for method in ["len", "chars", "push", "push_str", "trim", "to_uppercase"] {
            assert!(
                owned.iter().any(|it| it == method),
                "String missing {method} in {} items: {owned:?}",
                owned.len()
            );
        }
        let borrowed = query(
            &mut editor,
            "fn main() {\n    let title = \"RustLab\";\n    title",
            ".",
            "len",
            &mut time,
        );
        assert!(borrowed.iter().any(|it| it == "trim"));
        assert!(!borrowed.iter().any(|it| it == "push_str"));
        let narrowed = query(
            &mut editor,
            "fn main() {\n    let mut title = \"你好\".to_string();\n    title.",
            "pu",
            "push_str",
            &mut time,
        );
        assert!(narrowed.iter().any(|it| it == "push"));
        assert!(!narrowed.iter().any(|it| it == "trim"));
        let fields = query(
            &mut editor,
            "fn main() {\nlet mut card=model::Badge::earned();\ncard",
            ".",
            "record_score",
            &mut time,
        );
        assert!(fields.contains(&"points".to_owned()));
        assert!(
            !fields
                .iter()
                .any(|f| matches!(f.as_str(), "secret" | "push_str" | "title"))
        );
        let unsaved = query(
            &mut editor,
            "struct Draft { preview: bool }\nfn main() {\nlet card=Draft{preview:false};\ncard",
            ".",
            "preview",
            &mut time,
        );
        assert!(!unsaved.iter().any(|s| s == "points" || s == "record_score"));
        let locals = query(
            &mut editor,
            "fn other() { let task_outside = 0; }\nfn main() {\nlet task_inside = 1;\n",
            "task_",
            "task_inside",
            &mut time,
        );
        assert!(!locals.iter().any(|s| s == "task_outside"));
        let macros = query(
            &mut editor,
            "fn main() {\n    ",
            "pri",
            "println!",
            &mut time,
        );
        assert!(macros.iter().any(|name| name == "print!"));
        let _ = query(&mut editor, "fn main() {\n    ", "le", "let", &mut time);
        let mut code = editor.doc.text.clone();
        editor.selected = editor
            .items
            .iter()
            .position(|item| item.name() == "let")
            .unwrap();
        for action in [Some(egui::Key::Enter), None, Some(egui::Key::Tab)] {
            time += 0.02;
            let events = if let Some(key) = action {
                [true, false]
                    .map(|pressed| egui::Event::Key {
                        key,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                        repeat: false,
                        physical_key: None,
                    })
                    .to_vec()
            } else {
                vec![egui::Event::Text("task_name".into())]
            };
            let raw = egui::RawInput {
                events,
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    editor.show(ui, &mut code);
                });
            });
        }
        assert!(code.contains("let task_name = ;"), "{code}");
        assert_eq!(editor.location(), (2, 21));
        assert!(editor.tab_stops.is_none());
        editor.open(&other);
        assert!(editor.client.is_some(), "retain the project session");
        let next = query(
            &mut editor,
            "pub fn demo() {\nlet module_local=1;\n",
            "module_",
            "module_local",
            &mut time,
        );
        assert!(!next.iter().any(|s| s == "task_inside"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "mod other;\nfn main() {}"
        );
        drop(editor);
        for _ in 0..20 {
            if fs::remove_dir_all(&root).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn hover_signature_and_diagnostics_do_not_displace_each_other() {
        let (tx, rx) = mpsc::channel();
        let uri = "file:///C:/test/main.rs";
        let push = |v| tx.send(v).unwrap();
        push(Input::Change(1, "🦀汉字".into()));
        push(Input::Packet(json!({"id":1,"result":{}})));
        push(Input::Ask(Query::Hover, 1, 1, position("🦀")));
        push(Input::Ask(Query::Signature, 1, 2, position("🦀汉")));
        push(Input::Ask(Query::Hover, 1, 2, position("🦀汉")));
        push(Input::Packet(
            json!({"id":2,"result":{"contents":"过期结果"}}),
        ));
        push(Input::Packet(
            json!({"id":4,"result":{"contents":{"kind":"markdown","value":"变量文档"}}}),
        ));
        push(Input::Packet(
            json!({"id":3,"result":{"activeParameter":1,"signatures":[{"label":"f(甲, 乙)","parameters":[{"label":"甲"},{"label":[5,6]}]}]}}),
        ));
        push(Input::Packet(
            json!({"method":"textDocument/publishDiagnostics","params":{"uri":uri,"version":1,
            "diagnostics":[{"severity":1,"message":"错误","range":{"start":{"line":0,"character":2},"end":{"line":0,"character":4}}}]}}),
        ));
        push(Input::Stop);
        let events = std::cell::RefCell::new(Vec::new());
        session(Vec::new(), rx, uri, "file:///C:/test/", &|e| {
            events.borrow_mut().push(e)
        })
        .unwrap();
        let mut saw = (false, false, false);
        for event in events.into_inner() {
            match event {
                Update::Hover(1, 2, text) => {
                    assert_eq!(text, "变量文档");
                    saw.0 = true;
                }
                Update::Signature(1, 2, Some(sig)) => {
                    assert_eq!(sig.parameter.as_deref(), Some("乙"));
                    saw.1 = true;
                }
                Update::Diagnostics(1, items) => {
                    assert_eq!(items[0].range, 1..3);
                    saw.2 = true;
                }
                Update::Status(_) => {}
                _ => panic!("stale or misplaced reply"),
            }
        }
        assert_eq!(saw, (true, true, true));
    }

    #[test]
    #[ignore = "requires a local rust-analyzer and Rust source"]
    fn live_analyzer_resolves_hover_parameters_and_completions() {
        let root = std::env::temp_dir().join(format!(
            "RustLab-lsp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros()
        ));
        std::fs::create_dir_all(root.join("src")).unwrap();
        let file = root.join("src/main.rs");
        std::fs::write(root.join("Cargo.toml"),"[package]\nname=\"rustlab_lsp_check\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[workspace]\n").unwrap();
        let text = "/// Merge a task title.\nfn merge(title: &str, done: bool) -> usize { title.len() + done as usize }\nfn main() { let task_title = \"Rust\"; let _n = merge(task_title, false); }\n";
        std::fs::write(&file, text).unwrap();
        let ctx = egui::Context::default();
        let client = Client::spawn(file.clone(), ctx.clone());
        client.sync(1, text.to_owned());
        let hover = text.rfind("merge(").unwrap() + 1;
        let sig = text.rfind("false").unwrap();
        let complete = text.rfind("task_title").unwrap() + 5;
        let mut found = (false, false, false);
        let deadline = Instant::now() + Duration::from_secs(65);
        // Local symbols can resolve while the server is still indexing. Wait
        // for both conditions before handing the live session to the widget.
        let mut status = AnalyzerStatus::Starting;
        let ready = |found, status| found == (true, true, true) && status == AnalyzerStatus::Ready;
        while Instant::now() < deadline && !ready(found, status) {
            for (kind, at) in [
                (Query::Hover, hover),
                (Query::Signature, sig),
                (Query::Complete, complete),
            ] {
                client.ask(kind, 1, at, &text[..at]);
            }
            let end = Instant::now() + Duration::from_secs(2);
            while let Ok(reply) = client
                .updates
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            {
                match reply {
                    Update::Status(s) => status = s,
                    Update::Hover(1, _, s) => {
                        found.0 |= s.contains("merge") && s.contains("Merge a task title");
                    }
                    Update::Signature(1, _, Some(s)) => {
                        found.1 |= s.label.contains("merge")
                            && s.parameter.as_ref().is_some_and(|p| p.contains("done"))
                    }
                    Update::Suggestions(1, _, items) => {
                        found.2 |= items.iter().any(|item| item.label.contains("task_title"))
                    }
                    _ => {}
                }
                if ready(found, status) || status == AnalyzerStatus::Unavailable {
                    break;
                }
            }
            if status == AnalyzerStatus::Unavailable {
                break;
            }
        }
        // Drive a real pointer over an inferred variable. Check the rendered
        // tooltip separately from the source and from the protocol replies.
        let mut editor = crate::Editor::default();
        editor.open(&file);
        editor.enable_lsp(true);
        editor.client = Some(client);
        editor.health = status;
        // The client has already opened this exact text at version 1.
        editor.needs_sync = false;
        editor.revision = 1;
        editor.source = text.into();
        let mut code = text.to_owned();
        let mut pointer = None;
        let mut typed = false;
        let mut tooltip = String::new();
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(15) {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1120., 660.),
                )),
                time: Some(1. + started.elapsed().as_secs_f64()),
                events: pointer.into_iter().map(egui::Event::PointerMoved).collect(),
                ..Default::default()
            };
            let output = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!editor.show(ui, &mut code));
                });
            });
            for item in output.shapes {
                if let egui::Shape::Text(shape) = item.shape {
                    let label = shape.galley.text();
                    if label == text {
                        let line = &shape.galley.rows[2];
                        let col = text.lines().nth(2).unwrap().find("_n =").unwrap();
                        let x = (line.x_offset(col) + line.x_offset(col + 1)) * 0.5;
                        pointer = Some(shape.pos + egui::vec2(x, line.rect.center().y));
                    } else if label.contains("_n") {
                        tooltip = label.to_owned();
                        typed |= label.contains("usize");
                    }
                }
            }
            if typed {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        // Type a method prefix without F2. as_bytes is an actual str method,
        // not a keyword or an identifier declared in the sample document.
        let end = text.lines().nth(2).unwrap().rfind('}').unwrap();
        editor.jump(3, end + 1);
        let mut automatic = false;
        for n in 0..240 {
            let input = ["", " task_title.", "a", "s", "_", "b", "y"]
                .get(n)
                .filter(|s| !s.is_empty())
                .map(|s| egui::Event::Text(s.to_string()));
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1120., 660.),
                )),
                time: Some(1. + started.elapsed().as_secs_f64()),
                events: input.into_iter().collect(),
                ..Default::default()
            };
            let output = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    editor.show(ui, &mut code);
                });
            });
            if n>7 && output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().starts_with("as_bytes"))) {
                automatic=true;
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let remaining: Vec<_> = editor.items.iter().map(|i| i.label.clone()).collect();
        drop(editor);
        for _ in 0..20 {
            if std::fs::remove_dir_all(&root).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        assert!(
            ready(found, status),
            "hover, signature, completion: {found:?}, analyzer: {status:?}"
        );
        assert!(
            typed,
            "expected inferred type on _n, got {tooltip:?}, pointer {pointer:?}, analyzer {status:?}"
        );
        assert!(
            automatic,
            "missing automatic semantic completions for {code:?}, suggestions {remaining:?}"
        );
    }

    #[test]
    fn utf16_handles_unicode_and_crlf() {
        let a = "测试\r\n🦀变量";
        assert_eq!(position(a), json!({"line":1,"character":4}));
        assert_eq!(byte_position(a, &position(a)), Some(a.len()));
        assert_eq!(byte_position(a, &json!({"line":1,"character":1})), None);
        assert_eq!(byte_position(a, &json!({"line":2,"character":0})), None);
    }

    #[test]
    fn completion_respects_utf16_replacement() {
        let mut name = "let title = 1;".to_owned();
        Completion::local("title", "", "")
            .apply(&mut name, 7)
            .unwrap();
        assert_eq!(name, "let title = 1;");
        let mut code = String::from("🦀.学习");
        let item = Completion::parse(&json!({"label":"示例","textEdit":{
            "newText":"示例()", "range":{
                "start":{"line":0,"character":3}, "end":{"line":0,"character":5}
            }
        }}))
        .unwrap();
        assert_eq!(
            item.apply(&mut code, 4).map(|fields| fields[0].caret),
            Some(6)
        );
        assert_eq!(code, "🦀.示例()");
    }

    #[test]
    fn protocol_round_trip() {
        let msg = json!({"jsonrpc":"2.0","method":"中文"});
        let mut out = Vec::new();
        send(&mut out, msg.clone()).unwrap();
        let mut input = out.as_slice();
        assert_eq!(receive(&mut input).unwrap(), msg);
        assert!(receive(&mut input).is_err());
    }

    #[test]
    fn session_opens_latest_revision_and_discards_old_suggestions() {
        use std::cell::Cell;
        let (tx, input) = mpsc::channel();
        let mut out = Vec::new();
        let uri = "file:///C:/project/main.rs";
        let send = |i| tx.send(i).unwrap();
        send(Input::Change(1, "初始".into()));
        send(Input::Packet(json!({"id":1,"result":{}})));
        send(Input::Ask(Query::Complete, 1, 2, position("初始")));
        send(Input::Change(2, "已修改".into()));
        send(Input::Packet(json!({"id":2,"result":[{"label":"old"}]})));
        for version in [1, 2] {
            send(Input::Packet(json!({
                "method":"textDocument/publishDiagnostics",
                "params":{"uri":uri,"version":version, "diagnostics":[]}
            })));
        }
        send(Input::Stop);
        let count = Cell::new(0);
        session(
            &mut out,
            input,
            uri,
            "file:///C:/project/",
            &|update| match update {
                Update::Suggestions(..) => panic!("stale result"),
                Update::Diagnostics(v, _) => {
                    assert_eq!(v, 2);
                    count.set(count.get() + 1);
                }
                _ => {}
            },
        )
        .unwrap();
        assert_eq!(count.get(), 1);
        let wire = String::from_utf8(out).unwrap();
        assert!(wire.contains("textDocument/didOpen") && wire.contains("textDocument/didChange"));
    }
}
