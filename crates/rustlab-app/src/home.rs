use super::*;

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, age: f32) {
        let colors = palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(txt("学习首页", 27., colors.text).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if search_button(ui) {
                    self.nav.send(Intent::Search);
                }
            });
        });
        ui.add_space(9.);
        self.current_course(ui, age);
        ui.add_space(9.);
        self.practice_offer(ui, true);
        self.overview(ui);
        ui.add_space(13.);
        ui.horizontal(|ui| {
            section(ui, "学习路线");
            caption(ui, format!("共 {} 个阶段", STAGES.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab(ui, "全部课程  →", false) {
                    self.nav.send(Intent::Stage(self.stage));
                }
            });
        });

        let start = (self.state.current / 10).min(STAGES.len() - 4);
        card(ui)
            .inner_margin(Margin::symmetric(9, 5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.;
                for i in 0..4 {
                    self.stage_row(ui, start + i, i, age);
                }
            });
    }

    fn current_course(&mut self, ui: &mut Ui, age: f32) {
        let colors = palette(ui.ctx());
        let idx = self.state.current;
        let visited = self.prog(idx).visited;
        let lesson = &self.lessons[idx];
        // Leave room for all three reminders above the status bar on a
        // 940 × 620 window at 120%. Keep the banner stable when skipping.
        let height = (ui.ctx().screen_rect().height() - 324.).clamp(192., 238.);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let narrow = r.width() < 780.;
        let pad = if narrow { 22. } else { 30. };
        let art_width = (r.width() * 0.43).min(470.);
        banner(ui.painter(), r);
        let art = Rect::from_min_size(
            pos2(r.right() - art_width, r.top()),
            vec2(art_width, r.height()),
        );
        let reveal = 1. - (1. - (age / motion::ART_TIME).min(1.)).powi(3);
        artwork(ui, art, reveal);
        let mut content = r.shrink2(vec2(pad, (height - 160.).clamp(15., 27.)));
        content.max.x = art.left() + 5.;
        let mut go = false;
        // The banner already owns its full rectangle. Laying out its text must
        // not pull the following statistics strip up to the bottom of the text.
        {
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(content));
            ui.horizontal(|ui| {
                pill(ui, &format!("阶段 {:02}", lesson.stage), colors.accent);
                ui.label(txt(
                    STAGES[idx / 10],
                    14.,
                    blend(colors.muted, colors.text, 0.38),
                ));
            });
            ui.add_space(3.);
            let size = if narrow { 25. } else { 31. };
            ui.add(Label::new(txt(&lesson.title, size, colors.text).strong()).truncate())
                .on_hover_text(&lesson.title);
            ui.add(
                Label::new(txt(
                    &lesson.goal,
                    15.,
                    blend(colors.muted, colors.text, 0.25),
                ))
                .truncate(),
            )
            .on_hover_text(&lesson.goal);
            ui.add_space((height - 186.).clamp(5., 13.));
            ui.horizontal(|ui| {
                go = primary(
                    ui,
                    if visited {
                        "  继续学习    →  "
                    } else {
                        "  开始学习    →  "
                    },
                );
                ui.add_space(7.);
                ui.label(txt(
                    format!("第 {:02} / 10 节", lesson.number),
                    14.,
                    blend(colors.muted, colors.text, 0.25),
                ));
            });
        }
        if go {
            self.nav.send(Intent::Open(idx));
        }
    }

    fn overview(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        let stats = self.state.lessons.values();
        let metrics = [
            ("已通过课程", self.total() as u64, "节", colors.accent),
            ("学习时长", self.state.seconds / 60, "分钟", colors.blue),
            (
                "待复习",
                stats.clone().filter(|p| p.review()).count() as u64,
                "节",
                colors.gold,
            ),
            (
                "收藏课程",
                stats.filter(|p| p.bookmarked).count() as u64,
                "节",
                colors.red,
            ),
        ];
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 91.), Sense::hover());
        let p = ui.painter();
        p.rect(
            rect,
            14.,
            colors.panel,
            Stroke::new(1.0_f32, colors.line),
            StrokeKind::Inside,
        );
        let width = rect.width() / 4.;
        let small = width < 185.;
        for (i, (name, value, unit, color)) in metrics.into_iter().enumerate() {
            let r = Rect::from_min_size(
                rect.min + vec2(width * i as f32, 0.),
                vec2(width, rect.height()),
            );
            if i > 0 {
                p.vline(
                    r.left(),
                    r.top() + 21. ..=r.bottom() - 21.,
                    Stroke::new(1.0_f32, colors.line),
                );
            }
            let mut hover = 0.;
            if i >= 2 {
                let hit = ui.interact(r.shrink(4.), ui.id().with(("metric", i)), Sense::click());
                hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
                hover = hover_amount(&hit);
                p.rect_filled(hit.rect, 11., colors.raised.gamma_multiply(hover * 0.65));
                if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.nav.send(Intent::Review(if i == 2 { 1 } else { 2 }));
                }
            }
            let c = r.left_center() + vec2(if small { 28. } else { 42. }, 0.);
            let side = if small { 34. } else { 42. };
            let tile = Rect::from_center_size(c, Vec2::splat(side));
            p.rect_filled(tile, 12., color.gamma_multiply(0.115 + 0.06 * hover));
            stat_icon(p, c, i, color);
            let x = tile.right() + if small { 9. } else { 15. };
            p.text(
                pos2(x, c.y - 14.),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.),
                colors.muted,
            );
            let number = p.text(
                pos2(x, c.y + 12.),
                Align2::LEFT_CENTER,
                value.to_string(),
                FontId::proportional(if small { 21. } else { 24. }),
                colors.text,
            );
            p.text(
                pos2(number.right() + 6., c.y + 14.),
                Align2::LEFT_CENTER,
                unit,
                FontId::proportional(13.),
                colors.muted,
            );
            if i >= 2 && !small {
                chevron(
                    p,
                    r.right_center() - vec2(22. - hover * 3., 0.),
                    blend(colors.muted, colors.text, hover),
                );
            }
        }
    }

    fn stage_row(&mut self, ui: &mut Ui, i: usize, position: usize, age: f32) {
        let colors = palette(ui.ctx());
        let count = (i * 10..i * 10 + 10)
            .filter(|k| self.prog(*k).passed)
            .count();
        let active = i == self.state.current / 10;
        let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 65.), Sense::click());
        hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, STAGES[i]));
        let hover = hover_amount(&hit);
        let p = ui.painter();
        let fill = if active {
            blend(colors.panel, colors.selected, 0.36)
        } else {
            colors.panel
        };
        p.rect_filled(
            r.shrink2(vec2(0., 2.)),
            10.,
            blend(fill, colors.raised, 0.9 * hover),
        );
        let c = r.left_center() + vec2(32., 0.);
        if position > 0 {
            p.vline(c.x, r.top()..=c.y - 16., Stroke::new(1.4_f32, colors.line));
        }
        if position < 3 {
            p.vline(
                c.x,
                c.y + 16. ..=r.bottom(),
                Stroke::new(1.4_f32, colors.line),
            );
        }
        let t = ((age - position as f32 * 0.05) / 0.32).clamp(0., 1.);
        let progress = 1. - (1. - t).powi(3);
        let color = if active || count == 10 {
            colors.accent
        } else {
            colors.muted
        };
        let ring = if active { colors.accent } else { colors.line };
        p.circle(
            c,
            16.,
            if active {
                colors.selected
            } else {
                colors.editor
            },
            Stroke::new(1.0_f32, ring),
        );
        if active {
            p.circle_stroke(
                c,
                16. + 9. * (1. - progress),
                Stroke::new(
                    3.0_f32,
                    colors.accent.gamma_multiply(0.35 * (1. - progress)),
                ),
            );
        }
        p.text(
            c,
            Align2::CENTER_CENTER,
            format!("{:02}", i + 1),
            FontId::monospace(14.),
            color,
        );
        let title = p.text(
            c + vec2(34., -11.),
            Align2::LEFT_CENTER,
            STAGES[i],
            FontId::proportional(16.),
            colors.text,
        );
        if active && r.width() > 660. {
            p.text(
                title.right_center() + vec2(14., 0.),
                Align2::LEFT_CENTER,
                "当前阶段",
                FontId::proportional(12.),
                colors.accent,
            );
        }
        p.text(
            c + vec2(34., 12.),
            Align2::LEFT_CENTER,
            MILESTONES[i],
            FontId::proportional(13.),
            colors.muted,
        );
        let x = r.right() - 112.;
        let step = (r.width() * 0.018).clamp(10., 18.);
        let ratio =
            animate_value(ui.ctx(), ui.id().with(("stage", i)), count as f32, 0.28) * progress;
        if r.width() > 500. {
            for j in 0..10 {
                let left = x - (10 - j) as f32 * step;
                let b = Rect::from_min_size(pos2(left, c.y - 2.5), vec2(step - 3., 5.));
                p.rect_filled(b, 2., blend(colors.line, colors.accent, ratio - j as f32));
            }
        }
        p.text(
            pos2(x + 36., c.y),
            Align2::CENTER_CENTER,
            format!("{count} / 10"),
            FontId::monospace(13.),
            color,
        );
        chevron(
            p,
            r.right_center() - vec2(22. - hover * 4., 0.),
            blend(colors.muted, colors.text, hover),
        );
        if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.nav.send(Intent::Stage(i));
        }
    }
}

