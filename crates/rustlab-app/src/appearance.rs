use super::*;
use settings::{row, switch};

impl App {
    pub(super) fn appearance(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        let width = ui.available_width();
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            section(ui, "界面外观");
            ui.horizontal(|ui| {
                let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                for light in [false, true] {
                    if mode_tile(ui, w, light, colors) {
                        self.change_colors(ui.ctx(), light, colors.hue);
                    }
                }
            });
            ui.add_space(3.);
            row(
                ui,
                "主题色",
                "同步应用到导航、代码编辑器和实验室。",
                320.,
                |ui| {
                    for accent in Accent::ALL {
                        if swatch(ui, colors, accent) {
                            self.change_colors(ui.ctx(), colors.light, accent);
                        }
                    }
                },
            );
            ui.separator();
            let controls = (ui.available_width() - 270.).clamp(355., 460.);
            row(
                ui,
                "界面缩放",
                "每档 5%，松开生效，Esc 取消。Ctrl + 0 恢复默认。",
                controls,
                |ui| self.zoom_control(ui),
            );
            ui.separator();
            let mut enabled = !self.state.reduce_motion;
            if row(
                ui,
                "界面动效",
                "页面切换、操作反馈、学习进度和实验室动画。",
                42.,
                |ui| switch(ui, "界面动效", &mut enabled),
            ) {
                self.state.reduce_motion = !enabled;
                set_motion_enabled(ui.ctx(), enabled);
                self.motion.finish();
                self.attempt(|s| s.db.save(&s.state));
            }
        });
        ui.add_space(6.);
        card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section(ui, "工作台布局");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if tab_hint(
                        ui,
                        "恢复默认布局",
                        false,
                        "恢复导航、讲解和控制台的默认位置及尺寸",
                    ) {
                        self.reset_layout(ui.ctx());
                    }
                });
            });
            row(
                ui,
                "讲解面板",
                "拖动分隔线调整宽度，Ctrl + B 显示或隐藏。",
                158.,
                |ui| {
                    choice(ui, ["左侧", "右侧"], &mut self.state.layout.guide_right);
                },
            );
            ui.separator();
            row(
                ui,
                "导航栏",
                if width < 810. {
                    "窗口较窄时自动收起，放大后按偏好显示。"
                } else {
                    "工作台和窄窗口会自动切换到图标导航。"
                },
                158.,
                |ui| {
                    choice(ui, ["展开", "紧凑"], &mut self.state.layout.compact_nav);
                },
            );
        });
        ui.add_space(3.);
        caption(
            ui,
            format!(
                "RustLab  v{}     ·     自动记住窗口位置与面板布局",
                if cfg!(feature = "preview-regression") {
                    "0.7.0-preview.3  ·  04-10 回归测试"
                } else if cfg!(feature = "preview-0708") {
                    "0.7.0-preview.2  ·  07-08 独立试用"
                } else if cfg!(feature = "preview-0510") {
                    "0.6.0-preview.2  ·  05-10 独立试用"
                } else if cfg!(feature = "preview-0410") {
                    "0.6.0-preview.1  ·  04-10 独立试用"
                } else {
                    env!("CARGO_PKG_VERSION")
                }
            ),
        );
    }

    pub(super) fn reset_layout(&mut self, ctx: &Context) {
        self.state.layout = Default::default();
        self.wide = false;
        self.run.expanded = true;
        self.attempt(|s| {
            s.db.save(&s.state)?;
            s.toast("已恢复默认布局");
            Ok(())
        });
        ctx.request_repaint();
    }
}

fn choice(ui: &mut Ui, options: [&str; 2], current: &mut bool) {
    let colors = palette(ui.ctx());
    let id = ui.next_auto_id();
    let (rect, _) = ui.allocate_exact_size(vec2(158., 34.), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, 9., colors.editor);
    p.rect_stroke(
        rect,
        9.,
        Stroke::new(1.0_f32, colors.line),
        StrokeKind::Inside,
    );
    let x = toggle_amount(ui.ctx(), id.with("choice"), *current, 0.18);
    let marker = Rect::from_min_size(rect.min + vec2(3. + 76. * x, 3.), vec2(76., 28.));
    p.rect_filled(marker, 7., colors.selected);
    for (i, label) in options.into_iter().enumerate() {
        let enabled = *current == (i == 1);
        let r = Rect::from_min_size(rect.min + vec2(3. + 76. * i as f32, 1.), vec2(76., 32.));
        let hit = ui
            .interact(r, id.with(label), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let hot = hover_amount(&hit);
        if hit.has_focus() {
            p.rect_stroke(
                r,
                7.,
                Stroke::new(1.0_f32, colors.accent),
                StrokeKind::Inside,
            );
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(14.),
            if enabled {
                colors.accent
            } else {
                blend(colors.muted, colors.text, hot)
            },
        );
        hit.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, enabled, label));
        if hit.clicked() {
            *current = i == 1;
        }
    }
}

