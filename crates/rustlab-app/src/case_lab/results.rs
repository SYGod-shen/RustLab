//! Animate only recorded observations. Replaying a result never starts Cargo.
use super::{
    panel::{Click, Screen},
    *,
};

pub(super) fn good(c: Palette) -> Color32 {
    if c.light {
        Color32::from_rgb(0, 112, 94)
    } else {
        Color32::from_rgb(99, 222, 185)
    }
}

pub(super) fn issue(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Panicked => "函数发生 panic，未返回结果。检查 todo! 或查看原始输出。",
        Outcome::Stopped => "已停止，未验证。",
        Outcome::Timeout => "测试超时，未验证。检查是否有无限循环。",
        Outcome::Interrupted => "执行中断，未验证。请查看原始输出。",
        Outcome::NoRecord => "没有目标测试记录。请检查是否运行了 0 条测试。",
        Outcome::CompileError => "编译失败，未运行断言。请查看原始输出。",
        Outcome::Incomplete => "测试记录缺失或与进程结果不符，未验证。",
        _ => "",
    }
}

fn elapsed(ctx: &Context, start: Option<f64>) -> f32 {
    if motion_enabled(ctx)
        && let Some(start) = start
    {
        let t = (ctx.input(|i| i.time) - start) as f32;
        if t < 0.92 {
            ctx.request_repaint();
        }
        return t.max(0.);
    }
    1.
}

fn mark(ui: &mut Ui, pass: bool, color: Color32, progress: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(16., 16.), Sense::hover());
    let center = rect.center();
    ui.painter()
        .circle_filled(center, 8., color.gamma_multiply(0.16 * progress));
    let stroke = Stroke::new(1.7_f32, color);
    let draw = |a: Vec2, b: Vec2, k: f32| {
        let a = center + a;
        let b = center + b;
        if k > 0. {
            ui.painter().line_segment([a, a.lerp(b, k.min(1.))], stroke);
        }
    };
    if pass {
        draw(vec2(-4., 0.), vec2(-1., 3.), progress * 2.);
        draw(vec2(-1., 3.), vec2(4., -3.), progress * 2. - 1.);
    } else {
        draw(vec2(-3., -3.), vec2(3., 3.), progress * 2.);
        draw(vec2(-3., 3.), vec2(3., -3.), progress * 2. - 1.);
    }
}

/// Clip around the matching fragment for long titles. Escape the three pieces
/// independently to keep UTF-8 boundaries valid even around tabs or quotes.
fn target(ui: &mut Ui, title: &str, checked: Option<&Case>, t: f32) {
    let c = palette(ui.ctx());
    let hit = checked.and_then(Case::hit);
    let status = if checked.is_some_and(|v| v.key.trim().is_empty()) {
        "空关键词"
    } else if let Some(range) = &hit {
        if range.start == 0 {
            "命中开头"
        } else if range.end == title.len() {
            "命中末尾"
        } else {
            "命中中间"
        }
    } else if checked.is_some() {
        "没有命中"
    } else {
        "等待检验"
    };
    let range = hit.unwrap_or(0..0);
    let parts = [
        &title[..range.start],
        &title[range.clone()],
        &title[range.end..],
    ];
    let font = FontId::proportional(21.);
    let reveal = smooth(t / 0.42);
    ui.horizontal(|ui| {
        caption(ui, "标题");
        let (rect, response) = ui.allocate_exact_size(
            vec2((ui.available_width() - 98.).max(40.), 36.),
            Sense::hover(),
        );
        response.on_hover_text(format!("{title:?}"));
        let paint = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let glyphs =
            parts.map(|p| paint.layout_no_wrap(p.escape_debug().to_string(), font.clone(), c.text));
        let start = glyphs[0].size().x;
        let width = glyphs[1].size().x;
        let content = glyphs.iter().map(|g| g.size().x).sum::<f32>() + 12.;
        let offset = (start + width.min(rect.width() * 0.75) * 0.5 - rect.width() * 0.5)
            .clamp(0., (content - rect.width()).max(0.));
        let mut x = rect.left() + 4. - offset;
        if title.is_empty() {
            paint.text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                "\"\"",
                font.clone(),
                c.text,
            );
        }
        for (i, galley) in glyphs.into_iter().enumerate() {
            let size = galley.size();
            let pos = pos2(x, rect.center().y - size.y * 0.5);
            if i == 1 && width > 0. {
                let band = Rect::from_min_size(
                    pos - vec2(3., 2.),
                    vec2((width + 6.) * reveal, size.y + 4.),
                );
                paint.rect_filled(band, 4., c.selected);
                paint.hline(
                    band.x_range(),
                    band.bottom(),
                    Stroke::new(2.0_f32, c.accent),
                );
                paint.galley_with_override_text_color(pos, galley, blend(c.text, c.accent, reveal));
            } else {
                paint.galley(pos, galley, c.text);
            }
            x += size.x;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            pill(
                ui,
                status,
                if checked.is_some() { c.accent } else { c.muted },
            );
        });
    });
}

