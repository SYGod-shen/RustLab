use super::*;
use crate::case_lab::results::{good, hit_names, issue};

fn badge(status: Status, c: Palette) -> (&'static str, Color32) {
    match status {
        Status::Passed => ("通过", good(c)),
        Status::Failed => ("未通过", c.red),
        Status::Review => ("待复核", c.gold),
        Status::Wrong => ("预期有误", c.gold),
        Status::Problem => ("未验证", c.gold),
        Status::Queued => ("等待中", c.muted),
    }
}
fn matching<'a>(row: Option<&'a Row>, s: &Saved) -> Option<&'a Row> {
    row.filter(|r| r.saved.case == s.case && r.saved.rule == s.rule)
}

// Each segment is a test, in the same order as the visible list. Replaying
// these marks only changes paint and selection, never the Cargo job.
fn result_strip(ui: &mut Ui, rows: &[&Row], selected: Option<KeyId>, at: f64) -> Option<KeyId> {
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
        let (label, color) = badge(row.status(), c);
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
        let active = selected == Some(row.saved.id) || hover == Some(i);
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
        let row = rows[i];
        let clicked = response.clicked();
        response.on_hover_text(format!(
            "{}   ·   {}\n点击定位这条测试",
            row.saved.name,
            badge(row.status(), c).0
        ));
        if clicked {
            return Some(row.saved.id);
        }
    }
    None
}

impl Panel {
    pub(in crate::case_lab) fn batch_output(&mut self, ui: &mut Ui, screen: &Screen<'_>) {
        let c = palette(ui.ctx());
        let b = &self.batch;
        let reference = self.library.batch_phase;
        if b.changed(&self.book.data.saved) || (!reference && b.sources != *screen.files) {
            pill(ui, "上次结果 · 输入或源码已变更", c.gold);
        }
        caption(
            ui,
            if reference {
                "先用参考实现检查预期，样本断言失败表示识别到了差异。"
            } else {
                "只运行预期正确的测试。每条断言都对应下方一个 Cargo 测试名。"
            },
        );
        let mut number = 0;
        for row in &b.rows {
            let target = if reference && row.saved.rule == RULE {
                number += 1;
                Some(number)
            } else if reference {
                None
            } else {
                row.target
            };
            let Some(n) = target else { continue };
            ui.add(
                Label::new(
                    txt(
                        format!(
                            "case_{n:03}    {}    {}",
                            row.saved.name,
                            row.saved.case.assertion()
                        ),
                        13.,
                        c.blue,
                    )
                    .monospace(),
                )
                .wrap(),
            );
        }
        ui.separator();
        let raw = if reference {
            &b.reference_log
        } else {
            &b.personal_log
        };
        if raw.is_empty() {
            caption(
                ui,
                if b.running() {
                    "正在运行…"
                } else {
                    "本轮未执行这一阶段。"
                },
            );
        } else {
            ui.add(
                Label::new(txt(raw, 13., c.text).monospace())
                    .wrap()
                    .selectable(true),
            );
        }
    }

