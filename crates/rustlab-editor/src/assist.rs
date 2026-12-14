//! Local identifier suggestions work even without an analyzer. Only the
//! analyzer supplies inferred types and documentation for external symbols.
use super::{
    Editor, byte_at,
    completion::{self, KEYWORDS, local_items},
    is_rust,
    lsp::{AnalyzerStatus, Completion, Query, Signature},
    structure::{Source, word},
    view::View,
};
use egui::*;
use rustlab_ui::{palette, txt};
use std::time::Duration;

struct Hover {
    at: usize,
    since: f64,
    sent: bool,
    body: String,
}

#[derive(Default)]
pub(super) struct Assistance {
    hover: Option<Hover>,
    signature: Option<Signature>,
    signature_at: Option<usize>,
    call: Option<(usize, usize)>,
    pub reveal_choice: bool,
    pub completion: Option<usize>,
    pub selection_changed: bool,
    automatic: bool,
    query_due: Option<f64>,
    fallback_due: Option<f64>,
    member_since: Option<f64>,
    reveal_deadline: Option<f64>,
    retries: u8,
    // Never reuse old source ranges. Only simple token edits on the same
    // receiver may be refined between requests.
    names: Vec<Completion>,
    message: Option<(f64, &'static str)>,
}
impl Assistance {
    pub fn index_ready(&mut self) {
        // Re-request even when the learner has not typed another key.
        if self.completion.is_some() {
            self.query_due = Some(0.);
            self.retries = 0;
        }
        // A hover during indexing can produce an empty or incomplete reply.
        // Recheck only if the pointer is still on this symbol at render time.
        if let Some(h) = &mut self.hover {
            h.sent = false;
        }
    }
    pub fn retry(&mut self, now: f64, health: AnalyzerStatus) {
        if self.completion.is_none() || self.query_due.is_some() {
            return;
        }
        // A status transition to Ready can race the last empty reply. Keep
        // its immediate refresh, then allow a short bounded backoff.
        let delays: &[f64] = if self.member_since.is_some() {
            &[0.12, 0.35, 0.9]
        } else {
            &[0.09, 0.09]
        };
        if let Some(delay) = delays.get(self.retries as usize) {
            self.retries += 1;
            self.query_due = Some(now + delay);
        } else if health == AnalyzerStatus::Ready && self.member_since.take().is_some() {
            self.message = Some((now, "暂未找到可用成员，可按 F2 重试"));
        }
    }
    pub fn active(&self) -> bool {
        self.completion.is_some() || self.signature.is_some() || self.message.is_some()
    }
    pub fn hover_response(&mut self, at: usize, body: String) {
        if let Some(h) = &mut self.hover
            && h.at == at
            && !body.is_empty()
        {
            h.body = body;
        }
    }
    pub fn signature_response(&mut self, at: usize, value: Option<Signature>) {
        if self.signature_at == Some(at) && value.is_some() {
            self.signature = value;
            self.message = None;
        }
    }
}

fn declaration(src: &Source, at: usize) -> String {
    let name: String = src.chars[src.word_at(at)].iter().collect();
    if name.is_empty() {
        return String::new();
    }
    if let Some((_, help)) = KEYWORDS.iter().find(|(k, _)| *k == name) {
        return format!("{name}\n{help}");
    }
    let mut docs = Vec::new();
    for (row, &pos) in src.starts.iter().enumerate() {
        let line: String = src.chars[pos..src.end(row)].iter().collect();
        let line = line.trim();
        if let Some(doc) = line.strip_prefix("///") {
            docs.push(doc.trim().to_string());
            continue;
        }
        if !src.plain(pos + src.indent(row)) {
            docs.clear();
            continue;
        }
        let mut tokens = line
            .split(|c: char| !word(c))
            .filter(|s| !s.is_empty())
            .peekable();
        while let Some(k) = tokens.next() {
            if matches!(
                k,
                "fn" | "enum" | "struct" | "trait" | "const" | "let" | "static" | "type" | "mod"
            ) {
                if tokens.peek() == Some(&"mut") {
                    tokens.next();
                }
                if tokens.next() == Some(name.as_str()) {
                    let header = line
                        .split('{')
                        .next()
                        .unwrap_or(line)
                        .trim_end_matches([';', ' ']);
                    return format!("{}\n{}", header, docs.join("\n")).trim().to_owned();
                }
                break;
            }
        }
        docs.clear();
    }
    String::new()
}

fn call_site(src: &Source, at: usize) -> Option<(usize, usize)> {
    let mut nesting = 0;
    let mut arg = 0;
    let mut open = None;
    for i in (0..at.min(src.chars.len())).rev() {
        if !src.plain(i) {
            continue;
        }
        match src.chars[i] {
            ')' | ']' | '}' => nesting += 1,
            '(' if nesting == 0 => {
                open = Some(i);
                break;
            }
            '(' | '[' | '{' if nesting > 0 => nesting -= 1,
            ',' if nesting == 0 => arg += 1,
            '{' | ';' if nesting == 0 => return None,
            _ => {}
        }
    }
    Some((open?, arg))
}
fn local_signature(src: &Source, at: usize) -> Option<Signature> {
    let (end, arg) = call_site(src, at)?;
    let call = src.word_at(end);
    if call.is_empty() {
        return None;
    }
    let name: String = src.chars[call].iter().collect();
    let decl = declaration(src, end);
    let (label, docs) = decl.split_once('\n').unwrap_or((&decl, ""));
    if !label.contains(&format!("fn {name}(")) {
        return None;
    }
    let args = label.split_once('(')?.1.rsplit_once(')')?.0;
    let mut depth = 0;
    let parameter = args
        .split(|c| match c {
            '(' | '[' | '<' | '{' => {
                depth += 1;
                false
            }
            ')' | ']' | '>' | '}' => {
                depth = (depth - 1).max(0);
                false
            }
            ',' => depth == 0,
            _ => false,
        })
        .nth(arg)
        .map(|a| a.trim().to_owned())
        .filter(|s| !s.is_empty());
    Some(Signature {
        label: label.to_owned(),
        parameter,
        docs: docs.into(),
    })
}

fn anchor(ctx: &Context, at: Pos2, width: f32, height: f32, above: bool) -> Pos2 {
    let screen = ctx.screen_rect().shrink(7.);
    let x = at.x.min(screen.right() - width - 18.).max(screen.left());
    let y = if (above || at.y + height > screen.bottom()) && at.y - height - 25. > screen.top() {
        at.y - height - 25.
    } else {
        at.y + 4.
    };
    pos2(x, y)
}

fn pending_members(ui: &Ui, id: Id, at: Pos2, health: AnalyzerStatus, elapsed: f64) {
    // Fast local completions should never flash a loading indicator.
    if elapsed < 0.18 {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(0.18 - elapsed));
        return;
    }
    let colors = palette(ui.ctx());
    let animated = rustlab_ui::motion_enabled(ui.ctx());
    let text = match health {
        AnalyzerStatus::Starting => "正在启动分析器，稍后自动补全",
        AnalyzerStatus::Indexing => "正在索引项目，稍后自动补全",
        _ => "正在查找可用成员…",
    };
    Area::new(id.with("member-progress"))
        .order(Order::Foreground)
        .interactable(false)
        .fixed_pos(anchor(ui.ctx(), at, 232., 40., false))
        .fade_in(animated)
        .show(ui.ctx(), |ui| {
            Frame::popup(ui.style())
                .fill(colors.panel)
                .inner_margin(9)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if animated {
                            ui.add(Spinner::new().size(13.).color(colors.accent));
                        }
                        ui.add(Label::new(txt(text, 13., colors.text)).selectable(false));
                    });
                });
        });
}

