//! Timed paint effects. Snapshots contain draw commands for the body only.
//! They never re-run controls, own focus, or write to the user's project.
use super::*;
use egui::epaint::ClippedShape;

use timing::PAGE as PAGE_TIME;
pub(super) const ART_TIME: f32 = 0.65;
pub(super) use timing::PANEL as PANEL_TIME;

fn clock(ctx: &Context) -> f64 {
    ctx.input(|input| input.time)
}

#[derive(Clone, Copy)]
pub(super) struct PaintSpan {
    layer: LayerId,
    start: usize,
    clip: Rect,
}

impl PaintSpan {
    fn start(ctx: &Context, layer: LayerId, clip: Rect) -> Self {
        let start = ctx.graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
        Self { layer, start, clip }
    }

    pub(super) fn body(ctx: &Context) -> Self {
        let colors = palette(ctx);
        let layer = LayerId::background();
        let rect = ctx.available_rect();
        // A stationary base covers the edges while page content translates.
        ctx.layer_painter(layer).rect_filled(rect, 0., colors.bg);
        Self::start(ctx, layer, rect)
    }

    pub(super) fn inside(ui: &Ui) -> Self {
        Self::start(ui.ctx(), ui.layer_id(), ui.clip_rect())
    }

    /// Move paint and its original clipping boundary together. Round translations
    /// to physical pixels so glyphs and one-pixel dividers stay sharp at any DPI.
    pub(super) fn move_by(self, ctx: &Context, delta: Vec2, opacity: f32) {
        self.transform(ctx, delta, opacity, opacity);
    }

    /// Scale only the modal contents. Keeping the backdrop fixed avoids a
    /// bright border around the window and preserves the backdrop hit area.
    pub(super) fn dialog(self, ctx: &Context, center: Pos2, opacity: f32) {
        if opacity >= 1. {
            return;
        }
        let scale = 1. - 0.035 * (1. - opacity);
        let shift = center.to_vec2() * (1. - scale) + vec2(0., 8. * (1. - opacity));
        let transform = emath::TSTransform::new(shift, scale);
        ctx.graphics_mut(|g| {
            if let Some(list) = g.get_mut(self.layer) {
                for i in self.start..list.next_idx().0 {
                    list.mutate_shape(layers::ShapeIdx(i), |item| {
                        item.clip_rect = (transform * item.clip_rect).intersect(self.clip);
                        item.shape.transform(transform);
                        fade(&mut item.shape, opacity, opacity);
                    });
                }
            }
        });
    }

    fn transform(self, ctx: &Context, delta: Vec2, opacity: f32, type_opacity: f32) {
        let delta = physical_delta(ctx, delta);
        if delta == Vec2::ZERO && opacity == 1. && type_opacity == 1. {
            return;
        }
        ctx.graphics_mut(|g| {
            if let Some(list) = g.get_mut(self.layer) {
                for i in self.start..list.next_idx().0 {
                    list.mutate_shape(layers::ShapeIdx(i), |item| {
                        item.clip_rect = item.clip_rect.translate(delta).intersect(self.clip);
                        item.shape.translate(delta);
                        fade(&mut item.shape, opacity, type_opacity);
                    });
                }
            }
        });
    }
}

fn physical_delta(ctx: &Context, v: Vec2) -> Vec2 {
    let scale = ctx.pixels_per_point();
    (v * scale).round() / scale
}

fn fade(shape: &mut Shape, opacity: f32, type_opacity: f32) {
    if opacity == 1. && type_opacity == 1. {
        return;
    }
    match shape {
        Shape::Text(text) => text.opacity_factor *= type_opacity,
        Shape::Vec(shapes) => {
            for shape in shapes {
                fade(shape, opacity, type_opacity);
            }
        }
        _ if opacity == 1. => {}
        _ => epaint::shape_transform::adjust_colors(shape, move |color| {
            if *color != Color32::PLACEHOLDER {
                *color = color.gamma_multiply(opacity);
            }
        }),
    }
}

struct Outgoing {
    shapes: Vec<ClippedShape>,
    area: Rect,
    ppp: f32,
    direction: Vec2,
}

#[derive(Default)]
pub(super) struct Motion {
    pub(super) entered: Option<(Page, f64)>,
    old: Option<Outgoing>,
    appearance: Option<AppearanceChange>,
}

struct AppearanceChange {
    shapes: Vec<ClippedShape>,
    background: Color32,
    area: Rect,
    ppp: f32,
    started: f64,
    from_right: bool,
}

impl Motion {
    pub(super) fn finish(&mut self) {
        self.old = None;
        if let Some((_, t)) = &mut self.entered {
            *t = f64::NEG_INFINITY;
        }
    }

