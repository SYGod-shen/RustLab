//! Cursor, transaction and selection state belongs to a file, not a frame.
use super::{
    byte_at,
    structure::{Projection, Source, closing},
};
use std::{
    collections::{BTreeSet, VecDeque},
    ops::Range,
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Selection {
    pub anchor: usize,
    pub caret: usize,
}

impl Selection {
    pub fn at(pos: usize) -> Self {
        Self {
            anchor: pos,
            caret: pos,
        }
    }
    pub fn span(r: Range<usize>) -> Self {
        Self {
            anchor: r.start,
            caret: r.end,
        }
    }
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    pub fn map(self, mut f: impl FnMut(usize) -> usize) -> Self {
        Self {
            caret: f(self.caret),
            anchor: f(self.anchor),
        }
    }
}

struct Snapshot {
    text: String,
    cursors: Vec<Selection>,
}
impl Snapshot {
    fn size(&self) -> usize {
        self.text.len() + self.cursors.len() * std::mem::size_of::<Selection>()
    }
}
#[derive(Default)]
struct Stack {
    items: VecDeque<Snapshot>,
    bytes: usize,
}
impl Stack {
    fn push(&mut self, state: Snapshot) {
        self.bytes += state.size();
        self.items.push_back(state);
        while self.items.len() > 128 || (self.items.len() > 1 && self.bytes > 8 * 1024 * 1024) {
            self.bytes -= self.items.pop_front().unwrap().size();
        }
    }
    fn pop(&mut self) -> Option<Snapshot> {
        let entry = self.items.pop_back()?;
        self.bytes -= entry.size();
        Some(entry)
    }
}

#[derive(Default)]
pub(crate) struct Document {
    pub text: String,
    pub src: Source,
    pub cursors: Vec<Selection>,
    pub folds: BTreeSet<usize>,
    pub view: Projection,
    pub sync_cursor: bool,
    pub reveal: bool,
    pub generation: u64,
    undo: Stack,
    redo: Stack,
    group: Option<(f64, Vec<Selection>)>,
    rust: bool,
}

pub(crate) enum Edit<'a> {
    Text(&'a str),
    Paste(&'a str),
    Newline,
    Delete(bool),
    Indent(bool),
    Comment,
}

impl Document {
    pub fn new(text: &str, rust: bool) -> Self {
        Self {
            text: text.into(),
            src: Source::parse(text, rust),
            cursors: vec![Selection::default()],
            rust,
            sync_cursor: true,
            ..Default::default()
        }
    }
    pub fn primary(&self) -> Selection {
        self.cursors[0]
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.items.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.items.is_empty()
    }
    pub fn selected(&self) -> String {
        self.src.chars[self.primary().range()].iter().collect()
    }
    /// With no selection the clipboard operates on whole source lines. A
    /// folded projection must never silently replace the clipboard contents.
    pub fn clipboard(&mut self, cut: bool) -> String {
        let whole = self.cursors.iter().all(|s| s.range().is_empty());
        let mut ranges = Vec::new();
        for sel in &self.cursors {
            if whole {
                let row = self.src.row(sel.caret);
                let start = self.src.starts[row];
                let end = self
                    .src
                    .starts
                    .get(row + 1)
                    .copied()
                    .unwrap_or(self.src.chars.len());
                ranges.push(start..end);
            } else if !sel.range().is_empty() {
                ranges.push(sel.range());
            }
        }
        ranges.sort_by_key(|r| r.start);
        ranges.dedup();
        let separator = if whole { "" } else { self.src.newline() };
        let mut selected = ranges
            .iter()
            .map(|r| self.src.chars[r.clone()].iter().collect::<String>())
            .collect::<Vec<_>>()
            .join(separator);
        if whole && !selected.is_empty() && !selected.ends_with('\n') {
            selected.push_str(self.src.newline());
        }
        if cut && !selected.is_empty() {
            let mut output = String::new();
            let mut heads = Vec::new();
            let mut at = 0;
            let mut removed = 0;
            for range in ranges {
                if range.start < at {
                    continue;
                }
                output.extend(&self.src.chars[at..range.start]);
                heads.push(Selection::at(range.start - removed));
                removed += range.len();
                at = range.end;
            }
            output.extend(&self.src.chars[at..]);
            self.commit(output, heads, None);
        }
        selected
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            cursors: self.cursors.clone(),
        }
    }
    pub fn clear_extra(&mut self) {
        self.cursors.truncate(1);
    }
    pub fn select(&mut self, sel: Selection) {
        let sel = sel.map(|i| i.min(self.src.chars.len()));
        self.cursors = vec![sel];
        let (first, last) = (
            self.src.row(sel.range().start),
            self.src.row(sel.range().end),
        );
        let before = self.folds.len();
        self.folds
            .retain(|row| self.src.blocks[row] <= first || *row >= last);
        if before != self.folds.len() {
            self.refresh_view();
        }
        self.sync_cursor = true;
        self.reveal = true;
        self.group = None;
    }
    pub fn toggle_fold(&mut self, row: usize) {
        if !self.src.blocks.contains_key(&row) {
            return;
        }
        if !self.folds.remove(&row) {
            self.folds.insert(row);
            let last = self.src.blocks[&row];
            let pos = self.src.end(row);
            for sel in &mut self.cursors {
                *sel = sel.map(|i| {
                    if (row + 1..last).contains(&self.src.row(i)) {
                        pos
                    } else {
                        i
                    }
                });
            }
            self.normalize();
        }
        self.refresh_view();
    }
    fn refresh_view(&mut self) {
        self.view = if self.folds.is_empty() {
            Projection::default()
        } else {
            Projection::build(&self.src, &self.folds)
        };
        self.sync_cursor = true;
    }
    pub fn expand(&mut self) {
        if !self.folds.is_empty() {
            self.folds.clear();
            self.refresh_view();
        }
    }
    pub fn undo(&mut self, forward: bool) -> bool {
        let next = if forward {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        let Some(next) = next else { return false };
        let prev = self.snapshot();
        if forward {
            self.undo.push(prev);
        } else {
            self.redo.push(prev);
        }
        self.group = None;
        self.install(next.text, next.cursors);
        true
    }

    fn install(&mut self, text: String, mut cursors: Vec<Selection>) {
        let src = Source::parse(&text, self.rust);
        if !self.folds.is_empty() {
            // Rebase unaffected folded blocks. Any edit crossing a hidden
            // boundary expands it before the next paint.
            let prefix = self
                .src
                .chars
                .iter()
                .zip(&src.chars)
                .take_while(|(a, b)| a == b)
                .count();
            let suffix = self
                .src
                .chars
                .iter()
                .rev()
                .zip(src.chars.iter().rev())
                .take_while(|(a, b)| a == b)
                .count();
            self.folds = self
                .folds
                .iter()
                .filter_map(|&r| {
                    let end = self.src.blocks.get(&r)?;
                    let target = if self.src.end(*end) <= prefix {
                        r
                    } else if self.src.starts[r] >= self.src.chars.len() - suffix {
                        r.checked_add_signed(
                            src.starts.len() as isize - self.src.starts.len() as isize,
                        )?
                    } else {
                        return None;
                    };
                    src.blocks.contains_key(&target).then_some(target)
                })
                .collect();
        }
        for c in &mut cursors {
            *c = c.map(|i| i.min(src.chars.len()));
        }
        self.src = src;
        self.text = text;
        self.cursors = cursors;
        self.normalize();
        self.refresh_view();
        self.reveal = true;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn commit(&mut self, text: String, cursors: Vec<Selection>, typing: Option<f64>) -> bool {
        if self.text == text {
            self.cursors = cursors;
            self.normalize();
            self.sync_cursor = true;
            self.reveal = true;
            return false;
        }
        let grouped = typing.is_some_and(|now| {
            self.group
                .as_ref()
                .is_some_and(|(last, at)| now - *last < 0.65 && *at == self.cursors)
        });
        if !grouped {
            self.undo.push(self.snapshot());
        }
        self.redo = Stack::default();
        self.install(text, cursors);
        self.group = typing.map(|t| (t, self.cursors.clone()));
        true
    }

    fn normalize(&mut self) {
        if self.cursors.is_empty() {
            self.cursors.push(Selection::default());
        }
        if self.cursors.len() == 1 {
            return;
        }
        let first = self.primary();
        self.cursors.sort_by_key(|s| s.range().start);
        let mut merged: Vec<Selection> = Vec::new();
        for c in self.cursors.drain(..) {
            if let Some(last) = merged.last_mut()
                && (c.range().start < last.range().end
                    || c.range().start == last.range().start
                    || (c.range().is_empty() && c.caret == last.range().end))
            {
                *last = Selection::span(last.range().start..last.range().end.max(c.range().end));
            } else {
                merged.push(c);
            }
        }
        if let Some(pos) = merged.iter().position(|s| {
            s.range().start <= first.range().start && s.range().end >= first.range().end
        }) {
            merged.rotate_left(pos);
        }
        self.cursors = merged;
    }
    pub fn toggle_caret(&mut self, at: usize) {
        if let Some(n) = self
            .cursors
            .iter()
            .position(|s| s.range().contains(&at) || s.caret == at)
        {
            if self.cursors.len() > 1 {
                self.cursors.remove(n);
            }
        } else {
            self.cursors
                .insert(0, Selection::at(at.min(self.src.chars.len())));
        }
        self.group = None;
        self.sync_cursor = true;
    }
    pub fn add_line(&mut self, down: bool) {
        let (row, col) = self.src.position(self.primary().caret);
        let Some(r) = row.checked_add_signed(if down { 1 } else { -1 }) else {
            return;
        };
        if r >= self.src.starts.len() {
            return;
        }
        let at = self.src.at(r, col);
        if self.cursors.iter().all(|s| s.caret != at) {
            self.expand();
            self.toggle_caret(at);
            self.reveal = true;
        }
    }
    pub fn add_matches(&mut self, all: bool) {
        let primary = self.primary();
        let mut r = primary.range();
        if r.is_empty() {
            r = self.src.word_at(primary.caret);
            if r.is_empty() {
                return;
            }
            self.select(Selection::span(r.clone()));
            if !all {
                return;
            }
        }
        let needle: String = self.src.chars[r.clone()].iter().collect();
        let matches =
            super::search::matches(&self.text, &needle, true, self.src.word_at(r.start) == r);
        if all {
            self.cursors = matches.into_iter().map(Selection::span).collect();
            self.normalize();
        } else {
            for m in matches
                .iter()
                .filter(|m| m.start >= r.end)
                .chain(matches.iter().filter(|m| m.start < r.start))
            {
                if self
                    .cursors
                    .iter()
                    .all(|s| s.range().start >= m.end || s.range().end <= m.start)
                {
                    self.cursors.insert(0, Selection::span(m.clone()));
                    break;
                }
            }
        }
        self.expand();
        self.sync_cursor = true;
        self.reveal = true;
    }

    pub fn edit(&mut self, edit: Edit<'_>, now: f64) -> bool {
        self.normalize();
        match edit {
            Edit::Comment => return self.lines(None),
            Edit::Indent(back) if back || self.cursors.iter().any(|s| !s.range().is_empty()) => {
                return self.lines(Some(back));
            }
            _ => {}
        }
        let typing=matches!(edit,Edit::Text(t) if t.chars().count()==1 && !t.contains(['(',')','{','}','[',']','"','\n'])).then_some(now);
        let mut changes = Vec::new();
        let chars = &self.src.chars;
        let eol = self.src.newline();
        let mut ordered: Vec<_> = self.cursors.iter().copied().enumerate().collect();
        ordered.sort_by_key(|(_, s)| s.range().start);
        let lines = if let Edit::Paste(s) = edit {
            s.lines().collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        for (order, (index, sel)) in ordered.into_iter().enumerate() {
            let mut range = sel.range();
            let start = range.start;
            let left = if start > 0 {
                Some(chars[start - 1])
            } else {
                None
            };
            let right = chars.get(range.end).copied();
            let (row, col) = self.src.position(start);
            let indent = self.src.indent(row);
            let mut custom = None;
            let replacement = match edit {
                Edit::Comment => unreachable!("line comments were handled before per-cursor edits"),
                Edit::Paste(_) if self.cursors.len() > 1 && lines.len() == self.cursors.len() => {
                    lines[order].to_string()
                }
                Edit::Paste(s) => s.replace("\r\n", "\n").replace('\n', eol),
                Edit::Indent(_) => " ".repeat(4 - col % 4),
                Edit::Newline => {
                    let base: String = chars
                        [self.src.starts[row]..self.src.starts[row] + indent.min(col)]
                        .iter()
                        .collect();
                    let open = left.and_then(closing).filter(|_| self.src.plain(start));
                    let extra = if open.is_some() { "    " } else { "" };
                    let mut value = format!("{eol}{base}{extra}");
                    if open.is_some() && open == right {
                        custom = Some(Selection::at(value.chars().count()));
                        value.push_str(eol);
                        value.push_str(&base);
                    }
                    value
                }
                Edit::Delete(back) => {
                    if range.is_empty() {
                        if back && start > 0 {
                            if left.is_some_and(|c| {
                                closing(c) == right && right.is_some()
                                    || (c == '"' && right == Some('"') && !self.src.plain(start))
                            }) && self.src.plain(start - 1)
                            {
                                range = start - 1..start + 1;
                            } else if col > 0 && col <= indent && left == Some(' ') {
                                let n = chars[start - (col - 1) % 4 - 1..start]
                                    .iter()
                                    .rev()
                                    .take_while(|c| **c == ' ')
                                    .count();
                                range.start -= n;
                            } else {
                                let prefix = &self.text[..byte_at(&self.text, start)];
                                range.start -= prefix
                                    .graphemes(true)
                                    .next_back()
                                    .map_or(0, |g| g.chars().count());
                            }
                        } else if !back && start < chars.len() {
                            let tail = &self.text[byte_at(&self.text, start)..];
                            range.end +=
                                tail.graphemes(true).next().map_or(0, |g| g.chars().count());
                        }
                    }
                    String::new()
                }
                Edit::Text(t) => {
                    let ch = t.chars().next();
                    if let Some(c) = ch
                        && t.chars().count() == 1
                    {
                        let close = closing(c).or((c == '"').then_some('"'));
                        if !range.is_empty()
                            && let Some(end) = close
                        {
                            let body: String = chars[range.clone()].iter().collect();
                            custom = Some(Selection::span(1..range.len() + 1));
                            format!("{c}{body}{end}")
                        } else if range.is_empty()
                            && right == Some(c)
                            && (self.src.pairs.get(&start).is_some_and(|pos| *pos < start)
                                || c == '"' && !self.src.plain(start) && self.src.plain(start + 1))
                        {
                            range.end += 1;
                            t.into()
                        } else if let Some(end) = close
                            && self.src.plain(start)
                            && left != Some('\\')
                            && right.is_none_or(|v| v.is_whitespace() || ")]},;:".contains(v))
                        {
                            custom = Some(Selection::at(1));
                            format!("{c}{end}")
                        } else {
                            t.to_owned()
                        }
                    } else {
                        t.to_owned()
                    }
                }
            };
            let next = custom.unwrap_or_else(|| Selection::at(replacement.chars().count()));
            changes.push((range, replacement, next, index));
        }
        let mut output = String::new();
        let mut cursors = vec![Selection::default(); changes.len()];
        let (mut at, mut count) = (0, 0);
        for (r, value, after, index) in changes {
            if r.start < at {
                cursors[index] = Selection::at(count);
                continue;
            }
            output.extend(&chars[at..r.start]);
            count += r.start - at;
            cursors[index] = after.map(|n| n + count);
            count += value.chars().count();
            output.push_str(&value);
            at = r.end;
        }
        output.extend(&chars[at..]);
        self.commit(output, cursors, typing)
    }
    // Line commands act on each touched line once, even with overlapping cursors.
    fn lines(&mut self, indent: Option<bool>) -> bool {
        let mut rows = BTreeSet::new();
        for sel in &self.cursors {
            let r = sel.range();
            rows.extend(self.src.row(r.start)..=self.src.row(r.start.max(r.end.saturating_sub(1))));
        }
        let chars = &self.src.chars;
        let marker = if self.rust { "//" } else { "#" };
        let nonempty = |i: usize| self.src.starts[i] + self.src.indent(i) < self.src.end(i);
        let uncomment = indent.is_none()
            && rows.iter().filter(|&&i| nonempty(i)).all(|&i| {
                let offset = self.src.starts[i] + self.src.indent(i);
                chars[offset..]
                    .iter()
                    .take(marker.len())
                    .copied()
                    .eq(marker.chars())
            });
        let mut ops = Vec::new();
        for row in rows {
            let pos = self.src.starts[row];
            let spaces = self.src.indent(row);
            match indent {
                Some(false) => ops.push((pos, 0, "    ".to_string())),
                Some(true) if spaces > 0 => {
                    let n = if chars[pos] == '\t' {
                        1
                    } else {
                        chars[pos..pos + spaces.min(4)]
                            .iter()
                            .take_while(|c| **c == ' ')
                            .count()
                    };
                    ops.push((pos, n, String::new()));
                }
                None if nonempty(row) && uncomment => {
                    let n = marker.len()
                        + usize::from(chars.get(pos + spaces + marker.len()) == Some(&' '));
                    ops.push((pos + spaces, n, String::new()));
                }
                None if nonempty(row) => ops.push((pos + spaces, 0, format!("{marker} "))),
                _ => {}
            }
        }
        if ops.is_empty() {
            return false;
        }
        let mut text = String::new();
        let mut at = 0;
        for (start, n, s) in &ops {
            text.extend(&chars[at..*start]);
            text.push_str(s);
            at = *start + n;
        }
        text.extend(&chars[at..]);
        let cursors = self
            .cursors
            .iter()
            .map(|c| {
                c.map(|p| {
                    let mut result = p;
                    for (start, n, s) in ops.iter().take_while(|(start, _, _)| *start <= p) {
                        result = result + s.len() - (*n).min(p - start);
                    }
                    result
                })
            })
            .collect();
        self.commit(text, cursors, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cut_without_selection_only_changes_the_current_line() {
        let initial = "fn demo() {\r\n    work();\r\n}\r\n";
        let mut doc = Document::new(initial, true);
        doc.select(Selection::at(doc.src.at(1, 5)));
        assert_eq!(doc.clipboard(false), "    work();\r\n");
        assert_eq!(doc.text, initial);
        assert_eq!(doc.clipboard(true), "    work();\r\n");
        assert_eq!(doc.text, "fn demo() {\r\n}\r\n");
        doc.undo(false);
        assert_eq!(doc.text, initial);
        assert_eq!(doc.src.position(doc.primary().caret), (1, 5));
    }

    #[test]
    fn pairs_skip_close_wrap_and_split_with_crlf() {
        let mut d = Document::new("    fn main() \r\n", true);
        d.select(Selection::at(14));
        d.edit(Edit::Text("{"), 1.);
        assert_eq!(d.text, "    fn main() {}\r\n");
        d.edit(Edit::Newline, 2.);
        assert_eq!(d.text, "    fn main() {\r\n        \r\n    }\r\n");
        assert_eq!(d.src.position(d.primary().caret), (1, 8));
        d.undo(false);
        d.edit(Edit::Text("}"), 3.);
        assert_eq!(d.primary().caret, 16);
        assert_eq!(d.text, "    fn main() {}\r\n");
        d.select(Selection::span(7..11));
        d.edit(Edit::Text("["), 4.);
        assert_eq!(d.selected(), "main");
        assert!(d.text.contains("[main]"));
    }
    #[test]
    fn edits_multiple_occurrences_in_one_step() {
        let mut d = Document::new("名 + 名 + 名", true);
        d.add_matches(false);
        d.add_matches(false);
        d.add_matches(false);
        assert_eq!(d.cursors.len(), 3);
        d.edit(Edit::Text("总数"), 0.);
        assert_eq!(d.text, "总数 + 总数 + 总数");
        d.undo(false);
        assert_eq!(d.text, "名 + 名 + 名");
        assert_eq!(d.cursors.len(), 3);
        d.undo(true);
        assert_eq!(d.text, "总数 + 总数 + 总数");
        d.undo(false);
        d.edit(Edit::Paste("左\n中\n右"), 1.);
        assert_eq!(d.text, "左 + 中 + 右");
        assert!(!d.can_redo());
    }
    #[test]
    fn comments_and_indents_preserve_selection() {
        let mut d = Document::new("    a();\n    b();\nend", true);
        d.select(Selection::span(0..18));
        d.edit(Edit::Comment, 0.);
        assert_eq!(d.text, "    // a();\n    // b();\nend");
        d.edit(Edit::Comment, 0.);
        d.edit(Edit::Indent(false), 0.);
        assert_eq!(d.text, "        a();\n        b();\nend");
        d.edit(Edit::Indent(true), 0.);
        assert_eq!(d.text, "    a();\n    b();\nend");
    }
    #[test]
    fn grapheme_deletion_and_pair_deletion() {
        let mut d = Document::new("e\u{301}🦀{}", true);
        d.select(Selection::at(4));
        d.edit(Edit::Delete(true), 0.);
        assert_eq!(d.text, "e\u{301}🦀");
        d.edit(Edit::Delete(true), 0.);
        d.edit(Edit::Delete(true), 0.);
        assert_eq!(d.text, "");
    }
    #[test]
    fn fold_never_changes_source_or_history() {
        let mut d = Document::new("fn f() {\n    call();\n}\nend", true);
        d.toggle_fold(0);
        assert_eq!(d.view.text, "fn f() {\n}\nend");
        assert!(!d.can_undo());
        d.select(Selection::at(d.src.at(3, 3)));
        d.edit(Edit::Text("!"), 0.);
        assert_eq!(d.text, "fn f() {\n    call();\n}\nend!");
        d.select(Selection::at(d.src.at(1, 5)));
        assert!(d.folds.is_empty());
    }
}
