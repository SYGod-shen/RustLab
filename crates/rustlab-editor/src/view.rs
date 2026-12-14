//! TextEdit remains responsible for mouse selection and caret positioning.
//! The gutter and annotations use the same glyph positions as the text.
use super::{CodeTheme, Editor, GUTTER, Selection, highlight, syntax_context, token_color};
use egui::*;
use rustlab_ui::{blend, hover_amount, palette};
use std::ops::Range;

#[derive(Default)]
pub(super) struct View {
    pub anchor: Option<Pos2>,
    pub completion_anchor: Option<Pos2>,
    pub hovered: Option<(usize, Rect)>,
}

impl Editor {
    pub(super) fn render(&mut self, ui: &mut Ui, id: Id, enabled: bool) -> View {
        let colors = palette(ui.ctx());
        let editing = self.editing_token();
        let lang = if self.path.extension().is_some_and(|e| e == "toml") {
            "toml"
        } else {
            "rs"
        };
        let syntax = syntax_context(ui.ctx());
        let theme = CodeTheme::dark(15.);
        let mut layouter =
            |ui: &Ui, text: &str, _: f32| styled_text(ui, &syntax, &theme, text, lang, colors);
        let available = ui.available_rect_before_wrap();
        ui.painter().rect_filled(available, 0., colors.editor);
        let mut view = View::default();
        let mut toggle = None;
        let mut select_line = None;
        let folded = !self.doc.folds.is_empty();
        let mut display = if folded {
            self.doc.view.text.clone()
        } else {
            self.doc.text.clone()
        };
        ScrollArea::both()
            .id_salt(id.with("scroll"))
            .auto_shrink([false, false])
            .min_scrolled_width(1.)
            .min_scrolled_height(1.)
            .show_viewport(ui, |ui, viewport| {
                ui.add_space(12.);
                let left = available.left();
                let divider = left + GUTTER - 12.;
                let mut text_clip = ui.clip_rect();
                text_clip.min.x = divider + 1.;
                let text_painter = ui.painter_at(text_clip);
                let bg = text_painter.add(Shape::Noop);
                let mut rect = ui.available_rect_before_wrap();
                rect.min.x += GUTTER;
                rect.max.x = rect.max.x.max(rect.min.x + 1.);
                let out = ui
                    .scope_builder(
                        UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            ui.set_clip_rect(text_clip);
                            TextEdit::multiline(&mut display)
                                .id(id)
                                .code_editor()
                                .font(FontId::monospace(15.))
                                .frame(false)
                                .margin(0)
                                .cursor_at_end(false)
                                .desired_rows(1)
                                .desired_width((viewport.width() - GUTTER - 12.).max(1.))
                                .min_size(vec2(1., (viewport.height() - 24.).max(1.)))
                                .layouter(&mut layouter)
                                .show(ui)
                        },
                    )
                    .inner;
                let at_pointer = ui.input(|i| {
                    i.pointer
                        .interact_pos()
                        .filter(|p| text_clip.contains(*p) && available.contains(*p))
                });
                let alt_click =
                    enabled && ui.input(|i| i.modifiers.alt && i.pointer.primary_pressed());
                let doc = &mut self.doc;
                if alt_click && let Some(pos) = at_pointer {
                    let at = out
                        .galley
                        .cursor_from_pos(pos - out.galley_pos)
                        .ccursor
                        .index;
                    doc.toggle_caret(doc.view.to_source(&doc.src, at));
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.ctx().request_repaint();
                } else if let Some(range) = out.cursor_range {
                    let cursor = Selection {
                        anchor: range.secondary.ccursor.index,
                        caret: range.primary.ccursor.index,
                    };
                    if out.response.changed() && !folded && enabled {
                        doc.commit(std::mem::take(&mut display), vec![cursor], None);
                        self.highlighted = None;
                    } else {
                        let sel = cursor.map(|pos| doc.view.to_source(&doc.src, pos));
                        if sel != doc.primary()
                            || (ui.input(|i| i.pointer.primary_pressed()) && at_pointer.is_some())
                        {
                            doc.cursors = vec![sel];
                        }
                        if out.response.changed() {
                            doc.sync_cursor = true;
                        }
                    }
                }
                let current = doc.primary().caret;
                let (active_row, _) = doc.src.position(current);
                let cursor = out
                    .galley
                    .from_ccursor(text::CCursor::new(doc.view.to_view(&doc.src, current)));
                let caret = out
                    .galley
                    .pos_from_cursor(&cursor)
                    .translate(out.galley_pos.to_vec2());
                if std::mem::take(&mut doc.reveal) {
                    let mut target = caret.expand2(vec2(18., 26.));
                    target.min.x -= GUTTER;
                    ui.scroll_to_rect(target, None);
                }
                if text_clip.intersects(caret) && out.response.has_focus() {
                    view.anchor = Some(caret.left_bottom());
                    let start = doc.src.word_at(current).start;
                    let first = out
                        .galley
                        .from_ccursor(text::CCursor::new(doc.view.to_view(&doc.src, start)));
                    let x = out.galley.pos_from_cursor(&first).left() + out.galley_pos.x;
                    view.completion_anchor = Some(pos2(x.max(text_clip.left()), caret.bottom()));
                }
                let mut under = Vec::new();
                let brackets = doc.src.bracket(current);
                let mut marks = Vec::new();
                for problem in &self.compiler {
                    let start = doc.src.at(
                        problem.line.saturating_sub(1),
                        problem.column.saturating_sub(1),
                    );
                    let end = doc.src.at(
                        problem.end_line.saturating_sub(1),
                        problem.end_column.saturating_sub(1),
                    );
                    marks.push((start..end.max(start + 1), problem.error, &problem.message));
                }
                for problem in &self.diagnostics {
                    if problem.transient(&editing) {
                        continue;
                    }
                    marks.push((problem.range.clone(), problem.error, &problem.message));
                }
                let p = ui.painter();
                p.vline(
                    divider,
                    ui.clip_rect().y_range(),
                    Stroke::new(1.0_f32, colors.line),
                );
                for (visible, line) in out.galley.rows.iter().enumerate() {
                    let bounds = line.rect.translate(out.galley_pos.to_vec2());
                    if bounds.top() > ui.clip_rect().bottom() {
                        break;
                    }
                    if bounds.bottom() < ui.clip_rect().top() {
                        continue;
                    }
                    let row = doc.view.source_row(visible);
                    let Some(&start) = doc.src.starts.get(row) else {
                        continue;
                    };
                    let end = doc.src.end(row);
                    let x = |col: usize| out.galley_pos.x + line.x_offset(col);
                    let active = row == active_row && out.response.has_focus();
                    let mut tint = colors.accent;
                    let mut strength = 0.075;
                    let mut diagnostic = false;
                    if let Some((target, error, time)) = &mut self.highlighted
                        && *target == row
                    {
                        diagnostic = true;
                        tint = if *error { colors.red } else { colors.gold };
                        let now = ui.input(|i| i.time);
                        let age =
                            (now - *time.get_or_insert(now)) as f32 / rustlab_ui::timing::ERROR;
                        if rustlab_ui::motion_enabled(ui.ctx()) && age < 1. {
                            strength += 0.13 * (std::f32::consts::PI * age).sin();
                            ui.ctx().request_repaint();
                        }
                    }
                    if active || diagnostic {
                        let band = Rect::from_min_max(
                            pos2(divider, bounds.top()),
                            pos2(available.right(), bounds.bottom()),
                        );
                        under.push(Shape::rect_filled(band, 0., tint.gamma_multiply(strength)));
                        p.vline(divider, bounds.y_range(), Stroke::new(2.0_f32, tint));
                    }
                    let indent = doc.src.indent(row);
                    for n in (0..indent).step_by(4) {
                        under.push(Shape::line_segment(
                            [pos2(x(n), bounds.top()), pos2(x(n), bounds.bottom())],
                            Stroke::new(1.0_f32, colors.line),
                        ));
                    }
                    let painted = PaintedLine {
                        ui,
                        id,
                        doc,
                        out: &out,
                        painter: &text_painter,
                        colors,
                        visible,
                        row,
                        start,
                        end,
                        bounds,
                        left,
                    };
                    painted.highlights(&mut under, &self.search, brackets);
                    if !painted.diagnostics(&marks, at_pointer)
                        && let Some(hovered) = painted.symbol_at(at_pointer)
                    {
                        view.hovered = Some(hovered);
                    }
                    let ink = if active || diagnostic {
                        tint
                    } else {
                        colors.muted
                    };
                    match painted.gutter(ink, enabled) {
                        Some(LineClick::Fold(n)) => toggle = Some(n),
                        Some(LineClick::Select(r)) => select_line = Some(r),
                        None => {}
                    }
                }
                text_painter.set(bg, Shape::Vec(under));
                if !self.preedit.is_empty() && out.response.has_focus() {
                    let preview = text_painter.layout_no_wrap(
                        self.preedit.clone(),
                        FontId::monospace(15.),
                        colors.text,
                    );
                    let r = Rect::from_min_size(caret.left_top(), preview.size());
                    text_painter.rect_filled(r.expand(2.), 3., colors.selected);
                    text_painter.galley(r.min, preview, colors.text);
                    text_painter.hline(
                        r.x_range(),
                        r.bottom(),
                        Stroke::new(1.5_f32, colors.accent),
                    );
                }
                ui.add_space(12.);
            });
        if let Some(row) = toggle {
            self.doc.toggle_fold(row);
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
        if let Some(range) = select_line {
            self.doc.select(Selection::span(range));
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
        syntax.memory_mut(|m| m.caches.update());
        view
    }
}
fn styled_text(
    ui: &Ui,
    syntax: &Context,
    theme: &CodeTheme,
    text: &str,
    lang: &str,
    colors: rustlab_ui::Palette,
) -> std::sync::Arc<Galley> {
    let mut job = highlight(syntax, ui.style(), theme, text, lang);
    job.wrap.max_width = f32::INFINITY;
    for section in &mut job.sections {
        section.format.line_height = Some(23.);
        section.format.underline = Stroke::NONE;
        section.format.color = token_color(section.format.color, colors);
        if lang == "rs" {
            let token = &text[section.byte_range.clone()];
            if matches!(
                token,
                "fn" | "let"
                    | "struct"
                    | "match"
                    | "enum"
                    | "impl"
                    | "trait"
                    | "use"
                    | "pub"
                    | "mod"
                    | "async"
                    | "await"
                    | "mut"
                    | "move"
                    | "return"
                    | "if"
                    | "else"
                    | "for"
                    | "while"
                    | "loop"
                    | "const"
                    | "unsafe"
                    | "dyn"
            ) && !section.format.italics
            {
                section.format.color = colors.accent;
            } else if token.ends_with('!')
                && token.len() > 1
                && token[..token.len() - 1].chars().all(super::structure::word)
            {
                section.format.color = colors.blue;
            }
        }
    }
    ui.fonts(|f| f.layout_job(job))
}

enum LineClick {
    Select(Range<usize>),
    Fold(usize),
}

/// Shared row metrics keep the text, markers, diagnostics and click targets
/// aligned while scrolling horizontally and when the viewport is scaled.
struct PaintedLine<'a> {
    ui: &'a Ui,
    id: Id,
    doc: &'a super::Document,
    out: &'a text_edit::TextEditOutput,
    painter: &'a Painter,
    colors: rustlab_ui::Palette,
    visible: usize,
    row: usize,
    start: usize,
    end: usize,
    bounds: Rect,
    left: f32,
}

