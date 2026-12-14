//! Headless member-completion checks. The mock channels let us control the
//! order of indexing events and replies without relying on machine speed.
use super::*;
use crate::Editor;
use egui::{Event, Key};

#[test]
fn member_list_keeps_every_matching_method_and_prefers_borrowing_calls() {
    let mut raw = (0..130)
        .map(|n| json!({"kind":2,"label":format!("member_{n:03}(…)"), "detail":"fn(&mut self, usize)"}))
        .collect::<Vec<_>>();
    raw.push(json!({"kind":2, "label":"inspect()", "detail":"fn(&self) -> bool"}));
    raw.push(json!({"kind":5, "label":"status"}));
    let bare = completion_items(&raw, "变量.");
    assert_eq!(bare.len(), raw.len());
    assert_eq!(bare[0].name(), "status");
    assert_eq!(bare[1].name(), "inspect");
    assert_eq!(bare.last().unwrap().name(), "member_129");
    assert_eq!(completion_items(&raw, "变量.mem").len(), 130);
    assert_eq!(
        completion_items(&raw, "变量.member_129")[0].name(),
        "member_129"
    );
    assert_eq!(completion_items(&raw, "mem").len(), 48);
}

#[test]
fn retry_empty_member_responses_but_not_filtered_results_or_other_lookups() {
    let (tx, rx) = mpsc::channel();
    let uri = "file:///C:/study/src/main.rs";
    tx.send(Input::Packet(json!({"id":1,"result":{}}))).unwrap();
    for (n, (text, result)) in [
        ("s.", json!(null)),
        ("s.tr", json!({"items":[]})),
        ("s.zz", json!([{"label":"trim()","kind":2}])),
        ("unknown", json!([])),
    ]
    .into_iter()
    .enumerate()
    {
        let rev = n as i64 + 1;
        tx.send(Input::Change(rev, text.into())).unwrap();
        tx.send(Input::Ask(Query::Complete, rev, text.len(), position(text)))
            .unwrap();
        tx.send(Input::Packet(json!({"id":rev+1, "result":result})))
            .unwrap();
    }
    tx.send(Input::Stop).unwrap();
    let events = std::cell::RefCell::new(Vec::new());
    session(
        Vec::new(),
        rx,
        uri,
        "file:///C:/study/",
        &|update| match update {
            Update::Retry(rev, _) => events.borrow_mut().push((rev, true)),
            Update::Suggestions(rev, _, items) => {
                assert!(items.is_empty());
                events.borrow_mut().push((rev, false));
            }
            _ => {}
        },
    )
    .unwrap();
    assert_eq!(
        events.into_inner(),
        [(1, true), (2, true), (3, false), (4, false)]
    );
}

struct Fixture {
    ctx: egui::Context,
    editor: Editor,
    code: String,
    tx: Sender<Update>,
    requests: Receiver<Input>,
}

impl Fixture {
    fn new() -> Self {
        let (input, requests) = mpsc::channel();
        let (tx, updates) = mpsc::channel();
        let mut editor = Editor::default();
        editor.open(Path::new("src/main.rs"));
        editor.enable_lsp(true);
        editor.client = Some(Client {
            input,
            updates,
            root: PathBuf::new(),
        });
        editor.jump(3, 6);
        let mut f = Self {
            ctx: egui::Context::default(),
            editor,
            code: "fn main() {\n    let s = \"Rust\";\n    s\n}".into(),
            tx,
            requests,
        };
        f.frame(0., vec![]);
        f
    }

    fn draw(&mut self, now: f64, events: Vec<Event>) -> egui::FullOutput {
        self.ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(920., 600.),
                )),
                time: Some(now),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    self.editor.show(ui, &mut self.code);
                });
            },
        )
    }

    fn frame(&mut self, now: f64, events: Vec<Event>) -> Vec<String> {
        self.draw(now, events)
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn asked(&self) -> usize {
        self.requests
            .try_iter()
            .filter(|r| matches!(r, Input::Ask(Query::Complete, ..)))
            .count()
    }

    fn status(&self, status: AnalyzerStatus) {
        self.tx.send(Update::Status(status)).unwrap();
    }

    fn empty(&self) {
        self.tx
            .send(Update::Retry(self.editor.revision, self.editor.caret))
            .unwrap();
    }

    fn reply(&self) -> Update {
        Update::Suggestions(
            self.editor.revision,
            self.editor.caret,
            completion_items(&[json!({"kind":2,"label":"len()"})], "s."),
        )
    }

    fn long_line(&mut self) {
        self.status(AnalyzerStatus::Ready);
        self.frame(
            0.01,
            vec![
                Event::Paste(format!(";{}s", " ".repeat(140))),
                Event::Text(".".into()),
            ],
        );
        assert_eq!(self.asked(), 1);
        self.tx.send(self.reply()).unwrap();
        self.frame(0.02, vec![]);
        assert!(!self.editor.items.is_empty());
        assert!(!self.editor.choices_visible());
    }
}

