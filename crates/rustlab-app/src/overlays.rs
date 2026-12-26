use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum NoticeKind {
    Success,
    Stopped,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Dialog {
    Shortcuts,
    Commands,
    Reset,
    Restore(i64),
    Sequence,
    Regression,
}

#[derive(Clone, Copy)]
struct VisibleDialog {
    kind: Dialog,
    opened: f64,
    closing: Option<(f64, f32)>,
    return_focus: Option<Id>,
}

pub(super) fn cancel_closing_dialog(ctx: &Context) {
    ctx.data_mut(|d| {
        let id = Id::new("rustlab-dialog");
        if d.get_temp::<VisibleDialog>(id)
            .is_some_and(|visible| visible.closing.is_some())
        {
            d.remove::<VisibleDialog>(id);
        }
    });
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Completion {
    stage: usize,
    count: usize,
    repeated: bool,
}

impl App {
    /// A real modal keeps keyboard shortcuts and pointer events out of the editor.
    pub(super) fn show_dialog(&mut self, ctx: &Context) {
        let colors = palette(ctx);
        let state_id = Id::new("rustlab-dialog");
        let now = ctx.input(|i| i.time);
        let previous = ctx.data(|d| d.get_temp::<VisibleDialog>(state_id));
        let visible = match (self.dialog, previous) {
            (Some(kind), Some(last)) if kind == last.kind && last.closing.is_none() => last,
            (Some(kind), _) => VisibleDialog {
                kind,
                opened: now,
                closing: None,
                return_focus: ctx.memory(|m| m.focused()),
            },
            (None, Some(last))
                if motion_enabled(ctx)
                    && last
                        .closing
                        .is_some_and(|(at, _)| now - at < timing::DISMISS) =>
            {
                last
            }
            (None, _) => {
                if let Some(last) = previous {
                    ctx.data_mut(|d| d.remove::<VisibleDialog>(state_id));
                    if let Some(id) = last.return_focus {
                        ctx.memory_mut(|m| m.request_focus(id));
                        ctx.request_repaint();
                    }
                }
                return;
            }
        };
        let closing = visible.closing.is_some();
        let opacity = if !motion_enabled(ctx) || self.screenshot.is_some() {
            1.
        } else if let Some((t, level)) = visible.closing {
            level * (1. - smooth(((now - t) / timing::DISMISS) as f32))
        } else {
            1. - (1. - ((now - visible.opened) as f32 / timing::DIALOG).min(1.)).powi(3)
        };
        if opacity < 1. || closing {
            ctx.request_repaint();
        }
        let id = state_id.with(match visible.kind {
            Dialog::Shortcuts => "help",
            Dialog::Commands => "commands",
            Dialog::Sequence => "sequence-editor",
            Dialog::Regression => "regression-editor",
            _ => "confirm",
        });
        let mut dismiss = visible.kind == Dialog::Shortcuts
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1));
        let mut confirm = false;
        let mut picked = None;
        if visible.kind == Dialog::Commands
            && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::P))
        {
            dismiss = true;
        }
        let response = Modal::new(id)
            .area(Modal::default_area(id).default_height(520.).fade_in(false))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha(if colors.light {88} else {146}).gamma_multiply(opacity))
            .show(ctx, |ui| {
                let span = motion::PaintSpan::inside(ui);
                card(ui).inner_margin(22).show(ui, |ui| {
                    let width = match visible.kind {
                        Dialog::Commands => 566.,
                        Dialog::Sequence => 580.,
                        Dialog::Regression => 808.,
                        _ => 442.,
                    };
                    ui.set_width((ctx.screen_rect().width() - 100.).clamp(260., width));
                    match visible.kind {
                        Dialog::Commands => {
                            picked = self.command_menu(ui, closing);
                        }
                        Dialog::Shortcuts => {
                            dismiss |= shortcuts(ui, self.has_sequence(), self.has_case_lab(), self.has_regressions());
                        }
                        Dialog::Sequence => dismiss |= self.scene_editor(ui, closing),
                        Dialog::Regression => dismiss |= self.regression_editor(ui, closing),
                        Dialog::Reset | Dialog::Restore(_) => {
                            let reset = visible.kind == Dialog::Reset;
                            section(ui, if reset { "重置当前代码？" } else { "恢复这个快照？" });
                            if let Dialog::Restore(id) = visible.kind
                                && let Some((_, label)) = self.snapshots.iter().find(|(key, _)| *key == id) {
                                    ui.label(txt(label, 14., colors.accent));
                                }
                            ui.label(txt("当前项目文件将被替换。RustLab 会先保存一份快照，你可以在「我的项目」中恢复。", 14., colors.muted));
                            ui.add_space(9.);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                confirm = primary(ui, if reset { "备份并重置" } else { "备份并恢复" });
                                dismiss = ui.button("取消").clicked();
                            });
                        }
                    }
                });
                span.dialog(ctx,ctx.screen_rect().center(),opacity);
            });
        let mut state = visible;
        if !closing && (dismiss || confirm || picked.is_some() || response.should_close()) {
            if confirm {
                state.return_focus = None;
                let snapshot = match visible.kind {
                    Dialog::Restore(id) => Some(id),
                    _ => None,
                };
                self.nav.send(Intent::Restore(snapshot));
            }
            state.closing = Some((now, opacity));
            self.dialog = None;
            if let Some(command) = picked {
                if command.navigates() {
                    state.return_focus = None;
                }
                self.execute_command(ctx, command);
            }
            ctx.request_repaint();
        }
        ctx.data_mut(|d| d.insert_temp(state_id, state));
    }

    pub(super) fn celebrate(&mut self, repeated: bool) {
        let stage = self.state.current / 10;
        let count = (stage * 10..stage * 10 + 10)
            .filter(|i| self.prog(*i).passed)
            .count();
        self.toast(if repeated {
            "再次通过，已保存项目快照"
        } else if self.total() == self.lessons.len() {
            "全部课程已通过，毕业项目已保存"
        } else if count == 10 {
            "本阶段全部通过，已保存项目快照"
        } else {
            "本节练习通过，已保存项目快照"
        });
        self.completion = Some(Completion {
            stage,
            count,
            repeated,
        });
    }

    pub(super) fn show_notice(&mut self, ctx: &Context) {
        let colors = palette(ctx);
        if self.notice.is_empty() || self.dialog.is_some() {
            return;
        }
        let now = ctx.input(|i| i.time);
        let age = (now - *self.notice_at.get_or_insert(now)).max(0.) as f32;
        let duration = if self.notice_kind == NoticeKind::Error {
            7.
        } else if self.completion.is_some() {
            4.2
        } else {
            3.2
        };
        if age >= duration {
            self.notice.clear();
            self.completion = None;
            return;
        }
        let animated = motion_enabled(ctx) && self.screenshot.is_none();
        let remaining = duration - age;
        let enter = if self.notice_kind == NoticeKind::Error {
            timing::ERROR
        } else {
            0.14
        };
        let visibility = if animated {
            smooth(age / enter) * smooth(remaining / timing::DIALOG)
        } else {
            1.
        };
        let mark = if animated {
            smooth((age - 0.055) / 0.24)
        } else {
            1.
        };
        let progress = if animated && self.completion.is_some() {
            smooth(age / timing::COMPLETE)
        } else {
            1.
        };
        if visibility < 1. || mark < 1. || progress < 1. {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs_f32(if animated {
                (remaining - timing::DIALOG).max(0.)
            } else {
                remaining
            }));
        }
        let color = match self.notice_kind {
            NoticeKind::Success => colors.accent,
            NoticeKind::Stopped => colors.muted,
            NoticeKind::Error => colors.red,
        };
        let mut dismiss = false;
        let rise = (1. - visibility) * 8.;
        let (anchor, offset, width) = if let Some(rect) = self.editor_area
            && self.completion.is_some()
        {
            let offset =
                rect.right_bottom() - ctx.screen_rect().right_bottom() - vec2(14., 14. - rise);
            (
                Align2::RIGHT_BOTTOM,
                offset,
                (rect.width() - 58.).clamp(262., 340.),
            )
        } else {
            (Align2::CENTER_BOTTOM, vec2(0., -43. + rise), 340.)
        };
        Area::new(Id::new((
            "toast",
            self.completion.is_some(),
            self.notice_kind,
        )))
        .order(Order::Foreground)
        .movable(false)
        .fade_in(false)
        .anchor(anchor, offset)
        .show(ctx, |ui| {
            ui.multiply_opacity(visibility);
            let max_width = (ctx.screen_rect().width() - 140.).clamp(240., 590.);
            let border = if self.notice_kind == NoticeKind::Stopped {
                0.28
            } else {
                0.6
            };
            card(ui)
                .stroke(Stroke::new(1.0_f32, blend(colors.line, color, border)))
                .inner_margin(Margin {
                    left: 14,
                    right: 9,
                    top: 9,
                    bottom: 9,
                })
                .show(ui, |ui| {
                    let fixed = self.completion.map(|_| width.min(max_width));
                    let row_width = fixed.unwrap_or(max_width);
                    // Measure once, then align all three elements to the same
                    // centre, including when wrapping a long diagnostic.
                    const ICON: f32 = 22.;
                    const CLOSE: f32 = 28.;
                    const GAP: f32 = 9.;
                    const RESERVED: f32 = ICON + CLOSE + 2. * GAP;
                    let text = ui.painter().layout(
                        self.notice.clone(),
                        FontId::proportional(14.),
                        colors.text,
                        row_width - RESERVED,
                    );
                    let size = vec2(
                        fixed.unwrap_or(text.size().x + RESERVED),
                        text.size().y.max(CLOSE),
                    );
                    ui.set_width(size.x);
                    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
                    status_mark(
                        ui,
                        row.left_center() + vec2(ICON / 2., 0.),
                        self.notice_kind,
                        mark,
                        color,
                    );
                    let text_rect = Align2::LEFT_CENTER
                        .anchor_size(row.left_center() + vec2(ICON + GAP, 0.), text.size());
                    ui.put(text_rect, Label::new(text).selectable(true));
                    let close =
                        Align2::RIGHT_CENTER.anchor_size(row.right_center(), Vec2::splat(CLOSE));
                    dismiss = close_notice(ui, close, colors);
                    if let Some(completed) = self.completion {
                        completed.draw(ui, progress, colors);
                    }
                });
        });
        if dismiss {
            self.notice.clear();
            self.completion = None;
        }
    }
}

