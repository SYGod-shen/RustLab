use super::{
    Editor,
    buffer::{Document, Edit, Selection},
    is_rust,
    search::Mode,
};
use egui::{
    Event, Id, ImeEvent, Key, Modifiers, TextEdit, Ui,
    text::{CCursor, CCursorRange},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorAction {
    Find,
    Replace,
    GoTo,
    Undo,
    Redo,
    Comment,
    SelectNext,
    SelectAllOccurrences,
    Fold,
    Unfold,
    Complete,
    Signature,
}

impl Editor {
    pub fn request(&mut self, action: EditorAction) {
        self.pending = Some(action);
    }
    pub fn block_input(&mut self, blocked: bool) {
        self.blocked = blocked;
    }
    pub fn can_undo(&self) -> bool {
        self.doc.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.doc.can_redo()
    }
    pub fn cursor_count(&self) -> usize {
        self.doc.cursors.len()
    }
    pub fn is_searching(&self) -> bool {
        self.search.mode.is_some()
    }
    pub fn toggle_search(&mut self) {
        if self.search.mode.is_some() {
            self.search.close(&mut self.doc);
            self.focus();
        } else {
            self.request(EditorAction::Find);
        }
    }
    pub fn is_folded(&self, line: usize) -> bool {
        self.doc.folds.contains(&line.saturating_sub(1))
    }
    pub fn selection(&self) -> String {
        if self.doc.cursors.is_empty() {
            String::new()
        } else {
            self.doc.selected()
        }
    }
    /// Only known formatter output is added to undo history. An explicit disk
    /// reload or snapshot recovery must not reuse an unrelated edit history.
    pub fn formatted(&mut self, before: &str, after: &str) {
        if before == after {
            return;
        }
        self.sync_document(before);
        self.tab_stops = None;
        self.doc.expand();
        let at = super::char_location(after, self.line + 1, self.column + 1);
        self.doc
            .commit(after.to_owned(), vec![Selection::at(at)], None);
        self.items.clear();
        self.clear_diagnostic();
    }
    pub(super) fn sync_document(&mut self, text: &str) {
        if self.doc.cursors.is_empty() || self.doc.text != text {
            self.tab_stops = None;
            self.doc = Document::new(text, is_rust(&self.path));
            self.search = Default::default();
            self.items.clear();
            self.preedit.clear();
            self.clear_diagnostic();
        }
    }
    pub(super) fn sync_selection(&mut self, ui: &Ui, id: Id) {
        if !self.doc.sync_cursor {
            return;
        }
        let sel = self
            .doc
            .primary()
            .map(|i| self.doc.view.to_view(&self.doc.src, i));
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(sel.anchor),
            CCursor::new(sel.caret),
        )));
        state.clear_undoer();
        state.store(ui.ctx(), id);
        self.doc.sync_cursor = false;
    }
    fn perform(&mut self, ui: &Ui, id: Id, action: EditorAction) {
        use EditorAction::*;
        if !matches!(action, Complete | Signature) {
            self.tab_stops = None;
        }
        self.dismiss_suggestions();
        match action {
            Find | Replace | GoTo => {
                self.search.open(
                    match action {
                        Find => Mode::Find,
                        Replace => Mode::Replace,
                        _ => Mode::Line,
                    },
                    &self.doc,
                );
                return;
            }
            Undo | Redo => {
                self.doc.undo(action == Redo);
            }
            Comment => {
                self.doc.edit(Edit::Comment, 0.);
            }
            SelectNext | SelectAllOccurrences => {
                self.doc.add_matches(action == SelectAllOccurrences)
            }
            Fold => {
                let row = self.doc.src.row(self.doc.primary().caret);
                if let Some((&start, _)) = self
                    .doc
                    .src
                    .blocks
                    .iter()
                    .rev()
                    .find(|(first, last)| **first <= row && row <= **last)
                {
                    self.doc.toggle_fold(start);
                }
            }
            Unfold => self.doc.expand(),
            Complete => self.manual = true,
            Signature => self.signature_requested = true,
        }
        ui.memory_mut(|m| m.request_focus(id));
    }
    pub(super) fn handle_input(&mut self, ui: &Ui, id: Id, enabled: bool) {
        self.typed_at = None;
        if !enabled {
            self.items.clear();
            self.assist = Default::default();
            return;
        }
        let focus = ui.memory(|m| m.focused());
        let editor = focus == Some(id);
        let field = focus == Some(id.with("find")) || focus == Some(id.with("replace"));
        if !editor {
            self.preedit.clear();
        }
        let mut action = self.pending.take();
        if action.is_none() && (editor || field || focus.is_none()) && self.preedit.is_empty() {
            action = ui.input_mut(|i| {
                for (key, a) in [
                    (Key::F, EditorAction::Find),
                    (Key::H, EditorAction::Replace),
                    (Key::G, EditorAction::GoTo),
                ] {
                    if i.consume_key(Modifiers::CTRL, key) {
                        return Some(a);
                    }
                }
                None
            });
        }
        if let Some(action) = action {
            self.perform(ui, id, action);
            return;
        }
        if (self.search.mode.is_none() || self.assist.completion.is_some())
            && (!self.items.is_empty()
                || self.doc.cursors.len() > 1
                || !self.preedit.is_empty()
                || self.assist.active()
                || self.tab_stops.is_some())
            && (editor || focus.is_none())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            if !self.preedit.is_empty() {
                self.preedit.clear();
            } else if self.assist.completion.is_some() {
                self.dismiss_suggestions();
            } else if self.assist.active() {
                self.assist = Default::default();
            } else if self.tab_stops.is_some() {
                self.tab_stops = None;
            } else {
                self.doc.clear_extra();
            }
            ui.memory_mut(|m| m.request_focus(id));
            return;
        }
        if !editor {
            return;
        }
        let now = ui.input(|i| i.time);
        if !self.doc.folds.is_empty()
            && ui.input(|i| {
                (i.modifiers.command || i.modifiers.ctrl)
                    && (i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete))
            })
        {
            self.doc.expand();
        }
        let mut events = Vec::new();
        // Leave pointer selection, normal navigation, OS shortcuts and the
        // platform's IME placement to the underlying TextEdit.
        ui.input_mut(|i| {
            let composing =
                !self.preedit.is_empty() || i.events.iter().any(|e| matches!(e, Event::Ime(_)));
            i.events.retain(|event| {
                let take = match event {
                    Event::Text(_) | Event::Paste(_) | Event::Ime(_) => true,
                    Event::Copy | Event::Cut => true,
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers: m,
                        ..
                    } => {
                        let ctrl = m.ctrl || m.command;
                        if composing
                            && matches!(
                                key,
                                Key::Enter
                                    | Key::Tab
                                    | Key::ArrowDown
                                    | Key::ArrowUp
                                    | Key::Backspace
                                    | Key::Delete
                            )
                        {
                            return false;
                        }
                        (!ctrl
                            && !m.alt
                            && matches!(
                                key,
                                Key::Backspace | Key::Delete | Key::Enter | Key::Tab | Key::F2
                            ))
                            || (ctrl
                                && !m.alt
                                && (matches!(
                                    key,
                                    Key::A | Key::Z | Key::Y | Key::D | Key::Slash | Key::Space
                                ) || m.shift
                                    && matches!(
                                        key,
                                        Key::L | Key::OpenBracket | Key::CloseBracket
                                    )))
                            || (ctrl && m.alt && matches!(key, Key::ArrowUp | Key::ArrowDown))
                            || (!ctrl
                                && !m.alt
                                && self.choices_visible()
                                && matches!(key, Key::ArrowUp | Key::ArrowDown))
                            || (self.doc.cursors.len() > 1
                                && !ctrl
                                && !m.alt
                                && matches!(
                                    key,
                                    Key::ArrowLeft
                                        | Key::ArrowRight
                                        | Key::ArrowUp
                                        | Key::ArrowDown
                                        | Key::Home
                                        | Key::End
                                ))
                    }
                    _ => false,
                };
                if take {
                    events.push(event.clone());
                }
                !take
            });
        });
        for event in events {
            match event {
                Event::Text(text)
                    if !text.is_empty()
                        && self.preedit.is_empty()
                        && text != "\n"
                        && text != "\r"
                        && text != "\t" =>
                {
                    if self.doc.edit(Edit::Text(&text), now) {
                        self.typed_at = Some(self.doc.primary().caret);
                    }
                    if matches!(text.as_str(), "(" | ",") {
                        self.signature_requested = true;
                    }
                }
                Event::Paste(text) => {
                    self.doc.edit(Edit::Paste(&text), now);
                }
                Event::Ime(ImeEvent::Preedit(text)) => {
                    self.items.clear();
                    self.preedit = text;
                }
                Event::Ime(ImeEvent::Commit(text)) => {
                    self.preedit.clear();
                    if !text.is_empty() && self.doc.edit(Edit::Paste(&text), now) {
                        self.typed_at = Some(self.doc.primary().caret);
                    }
                }
                Event::Ime(ImeEvent::Disabled) => self.preedit.clear(),
                Event::Copy | Event::Cut => {
                    let text = self.doc.clipboard(event == Event::Cut);
                    if !text.is_empty() {
                        ui.ctx().copy_text(text);
                    }
                }
                Event::Key {
                    key, modifiers: m, ..
                } => {
                    if key == Key::Tab
                        && (m.shift || !self.assist.selection_changed || !self.choices_visible())
                        && let Some(mut stops) = self.tab_stops.take()
                    {
                        self.dismiss_suggestions();
                        if stops.advance(&mut self.doc, m.shift) {
                            self.tab_stops = Some(stops);
                        }
                        continue;
                    }
                    if self.choices_visible()
                        && self.source == self.doc.text
                        && !m.ctrl
                        && !m.alt
                        && !m.shift
                    {
                        let n = self.items.len();
                        match key {
                            Key::ArrowUp => {
                                self.assist.selection_changed = true;
                                self.assist.reveal_choice = true;
                                self.selected = (self.selected + n - 1) % n;
                                continue;
                            }
                            Key::ArrowDown => {
                                self.assist.selection_changed = true;
                                self.assist.reveal_choice = true;
                                self.selected = (self.selected + 1) % n;
                                continue;
                            }
                            Key::Tab | Key::Enter => {
                                self.accept(ui, id);
                                continue;
                            }
                            _ => {}
                        }
                    }
                    use EditorAction::*;
                    let action = match key {
                        Key::Z if m.shift => Redo,
                        Key::Z => Undo,
                        Key::Y => Redo,
                        Key::Slash => Comment,
                        Key::D => SelectNext,
                        Key::L => SelectAllOccurrences,
                        Key::OpenBracket => Fold,
                        Key::CloseBracket => Unfold,
                        Key::Space if m.shift => Signature,
                        Key::Space | Key::F2 => Complete,
                        Key::Tab => {
                            self.doc.edit(Edit::Indent(m.shift), now);
                            continue;
                        }
                        Key::Enter => {
                            self.doc.edit(Edit::Newline, now);
                            continue;
                        }
                        Key::Backspace | Key::Delete => {
                            if self.doc.edit(Edit::Delete(key == Key::Backspace), now)
                                && key == Key::Backspace
                            {
                                self.typed_at = Some(self.doc.primary().caret);
                            }
                            continue;
                        }
                        Key::A => {
                            self.doc
                                .select(Selection::span(0..self.doc.src.chars.len()));
                            continue;
                        }
                        Key::ArrowDown | Key::ArrowUp if m.alt => {
                            self.doc.add_line(key == Key::ArrowDown);
                            continue;
                        }
                        _ => {
                            self.doc.move_cursors(key, m.shift);
                            continue;
                        }
                    };
                    self.perform(ui, id, action);
                }
                _ => {}
            }
        }
    }
}

impl Document {
    fn move_cursors(&mut self, key: Key, extend: bool) {
        for cursor in &mut self.cursors {
            let (row, col) = self.src.position(cursor.caret);
            cursor.caret = match key {
                Key::ArrowUp => self.src.at(row.saturating_sub(1), col),
                Key::ArrowDown => self.src.at((row + 1).min(self.src.starts.len() - 1), col),
                Key::ArrowLeft if !extend && !cursor.range().is_empty() => cursor.range().start,
                Key::ArrowRight if !extend && !cursor.range().is_empty() => cursor.range().end,
                Key::ArrowLeft if col == 0 && row > 0 => self.src.end(row - 1),
                Key::ArrowRight if cursor.caret == self.src.end(row) => self.src.at(row + 1, 0),
                Key::ArrowLeft => cursor.caret.saturating_sub(1),
                Key::ArrowRight => (cursor.caret + 1).min(self.src.chars.len()),
                Key::Home => self.src.starts[row],
                Key::End => self.src.end(row),
                _ => cursor.caret,
            };
            if !extend {
                cursor.anchor = cursor.caret;
            }
        }
        self.sync_cursor = true;
        self.reveal = true;
    }
}