    /// Reveal the new palette without interpolating text through its background
    /// colour. Only the old paint is retained and the real controls stay live.
    pub(super) fn appearance(
        &mut self,
        ctx: &Context,
        before: Palette,
        after: Palette,
        still: bool,
    ) {
        if self.appearance.is_none() && before == after {
            return;
        }
        if still
            || !motion_enabled(ctx)
            || ctx.input(|i| {
                i.pointer.any_pressed()
                    || i.raw_scroll_delta != Vec2::ZERO
                    || i.events
                        .iter()
                        .any(|e| matches!(e, Event::Key { pressed: true, .. } | Event::Text(_)))
            })
        {
            self.appearance = None;
        }
        if still || !motion_enabled(ctx) {
            return;
        }
        let layer = LayerId::background();
        if before != after {
            let shapes = ctx.graphics(|g| {
                g.get(layer)
                    .map(|list| {
                        list.all_entries()
                            .filter(|item| !matches!(item.shape, Shape::Noop))
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default()
            });
            self.appearance = Some(AppearanceChange {
                shapes,
                background: before.bg,
                area: ctx.screen_rect(),
                ppp: ctx.pixels_per_point(),
                started: clock(ctx),
                from_right: after.light,
            });
            ctx.request_repaint();
            return;
        }
        let Some(change) = &self.appearance else {
            return;
        };
        let t = (clock(ctx) - change.started) as f32 / timing::PANEL;
        if t >= 1. || change.area != ctx.screen_rect() || change.ppp != ctx.pixels_per_point() {
            self.appearance = None;
            return;
        }
        let area = change.area;
        let edge = area.width() * smooth(t);
        let x = if change.from_right {
            area.right() - edge
        } else {
            area.left() + edge
        };
        let mut old = area;
        if change.from_right {
            old.max.x = x;
        } else {
            old.min.x = x;
        }
        let reveal = ctx.layer_painter(layer);
        reveal.rect_filled(old, 0., change.background);
        ctx.graphics_mut(|g| {
            let list = g.entry(layer);
            for item in &change.shapes {
                let clip = item.clip_rect.intersect(old);
                if clip.is_positive() {
                    list.add(clip, item.shape.clone());
                }
            }
        });
        ctx.request_repaint();
    }

    pub(super) fn begin(&mut self, ctx: &Context, page: Page, still: bool) -> f32 {
        let now = clock(ctx);
        if self.entered.is_none_or(|(old, _)| old != page) {
            self.entered = Some((page, now));
            self.old = None;
        }
        if !motion_enabled(ctx) || still {
            self.old = None;
            return f32::INFINITY;
        }
        let age = (now - self.entered.unwrap().1).max(0.) as f32;
        if let Some(old) = &self.old
            && (age >= PAGE_TIME
                || old.area != ctx.screen_rect()
                || old.ppp != ctx.pixels_per_point())
        {
            self.old = None;
        }
        if self.old.is_some() || (page == Page::Home && age < ART_TIME) {
            ctx.request_repaint();
        }
        age
    }

    /// Called after laying out the source, exactly once per committed navigation.
    /// During the outgoing fade, redirect the destination without restarting
    /// the clock. Only ever retain one page, even for repeated navigation.
    pub(super) fn leave(
        &mut self,
        ctx: &Context,
        span: PaintSpan,
        target: Page,
        direction: Vec2,
        clean_end: usize,
    ) {
        let now = clock(ctx);
        let previous = self.entered.replace((target, now));
        self.appearance = None;
        ctx.request_repaint();
        if !motion_enabled(ctx) {
            self.old = None;
            return;
        }
        if let Some((_, start)) = previous
            && self.old.is_some()
            && (now - start) < f64::from(PAGE_TIME * 0.40)
        {
            self.entered = Some((target, start));
            return;
        }
        let shapes = ctx.graphics(|g| {
            let Some(list) = g.get(span.layer) else {
                return vec![];
            };
            list.all_entries()
                .take(clean_end)
                .skip(span.start)
                .filter(|item| {
                    item.clip_rect.intersects(span.clip) && !matches!(item.shape, Shape::Noop)
                })
                .map(|item| ClippedShape {
                    clip_rect: item.clip_rect.intersect(span.clip),
                    shape: item.shape.clone(),
                })
                .collect()
        });
        self.old = Some(Outgoing {
            shapes,
            area: ctx.screen_rect(),
            ppp: ctx.pixels_per_point(),
            direction,
        });
    }

    pub(super) fn paint(&mut self, ctx: &Context, span: PaintSpan, age: f32) -> usize {
        let clean_end = ctx.graphics(|g| g.get(span.layer).map_or(0, |list| list.next_idx().0));
        let Some(old) = &self.old else {
            return clean_end;
        };
        // A deliberate input in the new content always takes priority over the effect.
        if !motion_enabled(ctx)
            || ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| span.clip.contains(p))
                    || i.raw_scroll_delta != Vec2::ZERO
                    || i.events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Text(_)
                                | Event::Paste(_)
                                | Event::Ime(ImeEvent::Preedit(_) | ImeEvent::Commit(_))
                        )
                    })
            })
        {
            self.old = None;
            return clean_end;
        }
        let t = (age / PAGE_TIME).clamp(0., 1.);
        let offset = (1. - t).powi(3);
        // Stagger typography while surfaces dissolve together. The crossover
        // is shorter than the travel time, preventing two legible text layers.
        let exit = smooth(t / 0.46);
        let old_text = 1. - smooth((t - 0.025) / 0.325);
        let new_text = smooth((t - 0.23) / 0.17);
        let new_surface = smooth((t - 0.075) / 0.38);
        span.transform(ctx, old.direction * (14. * offset), new_surface, new_text);
        if exit < 1. {
            let delta = physical_delta(ctx, old.direction * (-9. * exit));
            ctx.graphics_mut(|g| {
                let list = g.entry(span.layer);
                for item in &old.shapes {
                    let clip = item.clip_rect.translate(delta).intersect(span.clip);
                    if !clip.is_positive() {
                        continue;
                    }
                    let mut shape = item.shape.clone();
                    shape.translate(delta);
                    fade(&mut shape, 1. - exit, old_text);
                    list.add(clip, shape);
                }
            });
        }
        clean_end
    }
}