fn swatch(ui: &mut Ui, current: Palette, hue: Accent) -> bool {
    let label = hue.label();
    let color = hue.color(current.light);
    let active = current.hue == hue;
    let (rect, hit) = ui.allocate_exact_size(
        vec2(if hue == Accent::Rust { 118. } else { 92. }, 34.),
        Sense::click(),
    );
    let hover = hover_amount(&hit);
    let t = toggle_amount(ui.ctx(), hit.id.with("active"), active, 0.16);
    let p = ui.painter();
    p.rect(
        rect,
        9.,
        blend(current.panel, color, 0.105 * t + 0.05 * hover),
        Stroke::new(1.0_f32, blend(current.line, color, t.max(0.65 * hover))),
        StrokeKind::Inside,
    );
    let c = rect.left_center() + vec2(20., 0.);
    p.circle_filled(c, 7.5 + hover, color);
    if t > 0. {
        tick(p, c, current.on_accent.gamma_multiply(t), 0.76);
    }
    p.text(
        c + vec2(16., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.),
        blend(current.text, color, t),
    );
    hit.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, active, label));
    hit.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn mode_tile(ui: &mut Ui, width: f32, light: bool, current: Palette) -> bool {
    let label = if light { "浅色" } else { "深色" };
    let chosen = light == current.light;
    let (r, hit) = ui.allocate_exact_size(vec2(width, 91.), Sense::click());
    let t = toggle_amount(ui.ctx(), hit.id.with("mode"), chosen, 0.18);
    let hover = hover_amount(&hit);
    let p = ui.painter_at(r);
    p.rect(
        r,
        12.,
        blend(current.editor, current.selected, 0.5 * t + 0.15 * hover),
        Stroke::new(
            1.0_f32 + t * 0.4,
            blend(current.line, current.accent, t.max(hover * 0.55)),
        ),
        StrokeKind::Inside,
    );
    let c = r.left_center() + vec2(25., 0.);
    let col = blend(current.muted, current.accent, t.max(hover));
    p.circle_stroke(c, 9., Stroke::new(1.5_f32, col));
    if t > 0. {
        p.circle_filled(c, 9. * t, current.accent);
        tick(&p, c, current.on_accent.gamma_multiply(t), 0.92);
    }
    p.text(
        c + vec2(19., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(16.),
        current.text,
    );
    let sample = Palette::new(light, current.hue);
    // A miniature workbench shows both background and code contrast before switching.
    let size = vec2((width - 128.).clamp(88., 224.), 68.);
    let outer = Rect::from_min_size(r.right_center() - vec2(size.x + 12., size.y * 0.5), size);
    p.rect(
        outer,
        7.,
        sample.bg,
        Stroke::new(1.0_f32, sample.line),
        StrokeKind::Inside,
    );
    let left = outer.left() + 6.;
    let y = outer.top() + 6.;
    let nav = size.x * 0.26;
    p.rect_filled(
        Rect::from_min_size(pos2(left, y), vec2(nav, 56.)),
        4.,
        sample.panel,
    );
    for i in 0..4 {
        let bar = Rect::from_min_size(pos2(left + 4., y + 6. + i as f32 * 12.), vec2(nav - 8., 6.));
        p.rect_filled(bar, 2., if i == 1 { sample.accent } else { sample.line });
    }
    let x = left + nav + 7.;
    let body = size.x - nav - 19.;
    let h = Rect::from_min_size(pos2(x, y), vec2(body, 14.));
    p.rect_filled(h, 3., sample.selected);
    p.rect_filled(
        Rect::from_min_size(h.min + vec2(4., 5.), vec2(body * 0.4, 4.)),
        2.,
        sample.accent,
    );
    for (i, (indent, w, color)) in [
        (0., 0.64, sample.muted),
        (0.11, 0.71, sample.blue),
        (0.11, 0.48, sample.accent),
        (0., 0.27, sample.muted),
    ]
    .into_iter()
    .enumerate()
    {
        let start = pos2(x + body * indent, y + 21. + i as f32 * 9.);
        p.rect_filled(
            Rect::from_min_size(start, vec2(body * w, 3.)),
            2.,
            color.gamma_multiply(0.72),
        );
    }
    hit.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, chosen, label));
    hit.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn tick(p: &Painter, c: Pos2, color: Color32, scale: f32) {
    p.add(Shape::line(
        vec![
            c + vec2(-5., 0.) * scale,
            c + vec2(-1.5, 3.5) * scale,
            c + vec2(5., -4.) * scale,
        ],
        Stroke::new(1.8_f32, color),
    ));
}