/// Show which positions can match. This is a diagram of the search rule,
/// not a trace of the standard library's implementation of str::contains.
fn explain_search(ui: &mut Ui, case: &Case, time: f32) {
    let c = palette(ui.ctx());
    let title = case.title.to_ascii_lowercase();
    let hit = case.hit();
    let empty = case.key.trim().is_empty();
    let last = title
        .chars()
        .count()
        .saturating_sub(case.key.trim().chars().count());
    let from = hit
        .as_ref()
        .map_or(last, |r| title[..r.start].chars().count());
    let progress = smooth(time / 0.50);
    let end = case.key.trim().chars().count();
    let prefix = hit.as_ref().is_some_and(|h| h.start == 0);
    ui.columns(2, |cols| {
        for (i, method) in ["contains", "starts_with"].into_iter().enumerate() {
            let ui = &mut cols[i];
            let index = if i == 0 {
                (from as f32 * progress).round() as usize
            } else {
                0
            };
            let found = empty
                || if i == 0 {
                    hit.is_some() && index == from
                } else {
                    prefix
                };
            let color = if found {
                good(c)
            } else if i == 0 && progress < 1. {
                c.blue
            } else {
                c.red
            };
            ui.horizontal(|ui| {
                ui.label(txt(format!(".{method}"), 13., c.accent).monospace());
                let (area, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
                response.on_hover_text(format!(
                    "title.{method}(key)\n标题  {title:?}\n关键词  {:?}",
                    case.key.trim().to_ascii_lowercase()
                ));
                let paint = ui.painter().with_clip_rect(ui.clip_rect().intersect(area));
                let text = if title.is_empty() {
                    "\"\"".into()
                } else {
                    title.escape_debug().to_string()
                };
                let draw = |s: String| paint.layout_no_wrap(s, FontId::monospace(14.), c.text);
                let label = draw(text);
                let x = draw(
                    title
                        .chars()
                        .take(index)
                        .flat_map(char::escape_debug)
                        .collect(),
                )
                .size()
                .x;
                let w = draw(
                    title
                        .chars()
                        .skip(index)
                        .take(end)
                        .flat_map(char::escape_debug)
                        .collect(),
                )
                .size()
                .x
                .max(2.);
                let left = area.left() + 3.
                    - (x + w / 2. - area.width() / 2.)
                        .clamp(0., (label.size().x + 7. - area.width()).max(0.));
                let start = left + x;
                let band =
                    Rect::from_min_size(pos2(start - 2., area.top() + 2.), vec2(w + 4., 22.));
                paint.rect_filled(band, 4., color.gamma_multiply(0.16));
                paint.hline(band.x_range(), band.bottom(), Stroke::new(1.5_f32, color));
                paint.galley(
                    pos2(left, area.center().y - label.size().y / 2.),
                    label,
                    c.text,
                );
            });
        }
    });
    let why = if empty {
        "去掉两端空白后关键词为空，两个版本都能找到。"
    } else if prefix {
        "这个词就在开头。即使样本 A 只查开头，也能通过这条断言。"
    } else if hit.is_some() {
        "参考实现查整个标题。样本 A 只查开头，漏掉了后面的匹配。"
    } else {
        "整个标题里都没有这个词。样本 A 虽然只查开头，结果也相同。"
    };
    caption(ui, why);
}

pub(super) fn hit_names(hits: [bool; 3]) -> String {
    ["A", "B", "C"]
        .into_iter()
        .zip(hits)
        .filter_map(|(s, hit)| hit.then_some(s))
        .collect::<Vec<_>>()
        .join("、")
}

struct Card {
    name: &'static str,
    value: Option<(bool, bool)>,
    idle: &'static str,
    selected: bool,
    compact: bool,
    progress: f32,
}
fn card_result(ui: &mut Ui, card: Card) -> bool {
    let c = palette(ui.ctx());
    let clickable = card.value.is_some() && card.name != "参考实现";
    let height = if card.compact { 48. } else { 64. };
    let width = ui.available_width();
    let (rect, mut response) = ui.allocate_exact_size(
        vec2(width, height),
        if clickable {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if clickable {
        response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("查看{}的匹配规则", card.name));
    }
    let p = card.progress;
    let color = match card.value {
        Some((_, true)) => good(c),
        Some((_, false)) => c.red,
        None => c.muted,
    };
    let hover = if clickable {
        hover_amount(&response)
    } else {
        0.
    };
    let active = toggle_amount(ui.ctx(), response.id.with("select"), card.selected, 0.18);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        9.,
        blend(
            blend(c.panel, color, p * 0.05),
            c.selected,
            (hover * 0.55).max(active),
        ),
    );
    let border = if response.has_focus() {
        c.blue
    } else {
        blend(blend(c.line, color, p * 0.50), c.accent, active)
    };
    painter.rect_stroke(
        rect,
        9.,
        Stroke::new(1.0_f32 + active, border),
        StrokeKind::Inside,
    );
    let x = rect.left() + 9.;
    let top = rect.top() + if card.compact { 12. } else { 16. };
    let y = rect.bottom() - if card.compact { 14. } else { 20. } + (1. - p) * 4.;
    painter.text(
        pos2(x, top),
        Align2::LEFT_CENTER,
        card.name,
        FontId::proportional(13.),
        if card.selected { c.accent } else { c.muted },
    );
    if let Some((value, pass)) = card.value {
        let text = if pass { "通过" } else { "失败" };
        painter.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            if value { "true" } else { "false" },
            FontId::monospace(if width < 120. { 15. } else { 18. }),
            c.text.gamma_multiply(p),
        );
        let position = if width >= 120. { y } else { top };
        painter.text(
            pos2(rect.right() - 8., position),
            Align2::RIGHT_CENTER,
            text,
            FontId::proportional(12.),
            color.gamma_multiply(p),
        );
        if width > 126. {
            let box_rect = Rect::from_center_size(pos2(rect.right() - 45., y), vec2(16., 16.));
            let mut icon = ui.new_child(UiBuilder::new().max_rect(box_rect));
            mark(&mut icon, pass, color, smooth((p - 0.2) / 0.8));
        }
    } else {
        painter.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            card.idle,
            FontId::proportional(13.),
            c.muted,
        );
    }
    clickable && response.clicked()
}

