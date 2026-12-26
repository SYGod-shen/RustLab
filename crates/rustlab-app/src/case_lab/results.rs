//! Animate only recorded observations. Replaying a result never starts Cargo.
use super::{
    panel::{Click, Screen},
    *,
};

fn good(c: Palette) -> Color32 {
    if c.light {
        Color32::from_rgb(0, 112, 94)
    } else {
        Color32::from_rgb(99, 222, 185)
    }
}

fn issue(outcome: Outcome) -> &'static str {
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

fn card_result(
    ui: &mut Ui,
    title: &str,
    observation: Option<(bool, bool)>,
    placeholder: &str,
    t: f32,
    compact: bool,
) {
    let c = palette(ui.ctx());
    let progress = smooth(t / 0.32);
    let color = match observation {
        Some((_, true)) => good(c),
        Some((_, false)) => c.red,
        None => c.muted,
    };
    Frame::new()
        .stroke(Stroke::new(1.0_f32, blend(c.line, color, progress * 0.48)))
        .fill(blend(c.panel, color, progress * 0.045))
        .inner_margin(Margin::symmetric(12, 8))
        .corner_radius(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !compact {
                ui.label(txt(title, 14., c.muted));
            }
            let span = motion::PaintSpan::inside(ui);
            ui.horizontal(|ui| {
                if compact {
                    ui.label(txt(title, 14., c.muted));
                }
                if let Some((value, pass)) = observation {
                    ui.label(txt(value.to_string(), 20., c.text).monospace().strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.;
                        ui.label(txt(if pass { "断言通过" } else { "断言失败" }, 13., color));
                        mark(ui, pass, color, smooth((t - 0.07) / 0.24));
                    });
                } else {
                    ui.label(txt("—", 19., c.muted));
                    ui.label(txt(placeholder, 13., c.muted));
                }
            });
            span.move_by(ui.ctx(), vec2(0., (1. - progress) * 6.), progress);
        });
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
        let (base, sample) = match observed {
            Some(Outcome::Compared { reference, sample }) => {
                (Some((reference, true)), Some((sample, reference == sample)))
            }
            Some(Outcome::WrongExpectation(value)) => (Some((value, false)), None),
            _ => (None, None),
        };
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
        ui.columns(2, |columns| {
            card_result(
                &mut columns[0],
                "参考实现",
                base,
                idle,
                if base.is_some() { t - 0.14 } else { 1. },
                screen.narrow,
            );
            card_result(
                &mut columns[1],
                "样本 A",
                sample,
                if base.is_some() { "未执行" } else { idle },
                if sample.is_some() { t - 0.39 } else { 1. },
                screen.narrow,
            );
        });
        let can_explain = matches!(observed, Some(Outcome::Compared { .. }));
        let (label, tip, color) = match observed {
            Some(Outcome::Compared { reference, sample }) if reference != sample => (
                "已识别这个错误",
                "同一条断言在参考实现上通过，在样本 A 上失败。",
                good(c),
            ),
            Some(Outcome::Compared { .. }) => (
                "用例有效，暂未发现差异",
                "两边都通过了。试试把关键词换到标题中间。",
                c.blue,
            ),
            Some(Outcome::WrongExpectation(_)) => (
                "先检查预期",
                "要查整个标题。忽略 ASCII 大小写，去掉关键词首尾空白。空关键词匹配全部。",
                c.gold,
            ),
            Some(other) => ("本次未验证", issue(other), c.gold),
            None if checking => ("正在检验用例", "先验证你的预期，再检查样本 A。", c.accent),
            None if stale => (
                "输入或预期已改动",
                "请重新检验。上次结果可在「原始输出」中查看。",
                c.gold,
            ),
            None => (
                "这条测试能发现错误吗？",
                "选好预期，再用同一条断言检验两个版本。",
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
            explain_search(ui, case, elapsed(ui.ctx(), self.explain_at));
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
            for (mine, label) in [(false, "参考与样本 A"), (true, "我的实现")] {
                if tab(ui, label, mine == self.raw_mine) && self.pending.is_none() {
                    self.raw_mine = mine;
                }
            }
            if self.raw_mine && screen.diagnostics && secondary(ui, "查看编译诊断").clicked()
            {
                *click = Click::Diagnostics;
            }
        });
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
            Outcome::Compared { reference, sample } if reference != sample => {
                format!("预期 {reference}，样本 A 实际返回 {sample}。下方 Cargo 报红的是样本断言。")
            }
            Outcome::Compared { reference, .. } => {
                format!("预期 {reference}，两个实现都符合预期。")
            }
            Outcome::Personal(actual) => {
                format!("我的实现  ·  预期 {}   实际 {actual}", r.case.expected)
            }
            Outcome::WrongExpectation(actual) => format!(
                "参考实现  ·  预期 {}   实际 {actual}，未运行样本 A。",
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
