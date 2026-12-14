//! Shared visual language and native vector artwork.
use egui::*;
use std::path::Path;
mod artwork;
pub use artwork::artwork;

mod theme;
pub use theme::{Accent, Palette, palette};
/// Durations in seconds. Only input or a real state change starts a transition.
pub mod timing {
    pub const HOVER: f32 = 0.12;
    pub const PRESS: f32 = 0.10;
    pub const PAGE: f32 = 0.24;
    pub const PANEL: f32 = 0.22;
    pub const DIALOG: f32 = 0.18;
    pub const DISMISS: f64 = 0.115;
    pub const TAB: f32 = 0.165;
    pub const LIST: f32 = 0.30;
    pub const COMPLETE: f32 = 0.60;
    pub const ERROR: f32 = 0.20;
}

pub fn set_motion_enabled(ctx: &Context, enabled: bool) {
    ctx.all_styles_mut(|s| {
        s.animation_time = if enabled { timing::HOVER } else { 0. };
        s.scroll_animation = if enabled {
            style::ScrollAnimation::default()
        } else {
            style::ScrollAnimation::none()
        };
    });
    ctx.clear_animations();
    ctx.request_repaint();
}

pub fn motion_enabled(ctx: &Context) -> bool {
    ctx.style().animation_time > 0.
}

pub fn blend(from: Color32, to: Color32, t: f32) -> Color32 {
    from.lerp_to_gamma(to, t.clamp(0., 1.))
}

pub fn hover_amount(resp: &Response) -> f32 {
    toggle_amount(
        &resp.ctx,
        resp.id.with("hover"),
        resp.hovered() || resp.has_focus(),
        timing::HOVER,
    )
}

/// Symmetric easing keeps reversals continuous.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub fn toggle_amount(ctx: &Context, id: Id, target: bool, seconds: f32) -> f32 {
    if motion_enabled(ctx) {
        ctx.animate_bool_with_time_and_easing(id, target, seconds, smooth)
    } else if target {
        1.
    } else {
        0.
    }
}

#[derive(Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    start: f64,
}

/// Retarget from the current position, even on rapid changes of direction.
pub fn animate_value(ctx: &Context, id: Id, target: f32, duration: f32) -> f32 {
    let enabled = motion_enabled(ctx) && duration > 0.;
    let now = ctx.input(|i| i.time);
    let value = ctx.data_mut(|data| {
        let tween = data.get_temp_mut_or_insert_with(id, || Tween {
            from: target,
            to: target,
            start: now,
        });
        if !enabled {
            tween.from = target;
            tween.to = target;
        }
        let elapsed = (now - tween.start) as f32;
        let current = if tween.from == tween.to || elapsed >= duration {
            tween.to
        } else {
            lerp(tween.from..=tween.to, smooth(elapsed / duration))
        };
        if tween.to != target {
            *tween = Tween {
                from: current,
                to: target,
                start: now,
            };
        }
        current
    });
    if value != target {
        ctx.request_repaint();
    }
    value
}