fn explain_space(ui: &mut Ui, case: &Case, time: f32) {
    let c = palette(ui.ctx());
    let raw = &case.key;
    let progress = smooth(time / 0.55);
    ui.columns(2, |columns| {
        for (index, method) in ["trim()", "trim_matches(' ')"].into_iter().enumerate() {
            let result = if index == 0 {
                raw.trim()
            } else {
                raw.trim_matches(' ')
            };
            let ui = &mut columns[index];
            let (area, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::hover());
            let full = format!("{method}  →  {result:?}");
            response.on_hover_text(&full);
            let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
            let label = paint.text(
                area.left_center(),
                Align2::LEFT_CENTER,
                method,
                FontId::monospace(12.),
                c.accent,
            );
            let start = raw.len()
                - raw
                    .trim_start_matches(if index == 0 {
                        char::is_whitespace as fn(char) -> bool
                    } else {
                        |c: char| c == ' '
                    })
                    .len();
            let prefix = raw[..start].escape_debug().to_string();
            let suffix = raw[start + result.len()..].escape_debug().to_string();
            let font = FontId::monospace(14.);
            let faded = c.muted.gamma_multiply(1. - progress);
            let x = label.right() + 7.;
            let offset = paint
                .layout_no_wrap(prefix.clone(), font.clone(), c.muted)
                .size()
                .x
                * (1. - progress);
            let color = if result == raw.trim() { good(c) } else { c.red };
            paint.text(
                pos2(x, area.center().y - 7. * progress),
                Align2::LEFT_CENTER,
                prefix,
                font.clone(),
                faded,
            );
            let value = paint.layout_no_wrap(format!("{result:?}"), font.clone(), color);
            let rect = Rect::from_min_size(
                pos2(x + offset, area.center().y - value.size().y / 2.),
                value.size(),
            );
            paint.rect_filled(rect.expand(2.), 4., color.gamma_multiply(0.14));
            paint.galley(rect.min, value, color);
            paint.text(
                pos2(rect.right() + 2., area.center().y - 7. * progress),
                Align2::LEFT_CENTER,
                suffix,
                font,
                faded,
            );
        }
    });
    caption(
        ui,
        if raw.trim() != raw.trim_matches(' ') {
            "B 只去掉普通空格，保留了其他空白。参考实现会清除两端的所有空白。"
        } else {
            "B 只去掉普通空格。这次处理结果相同，试试在关键词两端加 Tab。"
        },
    );
}