impl PaintedLine<'_> {
    fn x(&self, col: usize) -> f32 {
        self.out.galley_pos.x + self.out.galley.rows[self.visible].x_offset(col)
    }
    fn span(&self, r: &Range<usize>) -> Option<Rect> {
        if r.end <= self.start || r.start > self.end || r.is_empty() {
            return None;
        }
        let x0 = self.x(r.start.saturating_sub(self.start));
        let x1 = self.x(r.end.min(self.end) - self.start);
        Some(Rect::from_min_max(
            pos2(x0, self.bounds.top() + 1.),
            pos2(x1.max(x0 + 5.), self.bounds.bottom() - 1.),
        ))
    }
    fn highlights(
        &self,
        under: &mut Vec<Shape>,
        search: &super::search::Search,
        brackets: Option<(usize, usize)>,
    ) {
        let (doc, colors, out, text_painter) = (self.doc, self.colors, self.out, self.painter);
        let (start, end, bounds) = (self.start, self.end, self.bounds);
        let x = |col| self.x(col);
        if let Some((a, b)) = brackets
            && out.response.has_focus()
        {
            for at in [a, b] {
                if let Some(r) = self.span(&(at..at + 1)) {
                    under.push(Shape::rect_filled(
                        r,
                        3.,
                        colors.accent.gamma_multiply(0.23),
                    ));
                }
            }
        }
        let found = &search.found;
        let first = found.partition_point(|m| m.end <= start);
        for (n, r) in found[first..]
            .iter()
            .enumerate()
            .take_while(|(_, r)| r.start <= end)
        {
            if let Some(area) = self.span(r) {
                let selected = first + n == search.active;
                under.push(Shape::rect_filled(
                    area,
                    3.,
                    colors
                        .gold
                        .gamma_multiply(if selected { 0.44 } else { 0.2 }),
                ));
                if selected {
                    under.push(Shape::rect_stroke(
                        area,
                        3.,
                        Stroke::new(1.0_f32, colors.gold),
                        StrokeKind::Inside,
                    ));
                }
            }
        }
        for cursor in doc.cursors.iter().skip(1) {
            if let Some(r) = self.span(&cursor.range()) {
                under.push(Shape::rect_filled(
                    r,
                    2.,
                    colors.accent.gamma_multiply(0.25),
                ));
            }
            if (start..=end).contains(&cursor.caret) {
                text_painter.vline(
                    x(cursor.caret - start),
                    bounds.y_range(),
                    Stroke::new(1.6_f32, colors.accent),
                );
            }
        }
    }

    fn diagnostics(
        &self,
        marks: &[(Range<usize>, bool, &String)],
        at_pointer: Option<Pos2>,
    ) -> bool {
        let (ui, id, colors, text_painter) = (self.ui, self.id, self.colors, self.painter);
        let (left, row, y) = (self.left, self.row, self.bounds.center().y);
        let text_clip = text_painter.clip_rect();
        let p = ui.painter();
        let mut marked = false;
        for (range, error, message) in marks {
            if let Some(r) = self.span(range) {
                let ink = if *error { colors.red } else { colors.gold };
                let r = r.intersect(text_clip);
                if r.is_positive() {
                    let mut wave = Vec::new();
                    let mut at = r.left();
                    while at <= r.right() + 1. {
                        wave.push(pos2(
                            at,
                            r.bottom() - if wave.len() % 2 == 0 { 0. } else { 2. },
                        ));
                        at += 2.5;
                    }
                    text_painter.add(Shape::line(wave, Stroke::new(1.3_f32, ink)));
                    if at_pointer.is_some_and(|pos| r.contains(pos)) {
                        self.out.response.clone().on_hover_text(*message);
                        marked = true;
                    }
                }
                p.circle_filled(pos2(left + 7., y), 2.8, ink);
                ui.interact(
                    Rect::from_center_size(pos2(left + 7., y), vec2(14., 18.)),
                    id.with(("diag", row, range.start)),
                    Sense::hover(),
                )
                .on_hover_text(*message);
            }
        }

        marked
    }

    fn symbol_at(&self, at_pointer: Option<Pos2>) -> Option<(usize, Rect)> {
        let (doc, out) = (self.doc, self.out);
        let (start, end, bounds) = (self.start, self.end, self.bounds);
        let x = |col| self.x(col);
        let line = &out.galley.rows[self.visible];
        if out.response.hovered()
            && let Some(pos) = at_pointer
            && bounds.y_range().contains(pos.y)
            && pos.x >= x(0)
            && pos.x <= x(end - start)
        {
            let col = line.char_at(pos.x - out.galley_pos.x);
            let i = start + col.min(end - start);
            let word = doc.src.word_at(i);
            if let Some(r) = self.span(&word)
                && r.contains(pos)
                && doc.src.plain(word.start)
            {
                return Some((word.start, r));
            }
        }

        None
    }

    fn gutter(&self, tint: Color32, enabled: bool) -> Option<LineClick> {
        let (ui, id, doc, colors, text_painter) =
            (self.ui, self.id, self.doc, self.colors, self.painter);
        let (left, row, y) = (self.left, self.row, self.bounds.center().y);
        let (start, end) = (self.start, self.end);
        let text_clip = text_painter.clip_rect();
        let line = &self.out.galley.rows[self.visible];
        let x = |col| self.x(col);
        let p = ui.painter();
        p.text(
            pos2(left + 36., y),
            Align2::RIGHT_CENTER,
            row + 1,
            FontId::monospace(13.),
            tint,
        );
        let hit = ui.interact(
            Rect::from_center_size(pos2(left + 26., y), vec2(25., line.height())),
            id.with(("line", row)),
            Sense::click(),
        );
        if hit
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("选中整行")
            .clicked()
            && enabled
        {
            return Some(LineClick::Select(
                start..doc.src.starts.get(row + 1).copied().unwrap_or(end),
            ));
        }
        if let Some(&last) = doc.src.blocks.get(&row) {
            let c = pos2(left + 49., y);
            let hit = ui.interact(
                Rect::from_center_size(c, vec2(19., line.height())),
                id.with(("fold", row)),
                Sense::click(),
            );
            let hover = hover_amount(&hit);
            let hidden = doc.folds.contains(&row);
            let amount = rustlab_ui::toggle_amount(
                ui.ctx(),
                id.with(("fold-angle", row)),
                hidden,
                rustlab_ui::timing::TAB,
            );
            let color = blend(colors.muted, colors.accent, hover.max(amount));
            let rotate = emath::Rot2::from_angle((1. - amount) * std::f32::consts::FRAC_PI_2);
            p.add(Shape::line(
                [vec2(-2., -4.), vec2(2., 0.), vec2(-2., 4.)]
                    .map(|v| c + rotate * v)
                    .to_vec(),
                Stroke::new(1.5_f32, color),
            ));
            if hit
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(if hidden {
                    "展开代码块"
                } else {
                    "折叠代码块"
                })
                .clicked()
                && enabled
            {
                return Some(LineClick::Fold(row));
            }
            if hidden {
                let r = Rect::from_min_size(pos2(x(end - start) + 9., y - 9.), vec2(66., 18.));
                text_painter.rect_filled(r, 5., colors.selected);
                text_painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("…  {} 行", last - row - 1),
                    FontId::proportional(12.),
                    colors.accent,
                );
                if r.intersects(text_clip)
                    && ui
                        .interact(
                            r.intersect(text_clip),
                            id.with(("expand", row)),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    && enabled
                {
                    return Some(LineClick::Fold(row));
                }
            }
        }
        None
    }
}