    pub(in crate::case_lab) fn saved(
        &mut self,
        ui: &mut Ui,
        screen: &Screen<'_>,
        click: &mut Click,
    ) {
        let c = palette(ui.ctx());
        if let Some(error) = self.book.error.clone() {
            ui.horizontal(|ui| {
                if secondary(ui, "另存副本").clicked() {
                    self.message = match self.book.save_copy(screen.home) {
                        Ok(()) => "草稿已另存".to_owned(),
                        Err(e) => e.to_string(),
                    };
                }
                let path = self
                    .book
                    .copy
                    .as_ref()
                    .map(|p| format!("   草稿副本  {}", p.display()))
                    .unwrap_or_default();
                let info = format!("{error}{path}");
                ui.add(Label::new(txt(&info, 13., c.gold)).truncate())
                    .on_hover_text(info);
            });
        }
        if self.book.data.saved.is_empty() {
            ui.add_space(10.);
            section(ui, "还没有保存的测试");
            caption(
                ui,
                "在「设计用例」中检验预期，再点「保存用例」。可以从中文标题、制表符或空输入开始。",
            );
            if primary(ui, "去设计用例") {
                self.view = View::Write;
                self.scroll_to_result = Some(false);
            }
            return;
        }
        let items = &self.book.data.saved;
        let counts: [usize; 3] = std::array::from_fn(|index| {
            items.iter().filter(|s| self.library.hits(s)[index]).count()
        });
        let changed = self.batch.changed(items);
        let edited = self.batch.sources != *screen.files;
        let fresh = !changed && !edited && self.batch.completed_at.is_some();
        ui.horizontal(|ui| {
            if tab(
                ui,
                &format!("全部  {}", items.len()),
                self.library.filter.is_none(),
            ) {
                self.library.filter = None;
                self.library.scroll = true;
            }
            for (n, name) in ["A", "B", "C"].iter().enumerate() {
                let selected = self.library.filter == Some(n);
                if tab_hint(
                    ui,
                    &format!("样本 {name}  {}", counts[n]),
                    selected,
                    "只看能识别该样本的已保存用例。运行全部仍按完整列表执行。",
                ) {
                    self.library.filter = (!selected).then_some(n);
                    self.library.scroll = true;
                }
            }
            let number = counts.iter().filter(|&&n| n > 0).count();
            if !screen.narrow {
                caption(ui, format!("已识别 {number} 种错误"));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.batch.completed_at.is_some()
                    && !changed
                    && !edited
                    && motion_enabled(ui.ctx())
                    && !screen.busy
                    && tab_hint(ui, "回放结果", false, "只播放这次批量结果，不执行代码")
                {
                    self.batch.completed_at = Some(ui.input(|i| i.time));
                    self.library.select(self.batch.first_result());
                }
                if screen.batch_diagnostics && tab(ui, "编译诊断", false) {
                    *click = Click::Diagnostics;
                }
                if fresh {
                    let problems: Vec<_> = items
                        .iter()
                        .filter(|s| {
                            self.batch.row(s.id).is_some_and(|r| {
                                matches!(r.status(), Status::Failed | Status::Problem)
                            })
                        })
                        .map(|s| s.id)
                        .collect();
                    if problems.len() > 1
                        && tab_hint(ui, "下一个问题", false, "依次定位未通过或未验证的用例")
                    {
                        let next = problems
                            .iter()
                            .position(|id| Some(*id) == self.library.selected)
                            .map_or(0, |i| (i + 1) % problems.len());
                        self.library.select(Some(problems[next]));
                    }
                }
            });
        });
        let skipped = items.iter().filter(|s| s.rule != RULE).count();
        let mut description = if let Some((reference, n)) = self.batch.progress() {
            if reference {
                format!("正在用参考实现复核 {n} 条预期")
            } else {
                format!("正在测试你的实现，共 {n} 条")
            }
        } else if self.batch.rows.is_empty() {
            if skipped > 0 {
                format!("{skipped} 条规则已变化，待复核项将被跳过。载入编辑后重新检验并保存。")
            } else {
                "点击「运行全部」复核已保存的预期，再按顺序测试你的代码。".into()
            }
        } else if changed || edited {
            format!(
                "上次结果已过期，{}。请重新运行全部。",
                if edited {
                    "代码已改变"
                } else {
                    "测试列表已改变"
                }
            )
        } else {
            let [mut passed, mut failed, mut skip, mut problem] = [0; 4];
            for r in &self.batch.rows {
                match r.status() {
                    Status::Passed => passed += 1,
                    Status::Failed => failed += 1,
                    Status::Review | Status::Wrong => skip += 1,
                    Status::Problem | Status::Queued => problem += 1,
                }
            }
            let mut label =
                format!("通过 {passed}    未通过 {failed}    跳过 {skip}    未验证 {problem}");
            if let Some(selected) = self.batch.only
                && let Some(s) = self.book.data.item(selected)
            {
                label = format!("本轮只测「{}」    {label}", s.name);
            }
            if !self.batch.draft_note.is_empty() {
                label.push_str("    ·    ");
                label.push_str(&self.batch.draft_note);
            }
            label
        };
        if let Some(i) = self.library.filter {
            description = format!(
                "样本 {}  ·  {} 条用例能识别它   |   {description}",
                ["A", "B", "C"][i],
                counts[i]
            );
        }
        let shade = if !self.batch.rows.is_empty() && (changed || edited) {
            c.gold
        } else {
            c.muted
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 18.;
            let width = ui.available_width();
            let strip =
                fresh && self.batch.only.is_none() && self.library.filter.is_none() && width > 600.;
            let span = if strip { width * 0.60 } else { width };
            ui.allocate_ui_with_layout(
                vec2(span, 18.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(Label::new(txt(&description, 13., shade)).truncate())
                        .on_hover_text(&description);
                },
            );
            if strip && let Some(start) = self.batch.completed_at {
                let rows: Vec<_> = items.iter().filter_map(|s| self.batch.row(s.id)).collect();
                if let Some(id) = result_strip(ui, &rows, self.library.selected, start) {
                    self.library.select(Some(id));
                }
            }
        });
        ui.separator();
        let visible: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, s)| self.library.filter.is_none_or(|n| self.library.hits(s)[n]))
            .collect();
        if visible.is_empty() {
            self.library.selected = None;
            caption(
                ui,
                "本轮还没有用例识别这个样本。可以回到「设计用例」尝试新输入，或运行全部以刷新结果。",
            );
            return;
        }
        if !visible
            .iter()
            .any(|(_, s)| Some(s.id) == self.library.selected)
        {
            self.library.selected = Some(visible[0].1.id);
        }
        if let Some(delta) = ui.input_mut(|i| {
            if i.consume_key(Modifiers::ALT, Key::PageDown) {
                Some(1)
            } else if i.consume_key(Modifiers::ALT, Key::PageUp) {
                Some(-1)
            } else {
                None
            }
        }) {
            let index = visible
                .iter()
                .position(|(_, s)| Some(s.id) == self.library.selected)
                .unwrap_or(0);
            let next = index.saturating_add_signed(delta).min(visible.len() - 1);
            self.library.selected = Some(visible[next].1.id);
            self.library.scroll = true;
        }
        let bounds = ui.available_rect_before_wrap();
        let split = bounds.left() + bounds.width() * 0.46;
        ui.painter()
            .vline(split, bounds.y_range(), Stroke::new(1.0_f32, c.line));
        let gap = if screen.narrow { 8. } else { 15. };
        let mut left = ui.new_child(UiBuilder::new().id_salt("saved-list").max_rect(
            Rect::from_min_max(bounds.min, pos2(split - gap, bounds.bottom())),
        ));
        let mut right = ui.new_child(UiBuilder::new().id_salt("saved-detail").max_rect(
            Rect::from_min_max(pos2(split + gap, bounds.top()), bounds.max),
        ));
        let scroll = std::mem::take(&mut self.library.scroll);
        let group = &self.batch;
        let now = ui.input(|i| i.time);
        let animate = motion_enabled(ui.ctx()) && !edited && !changed;
        ScrollArea::vertical()
            .id_salt("saved-order")
            .auto_shrink([false, false])
            .show(&mut left, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                for (n, (index, s)) in visible.iter().enumerate() {
                    let row = matching(group.row(s.id), s);
                    let (label, color) = if s.rule != RULE {
                        badge(Status::Review, c)
                    } else if let Some(r) = row {
                        if edited && r.personal.is_some() {
                            ("上次结果", c.gold)
                        } else {
                            badge(r.status(), c)
                        }
                    } else if group.row(s.id).is_some() {
                        ("已修改", c.gold)
                    } else {
                        ("未运行", c.muted)
                    };
                    let selected = self.library.selected == Some(s.id);
                    let hits = hit_names(self.library.hits(s));
                    let fraction = if animate && let Some(start) = group.completed_at {
                        let delay = n.min(8) as f32 * 0.065;
                        let value = smooth(((now - start) as f32 - delay) / 0.27);
                        if value < 1. {
                            ui.ctx().request_repaint();
                        }
                        value
                    } else {
                        1.
                    };
                    let w = ui.available_width() - 4.;
                    let height = if screen.narrow { 35. } else { 39. };
                    let (rect, response) = ui.allocate_exact_size(vec2(w, height), Sense::click());
                    let response = response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("{}\n{}", s.name, s.case.assertion()));
                    let amount =
                        toggle_amount(ui.ctx(), response.id.with("selected"), selected, 0.18);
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
                        paint.rect_stroke(
                            rect,
                            8.,
                            Stroke::new(1.0_f32, c.blue),
                            StrokeKind::Inside,
                        );
                    }
                    if amount > 0. {
                        paint.rect_filled(
                            Rect::from_min_size(
                                rect.min + vec2(0., 6.),
                                vec2(3., (height - 12.) * amount),
                            ),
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
                    let name_bound =
                        Rect::from_min_max(rect.min + vec2(33., 0.), rect.max - vec2(125., 0.));
                    paint
                        .with_clip_rect(name_bound.intersect(ui.clip_rect()))
                        .text(
                            start + vec2(34., 0.),
                            Align2::LEFT_CENTER,
                            &s.name,
                            FontId::proportional(14.),
                            c.text,
                        );
                    if !hits.is_empty() {
                        paint.text(
                            rect.right_center() - vec2(78., 0.),
                            Align2::RIGHT_CENTER,
                            hits,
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
                    if response.clicked() {
                        self.library.selected = Some(s.id);
                        self.message.clear();
                    }
                    if scroll && selected {
                        response.scroll_to_me(Some(Align::Center));
                    }
                }
            });
        if let Some(item) = self.library.selected.and_then(|id| self.book.data.item(id)) {
            let row = matching(group.row(item.id), item);
            motion::reveal(&mut right, "test-detail", item.id, |ui| {
                ScrollArea::vertical()
                    .id_salt(("saved-one", item.id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 5.);
                        ui.horizontal(|ui| {
                            ui.label(txt(&item.name, 15., c.text).strong());
                            if item.rule != RULE {
                                pill(ui, "待复核", c.gold);
                            }
                        });
                        ui.add(
                            Label::new(txt(item.case.assertion(), 14., c.blue).monospace())
                                .wrap()
                                .selectable(true),
                        );
                        if item.rule != RULE {
                            caption(ui, "跳过此条。规则版本已变化，请载入后重新检验并保存。");
                            return;
                        }
                        let observed = self.library.proof(item);
                        if let Some(compare) = observed {
                            let hits = hit_names(compare.hits());
                            caption(
                                ui,
                                if hits.is_empty() {
                                    "三种样本都符合预期".into()
                                } else {
                                    format!("识别样本  {hits}")
                                },
                            );
                        }
                        if let Some(r) = row {
                            if edited && r.personal.is_some() {
                                ui.label(txt("源码已改变，下方是上次结果", 13., c.gold));
                            }
                            match r.personal.or(r.checked) {
                                Some(Outcome::Personal(actual)) => {
                                    let pass = actual == item.case.expected;
                                    let (label, color) = badge(r.status(), c);
                                    ui.label(
                                        txt(
                                            format!(
                                                "我的实现  ·  {label}     预期 {}   实际 {actual}",
                                                item.case.expected
                                            ),
                                            14.,
                                            color,
                                        )
                                        .strong(),
                                    );
                                    if !pass {
                                        caption(ui, "回到代码修复 matches，再按 F8 重测。");
                                    }
                                }
                                Some(Outcome::WrongExpectation(actual)) => {
                                    ui.label(txt(
                                        format!(
                                            "已跳过。参考返回 {actual}，与预期不符。请载入修正。"
                                        ),
                                        13.,
                                        c.gold,
                                    ));
                                }
                                Some(Outcome::Compared { .. }) | None => {
                                    caption(ui, "等待本轮测试。")
                                }
                                Some(other) => {
                                    ui.label(txt(issue(other), 13., c.gold));
                                }
                            }
                        } else if group.row(item.id).is_some() {
                            caption(ui, "输入已修改，旧结果已过期。");
                        } else if observed.is_none() {
                            caption(ui, "重开后请运行全部，重新检验样本和自己的代码。");
                        } else {
                            caption(ui, "点击「运行全部」测试当前实现。");
                        }
                    });
            });
        }
    }
}