fn explain_empty(ui: &mut Ui, case: &Case, time: f32) {
    let c = palette(ui.ctx());
    let empty = case.title.is_empty();
    let key_empty = case.key.trim().is_empty();
    let progress = smooth(time / 0.5);
    ui.columns(2, |cols| {
        let display = if key_empty {
            r#"contains("")  →  true"#
        } else {
            "contains(key)"
        };
        let (test, result) = if empty {
            ("标题为空", "直接返回 false")
        } else {
            ("标题非空", "继续查找")
        };
        cols[0].label(txt(format!("参考  {display}"), 13., c.accent).monospace());
        cols[1].horizontal(|ui| {
            ui.label(txt(format!("C   {test}"), 13., c.text));
            let span = motion::PaintSpan::inside(ui);
            ui.label(txt(
                format!("→  {result}"),
                13.,
                if empty && key_empty { c.red } else { c.blue },
            ));
            span.move_by(ui.ctx(), vec2(-14. * (1. - progress), 0.), progress);
        });
    });
    caption(
        ui,
        if empty && key_empty {
            "空关键词能匹配空标题。C 遇到空标题就返回 false，漏掉了这个情况。"
        } else {
            "C 会拒绝所有空标题。试试让标题和处理空白后的关键词同时为空。"
        },
    );
}