impl Completion {
    fn draw(self, ui: &mut Ui, t: f32, colors: Palette) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
        let p = ui.painter();
        p.text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            format!("阶段 {:02}", self.stage + 1),
            FontId::proportional(13.),
            colors.muted,
        );
        p.text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            format!("{} / 10", self.count),
            FontId::monospace(13.),
            colors.accent,
        );
        let w = (rect.width() - 139.) / 10.;
        for n in 0..10 {
            let amount = if n >= self.count {
                0.
            } else if n + 1 == self.count && !self.repeated {
                t
            } else {
                1.
            };
            let size = vec2(w - 3., 6.);
            let r = Rect::from_min_size(rect.left_center() + vec2(72. + n as f32 * w, -3.), size);
            p.rect_filled(r, 3., colors.line);
            if amount > 0. {
                let mut fill = r;
                fill.set_width(r.width() * amount);
                p.rect_filled(fill, 3., colors.accent);
            }
        }
    }
}

/// On Windows, preedit, candidate selection and commit can arrive on separate frames.
pub(super) fn composing(ui: &Ui, id: Id, composing: &mut bool) -> bool {
    let active = ui.memory(|m| m.has_focus(id));
    let handled = ui.input_mut(|i| {
        let mut handled = *composing;
        for event in &i.events {
            if let Event::Ime(ime) = event {
                handled = true;
                match ime {
                    ImeEvent::Preedit(text) => *composing = !text.is_empty(),
                    ImeEvent::Disabled | ImeEvent::Commit(_) => *composing = false,
                    ImeEvent::Enabled => {}
                }
            }
        }
        if handled && active {
            i.consume_key(Modifiers::NONE, Key::Enter);
            i.consume_key(Modifiers::NONE, Key::Escape);
        }
        handled
    });
    if !active {
        *composing = false;
    }
    handled
}

