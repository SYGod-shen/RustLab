#![forbid(unsafe_code)]
//! Native RustLab code editor. File persistence belongs to the host.

mod assist;
mod buffer;
mod completion;
mod input;
mod lsp;
mod search;
mod snippet;
mod structure;
mod view;

use std::path::{Path, PathBuf};

use buffer::{Document, Selection};
use egui::{Color32, Id, Ui};
use egui_extras::syntax_highlighting::{CodeTheme, highlight};
pub use input::EditorAction;
use lsp::{AnalyzerStatus, Client, Completion, Diagnostic, Update};

const GUTTER: f32 = 72.;

/// egui_extras drops the parser together with its frame cache when no code
/// editor was drawn for one frame. Age this private cache on editor frames
/// only. It retains the syntax definitions and at most one frame of source.
#[derive(Clone, Default)]
struct SyntaxCache(egui::Context);

fn syntax_context(host: &egui::Context) -> egui::Context {
    host.data_mut(|data| {
        data.get_temp_mut_or_default::<SyntaxCache>(Id::new("rustlab-syntax"))
            .0
            .clone()
    })
}

pub fn prepare_highlighting(host: &egui::Context) {
    let ctx = syntax_context(host);
    // An early editor visit can also initialize this cache synchronously.
    let _ = std::thread::Builder::new()
        .name("syntax-warmup".into())
        .spawn(move || {
            let theme = CodeTheme::dark(15.);
            let style = ctx.style();
            for (lang, sample) in [
                (
                    "rs",
                    // Exercise common grammar paths as well as loading the theme.
                    r#"struct Entry { title: String }
impl Entry {
    fn label(&self) -> Option<&str> {
        let text = self.title.trim();
        if text.is_empty() { None } else { Some(text) }
    }
}
fn main() {
    let item = Entry { title: String::from("Rust") };
    if let Some(name) = item.label() { println!("{name}"); }
}"#,
                ),
                ("toml", "[package]\nedition = \"2024\""),
            ] {
                let _ = highlight(&ctx, &style, &theme, sample, lang);
            }
        });
}

// CodeTheme::dark uses Base16 Mocha. Keep syntect's token boundaries, but use
// cooler, higher-contrast colors on the editor's dark indigo background.
fn token_color(color: Color32, p: rustlab_ui::Palette) -> Color32 {
    if p.light {
        return match color.to_array() {
            [0x7e, 0x70, 0x5a, _] => p.muted,
            [0xa8, 0x9b, 0xb9, _] => Color32::from_rgb(107, 53, 180),
            [0xcb, 0x60, 0x77, _] => Color32::from_rgb(161, 31, 84),
            [0x8a, 0xb3, 0xb5, _] => Color32::from_rgb(17, 85, 168),
            [0x7b, 0xbd, 0xa4, _] => Color32::from_rgb(4, 98, 135),
            [0xbe, 0xb5, 0x5b, _] => Color32::from_rgb(139, 64, 12),
            [0xd2, 0x8b, 0x71, _] => Color32::from_rgb(174, 49, 47),
            _ => p.text,
        };
    }
    match color.to_array() {
        [0xd0, 0xc8, 0xc6, _] => Color32::from_rgb(225, 228, 247),
        [0x7e, 0x70, 0x5a, _] => Color32::from_rgb(151, 158, 185),
        [0xa8, 0x9b, 0xb9, _] => Color32::from_rgb(197, 160, 255),
        [0xcb, 0x60, 0x77, _] => Color32::from_rgb(245, 153, 184),
        [0x8a, 0xb3, 0xb5, _] => Color32::from_rgb(128, 180, 255),
        [0x7b, 0xbd, 0xa4, _] => Color32::from_rgb(146, 205, 255),
        [0xbe, 0xb5, 0x5b, _] => Color32::from_rgb(251, 204, 143),
        [0xd2, 0x8b, 0x71, _] => Color32::from_rgb(255, 160, 139),
        _ => color,
    }
}

