//! Shared list rows and the clickable result strip for personal Rust tests.
use super::*;

pub(crate) fn good(c: Palette) -> Color32 {
    if c.light {
        Color32::from_rgb(0, 112, 94)
    } else {
        Color32::from_rgb(99, 222, 185)
    }
}

pub(crate) struct Entry<'a> {
    pub id: u64,
    pub name: &'a str,
    pub badge: (&'static str, Color32),
}

impl Entry<'_> {
    pub fn draw(
        &self,
        ui: &mut Ui,
        index: usize,
        selected: bool,
        detail: &str,
        narrow: bool,
        elapsed: Option<f32>,
    ) -> Response {
        let c = palette(ui.ctx());
        let (label, color) = self.badge;
        let fraction = if let Some(elapsed) = elapsed {
            let value = smooth(elapsed / 0.27);
            if value < 1. {
                ui.ctx().request_repaint();
            }
            value
        } else {
            1.
        };
        let w = ui.available_width() - 4.;
        let height = if narrow { 35. } else { 39. };
        let (rect, response) = ui.allocate_exact_size(vec2(w, height), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, self.name));
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let amount = toggle_amount(ui.ctx(), response.id.with("selected"), selected, 0.18);
        let paint = ui.painter();
        paint.rect_filled(
            rect,
            8.,
            blend(
                blend(c.panel, c.raised, hover_amount(&response)),
                c.selected,
                amount,
            ),
        );
        if response.has_focus() {
            paint.rect_stroke(rect, 8., Stroke::new(1.0_f32, c.blue), StrokeKind::Inside);
        }
        if amount > 0. {
            paint.rect_filled(
                Rect::from_min_size(rect.min + vec2(0., 6.), vec2(3., (height - 12.) * amount)),
                3.,
                c.accent,
            );
        }
        let start = rect.left_center();
        paint.text(
            start + vec2(10., 0.),
            Align2::LEFT_CENTER,
            format!("{:02}", index + 1),
            FontId::monospace(12.),
            c.muted,
        );
        let name_bound = Rect::from_min_max(
            rect.min + vec2(33., 0.),
            rect.max - vec2(if detail.is_empty() { 78. } else { 125. }, 0.),
        );
        paint
            .with_clip_rect(name_bound.intersect(ui.clip_rect()))
            .text(
                start + vec2(34., 0.),
                Align2::LEFT_CENTER,
                self.name,
                FontId::proportional(14.),
                c.text,
            );
        if !detail.is_empty() {
            paint.text(
                rect.right_center() - vec2(78., 0.),
                Align2::RIGHT_CENTER,
                detail,
                FontId::monospace(13.),
                c.accent,
            );
        }
        paint.text(
            rect.right_center() - vec2(10., -4. * (1. - fraction)),
            Align2::RIGHT_CENTER,
            label,
            FontId::proportional(13.),
            color.gamma_multiply(fraction),
        );

        response
    }
}

// Each segment is a test, in the same order as the visible list. Replaying
// these marks only changes paint and selection, never the Cargo job.
pub(crate) fn result_strip(
    ui: &mut Ui,
    rows: &[Entry<'_>],
    selected: Option<u64>,
    at: f64,
) -> Option<u64> {
    if rows.is_empty() {
        return None;
    }
    let c = palette(ui.ctx());
    let w = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(w, 18.), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let step = w / rows.len() as f32;
    let gap = (step * 0.12).clamp(1., 4.);
    let hover = response
        .hover_pos()
        .map(|point| (((point.x - rect.left()) / step) as usize).min(rows.len() - 1));
    let elapsed = (ui.input(|i| i.time) - at) as f32;
    for (i, row) in rows.iter().enumerate() {
        let (label, color) = row.badge;
        let progress = if motion_enabled(ui.ctx()) {
            let delay = i as f32 * (0.85 / rows.len() as f32).min(0.16);
            let amount = smooth((elapsed - delay) / 0.33);
            if amount < 1. {
                ui.ctx().request_repaint();
            }
            amount
        } else {
            1.
        };
        let active = selected == Some(row.id) || hover == Some(i);
        let x = rect.left() + i as f32 * step;
        let shape = Rect::from_min_max(
            pos2(x + gap / 2., rect.top() + 1.),
            pos2(x + step - gap / 2., rect.bottom() - 1.),
        );
        let fill = blend(c.raised, color, if active { 0.26 } else { 0.12 });
        ui.painter().rect_filled(shape, 4., fill);
        if step > 69. {
            ui.painter().text(
                shape.center(),
                Align2::CENTER_CENTER,
                format!("{:02}  {label}", i + 1),
                FontId::proportional(11.5),
                color.gamma_multiply(progress),
            );
        }
        let mut bar = shape;
        bar.set_top(if step < 69. {
            shape.top()
        } else {
            shape.bottom() - 2.
        });
        bar.set_width(shape.width() * progress);
        ui.painter().rect_filled(
            bar,
            2.,
            color.gamma_multiply(if active { 1. } else { 0.68 }),
        );
        if active {
            ui.painter()
                .rect_stroke(shape, 4., Stroke::new(1.0_f32, color), StrokeKind::Inside);
        }
    }
    if let Some(i) = hover {
        let row = &rows[i];
        let clicked = response.clicked();
        response.on_hover_text(format!(
            "{}   ·   {}\n点击定位这条测试",
            row.name, row.badge.0
        ));
        if clicked {
            return Some(row.id);
        }
    }
    None
}