fn close_notice(ui: &mut Ui, rect: Rect, colors: Palette) -> bool {
    let response = ui.interact(rect, Id::new("dismiss-notice"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "关闭提示"));
    let hover = hover_amount(&response);
    let p = ui.painter();
    p.rect_filled(rect, 7., colors.raised.gamma_multiply(hover));
    if response.has_focus() {
        p.rect_stroke(
            rect,
            7.,
            Stroke::new(1.0_f32, colors.accent),
            StrokeKind::Inside,
        );
    }
    let center = rect.center();
    let stroke = Stroke::new(1.6_f32, blend(colors.muted, colors.text, hover));
    for delta in [vec2(4., 4.), vec2(4., -4.)] {
        p.line_segment([center - delta, center + delta], stroke);
    }
    response
        .on_hover_text("关闭提示")
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}

fn status_mark(ui: &Ui, center: Pos2, kind: NoticeKind, amount: f32, color: Color32) {
    let p = ui.painter();
    let stroke = Stroke::new(1.9_f32, color);
    p.circle_filled(center, 9. + 2. * amount, color.gamma_multiply(0.14));
    if kind == NoticeKind::Stopped {
        p.rect_filled(
            Rect::from_center_size(center, Vec2::splat(7. + 2. * amount)),
            2.,
            color,
        );
    } else if kind == NoticeKind::Error {
        p.line_segment([center - vec2(0., 5.), center + vec2(0., 1.)], stroke);
        p.circle_filled(center + vec2(0., 4.), 1.25, color);
    } else {
        let a = center + vec2(-5., 0.);
        let b = center + vec2(-1.5, 3.5);
        let c = center + vec2(5., -4.);
        if amount > 0. {
            p.line_segment([a, a.lerp(b, (amount * 3.).min(1.))], stroke);
        }
        if amount > 1. / 3. {
            p.line_segment([b, b.lerp(c, amount * 1.5 - 0.5)], stroke);
        }
    }
}