/// One-based Unicode scalar coordinates, with an exclusive end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub code: String,
    pub message: String,
    pub error: bool,
}

#[derive(Default)]
pub struct Editor {
    path: PathBuf,
    doc: Document,
    files: std::collections::HashMap<PathBuf, Document>,
    search: search::Search,
    pending: Option<EditorAction>,
    preedit: String,
    manual: bool,
    manual_only: bool,
    tab_stops: Option<snippet::TabStops>,
    typed_at: Option<usize>,
    signature_requested: bool,
    assist: assist::Assistance,
    blocked: bool,
    focus_next: bool,
    jump_to: Option<(usize, usize)>,
    highlighted: Option<(usize, bool, Option<f64>)>,
    caret: usize,
    line: usize,
    column: usize,
    enabled: bool,
    client: Option<Client>,
    health: AnalyzerStatus,
    needs_sync: bool,
    revision: i64,
    source: String,
    diagnostics: Vec<Diagnostic>,
    compiler: Vec<Problem>,
    items: Vec<Completion>,
    selected: usize,
}

impl Editor {
    pub fn focus(&mut self) {
        self.focus_next = true;
    }
    pub fn location(&self) -> (usize, usize) {
        (self.line + 1, self.column + 1)
    }

    pub fn open(&mut self, path: &Path) {
        if self.path != path {
            let enabled = self.enabled;
            let client = self.client.take().filter(|c| c.switch(path));
            let health = if client.is_some() {
                self.health
            } else {
                AnalyzerStatus::Starting
            };
            let mut files = std::mem::take(&mut self.files);
            if !self.path.as_os_str().is_empty() && !self.doc.cursors.is_empty() {
                files.insert(self.path.clone(), std::mem::take(&mut self.doc));
            }
            let mut doc = files.remove(path).unwrap_or_default();
            doc.sync_cursor = true;
            *self = Self {
                path: path.to_owned(),
                doc,
                files,
                enabled,
                manual_only: self.manual_only,
                client,
                health,
                // Never reuse revision numbers for different files in one session.
                revision: self.revision + 1,
                needs_sync: true,
                ..Default::default()
            };
        }
    }

    /// File coordinates supplied by Cargo are 1-based scalar values.
    pub fn jump(&mut self, line: usize, column: usize) {
        self.tab_stops = None;
        self.jump_to = Some((line, column));
        self.dismiss_suggestions();
    }
    pub fn jump_diagnostic(&mut self, line: usize, column: usize, error: bool) {
        self.jump(line, column);
        self.highlighted = Some((line.saturating_sub(1), error, None));
    }

    pub fn clear_diagnostic(&mut self) {
        self.highlighted = None;
        self.compiler.clear();
    }

    pub fn enable_lsp(&mut self, enable: bool) {
        if self.enabled != enable {
            self.assist = Default::default();
            self.items.clear();
            self.source.clear();
        }
        self.enabled = enable;
        if !enable {
            self.client = None;
            self.health = AnalyzerStatus::Starting;
            self.items.clear();
            self.diagnostics.clear();
        }
    }

    pub fn analyzer_ready(&self) -> bool {
        self.enabled && self.health == AnalyzerStatus::Ready && is_rust(&self.path)
    }

    pub fn semantic_candidates(&self) -> impl Iterator<Item = &str> {
        let visible = self.choices_visible();
        self.items
            .iter()
            .filter(move |item| visible && item.semantic)
            .map(Completion::name)
    }
    // Suppress only the transient analyzer error on the incomplete token
    // while its suggestions are visible. Cargo diagnostics remain intact.
    fn editing_token(&self) -> Option<std::ops::Range<usize>> {
        if !self.choices_visible() || self.assist.completion != Some(self.caret) {
            return None;
        }
        let start = self.doc.src.word_at(self.caret).start;
        Some(start.saturating_sub(1)..self.caret + 1)
    }

    pub fn set_auto_complete(&mut self, enabled: bool) {
        let manual_only = !enabled;
        if self.manual_only != manual_only {
            self.manual_only = manual_only;
            self.dismiss_suggestions();
        }
    }