fn hint(ui: &Ui, id: Id, at: Pos2, body: &str, highlight: Option<&str>) {
    let p = palette(ui.ctx());
    let width = (ui.ctx().screen_rect().width() - 68.).clamp(180., 430.);
    let mut lines = body.lines().filter(|s| !s.is_empty());
    let Some(title) = lines.next() else { return };
    let description = lines.take(5).collect::<Vec<_>>().join("\n");
    let position = anchor(
        ui.ctx(),
        at,
        width,
        if description.is_empty() { 56. } else { 136. },
        true,
    );
    Area::new(id)
        .order(Order::Tooltip)
        .interactable(false)
        .fixed_pos(position)
        .fade_in(rustlab_ui::motion_enabled(ui.ctx()))
        .show(ui.ctx(), |ui| {
            Frame::popup(ui.style())
                .fill(p.panel)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_max_width(width);
                    ui.spacing_mut().item_spacing.y = 5.;
                    let title = title.chars().take(180).collect::<String>();
                    let mut job = text::LayoutJob::default();
                    let mut add = |s: &str, emphasis: bool| {
                        job.append(
                            s,
                            0.,
                            TextFormat {
                                font_id: FontId::monospace(14.),
                                color: if emphasis { p.accent } else { p.text },
                                background: if emphasis {
                                    p.selected
                                } else {
                                    Color32::TRANSPARENT
                                },
                                ..Default::default()
                            },
                        )
                    };
                    if let Some(target) = highlight.filter(|v| !v.is_empty())
                        && let Some((a, b)) = title.split_once(target)
                    {
                        add(a, false);
                        add(target, true);
                        add(b, false);
                    } else {
                        add(&title, false);
                    }
                    ui.add(Label::new(job).wrap().selectable(false));
                    if !description.is_empty() {
                        ui.separator();
                        ui.add(
                            Label::new(txt(
                                description.chars().take(270).collect::<String>(),
                                13.,
                                p.muted,
                            ))
                            .wrap()
                            .selectable(false),
                        );
                    }
                });
        });
}