fn key(key: Key) -> Vec<Event> {
    vec![Event::Key {
        key,
        pressed: true,
        physical_key: None,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]
}

#[test]
fn stationary_hover_refreshes_after_indexing_and_stops_on_pointer_exit() {
    let mut f = Fixture::new();
    f.status(AnalyzerStatus::Indexing);
    // Derive the hit position from the editor's actual font metrics.
    let output = f.draw(0.01, vec![]);
    let pointer = output
        .shapes
        .iter()
        .find_map(|s| {
            if let egui::Shape::Text(label) = &s.shape
                && label.galley.text() == f.code
            {
                let row = &label.galley.rows[2];
                let x = (row.x_offset(4) + row.x_offset(5)) * 0.5;
                return Some(label.pos + egui::vec2(x, row.rect.center().y));
            }
            None
        })
        .unwrap();
    let hover = |f: &Fixture| {
        f.requests
            .try_iter()
            .filter_map(|q| match q {
                Input::Ask(Query::Hover, version, at, _) => Some((version, at)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    f.frame(0.05, vec![Event::PointerMoved(pointer)]);
    f.frame(0.55, vec![]);
    let first = hover(&f);
    assert_eq!(first.len(), 1);
    let (rev, at) = first[0];
    f.tx.send(Update::Hover(rev, at, String::new())).unwrap();
    f.frame(0.60, vec![]);
    f.status(AnalyzerStatus::Ready);
    f.frame(0.65, vec![]);
    assert_eq!(hover(&f), first, "refresh without a second pointer event");
    f.tx.send(Update::Hover(rev, at, "let s: &str".into()))
        .unwrap();
    f.frame(0.80, vec![]);
    let labels = f.frame(1.00, vec![]);
    assert!(
        labels.iter().any(|label| label == "let s: &str"),
        "{labels:?}"
    );
    f.frame(1.10, vec![Event::PointerGone]);
    f.status(AnalyzerStatus::Indexing);
    f.status(AnalyzerStatus::Ready);
    f.frame(1.50, vec![]);
    assert!(hover(&f).is_empty());
}

#[test]
fn first_dot_survives_indexing_and_a_racing_empty_reply() {
    let mut f = Fixture::new();
    f.status(AnalyzerStatus::Indexing);
    f.frame(0.01, vec![Event::Text(".".into())]);
    assert_eq!(f.asked(), 1);
    f.empty();
    let early = f.frame(0.04, vec![]);
    assert!(!early.iter().any(|t| t.contains("稍后自动补全")));
    assert_eq!(f.asked(), 0);
    f.frame(0.24, vec![]);
    let pending = f.frame(0.36, vec![]);
    assert!(
        pending.iter().any(|t| t.contains("正在索引项目")),
        "{pending:?}"
    );
    assert_eq!(f.asked(), 1);
    f.status(AnalyzerStatus::Ready);
    f.empty();
    f.frame(0.4, vec![]);
    assert_eq!(f.asked(), 1, "Ready should refresh immediately");
    f.empty();
    f.frame(0.41, vec![]);
    assert_eq!(f.asked(), 0);
    f.frame(0.6, vec![]);
    assert_eq!(f.asked(), 1, "recover even from an empty post-index reply");
    f.tx.send(f.reply()).unwrap();
    f.frame(0.62, vec![]);
    assert_eq!(f.editor.semantic_candidates().next(), Some("len"));
}

#[test]
fn escape_and_new_edits_reject_late_results() {
    let mut f = Fixture::new();
    f.status(AnalyzerStatus::Indexing);
    f.frame(0.01, vec![Event::Text(".".into())]);
    assert_eq!(f.asked(), 1);
    let old = f.reply();
    f.empty();
    f.frame(0.04, vec![]);
    f.frame(0.08, key(Key::Escape));
    f.tx.send(f.reply()).unwrap();
    f.status(AnalyzerStatus::Ready);
    f.frame(0.4, vec![]);
    assert_eq!(f.asked(), 0);
    assert!(!f.editor.assist.active());
    assert!(f.editor.items.is_empty());
    f.frame(0.42, key(Key::F2));
    assert_eq!(f.asked(), 1);
    f.frame(0.44, vec![Event::Text("le".into())]);
    f.tx.send(old).unwrap();
    f.frame(0.55, vec![]);
    assert!(f.editor.items.is_empty());
    assert_eq!(f.asked(), 1);
}

#[test]
fn fast_member_reply_remains_available_after_auto_scroll() {
    let mut f = Fixture::new();
    f.long_line();
    let mut last = vec![];
    for i in 1..=30 {
        last = f.frame(0.02 + 0.02 * i as f64, vec![]);
    }
    assert!(last.iter().any(|label| label == "len()"), "{last:?}");
    f.frame(0.7, key(Key::Enter));
    assert!(f.code.contains("s.len()"));
}

#[test]
fn hidden_member_popup_does_not_capture_enter_or_tab() {
    for k in [Key::Enter, Key::Tab] {
        let mut f = Fixture::new();
        f.long_line();
        let before = f.code.clone();
        f.frame(0.03, key(k));
        assert_ne!(before, f.code);
        assert!(!f.code.contains("len()"), "{:?}", f.code);
        assert!(f.editor.items.is_empty());
    }
}