    pub fn status(&self) -> String {
        let mut status = format!("Ln {}, Col {}", self.line + 1, self.column + 1);
        if let Some(stops) = &self.tab_stops {
            status.push_str(&stops.status());
        }
        if self.doc.cursors.len() > 1 {
            status.push_str(&format!("   ·   {} 个光标", self.doc.cursors.len()));
        }
        if !self.doc.folds.is_empty() {
            status.push_str(&format!("   ·   折叠 {} 处", self.doc.folds.len()));
        }
        if self.enabled {
            status.push_str("   ·   ");
            if !is_rust(&self.path) {
                status.push_str("仅 Rust 文件支持补全");
            } else {
                status.push_str(self.health.label());
            }
            let token = self.editing_token();
            let count = self
                .diagnostics
                .iter()
                .filter(|d| !d.transient(&token))
                .count();
            if count > 0 {
                status.push_str(&format!("   ·   {count} 条诊断"));
            }
        }
        status
    }

    fn poll(&mut self, ui: &Ui) {
        if !self.enabled || !is_rust(&self.path) {
            return;
        }
        if self.client.is_none() && self.health != AnalyzerStatus::Unavailable {
            self.client = Some(Client::spawn(self.path.clone(), ui.ctx().clone()));
            self.needs_sync = true;
        }
        if self.choices_visible() && ui.input(|i| i.pointer.any_down() || i.pointer.any_released())
        {
            if ui.input(|i| i.pointer.any_released()) {
                ui.ctx().request_repaint();
            }
            return;
        }
        let mut suggestions = None;
        if let Some(c) = &self.client {
            for update in c.updates.try_iter() {
                match update {
                    Update::Status(status) => {
                        if self.health != status && status == AnalyzerStatus::Ready {
                            self.assist.index_ready();
                        }
                        self.health = status;
                    }
                    Update::Retry(rev, at)
                        if rev == self.revision && self.assist.completion == Some(at) =>
                    {
                        self.assist.retry(ui.input(|i| i.time), self.health);
                    }
                    Update::Diagnostics(rev, items) if rev == self.revision => {
                        self.diagnostics = items
                    }
                    Update::Suggestions(rev, caret, items)
                        if rev == self.revision
                            && caret == self.caret
                            && self.assist.completion == Some(caret) =>
                    {
                        suggestions = Some(items);
                    }
                    Update::Hover(rev, at, text) if rev == self.revision => {
                        self.assist.hover_response(at, text)
                    }
                    Update::Signature(rev, at, sig) if rev == self.revision && self.caret == at => {
                        self.assist.signature_response(at, sig)
                    }
                    _ => {}
                }
            }
        }
        if let Some(items) = suggestions {
            self.receive_suggestions(items);
        }
        if self.health == AnalyzerStatus::Unavailable {
            self.client = None;
            self.diagnostics.clear();
        }
    }

    /// Render the current source. A folded projection is never copied to the host.
    pub fn show(&mut self, ui: &mut Ui, code: &mut String) -> bool {
        self.show_with_problems(ui, code, &[])
    }

