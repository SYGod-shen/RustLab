use super::{
    buffer::{Document, Selection},
    structure::word,
};
use egui::*;
use rustlab_ui::{palette, tab_hint, txt};
use std::ops::Range;

/// Case folding may change byte and character lengths. Keep a map back to
/// original scalar boundaries, and never match half of a folded character.
pub(crate) fn matches(text: &str, needle: &str, case: bool, whole: bool) -> Vec<Range<usize>> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mut folded = String::new();
    let mut offsets = Vec::new();
    let chars: Vec<_> = text.chars().collect();
    for &ch in &chars {
        offsets.push(folded.len());
        if case {
            folded.push(ch);
        } else {
            folded.extend(ch.to_lowercase());
        }
    }
    offsets.push(folded.len());
    let needle = if case {
        needle.to_string()
    } else {
        needle.to_lowercase()
    };
    folded
        .match_indices(&needle)
        .filter_map(|(offset, _)| {
            let a = offsets.binary_search(&offset).ok()?;
            let b = offsets.binary_search(&(offset + needle.len())).ok()?;
            if whole && ((a > 0 && word(chars[a - 1])) || chars.get(b).is_some_and(|ch| word(*ch)))
            {
                return None;
            }
            Some(a..b)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Find,
    Replace,
    Line,
}

#[derive(Default)]
pub(crate) struct Search {
    pub mode: Option<Mode>,
    previous: Option<Mode>,
    pub query: String,
    pub found: Vec<Range<usize>>,
    pub active: usize,
    replacement: String,
    line: String,
    case: bool,
    whole: bool,
    focus: bool,
    invalid: bool,
    generation: u64,
    composing: bool,
    message: String,
}

impl Search {
    pub fn open(&mut self, mode: Mode, doc: &Document) {
        if self.mode.is_none() && mode != Mode::Line {
            let selected = doc.selected();
            if !selected.is_empty() && !selected.contains('\n') {
                self.query = selected;
            }
        }
        self.mode = Some(mode);
        self.focus = true;
        self.invalid = true;
        self.message.clear();
        self.line.clear();
        self.composing = false;
    }
    pub fn close(&mut self, doc: &mut Document) {
        self.mode = None;
        self.found.clear();
        self.composing = false;
        doc.sync_cursor = true;
    }
    fn refresh(&mut self, doc: &Document, from: usize) {
        self.found = matches(&doc.text, &self.query, self.case, self.whole);
        self.active = self.found.iter().position(|r| r.start >= from).unwrap_or(0);
        self.generation = doc.generation;
        self.invalid = false;
    }
    fn select(&self, doc: &mut Document) {
        if let Some(range) = self.found.get(self.active) {
            doc.select(Selection::span(range.clone()));
        }
    }
    pub fn step(&mut self, doc: &mut Document, back: bool) {
        if self.found.is_empty() {
            return;
        }
        let n = self.found.len();
        self.active = if back {
            (self.active + n - 1) % n
        } else {
            (self.active + 1) % n
        };
        self.message.clear();
        self.select(doc);
    }
    fn replace(&mut self, doc: &mut Document, all: bool) {
        if self.found.is_empty() {
            return;
        }
        let ranges = if all {
            &self.found[..]
        } else {
            std::slice::from_ref(&self.found[self.active])
        };
        // Stay on the match the learner was reading. Moving the caret to the
        // last replacement can scroll a narrow workbench far off to the right.
        let width = self.replacement.chars().count();
        let active = if all { self.active } else { 0 };
        let removed: usize = ranges[..active].iter().map(Range::len).sum();
        let start = ranges[active].start - removed + active * width;
        let next = start + width;
        let mut text = String::new();
        let mut at = 0;
        for r in ranges {
            text.extend(&doc.src.chars[at..r.start]);
            text.push_str(&self.replacement);
            at = r.end;
        }
        text.extend(&doc.src.chars[at..]);
        let count = ranges.len();
        doc.expand();
        let cursor = if all {
            Selection::span(start..next)
        } else {
            Selection::at(next)
        };
        doc.commit(text, vec![cursor], None);
        self.refresh(doc, next);
        if !all {
            self.select(doc);
        }
        self.message = format!("已替换 {count} 处");
    }
    fn target(&self, doc: &Document) -> Option<usize> {
        let mut parts = self.line.trim().split(':');
        let row = parts.next()?.parse::<usize>().ok()?.checked_sub(1)?;
        let col = parts
            .next()
            .unwrap_or("1")
            .parse::<usize>()
            .ok()?
            .checked_sub(1)?;
        if row >= doc.src.starts.len() || parts.next().is_some() {
            return None;
        }
        Some(doc.src.at(row, col))
    }
    pub fn show(&mut self, ui: &mut Ui, id: Id, doc: &mut Document, enabled: bool) {
        // Give the controls their final width and animate a clipped viewport,
        // so keyboard focus and hit areas stay fixed during the transition.
        let target = match self.mode {
            None => 0.,
            Some(Mode::Replace) => 2.,
            Some(_) => 1.,
        };
        let interacting = ui.input(|i| {
            i.pointer.any_pressed()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Text(_) | Event::Paste(_) | Event::Ime(ImeEvent::Commit(_))
                    )
                })
        });
        let height = rustlab_ui::animate_value(
            ui.ctx(),
            id.with("search-height"),
            target,
            if interacting { 0. } else { 0.14 },
        );
        if self.mode.is_none() && height <= 0. {
            self.previous = None;
            return;
        }
        let Some(mode) = self.mode.or(self.previous) else {
            return;
        };
        self.previous = Some(mode);
        let closing = self.mode.is_none();
        let rect = ui.available_rect_before_wrap();
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("search-panel", id))
                .max_rect(rect),
        );
        let visible = if self.mode.is_some() && (height - target).abs() < 0.001 {
            1.
        } else {
            (height / if mode == Mode::Replace { 2. } else { 1. }).min(1.)
        };
        let mut clip = rect.intersect(ui.clip_rect());
        clip.max.y = clip
            .max
            .y
            .min(rect.top() + visible * if mode == Mode::Replace { 80. } else { 44. });
        child.set_clip_rect(clip);
        child.multiply_opacity((visible * 2.2).min(1.));
        if closing {
            child.disable();
        }
        self.bar(&mut child, id, doc, enabled && !closing, mode);
        let h = if visible >= 1. {
            child.min_rect().height()
        } else {
            child.min_rect().height() * visible
        };
        ui.allocate_exact_size(vec2(rect.width(), h), Sense::hover());
    }
    fn bar(&mut self, ui: &mut Ui, id: Id, doc: &mut Document, enabled: bool, mode: Mode) -> bool {
        let line = mode == Mode::Line;
        let colors = palette(ui.ctx());
        let field = id.with("find");
        let replace = id.with("replace");
        let focused = ui.memory(|m| m.focused());
        let typing = focused == Some(field) || focused == Some(replace);
        let mut close = false;
        let mut next = false;
        let mut prev = false;
        let mut one = false;
        let mut all = false;
        let mut go = false;
        if enabled {
            ui.input_mut(|i| {
                let mut ime = self.composing;
                if typing {
                    for e in &i.events {
                        if let Event::Ime(value) = e {
                            ime = true;
                            self.composing = matches!(value,ImeEvent::Preedit(s) if !s.is_empty());
                        }
                    }
                }
                if ime {
                    i.consume_key(Modifiers::NONE, Key::Enter);
                    return;
                }
                close = i.consume_key(Modifiers::NONE, Key::Escape);
                if !line {
                    prev = i.consume_key(Modifiers::SHIFT, Key::F3);
                    next = i.consume_key(Modifiers::NONE, Key::F3);
                }
                if typing {
                    if i.consume_key(Modifiers::SHIFT, Key::Enter) {
                        prev = true;
                    }
                    if i.consume_key(Modifiers::NONE, Key::Enter) {
                        if line {
                            go = true;
                        } else if focused == Some(replace) {
                            one = true;
                        } else {
                            next = true;
                        }
                    }
                }
            });
        }
        let opening = std::mem::take(&mut self.focus);
        let wide = ui.available_width() > 495.;
        let initial = doc.primary().range().start;
        Frame::new()
            .fill(colors.panel)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(4., 5.);
                ui.spacing_mut().interact_size.y = 28.;
                ui.spacing_mut().button_padding = vec2(6., 4.);
                ui.horizontal(|ui| {
                    if !line {
                        let show = mode == Mode::Replace;
                        if tab_hint(
                            ui,
                            if show { "−" } else { "+" },
                            show,
                            "展开或收起替换    Ctrl + H",
                        ) {
                            self.mode = Some(if show { Mode::Find } else { Mode::Replace });
                        }
                    } else {
                        ui.label(txt("转到行", 13., colors.muted));
                    }
                    let reserve = if line {
                        155.
                    } else if wide {
                        272.
                    } else {
                        235.
                    };
                    let width = (ui.available_width() - reserve).clamp(54., 420.);
                    let value = if line {
                        &mut self.line
                    } else {
                        &mut self.query
                    };
                    let len = value.chars().count();
                    let response = ui.add(
                        TextEdit::singleline(value)
                            .id(field)
                            .desired_width(width)
                            .margin(Margin::symmetric(8, 5))
                            .hint_text(if line { "行号或行:列" } else { "查找" }),
                    );
                    if opening {
                        response.request_focus();
                        let mut state = TextEdit::load_state(ui.ctx(), field).unwrap_or_default();
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(len),
                            )));
                        state.store(ui.ctx(), field);
                    }
                    if response.changed() {
                        self.invalid = true;
                        self.message.clear();
                    }
                    if line {
                        let valid = self.target(doc).is_some();
                        let label = if !self.line.is_empty() && !valid {
                            "无效行号".to_string()
                        } else {
                            format!("共 {} 行", doc.src.starts.len())
                        };
                        ui.label(txt(
                            label,
                            12.,
                            if !self.line.is_empty() && !valid {
                                colors.red
                            } else {
                                colors.muted
                            },
                        ));
                        go |= tab_hint(ui, "跳转", valid, "Enter");
                    } else {
                        if tab_hint(ui, "Aa", self.case, "区分大小写") {
                            self.case = !self.case;
                            self.invalid = true;
                        }
                        if tab_hint(ui, "全词", self.whole, "全词匹配") {
                            self.whole = !self.whole;
                            self.invalid = true;
                        }
                        if enabled && (self.invalid || self.generation != doc.generation) {
                            let select = self.invalid;
                            self.refresh(doc, initial);
                            if select {
                                self.select(doc);
                            }
                        }
                        let n = self.found.len();
                        let count = if self.query.is_empty() {
                            "—".into()
                        } else if n == 0 && !self.message.is_empty() {
                            "0/0".into()
                        } else if n == 0 {
                            "无匹配".into()
                        } else {
                            format!("{}/{}", self.active + 1, n)
                        };
                        ui.label(txt(
                            count,
                            12.,
                            if n == 0 && !self.query.is_empty() && self.message.is_empty() {
                                colors.red
                            } else {
                                colors.muted
                            },
                        ));
                        prev |= tab_hint(ui, "↑", false, "上一个    Shift + F3");
                        next |= tab_hint(ui, "↓", false, "下一个    F3");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close |= tab_hint(ui, "×", false, "关闭    Esc");
                    });
                });
                if mode == Mode::Replace {
                    ui.horizontal(|ui| {
                        ui.add_space(26.);
                        let width = (ui.available_width() - if wide { 272. } else { 235. })
                            .clamp(54., 420.);
                        ui.add(
                            TextEdit::singleline(&mut self.replacement)
                                .id(replace)
                                .desired_width(width)
                                .margin(Margin::symmetric(8, 5))
                                .hint_text("替换为"),
                        );
                        ui.add_enabled_ui(!self.found.is_empty() && enabled, |ui| {
                            ui.horizontal(|ui| {
                                one |= tab_hint(ui, "替换", false, "替换当前匹配    Enter");
                                all |= tab_hint(ui, "全部替换", true, "替换当前文件中所有匹配");
                            });
                        });
                        if !self.message.is_empty() {
                            ui.add(Label::new(txt(&self.message, 12., colors.accent)).truncate());
                        }
                    });
                }
            });
        if !enabled {
            return false;
        }
        if go && let Some(at) = self.target(doc) {
            doc.select(Selection::at(at));
            close = true;
        } else if next || prev {
            self.step(doc, prev);
        } else if one || all {
            self.replace(doc, all);
        }
        if close {
            self.close(doc);
            ui.memory_mut(|m| m.request_focus(id));
        }
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_boundaries_and_words() {
        assert_eq!(
            matches("🦀ab AB ab1 _ab", "Ab", false, true),
            vec![1..3, 4..6]
        );
        assert_eq!(matches("İ汉字i", "汉字", false, false), vec![1..3]);
        assert!(matches("abc", "", false, false).is_empty());
    }
    #[test]
    fn replace_is_a_single_undoable_transaction() {
        let mut doc = Document::new("变量 变量\n变量", true);
        let mut s = Search {
            query: "变量".into(),
            replacement: "变量1".into(),
            ..Default::default()
        };
        s.refresh(&doc, 0);
        s.replace(&mut doc, true);
        assert_eq!(doc.text, "变量1 变量1\n变量1");
        assert_eq!(doc.selected(), "变量1");
        assert_eq!(doc.src.position(doc.primary().caret), (0, 3));
        assert!(doc.undo(false));
        assert_eq!(doc.text, "变量 变量\n变量");
        assert!(doc.undo(true));
        assert_eq!(doc.text, "变量1 变量1\n变量1");
    }
}