fn shortcuts(ui: &mut Ui, sequence: bool, case_lab: bool, regression: bool) -> bool {
    const REGRESSION: &[(&str, &str)] = &[
        ("保存为回归测试 / 我的测试", "Alt + F8 / Shift + F8"),
        ("只测选中 / 运行全部", "Ctrl + Shift + F6 / F8"),
        ("回归测试 · 上一条 / 下一条", "Alt + Shift + Page Up / Down"),
    ];
    const PERSONAL: &[(&str, &str)] = &[
        ("写测试开关 / 检验用例", "F6 / Ctrl + F6"),
        ("我的测试", "Shift + F8"),
        ("测我的代码 / 只测选中", "Ctrl + Shift + F6"),
        ("运行全部已保存的个人测试", "F8"),
        ("我的测试 · 上一条 / 下一条", "Alt + Page Up / Down"),
    ];
    const SEQUENCE: &[(&str, &str)] = &[
        ("连续自测开关 / 运行", "F6 / Ctrl + F6"),
        ("自测上一步 / 下一步", "Alt + Page Up / Down"),
    ];
    const GENERAL: &[(&str, &str)] = &[
        ("命令面板", "Ctrl + Shift + P"),
        ("搜索课程", "Ctrl + K"),
        ("切换匹配项并打开", "↑  ↓    Enter"),
        ("后退 / 前进", "Alt + ←  /  →"),
        ("缩小 / 放大 / 恢复默认", "Ctrl + −  /  +  /  0"),
        ("保存代码和笔记", "Ctrl + S"),
        ("运行代码", "Ctrl + Enter"),
        ("切换讲解面板", "Ctrl + B"),
        ("展开或收起控制台", "Ctrl + J"),
        ("实验室播放、暂停和分步", "空格   /   ←  →"),
        ("代码补全", "F2  /  Ctrl + 空格"),
    ];
    const EDITOR: &[(&str, &str)] = &[
        ("查找 / 替换 / 转到行", "Ctrl + F / H / G"),
        ("上一个 / 下一个匹配", "Shift + F3 / F3"),
        ("选中下一个 / 全部相同项", "Ctrl + D / Ctrl + Shift + L"),
        ("上下添加光标", "Ctrl + Alt + ↑ / ↓"),
        ("增减光标 / 退出多光标", "Alt + 单击 / Esc"),
        ("缩进 / 反缩进 / 切换注释", "Tab / Shift + Tab / Ctrl + /"),
        ("折叠或展开 / 全部展开", "Ctrl + Shift + [ / ]"),
        ("撤销 / 重做", "Ctrl + Z / Y"),
        ("补全 / 参数提示", "F2 / Ctrl + Shift + 空格"),
        ("格式化项目", "Alt + Shift + F"),
        ("对比版本 / 下一处差异", "Ctrl + Shift + D / F7"),
    ];
    let id = ui.id().with("help-page");
    let mut editor = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let mut dismiss = false;
    let colors = palette(ui.ctx());
    ui.horizontal(|ui| {
        section(ui, "键盘快捷键");
        if tab(ui, "常用", !editor) {
            editor = false;
        }
        if tab(ui, "编辑器", editor) {
            editor = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            dismiss = secondary(ui, "关闭  Esc").clicked();
        });
    });
    ui.data_mut(|d| d.insert_temp(id, editor));
    ui.separator();
    let compact = ui.ctx().screen_rect().height() < 610.;
    let draw = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = if compact { 3. } else { 6. };
        if compact {
            ui.spacing_mut().interact_size.y = 25.;
        }
        let extras = if sequence && !editor {
            SEQUENCE
        } else if case_lab && !editor {
            PERSONAL
        } else {
            &[]
        };
        let rows = if editor { EDITOR } else { GENERAL };
        let tests = if regression && !editor {
            REGRESSION
        } else {
            &[]
        };
        for &(label, shortcut) in rows.iter().chain(extras).chain(tests) {
            ui.horizontal(|ui| {
                ui.label(txt(label, 14., colors.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    pill(ui, shortcut, colors.accent);
                });
            });
        }
    };
    motion::reveal(ui, "shortcuts-page", editor, |ui| {
        if ui.ctx().screen_rect().height()
            < if regression {
                730.
            } else if sequence || case_lab {
                580.
            } else {
                440.
            }
        {
            ScrollArea::vertical()
                .max_height((ui.ctx().screen_rect().height() - 132.).max(125.))
                .show(ui, draw);
        } else {
            draw(ui);
        }
    });
    dismiss
}
