use super::*;

// Keep the comparison layout at its final width and height during a slide.
// Resizing the window or changing UI scale always takes effect immediately.
#[derive(Clone, Copy)]
struct Slide {
    from: f32,
    to: f32,
    started: f64,
    viewport: Vec2,
}

impl Slide {
    fn height(&self, now: f64) -> f32 {
        lerp(
            self.from..=self.to,
            smooth((now - self.started) as f32 / timing::PANEL),
        )
    }
}

impl App {
    pub(crate) fn sequence_panel(&mut self, ctx: &Context) -> bool {
        if !self.has_sequence() {
            return false;
        }
        let c = palette(ctx);
        let h = ctx.available_rect().height();
        let full = (h * 0.48).clamp(310., 398.).min((h - 137.).max(216.));
        let open = self.sequence_visible();
        let ordinary = self.run.tab != TAB;
        let normal = self.state.layout.terminal_height.unwrap_or(251.).min(full);
        let target = if open {
            full
        } else if self.run.expanded {
            normal
        } else {
            44.
        };
        let now = ctx.input(|i| i.time);
        let viewport = ctx.screen_rect().size();
        let animate = motion_enabled(ctx) && self.screenshot.is_none() && !ordinary;
        let height = ctx.data_mut(|data| {
            let state = data.get_temp_mut_or_insert_with(Id::new("sequence-slide"), || Slide {
                from: target,
                to: target,
                started: now,
                viewport,
            });
            if !animate || state.viewport != viewport {
                *state = Slide {
                    from: target,
                    to: target,
                    started: now,
                    viewport,
                };
            } else if state.to != target {
                *state = Slide {
                    from: state.height(now),
                    to: target,
                    started: now,
                    viewport,
                };
            }
            state.height(now)
        });
        if height != target {
            ctx.request_repaint();
        }
        if !open && (ordinary || height <= 44.) {
            return false;
        }
        // The underlying console is collapsed when "回到代码" is clicked.
        // Update its animation as well so it doesn't expand again for a frame.
        toggle_amount(ctx, Id::new("terminal-open"), false, 0.16);
        let small = ctx.available_rect().width() < 930.;
        let margin = if small { 10 } else { 18 };
        TopBottomPanel::bottom("sequence-panel")
            .frame(Frame::new().fill(c.bg).stroke(Stroke::new(1.0_f32, c.line)))
            .exact_height(height)
            .show(ctx, |panel| {
                let bounds = panel.max_rect();
                let rect = Rect::from_min_size(bounds.min, vec2(bounds.width(), full))
                    .shrink2(vec2(margin as f32, if full < 312. { 6. } else { 11. }));
                let mut ui = panel.new_child(UiBuilder::new().max_rect(rect));
                ui.set_clip_rect(panel.clip_rect().intersect(bounds));
                ui.multiply_opacity(smooth((height - 44.) / (full * 0.42)));
                if !open {
                    ui.disable();
                }
                ui.spacing_mut().item_spacing = if small { vec2(5., 4.) } else { vec2(8., 7.) };
                ui.spacing_mut().button_padding = if small { vec2(7., 4.) } else { vec2(11., 5.) };
                ui.spacing_mut().interact_size.y = 28.;
                self.sequence_header(&mut ui, small);
                ui.separator();
                let p = &mut self.run.sequence;
                let stale = p.stale(&self.work.files);
                motion::reveal(
                    &mut ui,
                    "scene",
                    (
                        p.book.index,
                        p.file_scene.map(|scene| scene as usize),
                        p.view.raw,
                        p.view.previous_inputs,
                    ),
                    |ui| p.timeline(ui, stale),
                );
            });
        true
    }