    pub fn show_with_problems(
        &mut self,
        ui: &mut Ui,
        code: &mut String,
        problems: &[Problem],
    ) -> bool {
        self.sync_document(code);
        let start = self.doc.generation;
        let id = Id::new(("rustlab-code", &self.path));
        let enabled = ui.is_enabled()
            && !self.blocked
            && !ui.memory(|m| m.top_modal_layer().is_some() || m.any_popup_open());
        if enabled && std::mem::take(&mut self.focus_next) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        if let Some((line, column)) = self.jump_to.take() {
            let index = char_location(&self.doc.text, line, column);
            self.doc.select(Selection::at(index));
            if enabled {
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
        if self.compiler != problems {
            self.compiler = problems.to_vec();
        }
        self.handle_input(ui, id, enabled);
        if let Some(stops) = &mut self.tab_stops
            && !stops.sync(&self.doc)
        {
            self.tab_stops = None;
        }
        // Process confirmation keys against the last painted choices. A
        // response arriving in this frame must not hijack a normal newline.
        self.poll(ui);
        if self.pending.is_some() {
            ui.ctx().request_repaint();
        }
        self.search.show(ui, id, &mut self.doc, enabled);
        self.sync_selection(ui, id);
        if start != self.doc.generation {
            self.clear_diagnostic();
            self.diagnostics.clear();
            self.items.clear();
        }
        let view = self.render(ui, id, enabled);
        if let Some(stops) = &mut self.tab_stops
            && !stops.sync(&self.doc)
        {
            self.tab_stops = None;
        }
        let caret = self.doc.primary().caret;
        if self.caret != caret {
            self.items.clear();
        }
        self.caret = caret;
        (self.line, self.column) = self.doc.src.position(self.caret);
        let changed = self.doc.generation != start;
        self.assist_ui(ui, id, view, enabled, changed);
        if self.doc.generation != start {
            code.clone_from(&self.doc.text);
            ui.ctx().request_repaint();
            return true;
        }
        false
    }

    fn accept(&mut self, ui: &Ui, id: Id) -> bool {
        let Some(item) = self.items.get(self.selected) else {
            return false;
        };
        let mut text = self.doc.text.clone();
        let next = item.apply(&mut text, self.doc.primary().caret);
        self.dismiss_suggestions();
        if let Some(fields) = next {
            let first = fields[0];
            self.doc.commit(text, vec![first], None);
            self.signature_requested =
                first.caret > 0 && self.doc.src.chars.get(first.caret - 1) == Some(&'(');
            if fields.len() > 1 {
                self.tab_stops = Some(snippet::TabStops::new(fields, self.doc.src.chars.len()));
            }
            ui.memory_mut(|m| m.request_focus(id));
            true
        } else {
            false
        }
    }
}

fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "rs")
}

fn char_location(text: &str, line: usize, column: usize) -> usize {
    let mut rows = text.split('\n');
    let mut before = 0;
    for _ in 1..line {
        let Some(s) = rows.next() else {
            return text.chars().count();
        };
        before += s.chars().count() + 1;
    }
    rows.next().map_or_else(
        || text.chars().count(),
        |s| {
            before
                + column
                    .saturating_sub(1)
                    .min(s.trim_end_matches('\r').chars().count())
        },
    )
}

fn byte_at(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_columns_are_one_based_scalars() {
        assert_eq!(char_location("文🦀\r\n  行\n", 2, 3), 6);
        assert_eq!(char_location("文🦀\r\n  行\n", 1, 99), 2);
        assert_eq!(char_location("hello", 12, 4), 5);
        assert_eq!(char_location("hello", 0, 0), 0);
        assert_eq!(byte_at("中a🦀", 2), 4);
    }

    #[test]
    fn syntax_cache_survives_inactive_frames_but_is_isolated_per_window() {
        let host = egui::Context::default();
        let syntax = syntax_context(&host);
        let code = "fn main() {}";
        let theme = CodeTheme::dark(15.);
        let before = highlight(&syntax, &host.style(), &theme, code, "rs");
        syntax.memory_mut(|m| m.caches.update());
        for _ in 0..5 {
            let _ = host.run(Default::default(), |_| {});
        }
        let restored = syntax_context(&host);
        assert!(syntax == restored);
        assert!(syntax != syntax_context(&egui::Context::default()));
        assert_eq!(
            highlight(&restored, &host.style(), &theme, code, "rs"),
            before
        );
    }

    #[test]
    fn jump_to_error_in_headless_editor() {
        let mut editor = Editor::default();
        let mut code = String::from("fn main() {\n    // 学习\n}");
        editor.open(Path::new("src/main.rs"));
        editor.jump(2, 6);
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!editor.show(ui, &mut code));
            });
        });
        assert_eq!(editor.status(), "Ln 2, Col 6");
    }
}