fn chevron(p: &Painter, c: Pos2, color: Color32) {
    p.add(Shape::line(
        vec![c + vec2(-2., -4.), c + vec2(2., 0.), c + vec2(-2., 4.)],
        Stroke::new(1.6_f32, color),
    ));
}

fn stat_icon(p: &Painter, c: Pos2, index: usize, color: Color32) {
    let stroke = Stroke::new(1.65_f32, color);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            stroke,
        ));
    };
    match index {
        0 => {
            p.circle_stroke(c, 9., stroke);
            line(&[(-4., 0.), (-1., 3.), (5., -3.)]);
        }
        1 => {
            p.circle_stroke(c, 9., stroke);
            line(&[(0., -5.), (0., 0.), (4., 2.)]);
        }
        2 => {
            let points = (0..=32)
                .map(|j| c + 8.6 * Vec2::angled(-2.46 + 5.45 * j as f32 / 32.))
                .collect();
            p.add(Shape::line(points, stroke));
            line(&[(-7., -10.), (-7., -4.), (-1., -4.)]);
            line(&[(0., -4.), (0., 0.), (3., 2.)]);
        }
        _ => line(&[
            (-6., -8.),
            (6., -8.),
            (6., 9.),
            (0., 5.),
            (-6., 9.),
            (-6., -8.),
        ]),
    }
}