    fn sequence_header(&mut self, ui: &mut Ui, small: bool) {
        let c = palette(ui.ctx());
        let mut choose = None;
        let mut choose_file = None;
        let mut edit = None;
        let mut run = false;
        let mut go_back = false;
        let mut stop = false;
        let mut toggle_history = false;
        let busy = self.run.job.is_some();
        let running = self.run.sequence.pending.is_some();
        let panel = &self.run.sequence;
        let compact = ui.available_width() < 1080.;
        ui.horizontal(|ui| {
            ui.set_min_height(36.);
            if !small {
                sequence_icon(ui);
                ui.label(txt("连续自测", 17., c.text).strong());
            }
            pill(ui, "不计分", c.accent);
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    if let Some(selected) = panel.file_scene {
                        for (scene, label) in [
                            (files::Scenario::ReadWrite, "读写清单"),
                            (files::Scenario::Corrupt, "损坏保护"),
                        ] {
                            if tab(ui, label, selected == scene) {
                                choose_file = Some(scene);
                            }
                        }
                        if !compact {
                            ui.separator();
                            caption(ui, "临时文件  /  taskflow.json");
                        }
                        return;
                    }
                    if small && panel.custom() {
                        scenario_menu(ui, panel, true, &mut choose);
                    } else {
                        for (index, item) in panel.book.scenarios[..2].iter().enumerate() {
                            if tab(ui, &item.name, index == panel.book.index) {
                                choose = Some(index);
                            }
                        }
                        if panel.book.scenarios.len() > 2 && !small {
                            scenario_menu(ui, panel, false, &mut choose);
                        }
                    }
                    let edit_label = if panel.custom() {
                        "编辑场景"
                    } else {
                        "复制编辑"
                    };
                    if let Some(error) = &panel.book.error {
                        ui.label(txt("场景读取失败", 13., c.red))
                            .on_hover_text(error);
                    } else if compact {
                        ui.menu_button("场景", |ui| {
                            if ui.button(edit_label).clicked() {
                                edit = Some(false);
                                ui.close_menu();
                            }
                            if ui.button("新建场景").clicked() {
                                edit = Some(true);
                                ui.close_menu();
                            }
                            if small && !panel.custom() && panel.book.scenarios.len() > 2 {
                                ui.separator();
                                for (i, scene) in panel.book.scenarios.iter().enumerate().skip(2) {
                                    if ui.button(&scene.name).clicked() {
                                        choose = Some(i);
                                        ui.close_menu();
                                    }
                                }
                            }
                        });
                    } else {
                        if secondary(ui, edit_label).clicked() {
                            edit = Some(false);
                        }
                        if tab(ui, "新建场景", false) {
                            edit = Some(true);
                        }
                    }
                });
            });
            if panel.changed_inputs() {
                let label = if panel.view.previous_inputs {
                    "查看新操作"
                } else {
                    "上次结果"
                };
                toggle_history = tab(ui, label, panel.view.previous_inputs);
            }
            let run_label = if panel.record().is_some() || panel.file_record().is_some() {
                if small {
                    "重新运行"
                } else {
                    "重新运行这组操作"
                }
            } else {
                "运行这组操作"
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tab_hint(ui, "回到代码", false, "收起自测并恢复编辑焦点    F6") {
                    go_back = true;
                }
                if running {
                    let label = if self.run.stopping {
                        "正在停止"
                    } else {
                        "停止自测"
                    };
                    if ui
                        .add_enabled(!self.run.stopping, Button::new(txt(label, 14., c.red)))
                        .clicked()
                    {
                        stop = true;
                    }
                    activity(ui);
                } else {
                    let button = ui.add_enabled_ui(!busy, |ui| primary(ui, run_label));
                    run = button.inner;
                    button
                        .response
                        .on_hover_text(if panel.file_scene.is_some() {
                            "用当前代码在新的临时目录中运行    Ctrl + F6"
                        } else {
                            "用当前代码从初始清单运行    Ctrl + F6"
                        });
                }
            });
        });
        if let Some(i) = choose {
            self.run.sequence.choose(i);
        }
        if let Some(scene) = choose_file {
            self.run.sequence.select_file(scene);
        }
        if let Some(blank) = edit {
            self.edit_scene(blank);
        }
        if toggle_history {
            let p = &mut self.run.sequence;
            p.choose_inputs(!p.view.previous_inputs);
        }
        if go_back {
            self.back_to_code();
        }
        if stop {
            self.stop_job();
        }
        if run {
            self.launch(Action::Sequence);
        }
    }
}

fn scenario_menu(ui: &mut Ui, panel: &Panel, all: bool, choose: &mut Option<usize>) {
    let title = if panel.custom() {
        &panel.current().name
    } else {
        "我的场景"
    };
    ComboBox::from_id_salt("saved-scenes")
        .width(if all { 198. } else { 128. })
        .selected_text(title)
        .truncate()
        .show_ui(ui, |ui| {
            for (index, scene) in
                panel
                    .book
                    .scenarios
                    .iter()
                    .enumerate()
                    .skip(if all { 0 } else { 2 })
            {
                if ui
                    .selectable_label(index == panel.book.index, &scene.name)
                    .clicked()
                {
                    *choose = Some(index);
                }
            }
        });
}

fn sequence_icon(ui: &mut Ui) {
    let c = palette(ui.ctx());
    let (r, _) = ui.allocate_exact_size(vec2(24., 26.), Sense::hover());
    let p = ui.painter();
    for i in 0..3 {
        let a = r.left_center() + vec2(4., 7. * (i as f32 - 1.));
        let ink = if i == 2 { c.blue } else { c.accent };
        p.circle_filled(a, 1.8, ink);
        p.hline(
            a.x + 5. ..=r.right() - if i == 2 { 6. } else { 2. },
            a.y,
            Stroke::new(1.8_f32, ink),
        );
    }
}