impl Editor {
    pub(super) fn choices_visible(&self) -> bool {
        !self.items.is_empty() && self.assist.reveal_deadline.is_none()
    }

    pub(super) fn dismiss_suggestions(&mut self) {
        self.items.clear();
        self.selected = 0;
        if self.assist.completion.take().is_some() {
            self.assist.message = None;
        }
        self.assist.names.clear();
        self.assist.query_due = None;
        self.assist.fallback_due = None;
        self.assist.member_since = None;
        self.assist.reveal_deadline = None;
        self.assist.selection_changed = false;
        self.assist.retries = 0;
        self.assist.reveal_choice = false;
    }

    // A valid semantic reply is authoritative, including an empty list.
    // Do not mix out-of-scope text matches into the server's candidates.
    pub(super) fn receive_suggestions(&mut self, items: Vec<Completion>) {
        if self.assist.completion != Some(self.caret) {
            return;
        }
        if items.is_empty() && self.health != AnalyzerStatus::Ready {
            return;
        }
        self.assist.member_since = None;
        self.assist.fallback_due = None;
        let prefix = &self.source[..byte_at(&self.source, self.caret)];
        let start = super::lsp::position(prefix.trim_end_matches(word));
        let end = super::lsp::position(prefix);
        self.assist.names = items
            .iter()
            .filter(|item| item.reusable(&start, &end))
            .cloned()
            .map(Completion::without_range)
            .collect();
        let previous = if self.assist.selection_changed {
            self.items.get(self.selected)
        } else {
            None
        };
        let token = completion::typed(prefix);
        let mut seen = std::collections::HashSet::new();
        let mut choices = Vec::with_capacity(items.len());
        for item in items {
            if item.score(token).is_some()
                && (!self.assist.automatic || !item.redundant(token))
                && seen.insert((item.kind, item.name().to_owned()))
            {
                choices.push(item);
            }
        }
        let target =
            previous.and_then(|selected| choices.iter().position(|x| x.same_symbol(selected)));
        self.selected = target.unwrap_or(0);
        self.assist.selection_changed = target.is_some();
        self.assist.reveal_choice = true;
        self.items = choices;
        self.assist.message = None;
        if self.items.is_empty() && self.assist.automatic && self.assist.query_due.is_none() {
            self.assist.completion = None;
        }
    }