pub fn setup(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let fonts = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join("Fonts");
    for path in [
        fonts.join("msyh.ttc"),
        fonts.join("simhei.ttf"),
        fonts.join("NotoSansSC-VF.ttf"),
        Path::new("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc").into(),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            f.font_data
                .insert("chinese".into(), FontData::from_owned(bytes).into());
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                f.families.get_mut(&family).unwrap().push("chinese".into());
            }
            break;
        }
    }
    ctx.set_fonts(f);
    // App shortcuts and the slider use the same bounded, persistent scale.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.animation_time = timing::HOVER;
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 30.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(14.));
    });
    Palette::default().install(ctx);
}
pub fn card(ui: &Ui) -> Frame {
    let colors = palette(ui.ctx());
    Frame::new()
        .fill(colors.panel)
        .stroke(Stroke::new(1.0_f32, colors.line))
        .inner_margin(18)
        .corner_radius(14)
}
pub fn txt(s: impl Into<String>, size: f32, c: Color32) -> RichText {
    RichText::new(s).size(size).color(c)
}
pub fn caption(ui: &mut Ui, s: impl Into<String>) {
    let colors = palette(ui.ctx());
    ui.label(txt(s, 13., colors.muted));
}
pub fn section(ui: &mut Ui, s: &str) {
    let colors = palette(ui.ctx());
    ui.label(txt(s, 19., colors.text).strong());
}
pub fn heading(ui: &mut Ui, s: &str, subtitle: &str) {
    let colors = palette(ui.ctx());
    ui.label(txt(s, 27., colors.text).strong());
    caption(ui, subtitle);
    ui.add_space(10.);
}
pub fn primary(ui: &mut Ui, label: &str) -> bool {
    action(ui, label, ButtonStyle::Primary).clicked()
}
pub fn secondary(ui: &mut Ui, label: &str) -> Response {
    action(ui, label, ButtonStyle::Secondary)
}
pub fn tab(ui: &mut Ui, label: &str, selected: bool) -> bool {
    action(ui, label, ButtonStyle::Tab(selected)).clicked()
}

pub fn tab_hint(ui: &mut Ui, label: &str, selected: bool, hint: &str) -> bool {
    action(ui, label, ButtonStyle::Tab(selected))
        .on_hover_text(hint)
        .clicked()
}

#[derive(Clone, Copy)]
enum ButtonStyle {
    Primary,
    Secondary,
    Tab(bool),
}

fn press_amount(response: &Response) -> f32 {
    let ctx = &response.ctx;
    if !motion_enabled(ctx) {
        return 0.;
    }
    let held = toggle_amount(
        ctx,
        response.id.with("press"),
        response.is_pointer_button_down_on(),
        timing::PRESS,
    );
    // A short click can arrive entirely between two rendered frames. Give
    // it the same release feedback as a slow press, without moving hit boxes.
    let now = ctx.input(|i| i.time);
    let release_id = response.id.with("release");
    if response.clicked() {
        ctx.data_mut(|d| d.insert_temp(release_id, now));
    }
    if let Some(start) = ctx.data(|d| d.get_temp::<f64>(release_id)) {
        let t = (now - start) as f32 / timing::PRESS;
        if t < 1. {
            ctx.request_repaint();
            return held.max(0.8 * (1. - smooth(t)));
        }
        ctx.data_mut(|d| d.remove::<f64>(release_id));
    }
    held
}

fn action(ui: &mut Ui, label: &str, style: ButtonStyle) -> Response {
    let colors = palette(ui.ctx());
    let bg = ui.painter().add(Shape::Noop);
    let text = match style {
        ButtonStyle::Primary => txt(label, 14., colors.on_accent).strong(),
        ButtonStyle::Secondary => txt(label, 14., colors.text),
        ButtonStyle::Tab(selected) => txt(
            label,
            14.,
            if selected {
                colors.accent
            } else {
                colors.muted
            },
        ),
    };
    let mut button = Button::new(text)
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE);
    if matches!(style, ButtonStyle::Primary) {
        button = button.min_size(vec2(94., 36.));
    }
    let response = ui.add(button).on_hover_cursor(CursorIcon::PointingHand);
    let hover = hover_amount(&response);
    let press = press_amount(&response);
    let fill = match style {
        ButtonStyle::Primary => blend(
            blend(colors.accent, colors.text, hover * 0.14),
            colors.text,
            press * 0.12,
        ),
        ButtonStyle::Secondary => blend(
            blend(colors.raised, colors.line, hover),
            colors.selected,
            press,
        ),
        ButtonStyle::Tab(selected) => {
            let active = toggle_amount(ui.ctx(), response.id.with("selected"), selected, 0.15);
            blend(
                colors.raised.gamma_multiply(hover * 0.8),
                colors.selected,
                active.max(press),
            )
        }
    };
    // Only the paint changes. The hit target and adjacent layout stay fixed.
    let r = response.rect.shrink(press * 1.3);
    ui.painter().set(bg, Shape::rect_filled(r, 8., fill));
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            9.,
            Stroke::new(1.0_f32, colors.blue),
            StrokeKind::Outside,
        );
    } else if hover > 0. && matches!(style, ButtonStyle::Secondary) {
        ui.painter().rect_stroke(
            r,
            8.,
            Stroke::new(1.0_f32, colors.accent.gamma_multiply(0.42 * hover)),
            StrokeKind::Inside,
        );
    }
    response
}
pub fn pill(ui: &mut Ui, label: &str, c: Color32) {
    Frame::new()
        .inner_margin(Margin::symmetric(9, 4))
        .corner_radius(5)
        .fill(c.gamma_multiply(0.13))
        .show(ui, |ui| {
            ui.label(txt(label, 12., c));
        });
}