impl Panel {
    pub(super) fn results(&mut self, ui: &mut Ui, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        let case = self.book.data.draft.case().ok();
        let reference = self
            .comparison
            .as_ref()
            .filter(|r| Some(&r.case) == case.as_ref());
        let stale = reference.is_none() && self.comparison.is_some();
        let title = case
            .as_ref()
            .map_or(self.book.data.draft.title.as_str(), |v| &v.title);
        let checking = self.pending.is_some() && !self.animating_mine;
        let testing = self.pending.is_some() && self.animating_mine;
        let time = elapsed(ui.ctx(), self.completed_at);
        let t = if self.animating_mine { 1. } else { time };
        let observed = reference.map(|r| r.outcome);
        let base = match observed {
            Some(Outcome::Compared { reference, .. }) => Some((reference, true)),
            Some(Outcome::WrongExpectation(value)) => Some((value, false)),
            _ => None,
        };
        let samples = observed.and_then(Outcome::samples);
        let hits = hit_names(observed.map(Outcome::hits).unwrap_or_default());
        let hit_label = format!("已识别样本 {hits}");
        target(
            ui,
            title,
            reference.filter(|_| base.is_some()).map(|r| &r.case),
            t,
        );
        let idle = if checking {
            "检验中"
        } else if stale {
            "上次结果已过期"
        } else if observed.is_some() {
            "未验证"
        } else {
            "等待检验"
        };
        ui.columns(4, |cols| {
            for (i, name) in ["参考实现", "样本 A", "样本 B", "样本 C"]
                .into_iter()
                .enumerate()
            {
                let value = if i == 0 {
                    base
                } else {
                    samples.map(|values| {
                        let v = values[i - 1];
                        (v, Some(v) == base.map(|(r, _)| r))
                    })
                };
                let progress = if value.is_some() {
                    smooth((t - 0.08 - i as f32 * 0.125) / 0.26)
                } else {
                    1.
                };
                if card_result(
                    &mut cols[i],
                    Card {
                        name,
                        value,
                        idle: if base.is_some() { "未执行" } else { idle },
                        selected: self.why && self.sample + 1 == i && samples.is_some(),
                        compact: screen.narrow,
                        progress,
                    },
                ) {
                    self.why = true;
                    self.sample = i - 1;
                    self.explain_at = Some(cols[i].input(|i| i.time));
                    self.scroll_to_result = Some(true);
                }
            }
        });
        let can_explain = samples.is_some();
        let (label, tip, color) = match observed {
            Some(Outcome::Compared { .. }) if !hits.is_empty() => (
                hit_label.as_str(),
                "参考实现通过了。点击任一张样本卡，对比它的处理方式。",
                good(c),
            ),
            Some(Outcome::Compared { .. }) => (
                "用例有效，暂未发现差异",
                "试试换个位置、两端加 Tab，或让两个字符串都为空。",
                c.blue,
            ),
            Some(Outcome::WrongExpectation(_)) => (
                "先检查预期",
                "要查整个标题。忽略 ASCII 大小写，去掉关键词首尾空白。空关键词匹配全部。",
                c.gold,
            ),
            Some(other) => ("本次未验证", issue(other), c.gold),
            None if checking => ("正在检验用例", "先验证你的预期，再检查三个样本。", c.accent),
            None if stale => (
                "输入或预期已改动",
                "请重新检验。上次结果可在「原始输出」中查看。",
                c.gold,
            ),
            None => (
                "这条测试能发现错误吗？",
                "先选一个预期，再用同一条断言检验三个样本。",
                c.text,
            ),
        };
        let span = motion::PaintSpan::inside(ui);
        ui.horizontal(|ui| {
            ui.label(txt(label, 16., color).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if can_explain
                    && tab(
                        ui,
                        if self.why {
                            "收起原因"
                        } else {
                            "看原因"
                        },
                        self.why,
                    )
                {
                    self.why = !self.why;
                    self.explain_at = Some(ui.input(|i| i.time));
                    self.scroll_to_result = Some(true);
                }
                if base.is_some()
                    && motion_enabled(ui.ctx())
                    && !screen.busy
                    && tab_hint(ui, "回放", false, "只回放本次对照动画，不重新执行代码")
                {
                    self.animating_mine = false;
                    self.completed_at = Some(ui.input(|i| i.time));
                    self.explain_at = self.completed_at.map(|at| at + 0.42);
                }
            });
        });
        if self.why
            && can_explain
            && let Some(case) = case.as_ref()
        {
            let time = elapsed(ui.ctx(), self.explain_at);
            match self.sample {
                1 => explain_space(ui, case, time),
                2 => explain_empty(ui, case, time),
                _ => explain_search(ui, case, time),
            }
        } else {
            caption(ui, tip);
        }
        let alpha = if base.is_some() {
            smooth((t - 0.54) / 0.27)
        } else {
            1.
        };
        span.move_by(ui.ctx(), vec2(0., (1. - alpha) * 5.), alpha);
        ui.separator();
        let span = motion::PaintSpan::inside(ui);
        let personal = self.personal.as_ref();
        let mut detail = None;
        ui.horizontal(|ui| {
            ui.label(txt("我的实现", 14., c.text).strong());
            if testing {
                caption(ui, "正在临时副本中测试…");
            } else if let Some(r) = personal {
                if r.sources.as_ref() != Some(screen.files) || Some(&r.case) != case.as_ref() {
                    ui.label(txt("上次结果已过期，请重测", 13., c.gold));
                } else if let Outcome::Personal(value) = r.outcome {
                    let pass = value == r.case.expected;
                    let color = if pass { good(c) } else { c.red };
                    mark(
                        ui,
                        pass,
                        color,
                        if self.animating_mine {
                            smooth(time / 0.4)
                        } else {
                            1.
                        },
                    );
                    ui.label(txt(if pass { "通过" } else { "未通过" }, 14., color));
                    ui.label(
                        txt(
                            format!("预期 {}   实际 {value}", r.case.expected),
                            14.,
                            c.text,
                        )
                        .monospace(),
                    );
                } else {
                    ui.label(txt("未验证", 14., c.gold));
                    detail = Some(issue(r.outcome));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if tab(ui, "查看断言", false) {
                        self.view = View::Raw;
                        self.raw_mine = true;
                        self.library.show_batch = false;
                    }
                });
            } else {
                caption(
                    ui,
                    if can_explain {
                        "预期正确，可以测自己的代码了。"
                    } else {
                        "先检验预期，再测自己的代码。"
                    },
                );
            }
        });
        if let Some(detail) = detail {
            caption(ui, detail);
        }
        let alpha = if personal.is_some() && self.animating_mine {
            smooth(time / 0.32)
        } else {
            1.
        };
        span.move_by(ui.ctx(), vec2(0., (1. - alpha) * 5.), alpha);
    }

    pub(super) fn raw(&mut self, ui: &mut Ui, screen: &Screen<'_>, click: &mut Click) {
        let c = palette(ui.ctx());
        ui.horizontal(|ui| {
            for (mine, label) in [(false, "参考与样本"), (true, "我的实现")] {
                if tab(ui, label, !self.library.show_batch && mine == self.raw_mine)
                    && self.pending.is_none()
                {
                    self.raw_mine = mine;
                    self.library.show_batch = false;
                }
            }
            if !self.batch.rows.is_empty() {
                for (reference, label) in [(true, "批量复核"), (false, "批量实测")] {
                    if tab(
                        ui,
                        label,
                        self.library.show_batch && self.library.batch_phase == reference,
                    ) {
                        self.library.show_batch = true;
                        self.library.batch_phase = reference;
                    }
                }
            }
            if (if self.library.show_batch {
                screen.batch_diagnostics
            } else {
                self.raw_mine && screen.diagnostics
            }) && secondary(ui, "查看编译诊断").clicked()
            {
                *click = Click::Diagnostics;
            }
        });
        if self.library.show_batch {
            self.batch_output(ui, screen);
            return;
        }
        let Some(r) = (if self.raw_mine {
            &self.personal
        } else {
            &self.comparison
        })
        .as_ref() else {
            caption(
                ui,
                if self.pending.is_some() {
                    "测试完成后显示本次输出。"
                } else {
                    "还没有此项的运行记录。"
                },
            );
            return;
        };
        if self.book.data.draft.case().ok().as_ref() != Some(&r.case)
            || r.sources.as_ref().is_some_and(|s| s != screen.files)
        {
            pill(ui, "上次结果 · 当前输入或源码已改变", c.gold);
        }
        ui.label(txt(r.case.assertion(), 14., c.blue).monospace());
        let summary = match r.outcome {
            Outcome::Compared {
                reference,
                samples: [a, b, c],
            } => format!(
                "预期 {reference}   ·   A {a}   B {b}   C {c}。Cargo 报红表示有样本断言失败。"
            ),
            Outcome::Personal(actual) => {
                format!("我的实现  ·  预期 {}   实际 {actual}", r.case.expected)
            }
            Outcome::WrongExpectation(actual) => format!(
                "参考实现  ·  预期 {}   实际 {actual}，三个样本均未执行。",
                r.case.expected
            ),
            other => issue(other).into(),
        };
        caption(ui, summary);
        ui.separator();
        ui.add(
            Label::new(txt(&r.raw, 13., c.text).monospace())
                .wrap()
                .selectable(true),
        );
    }
}