    fn automatic_cache(&mut self, caret: usize) -> Vec<Completion> {
        let Some(previous) = self.assist.completion else {
            return vec![];
        };
        if self.assist.names.is_empty() {
            return vec![];
        }
        let (old, tail) = self.source.split_at(byte_at(&self.source, previous));
        let (new, rest) = self.doc.text.split_at(byte_at(&self.doc.text, caret));
        if tail == rest && old.trim_end_matches(word) == new.trim_end_matches(word) {
            return std::mem::take(&mut self.assist.names);
        }
        vec![]
    }

    pub(super) fn assist_ui(
        &mut self,
        ui: &mut Ui,
        id: Id,
        view: View,
        enabled: bool,
        changed: bool,
    ) {
        let manual = std::mem::take(&mut self.manual);
        let typing = self.typed_at.take() == Some(self.caret) && changed && !self.manual_only;
        let cached = if typing {
            self.automatic_cache(self.caret)
        } else {
            Vec::new()
        };
        let mut sig = std::mem::take(&mut self.signature_requested);
        let now = ui.input(|i| i.time);
        // Keep a signature visible while typing within one argument, and
        // refresh the active parameter on keyboard or pointer navigation.
        let moving = self.assist.signature_at.is_some_and(|at| at != self.caret);
        let mut keep = None;
        if (moving || changed)
            && let Some(previous) = self.assist.call
        {
            let next = call_site(&self.doc.src, self.caret);
            if next == Some(previous) && self.assist.signature.is_some() && !sig {
                keep = Some((previous, self.assist.signature.take()));
            } else if next.is_some() {
                sig = true;
            }
        }
        if self.doc.text != self.source || self.revision == 0 || self.needs_sync {
            self.needs_sync = false;
            self.items.clear();
            self.diagnostics.clear();
            self.revision += 1;
            self.source.clone_from(&self.doc.text);
            self.assist = Default::default();
            if is_rust(&self.path)
                && let Some(c) = &self.client
            {
                c.sync(self.revision, self.source.clone());
            }
        }
        if !enabled
            || self.doc.cursors.len() > 1
            || !self.preedit.is_empty()
            || !is_rust(&self.path)
        {
            self.items.clear();
            self.assist = Default::default();
            return;
        }
        let focused = ui.memory(|m| m.has_focus(id)) && ui.input(|i| i.focused);
        let popup_focus = self.choices_visible() && self.assist_popup_anchor(ui, id).is_some();
        if self.assist.completion.is_some_and(|at| at != self.caret)
            || (!focused && !popup_focus)
            || !self.doc.primary().range().is_empty()
        {
            self.dismiss_suggestions();
        }
        let prefix = &self.source[..byte_at(&self.source, self.caret)];
        let auto = typing
            && focused
            && self.doc.primary().range().is_empty()
            && completion::may_suggest(&self.doc.src, self.caret, prefix);
        if manual || auto {
            self.dismiss_suggestions();
            self.assist.automatic = !manual;
            self.assist.completion = Some(self.caret);
            self.assist.reveal_choice = true;
            // The scroll animation triggered by the edit can outlast a
            // fast server response. Keep the choices inactive until painted.
            if auto && view.anchor.is_none() {
                let duration = ui.style().scroll_animation.duration.max;
                self.assist.reveal_deadline = Some(now + f64::from(duration) + 0.10);
            }
            let prefix = &self.source[..byte_at(&self.source, self.caret)];
            let token = completion::typed(prefix);
            if self.client.is_some() {
                // Refine only semantic names returned for this receiver. New
                // edits always get a fresh query against the unsaved buffer.
                self.items = cached
                    .iter()
                    .filter(|item| item.score(token).is_some() && !item.redundant(token))
                    .cloned()
                    .collect();
                self.items.sort_by(|a, b| {
                    a.score(token)
                        .cmp(&b.score(token))
                        .then_with(|| b.preselect.cmp(&a.preselect))
                        .then_with(|| a.sort_text.cmp(&b.sort_text))
                        .then_with(|| a.label.cmp(&b.label))
                });
                self.assist.names = cached;
                let delay = if manual || token.is_empty() {
                    0.
                } else {
                    0.035
                };
                self.assist.query_due = Some(now + delay);
                if completion::member_access(prefix) {
                    self.assist.member_since = self.items.is_empty().then_some(now);
                } else {
                    self.assist.fallback_due = Some(now + 0.18);
                }
            } else if self.health == AnalyzerStatus::Unavailable && prefix.ends_with('.') {
                self.assist.message = Some((now, "分析器不可用，请检查 rust-analyzer 设置"));
            } else {
                self.assist.fallback_due = Some(now);
            }
        }
        let prefix = &self.source[..byte_at(&self.source, self.caret)];
        if let Some(due) = self.assist.query_due
            && let Some(client) = &self.client
        {
            if now >= due {
                self.assist.query_due = None;
                client.ask(Query::Complete, self.revision, self.caret, prefix);
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(due - now));
            }
        }
        if let Some(due) = self.assist.fallback_due {
            if now >= due || self.client.is_none() {
                self.assist.fallback_due = None;
                if self.items.is_empty() {
                    self.items =
                        local_items(&self.doc.src, self.caret, prefix, !self.assist.automatic);
                    if self.client.is_none() && self.items.is_empty() && self.assist.automatic {
                        self.assist.completion = None;
                    }
                    if !self.items.is_empty() {
                        self.assist.message = None;
                    }
                }
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(due - now));
            }
        }
        if let Some(start) = self.assist.member_since {
            if self.client.is_none() {
                self.assist.query_due = None;
                self.assist.member_since = None;
                self.assist.message = Some((now, "分析器不可用，请检查 rust-analyzer 设置"));
            } else if now - start >= 10. {
                // Stop animating, but still accept late results and Ready notifications.
                self.assist.member_since = None;
                self.assist.message = Some((now, "分析耗时较长，可按 F2 重试"));
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(10. - (now - start)));
            }
        }
        if self.assist.completion.is_some()
            && !self.assist.automatic
            && self.items.is_empty()
            && self.assist.member_since.is_none()
            && self.assist.message.is_none()
        {
            self.assist.message = Some((
                now,
                if self.assist.fallback_due.is_some()
                    || (self.client.is_some() && self.health != AnalyzerStatus::Ready)
                {
                    "正在分析当前代码…"
                } else if self.client.is_none() {
                    "没有匹配的声明，可检查 rust-analyzer 设置"
                } else {
                    "当前位置没有匹配项"
                },
            ));
        }
        if self.assist.signature_at.is_some_and(|at| at != self.caret) {
            self.assist.signature = None;
            self.assist.signature_at = None;
            self.assist.call = None;
            self.assist.message = None;
        }
        if let Some((call, signature)) = keep {
            self.assist.signature_at = Some(self.caret);
            self.assist.call = Some(call);
            self.assist.signature = signature;
        }
        if sig && self.doc.src.plain(self.caret) {
            self.assist.signature_at = Some(self.caret);
            self.assist.call = call_site(&self.doc.src, self.caret);
            self.assist.signature = local_signature(&self.doc.src, self.caret);
            if let Some(c) = &self.client {
                c.ask(Query::Signature, self.revision, self.caret, prefix);
            }
            if !changed && self.assist.signature.is_none() {
                self.assist.message = Some((now, "请把光标放在函数调用的参数列表中"));
            }
        }
        if let Some(end) = self.assist.reveal_deadline {
            if view.anchor.is_some() {
                self.assist.reveal_deadline = None;
            } else if now >= end
                || ui.input(|i| i.pointer.any_pressed() || i.raw_scroll_delta != Vec2::ZERO)
            {
                self.dismiss_suggestions();
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(end - now));
                return;
            }
        }
        if let Some(pos) = view.anchor {
            if !self.items.is_empty() {
                if self.popup(ui, id, view.completion_anchor.unwrap_or(pos)) {
                    self.accept(ui, id);
                    ui.ctx().request_repaint();
                }
                return;
            }
            if let Some(start) = self.assist.member_since {
                pending_members(
                    ui,
                    id,
                    view.completion_anchor.unwrap_or(pos),
                    self.health,
                    now - start,
                );
                return;
            }
            if let Some(sig) = &self.assist.signature {
                let body = format!("{}\n{}", sig.label, sig.docs);
                hint(
                    ui,
                    id.with("signature"),
                    pos,
                    &body,
                    sig.parameter.as_deref(),
                );
                return;
            }
            if let Some((start, msg)) = self.assist.message
                && now - start < 2.0
            {
                hint(ui, id.with("editor-message"), pos, msg, None);
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64((2. - (now - start)).max(0.)));
                return;
            }
        } else if !self.items.is_empty() {
            if let Some(pos) = self.assist_popup_anchor(ui, id) {
                if self.popup(ui, id, pos) {
                    self.accept(ui, id);
                    ui.ctx().request_repaint();
                }
            } else {
                self.dismiss_suggestions();
            }
        }
        if let Some((at, r)) = view.hovered
            && !ui.input(|i| i.pointer.any_down())
        {
            if self.assist.hover.as_ref().is_none_or(|h| h.at != at) {
                self.assist.hover = Some(Hover {
                    at,
                    since: now,
                    sent: false,
                    body: String::new(),
                });
            }
            let h = self.assist.hover.as_mut().unwrap();
            if now - h.since >= 0.32 {
                if !h.sent {
                    if h.body.is_empty() {
                        h.body = declaration(&self.doc.src, at);
                    }
                    if let Some(c) = &self.client {
                        c.ask(
                            Query::Hover,
                            self.revision,
                            at,
                            &self.source[..byte_at(&self.source, at)],
                        );
                    }
                    h.sent = true;
                }
                if !h.body.is_empty() {
                    hint(ui, id.with("symbol"), r.left_bottom(), &h.body, None);
                }
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(325));
            }
        } else {
            self.assist.hover = None;
        }
    }

    fn assist_popup_anchor(&self, ui: &Ui, id: Id) -> Option<Pos2> {
        let above = ui
            .ctx()
            .pointer_interact_pos()
            .and_then(|p| ui.ctx().layer_id_at(p))
            .is_some_and(|l| l.id == id.with("suggest"));
        if above {
            ui.ctx().data(|d| d.get_temp(id.with("last-anchor")))
        } else {
            None
        }
    }
    fn popup(&mut self, ui: &Ui, id: Id, at: Pos2) -> bool {
        let colors = palette(ui.ctx());
        let mut accept = false;
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("last-anchor"), at));
        let layer = id.with("suggest");
        let token = completion::typed(&self.source[..byte_at(&self.source, self.caret)]);
        let width = 336.;
        let pos = anchor(ui.ctx(), at, width, 270., false);
        Area::new(layer)
            .fixed_pos(pos)
            .order(Order::Foreground)
            .movable(false)
            .fade_in(rustlab_ui::motion_enabled(ui.ctx()))
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style())
                    .fill(colors.panel)
                    .inner_margin(6)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = 2.;
                        let step = std::mem::take(&mut self.assist.reveal_choice);
                        let row_height = 27.;
                        ScrollArea::vertical()
                            .id_salt("choices")
                            .max_height(201.)
                            .show_rows(ui, row_height, self.items.len(), |ui, rows| {
                                let size = vec2(width - 8., row_height);
                                if step {
                                    // A keyboard selection can wrap beyond the visible rows.
                                    let stride = row_height + ui.spacing().item_spacing.y;
                                    let y = (self.selected as f32 - rows.start as f32) * stride;
                                    let target = ui.next_widget_position() + vec2(0., y);
                                    ui.scroll_to_rect_animation(
                                        Rect::from_min_size(target, size),
                                        None,
                                        style::ScrollAnimation::none(),
                                    );
                                }
                                for i in rows {
                                    let item = &self.items[i];
                                    let (r, hit) = ui.allocate_exact_size(size, Sense::click());
                                    let selected = i == self.selected;
                                    if !ui.is_rect_visible(r) {
                                        continue;
                                    }
                                    let hover = rustlab_ui::hover_amount(&hit);
                                    if selected || hover > 0. {
                                        ui.painter().rect_filled(
                                            r,
                                            6.,
                                            if selected {
                                                colors.selected
                                            } else {
                                                colors.raised.gamma_multiply(hover)
                                            },
                                        );
                                    }
                                    paint_choice(ui, r, item, token, selected, colors);
                                    hit.widget_info(|| {
                                        WidgetInfo::selected(
                                            WidgetType::SelectableLabel,
                                            true,
                                            selected,
                                            &item.label,
                                        )
                                    });
                                    if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        self.selected = i;
                                        accept = true;
                                    }
                                }
                            });
                        if let Some(item) = self.items.get(self.selected) {
                            ui.separator();
                            if item.detail.chars().count() > 14 || item.detail.contains("->") {
                                ui.add(Label::new(txt(&item.detail, 12., colors.muted)).truncate());
                            }
                            if let Some(line) = item.docs.lines().next() {
                                ui.add(Label::new(txt(line, 12., colors.text)).truncate());
                            }
                            ui.horizontal(|ui| {
                                ui.label(txt(
                                    if self.tab_stops.is_some() {
                                        "↑ ↓ 选择    Enter 插入    Tab 下一项"
                                    } else {
                                        "↑ ↓ 选择    Tab / Enter 插入    Esc 关闭"
                                    },
                                    12.,
                                    colors.muted,
                                ));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(txt(
                                        format!("{} / {}", self.selected + 1, self.items.len()),
                                        12.,
                                        colors.muted,
                                    ));
                                });
                            });
                        }
                    });
            });
        if ui.input(|i| i.pointer.any_pressed())
            && !accept
            && self.assist_popup_anchor(ui, id).is_none()
        {
            self.dismiss_suggestions();
        }
        accept
    }
}