/// Draw placeholders only while a real operation is waiting for its first output.
pub fn pending_rows(ui: &mut Ui) {
    let colors = palette(ui.ctx());
    let animated = motion_enabled(ui.ctx());
    let phase = ui.input(|i| (i.time / 1.5).fract() as f32);
    let width = ui.available_width().min(490.);
    for (n, length) in [0.88, 0.58, 0.7].into_iter().enumerate() {
        if ui.available_height() < 12. {
            break;
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width * length, 7.), Sense::hover());
        if ui.is_rect_visible(rect) {
            let wave = if animated {
                0.5 - 0.5 * ((phase - 0.09 * n as f32) * std::f32::consts::TAU).cos()
            } else {
                0.
            };
            ui.painter()
                .rect_filled(rect, 4., blend(colors.line, colors.accent, 0.12 * wave));
            if animated {
                ui.ctx().request_repaint();
            }
        }
    }
}
pub fn bar(ui: &mut Ui, progress: f32, color: Color32) {
    let colors = palette(ui.ctx());
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 5.), Sense::hover());
    let progress = animate_value(
        ui.ctx(),
        response.id.with("progress"),
        progress.clamp(0., 1.),
        0.32,
    );
    ui.painter().rect_filled(r, 3., colors.line);
    if progress > 0. {
        ui.painter().rect_filled(
            Rect::from_min_size(r.min, vec2((r.width() * progress).max(5.), 5.)),
            3.,
            color,
        );
    }
}
pub fn markdown(ui: &mut Ui, text: &str) {
    let colors = palette(ui.ctx());
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut job = text::LayoutJob::default();
    let mut strong = false;
    for e in Parser::new(text) {
        let (s, c) = match e {
            Event::Start(Tag::Strong) => {
                strong = true;
                continue;
            }
            Event::End(TagEnd::Strong) => {
                strong = false;
                continue;
            }
            Event::Text(t) | Event::InlineHtml(t) | Event::Html(t) => (
                t.to_string(),
                if strong { colors.gold } else { colors.text },
            ),
            Event::Code(t) => (t.to_string(), colors.accent),
            Event::HardBreak | Event::SoftBreak => ("\n".to_owned(), colors.text),
            _ => continue,
        };
        job.append(
            &s,
            0.,
            TextFormat {
                font_id: FontId::proportional(15.),
                line_height: Some(25.),
                color: c,
                ..Default::default()
            },
        );
    }
    ui.add(Label::new(job).wrap());
}
pub fn mark(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let pt = |x: f32, y: f32| c + vec2(x * r, y * r);
    for i in 0..12 {
        let v = Vec2::angled(std::f32::consts::TAU * i as f32 / 12.);
        p.line_segment([c + v * r * 0.82, c + v * r], Stroke::new(0.14 * r, col));
    }
    p.circle_stroke(c, r * 0.77, Stroke::new(0.105 * r, col));
    let st = Stroke::new(r * 0.113, col);
    for (a, b) in [
        ((-0.35, -0.38), (-0.35, 0.38)),
        ((-0.35, -0.38), (0.17, -0.38)),
        ((0.17, -0.38), (0.35, -0.20)),
        ((0.35, -0.20), (0.35, -0.06)),
        ((0.35, -0.06), (0.2, 0.07)),
        ((0.2, 0.07), (-0.35, 0.07)),
        ((0.07, 0.07), (0.40, 0.4)),
    ] {
        p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], st);
    }
}
pub fn nav(ui: &mut Ui, index: usize, label: &str, active: bool, labels: f32) -> bool {
    let colors = palette(ui.ctx());
    let (_, r) = ui.allocate_space(vec2(ui.available_width(), 42.));
    let resp = ui.interact(r, ui.id().with(("nav-item", index)), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, label));
    let hover = hover_amount(&resp);
    let selected = toggle_amount(ui.ctx(), resp.id.with("nav-selected"), active, 0.17);
    let col = blend(
        blend(colors.muted, colors.text, hover),
        blend(colors.accent, colors.text, 0.28),
        selected,
    );
    ui.painter().rect_filled(
        r,
        10.,
        blend(
            colors.raised.gamma_multiply(hover * 0.75),
            colors.selected,
            selected,
        ),
    );
    if active {
        let y = animate_value(ui.ctx(), ui.id().with("nav-indicator"), r.center().y, 0.18);
        let marker = Rect::from_center_size(pos2(r.left() + 1.8, y), vec2(3.6, 20.));
        ui.painter().rect_filled(marker, 2., colors.accent);
    }
    let c = pos2(r.left() + 24., r.center().y);
    let p = ui.painter();
    let st = Stroke::new(1.55_f32, col);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|(x, y)| c + vec2(*x, *y)).collect(),
            st,
        ));
    };
    let square = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(
            Rect::from_min_size(c + vec2(x, y), vec2(w, h)),
            1.5,
            st,
            StrokeKind::Middle,
        );
    };
    match index {
        0 => {
            for x in [-8., 1.5] {
                for y in [-8., 1.5] {
                    square(x, y, 6.5, 6.5)
                }
            }
        }
        1 => {
            line(&[
                (-9., -7.),
                (-3., -7.),
                (0., -5.),
                (3., -7.),
                (9., -7.),
                (9., 6.),
                (3., 6.),
                (0., 8.),
                (-3., 6.),
                (-9., 6.),
                (-9., -7.),
            ]);
            line(&[(0., -5.), (0., 8.)]);
        }
        2 => {
            square(-9., -7., 18., 14.);
            line(&[(-5., -3.), (-2., 0.), (-5., 3.)]);
            line(&[(0., 3.), (5., 3.)]);
        }
        3 => {
            line(&[(-5., -8.), (5., -8.)]);
            line(&[
                (-3., -8.),
                (-3., -2.),
                (-8., 6.),
                (-7., 8.),
                (7., 8.),
                (8., 6.),
                (3., -2.),
                (3., -8.),
            ]);
            line(&[(-5., 2.), (5., 2.)]);
        }
        4 => {
            line(&[
                (-9., -6.),
                (-2., -6.),
                (0., -3.),
                (9., -3.),
                (9., 7.),
                (-9., 7.),
                (-9., -6.),
            ]);
        }
        5 => {
            line(&[
                (-6., -8.),
                (6., -8.),
                (6., 8.),
                (0., 4.),
                (-6., 8.),
                (-6., -8.),
            ]);
        }
        _ => {
            p.circle_stroke(c, 7., st);
            p.circle_stroke(c, 2., st);
            for i in 0..8 {
                let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([c + v * 7., c + v * 9.5], st);
            }
        }
    }
    if labels > 0. {
        p.text(
            c + vec2(23., -1.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(15.),
            col.gamma_multiply(labels),
        );
    }
    let resp = if labels == 0. {
        resp.on_hover_text(label)
    } else {
        resp
    };
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
