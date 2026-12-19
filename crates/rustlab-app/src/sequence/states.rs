//! Painted rows leave the interactive layout stationary. We only follow a task
//! by name when it unambiguously identifies one row on BOTH sides of a step.
use super::*;
use model::{List, title};
use std::collections::HashSet;

pub(super) struct Snapshot<'a> {
    pub label: &'a str,
    pub from: Option<&'a List>,
    pub items: Option<&'a List>,
    pub returned: Option<usize>,
    pub compare: Option<&'a List>,
    pub empty: &'a str,
    pub ink: Color32,
}

fn repeated(list: &List) -> bool {
    let mut names = HashSet::new();
    list.iter().any(|(s, _)| !names.insert(s))
}

/// During a stable deletion, surviving tasks slide together. A swap crosses
/// stationary rows, so let the moved item leave and re-enter at its new slot
/// instead of painting two names over one another in the middle of the move.
fn position(old: Rect, new: Rect, slide: f32, cross: bool) -> (Rect, f32) {
    if !cross {
        return (new.translate((old.min - new.min) * (1. - slide)), 1.);
    }
    if slide < 0.5 {
        let out = smooth(slide * 2.);
        (old.translate(vec2(14. * out, 0.)), 1. - out)
    } else {
        let enter = smooth((slide - 0.5) * 2.);
        (new.translate(vec2(14. * (1. - enter), 0.)), enter)
    }
}