fn search_button(ui: &mut Ui) -> bool {
    let colors = palette(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(208., 36.), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "搜索课程"));
    let p = ui.painter();
    let hover = hover_amount(&resp);
    let color = blend(colors.muted, colors.text, hover);
    p.rect(
        r,
        10.,
        blend(colors.panel, colors.raised, hover),
        Stroke::new(1.0_f32, blend(colors.line, colors.accent, hover)),
        StrokeKind::Inside,
    );
    let c = r.left_center() + vec2(18., -1.);
    let stroke = Stroke::new(1.5_f32, color);
    p.circle_stroke(c, 5.4, stroke);
    p.line_segment([c + vec2(4., 4.), c + vec2(8., 8.)], stroke);
    p.text(
        r.left_center() + vec2(36., 0.),
        Align2::LEFT_CENTER,
        "搜索课程",
        FontId::proportional(14.),
        color,
    );
    let key = Rect::from_center_size(r.right_center() - vec2(20., 0.), vec2(21., 21.));
    p.rect(
        key,
        5.,
        colors.editor,
        Stroke::new(1.0_f32, colors.line),
        StrokeKind::Inside,
    );
    p.text(
        key.center(),
        Align2::CENTER_CENTER,
        "/",
        FontId::monospace(13.),
        colors.muted,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

// Rounded gradient drawn as a strip so the art and text share a single surface.
fn banner(p: &Painter, r: Rect) {
    let colors = palette(p.ctx());
    let radius = 18.;
    let mut mesh = Mesh::default();
    let mut column = |x: f32, inset: f32| {
        let t = (x - r.left()) / r.width();
        let top = blend(
            blend(colors.panel, colors.selected, 0.47),
            blend(
                colors.selected,
                colors.accent,
                if colors.light { 0.115 } else { 0.16 },
            ),
            t,
        );
        let bottom = blend(colors.panel, colors.selected, 0.1 + t * 0.5);
        let n = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, r.top() + inset), top);
        mesh.colored_vertex(pos2(x, r.bottom() - inset), bottom);
        if n > 0 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    };
    for i in 0..=12 {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 12.;
        column(r.left() + radius * (1. - a.cos()), radius * (1. - a.sin()));
    }
    for i in 0..=12 {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 12.;
        column(r.right() - radius * (1. - a.sin()), radius * (1. - a.cos()));
    }
    p.add(Shape::mesh(mesh));
    p.rect_stroke(
        r,
        radius,
        Stroke::new(1.0_f32, colors.accent.gamma_multiply(0.24)),
        StrokeKind::Inside,
    );
}