/// Only the region below a tab changes. Keep its controls and the surrounding
/// layout fixed. No entrance is played on the first visit to a page.
pub(super) fn reveal<R>(
    ui: &mut Ui,
    key: &'static str,
    value: impl std::hash::Hash,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let id = ui.id().with(key);
    let value = Id::new(value);
    let now = clock(&ctx);
    let enabled = motion_enabled(&ctx)
        && !ctx.input(|i| i.pointer.any_down() || i.raw_scroll_delta != Vec2::ZERO);
    let elapsed = ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_insert_with(id, || (value, f64::NEG_INFINITY));
        if !enabled {
            *state = (value, f64::NEG_INFINITY);
        } else if state.0 != value {
            *state = (value, now);
        }
        (now - state.1) as f32
    });
    let span = PaintSpan::inside(ui);
    let result = content(ui);
    if elapsed < timing::TAB {
        let remaining = (1. - elapsed / timing::TAB).powi(3);
        span.move_by(&ctx, vec2(0., 6. * remaining), 1. - 0.38 * remaining);
        ctx.request_repaint();
    }
    result
}

/// Stagger just the visible rows, with a single clock per list. Scrolling,
/// typing, or pointing at a target immediately ends the sequence.
pub(super) struct ListEntrance {
    elapsed: f32,
    n: u8,
}

impl ListEntrance {
    pub(super) fn new(ui: &Ui, visit: Option<(Page, f64)>, value: usize, animated: bool) -> Self {
        let id = ui.id().with("row-entrance");
        let key = (visit.map(|(page, t)| (page as u8, t.to_bits())), value);
        let now = clock(ui.ctx());
        let enabled = animated
            && motion_enabled(ui.ctx())
            && !ui.input(|i| {
                i.pointer.any_down()
                    || i.raw_scroll_delta != Vec2::ZERO
                    || i.smooth_scroll_delta != Vec2::ZERO
                    || i.key_down(Key::ArrowDown)
                    || i.key_down(Key::ArrowUp)
            });
        let elapsed = ui.ctx().data_mut(|d| {
            let state = d.get_temp_mut_or_insert_with(id, || (key, now));
            if state.0 != key {
                *state = (key, now);
            }
            if !enabled {
                state.1 = f64::NEG_INFINITY;
            }
            (now - state.1) as f32
        });
        Self { elapsed, n: 0 }
    }

    pub(super) fn start(&self, ui: &Ui) -> Option<PaintSpan> {
        (self.elapsed < timing::LIST).then(|| PaintSpan::inside(ui))
    }

    pub(super) fn finish(&mut self, ui: &Ui, span: Option<PaintSpan>) {
        if let Some(span) = span {
            let delay = f32::from(self.n.min(8)) * 0.015;
            let t = ((self.elapsed - delay) / (timing::LIST - 0.12)).clamp(0., 1.);
            let remain = (1. - t).powi(3);
            span.move_by(ui.ctx(), vec2(0., 6. * remain), 1. - 0.5 * remain);
            self.n = self.n.saturating_add(1);
            ui.ctx().request_repaint();
        }
    }
}