pub(super) fn draw(ui: &mut Ui, panels: [Snapshot<'_>; 3], progress: f32, compact: bool) {
    let max_rows = panels
        .iter()
        .map(|p| p.items.map_or(0, Vec::len).max(p.from.map_or(0, Vec::len)))
        .max()
        .unwrap_or(0)
        .max(1);
    let duplicate = panels
        .iter()
        .any(|p| p.items.is_some_and(repeated) || p.from.is_some_and(repeated));
    if compact {
        for (i, p) in panels.iter().enumerate() {
            ui.push_id(i, |ui| p.draw(ui, progress, max_rows, duplicate, true));
        }
    } else {
        ui.columns(3, |cols| {
            for (i, p) in panels.iter().enumerate() {
                p.draw(&mut cols[i], progress, max_rows, duplicate, false);
            }
        });
    }
    if duplicate {
        caption(ui, "存在重复标题，按下标对照前后值，不推断任务身份。");
    }
}

impl Snapshot<'_> {
    fn draw(&self, ui: &mut Ui, progress: f32, max_rows: usize, duplicate: bool, compact: bool) {
        let c = palette(ui.ctx());
        let from = self.from;
        let n = self.items.map_or(0, Vec::len);
        let err = self
            .compare
            .zip(self.items)
            .is_some_and(|(w, a)| w != a || self.returned != Some(w.len()));
        let w = ui.available_width();
        let cols = if compact { 3 } else { 1 };
        let gap = if compact { 3. } else { 6. };
        let head = if compact { 139. } else { 39. };
        let row_h = if compact { 24. } else { 34. };
        let rows = if compact {
            n.max(from.map_or(0, Vec::len)).max(1).div_ceil(cols)
        } else {
            max_rows.max(2)
        };
        let h = if compact { 4. } else { head + 10. } + rows as f32 * (row_h + gap);
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter().with_clip_rect(r);
        p.rect(
            r,
            if compact { 7. } else { 12. },
            c.panel,
            Stroke::new(
                1.0_f32,
                if err {
                    blend(c.line, c.red, 0.68)
                } else {
                    c.line
                },
            ),
            StrokeKind::Inside,
        );
        let at = if compact {
            r.left_center() + vec2(9., 0.)
        } else {
            r.min + vec2(13., 20.)
        };
        p.text(
            at,
            Align2::LEFT_CENTER,
            self.label,
            FontId::proportional(if compact { 13. } else { 15. }),
            self.ink,
        );
        let metric = if let Some(ret) = self.returned {
            format!("返回 {ret}")
        } else if self.items.is_some() {
            format!("{n} 项")
        } else {
            String::new()
        };
        let metric_x = if compact {
            r.min.x + head - 8.
        } else {
            r.right() - 13.
        };
        let metric_pos = pos2(metric_x, at.y);
        let ret_wrong = self
            .compare
            .is_some_and(|w| self.returned.is_some_and(|n| n != w.len()));
        let metric_ink = if ret_wrong { c.red } else { c.muted };
        let text = if metric.chars().count() > if compact { 7 } else { 15 } {
            "返回 …"
        } else {
            &metric
        };
        let metric_rect = p.text(
            metric_pos,
            Align2::RIGHT_CENTER,
            text,
            FontId::proportional(12.),
            metric_ink,
        );
        if text != metric {
            ui.interact(metric_rect, ui.id().with("return"), Sense::hover())
                .on_hover_text(metric);
        }
        let origin = if compact {
            r.min + vec2(head, 3.5)
        } else {
            r.min + vec2(10., head)
        };
        let row_w =
            ((r.right() - origin.x - if compact { 1. } else { 4. }) / cols as f32 - gap).max(1.);
        let slot = |i: usize| {
            Rect::from_min_size(
                origin
                    + vec2(
                        (i % cols) as f32 * (row_w + gap),
                        (i / cols) as f32 * (row_h + gap),
                    ),
                vec2(row_w, row_h),
            )
        };
        let body = Rect::from_min_max(origin, r.max - vec2(7., if compact { 4. } else { 11. }));
        let Some(items) = self.items else {
            p.text(
                body.center(),
                Align2::CENTER_CENTER,
                self.empty,
                FontId::proportional(13.),
                self.ink,
            );
            return;
        };
        let mut t = if from.is_some() { progress } else { 1. };
        let origins = if t < 1. {
            items
                .iter()
                .enumerate()
                .map(|(i, (s, _))| {
                    from.and_then(|old| {
                        if duplicate {
                            (i < old.len()).then_some(i)
                        } else {
                            old.iter().position(|v| &v.0 == s)
                        }
                    })
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        // An incorrect implementation may replace a title or insert at the
        // front. A new row would be painted over the one occupying its slot.
        // There is no reliable identity to animate in that case.
        if from.is_some_and(|v| origins.iter().take(v.len()).any(Option::is_none)) {
            t = 1.;
        }
        let deleting = from.is_some_and(|v| v.len() > items.len());
        const FADE_OUT: f32 = 0.4;
        let slide = if deleting && !duplicate {
            smooth((t - FADE_OUT) / (1. - FADE_OUT))
        } else {
            smooth(t)
        };
        if !duplicate
            && t < FADE_OUT
            && let Some(old) = from
        {
            for (i, (name, done)) in old.iter().enumerate() {
                if !items.iter().any(|v| &v.0 == name) {
                    let amount = smooth(t / FADE_OUT);
                    let rect = slot(i).translate(vec2(-gap * amount, 0.));
                    let mut ghost = p.clone();
                    ghost.multiply_opacity(1. - amount);
                    paint_row(
                        &ghost,
                        rect,
                        i,
                        name,
                        *done,
                        RowStyle {
                            c,
                            ink: c.red,
                            compact,
                        },
                        1.,
                    );
                    ghost.hline(
                        rect.left() + 7.
                            ..=rect.left() + (rect.width() - 14.) * smooth(t / 0.25) + 7.,
                        rect.center().y,
                        Stroke::new(1.5_f32, c.red),
                    );
                }
            }
        }
        if items.is_empty() && (!deleting || t >= FADE_OUT || duplicate) {
            p.text(
                body.center(),
                Align2::CENTER_CENTER,
                "空清单",
                FontId::proportional(13.),
                c.muted,
            );
        }
        for (i, (s, done)) in items.iter().enumerate() {
            let old_index = origins.get(i).copied().flatten();
            let old = old_index.and_then(|j| from.map(|v| &v[j]));
            let dest = slot(i);
            let mut row = dest;
            let mut displayed = i;
            let mut alpha = 1.;
            let mut check = 1.;
            let mut visible_done = *done;
            if t < 1. {
                if let Some(j) = old_index {
                    if i != j {
                        let crossing = (compact && i / cols != j / cols)
                            || origins.iter().enumerate().any(|(k, prev)| {
                                prev.is_some_and(|was| (i < k && j > was) || (i > k && j < was))
                            });
                        (row, alpha) = position(slot(j), dest, slide, crossing);
                        if slide < 0.5 {
                            displayed = j;
                        }
                    }
                    if let Some(prev) = old
                        && prev.1 != *done
                    {
                        check = if *done {
                            smooth(t / 0.76)
                        } else {
                            1. - smooth(t / 0.76)
                        };
                        visible_done = if t < 0.32 { prev.1 } else { *done };
                    }
                } else {
                    let enter = 1. - (1. - (t / 0.8).min(1.)).powi(3);
                    alpha = enter;
                    row = dest.translate(vec2(0., 10. * (1. - enter)));
                }
            }
            if !ui.is_rect_visible(row) {
                continue;
            }
            let changed = self
                .compare
                .is_some_and(|expected| expected.get(i) != Some(&items[i]));
            let ink = if changed {
                c.red
            } else if visible_done {
                c.blue
            } else {
                c.muted
            };
            let mut painter = p.clone();
            painter.multiply_opacity(alpha);
            paint_row(
                &painter,
                row,
                displayed,
                s,
                visible_done,
                RowStyle { c, ink, compact },
                check,
            );
            if let Some(prev) = old
                && prev.1 != *done
                && t < 1.
            {
                let pulse = (t * std::f32::consts::PI).sin();
                p.rect_stroke(
                    row,
                    6.,
                    Stroke::new(1.3_f32, ink.gamma_multiply(pulse)),
                    StrokeKind::Inside,
                );
            }
            let status = if *done { "已完成" } else { "待办" };
            ui.interact(dest, ui.id().with(("item", i)), Sense::hover())
                .on_hover_text(format!("下标 {i}  ·  {status}\n{s:?}"));
        }
    }
}

struct RowStyle {
    c: Palette,
    ink: Color32,
    compact: bool,
}

fn paint_row(
    p: &Painter,
    r: Rect,
    index: usize,
    name: &str,
    done: bool,
    style: RowStyle,
    check: f32,
) {
    let RowStyle { c, ink, compact } = style;
    let pad = if compact { 6. } else { 10. };
    let size = if compact { 12. } else { 14. };
    p.rect_filled(
        r,
        6.,
        if ink == c.red {
            blend(c.panel, c.red, 0.12)
        } else {
            c.raised
        },
    );
    let idx = p.text(
        r.left_center() + vec2(pad, 0.),
        Align2::LEFT_CENTER,
        format!("[{index}]"),
        FontId::monospace(11.5),
        c.muted,
    );
    let status = if done { "已完成" } else { "待办" };
    let right = p.text(
        r.right_center() - vec2(pad, 0.),
        Align2::RIGHT_CENTER,
        status,
        FontId::proportional(if compact { 11.5 } else { 12.5 }),
        ink,
    );
    let center = pos2(right.left() - 10., r.center().y);
    let radius = if compact { 5. } else { 6. };
    p.circle_stroke(center, radius, Stroke::new(1.3_f32, ink));
    if done || check < 1. {
        let a = center - vec2(0.54, 0.) * radius;
        let b = center + vec2(-0.14, 0.38) * radius;
        let d = center + vec2(0.60, -0.43) * radius;
        let pen = Stroke::new(1.5_f32, ink);
        p.line_segment([a, a.lerp(b, (check * 2.7).min(1.))], pen);
        if check > 0.37 {
            p.line_segment([b, b.lerp(d, (check - 0.37) / 0.63)], pen);
        }
    }
    let x = idx.right() + if compact { 5. } else { 8. };
    let width = (center.x - radius - 5. - x).max(1.);
    let mut layout =
        text::LayoutJob::simple_singleline(title(name), FontId::proportional(size), c.text);
    layout.wrap = text::TextWrapping::truncate_at_width(width);
    let galley = p.layout_job(layout);
    p.galley(
        pos2(x, r.center().y - galley.size().y * 0.5),
        galley,
        c.text,
    );
}