fn paint_choice(
    ui: &Ui,
    r: Rect,
    item: &Completion,
    token: &str,
    selected: bool,
    colors: rustlab_ui::Palette,
) {
    let (tag, color) = match item.kind {
        _ if item.name().ends_with('!') => ("!", colors.gold),
        2..=4 => ("fn", colors.blue),
        5 => ("F", colors.gold),
        6 => ("v", colors.accent),
        7 | 8 | 13 | 22 | 25 => ("T", colors.blue),
        9 => ("M", colors.accent),
        14 => ("K", colors.accent),
        _ => match item.detail.as_str() {
            "宏" => ("!", colors.gold),
            "类型" | "枚举" | "trait" => ("T", colors.blue),
            "关键字" => ("K", colors.accent),
            "函数" | "方法" | "关联项" => ("fn", colors.blue),
            _ if item.label.contains('(') || item.detail.starts_with("fn ") => ("fn", colors.blue),
            _ => ("v", colors.muted),
        },
    };
    let p = ui.painter();
    let center = r.left_center() + vec2(16., 0.);
    p.rect_filled(
        Rect::from_center_size(center, vec2(21., 18.)),
        5.,
        color.gamma_multiply(0.13),
    );
    p.text(
        center,
        Align2::CENTER_CENTER,
        tag,
        FontId::monospace(12.),
        color,
    );
    let detail = item
        .detail
        .rsplit_once(" -> ")
        .map_or(item.detail.as_str(), |(_, result)| result);
    let mut summary = text::LayoutJob::simple_singleline(
        detail.to_string(),
        FontId::proportional(12.),
        colors.muted,
    );
    summary.wrap = text::TextWrapping::truncate_at_width(137.);
    let info = p.layout_job(summary);
    let info_width = info.size().x;
    p.galley(
        r.right_center() - vec2(8. + info_width, info.size().y * 0.5),
        info,
        colors.muted,
    );
    let mut label = text::LayoutJob::default();
    let mut append = |part: &str, color| {
        label.append(
            part,
            0.,
            TextFormat {
                font_id: FontId::monospace(14.),
                color,
                ..Default::default()
            },
        );
    };
    let mut points = Vec::new();
    if item
        .label
        .get(..token.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(token))
    {
        let (head, tail) = item.label.split_at(token.len());
        append(head, colors.accent);
        append(tail, colors.text);
    } else if completion::segment_match(&item.label, token, |ix| points.push(ix)) {
        let mut prev = 0;
        for i in points {
            append(&item.label[prev..i], colors.text);
            append(&item.label[i..i + 1], colors.accent);
            prev = i + 1;
        }
        append(&item.label[prev..], colors.text);
    } else {
        append(&item.label, colors.text);
    }
    label.wrap = text::TextWrapping::truncate_at_width((r.width() - info_width - 52.).max(110.));
    let galley = p.layout_job(label);
    p.galley(
        r.left_center() + vec2(33., -galley.size().y * 0.5),
        galley,
        colors.text,
    );
    if selected {
        p.rect_filled(
            Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., 15.)),
            2.,
            colors.accent,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn member_retries_are_bounded_and_cancel_when_context_changes() {
        let mut editor = Editor::default();
        editor.assist.completion = Some(10);
        editor.assist.member_since = Some(2.);
        for delay in [0.12, 0.35, 0.9] {
            editor.assist.retry(2., AnalyzerStatus::Ready);
            assert_eq!(editor.assist.query_due.take(), Some(2. + delay));
        }
        editor.assist.retry(4., AnalyzerStatus::Ready);
        assert!(editor.assist.query_due.is_none());
        assert!(editor.assist.member_since.is_none());
        assert!(editor.assist.message.is_some());
        editor.jump(2, 1);
        editor.assist.index_ready();
        editor.assist.retry(5., AnalyzerStatus::Ready);
        assert!(editor.assist.query_due.is_none());
        assert!(!editor.assist.active());
    }

    #[test]
    fn semantic_list_replaces_fallback_and_tracks_user_selection() {
        let mut editor = Editor::default();
        editor.sync_document("pri");
        editor.source = "pri".into();
        editor.caret = 3;
        editor.health = AnalyzerStatus::Ready;
        editor.items = vec![
            Completion::local("private_guess", "", ""),
            Completion::local("priority", "", ""),
        ];
        editor.assist.completion = Some(3);
        editor.assist.automatic = true;
        editor.selected = 1;
        editor.assist.selection_changed = true;
        let item =
            |name: &str| Completion::parse(&serde_json::json!({"label":name,"kind":6})).unwrap();
        editor.receive_suggestions(vec![
            item("priority"),
            item("print"),
            item("priority"),
            item("other"),
        ]);
        assert_eq!(editor.items[editor.selected].label, "priority");
        assert_eq!(editor.items.len(), 2);
        assert!(editor.items.iter().all(|i| i.semantic));
        editor.receive_suggestions(vec![item("print"), item("priority")]);
        assert_eq!(editor.selected, 1);
        editor.receive_suggestions(vec![]);
        assert!(editor.items.is_empty());
        editor.dismiss_suggestions();
        editor.receive_suggestions(vec![item("priority")]);
        assert!(editor.items.is_empty());
    }
    #[test]
    fn local_info_includes_docs_and_tracks_nested_arguments() {
        let src = Source::parse(
            "/// 合并标题\nfn merge(a: String, b: usize) -> String { a }\nfn main() { merge(pick(1, 2), ",
            true,
        );
        let sig = local_signature(&src, src.chars.len()).unwrap();
        assert_eq!(sig.parameter.as_deref(), Some("b: usize"));
        assert_eq!(sig.docs, "合并标题");
        assert!(
            local_items(&src, src.chars.len(), "", true)
                .iter()
                .any(|v| v.label == "merge")
        );
    }
}
