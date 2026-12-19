use super::*;
use egui::text::{CCursor, CCursorRange};

#[derive(Clone, Copy, PartialEq)]
enum SearchKey {
    Previous,
    Next,
    Open,
}

pub(super) fn index(lessons: &[Lesson]) -> Vec<String> {
    lessons
        .iter()
        .enumerate()
        .map(|(i, lesson)| {
            format!(
                "{} {} {} {} {} {}",
                lesson.id(),
                STAGES[i / 10],
                lesson.title,
                lesson.goal,
                lesson.explanation,
                lesson.example
            )
            .to_lowercase()
        })
        .collect()
}

impl App {
    pub(super) fn catalogue(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        ui.set_width(ui.available_width() - 12.);
        let ime_frame = self.dialog.is_none()
            && composing(ui, Id::new("search"), &mut self.nav.search_composing);
        // egui surrenders focus at the start of an Escape frame. Handle it
        // before drawing the field so the first press clears, the second blurs.
        if !self.search.is_empty()
            && self.dialog.is_none()
            && !ui.memory(|m| m.any_popup_open() || m.top_modal_layer().is_some())
            && !ime_frame
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.search.clear();
            self.nav.reset_results();
            self.nav.focus_search = true;
        }
        let mut key = None;
        ui.horizontal(|ui| {
            ui.label(txt("课程中心", 27., colors.text).strong());
            pill(ui, &format!("{} 节课", self.lessons.len()), colors.accent);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let focus = self.dialog.is_none()
                    && ui.memory(|m| m.top_modal_layer().is_none())
                    && std::mem::take(&mut self.nav.focus_search);
                let changed;
                (key, changed) = search_field(
                    ui,
                    &mut self.search,
                    focus,
                    ime_frame || self.dialog.is_some(),
                );
                if changed {
                    self.nav.reset_results();
                }
            });
        });
        if !self.search.trim().is_empty() && ui.memory(|m| m.has_focus(Id::new("search"))) {
            caption(ui, "↑ ↓  选择课程      Enter  打开      Esc  清空搜索");
        } else {
            caption(ui, "TaskFlow 实战    ·    从命令行清单到可部署的 Rust 服务");
        }
        ui.add_space(9.);
        if ui.available_width() < 825. {
            if self.search.trim().is_empty() {
                let previous = self.stage;
                ComboBox::from_id_salt("compact-stage")
                    .width(ui.available_width())
                    .show_index(ui, &mut self.stage, STAGES.len(), |i| {
                        format!("{:02}     {}", i + 1, STAGES[i])
                    });
                if previous != self.stage {
                    self.nav.reset_results();
                }
            }
            self.results(ui, key);
            return;
        }
        ui.horizontal_top(|ui| {
            let width = (ui.available_width() * 0.22).clamp(226., 250.);
            ui.allocate_ui_with_layout(
                vec2(width, ui.available_height()),
                Layout::top_down(Align::Min),
                |ui| {
                    ScrollArea::vertical()
                        .id_salt("stage-index")
                        .auto_shrink([false, true])
                        .show(ui, |ui| self.stage_index(ui));
                },
            );
            ui.add_space(8.);
            ui.vertical(|ui| self.results(ui, key));
        });
    }

    fn stage_index(&mut self, ui: &mut Ui) {
        let colors = palette(ui.ctx());
        card(ui).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.;
            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 39.), Sense::hover());
            let p = ui.painter();
            p.text(
                head.left_center() + vec2(12., 0.),
                Align2::LEFT_CENTER,
                "学习阶段",
                FontId::proportional(15.),
                colors.text,
            );
            p.text(
                head.right_center() - vec2(12., 0.),
                Align2::RIGHT_CENTER,
                format!("共 {} 个", STAGES.len()),
                FontId::proportional(12.),
                colors.muted,
            );
            for (i, title) in STAGES.iter().enumerate() {
                let (r, hit) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
                let selected = self.search.trim().is_empty() && self.stage == i;
                let hover = hover_amount(&hit);
                let t = animate_value(
                    ui.ctx(),
                    hit.id.with("selection"),
                    if selected { 1. } else { 0. },
                    0.16,
                );
                let p = ui.painter();
                p.rect_filled(
                    r,
                    8.,
                    blend(
                        blend(colors.panel, colors.raised, hover),
                        colors.selected,
                        t,
                    ),
                );
                let number = r.left_center() + vec2(22., 0.);
                p.text(
                    number,
                    Align2::CENTER_CENTER,
                    format!("{:02}", i + 1),
                    FontId::monospace(13.),
                    blend(colors.muted, colors.accent, t),
                );
                p.text(
                    number + vec2(20., 0.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(14.),
                    blend(colors.muted, colors.text, t.max(hover)),
                );
                hit.widget_info(|| {
                    WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, *title)
                });
                if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.stage = i;
                    self.search.clear();
                    self.nav.reset_results();
                }
            }
        });
    }

    fn results(&mut self, ui: &mut Ui, key: Option<SearchKey>) {
        let colors = palette(ui.ctx());
        ui.set_width(ui.available_width());
        let query = self.search.trim().to_lowercase();
        let ids: Vec<_> = if query.is_empty() {
            let start = self.stage * 10;
            let passed = (start..start + 10).filter(|i| self.prog(*i).passed).count();
            ui.horizontal(|ui| {
                section(ui, MILESTONES[self.stage]);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    caption(ui, format!("已通过 {passed} / 10 节"));
                });
            });
            bar(ui, passed as f32 / 10., colors.accent);
            (start..start + 10).collect()
        } else {
            // Prepared once at startup, so a running transition does not clone
            // and lowercase the entire course on every animation frame.
            let matches: Vec<_> = self
                .search_index
                .iter()
                .enumerate()
                .filter_map(|(index, text)| text.contains(&query).then_some(index))
                .collect();
            section(ui, &format!("找到 {} 节课", matches.len()));
            if matches.is_empty() {
                card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        empty_icon(ui, true);
                        section(ui, "没有找到匹配的课程");
                        caption(
                            ui,
                            "试试课程编号、知识点或代码片段，例如 01-01 或 println!。",
                        );
                        if tab(ui, "返回阶段课程", true) {
                            self.search.clear();
                            self.nav.reset_results();
                        }
                        ui.add_space(14.);
                    });
                });
            }
            matches
        };
        if !ids.is_empty() {
            let selected = ids
                .iter()
                .position(|i| Some(*i) == self.nav.selected_result);
            if !query.is_empty() && selected.is_none() {
                self.nav.selected_result = Some(ids[0]);
            }
            match key {
                Some(SearchKey::Previous | SearchKey::Next) => {
                    let first = usize::from(!query.is_empty());
                    let position = if key == Some(SearchKey::Next) {
                        selected.map_or(first, |i| i + 1).min(ids.len() - 1)
                    } else {
                        selected.unwrap_or(0).saturating_sub(1)
                    };
                    self.nav.selected_result = Some(ids[position]);
                    self.nav.reveal_result = true;
                }
                Some(SearchKey::Open) => {
                    self.nav.send(Intent::Open(ids[selected.unwrap_or(0)]));
                }
                _ => {}
            }
        }
        ui.add_space(4.);
        // Do not animate each keystroke. The list changes in place while typing.
        self.scrolling_lessons(ui, &ids);
    }

    fn scrolling_lessons(&mut self, ui: &mut Ui, ids: &[usize]) {
        let mut scroll = ScrollArea::vertical()
            .id_salt(("lesson-results", self.page as u8))
            .auto_shrink([false, true]);
        if std::mem::take(&mut self.nav.reset_list) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            ui.spacing_mut().scroll.floating = true;
            self.lesson_rows(ui, ids);
        });
        self.nav.reveal_result = false;
    }

    pub(super) fn review(&mut self, ui: &mut Ui) {
        ui.set_width(ui.available_width() - 12.);
        heading(
            ui,
            "复习中心",
            "连续两次验收遇到问题的课程会加入错题本，通过后自动移出。",
        );
        self.practice_offer(ui, false);
        let filters = ["全部记录", "错题本", "已收藏", "学习笔记", "最近学习"];
        ui.horizontal_wrapped(|ui| {
            for (i, title) in filters.iter().enumerate() {
                if tab(ui, title, self.filter == i as u8) {
                    self.filter = i as u8;
                    self.nav.reset_results();
                }
            }
        });
        ui.add_space(5.);
        let ids: Vec<_> = if self.filter == 4 {
            self.state
                .recent
                .iter()
                .copied()
                .filter(|i| *i < self.lessons.len())
                .collect()
        } else {
            (0..self.lessons.len())
                .filter(|i| {
                    let p = self.prog(*i);
                    match self.filter {
                        1 => p.review(),
                        2 => p.bookmarked,
                        3 => !p.note.trim().is_empty(),
                        _ => p.visited,
                    }
                })
                .collect()
        };
        if ids.is_empty() {
            let empty = match self.filter {
                1 => "目前没有需要重做的练习。",
                2 => "在工作台收藏课程后，就能在这里找到它。",
                3 => "在工作台记下的笔记会按课程整理在这里。",
                _ => "打开一节课后，就可以在这里继续学习。",
            };
            card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    empty_icon(ui, false);
                    section(
                        ui,
                        [
                            "还没有学习记录",
                            "暂无错题",
                            "还没有收藏",
                            "还没有笔记",
                            "暂无最近学习",
                        ][self.filter as usize],
                    );
                    caption(ui, empty);
                    ui.add_space(8.);
                    if primary(ui, "浏览课程") {
                        self.nav.send(Intent::Stage(self.stage));
                    }
                    ui.add_space(26.);
                });
            });
        } else {
            self.scrolling_lessons(ui, &ids);
        }
    }

    pub(super) fn lesson_rows(&mut self, ui: &mut Ui, ids: &[usize]) {
        let colors = palette(ui.ctx());
        if ids.is_empty() {
            return;
        }
        let review = self.page == Page::Review;
        let course = self.page == Page::Course;
        let mut entrance = motion::ListEntrance::new(
            ui,
            self.motion.entered,
            if review {
                usize::from(self.filter)
            } else {
                self.stage
            },
            self.screenshot.is_none()
                && !self.nav.reveal_result
                && (!course || self.search.trim().is_empty()),
        );
        let mut open = None;
        card(ui).inner_margin(5).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            for (index, &i) in ids.iter().enumerate() {
                let lesson = &self.lessons[i];
                let (_, r) = ui.allocate_space(vec2(ui.available_width(), 60.));
                let selected = course && self.nav.selected_result == Some(i);
                if selected && self.nav.reveal_result {
                    ui.scroll_to_rect(r.expand(4.), None);
                }
                if !ui.is_rect_visible(r) && !review {
                    continue;
                }
                let progress = self.prog(i);
                let span = if ui.is_rect_visible(r) {
                    entrance.start(ui)
                } else {
                    None
                };
                if ui.is_rect_visible(r) {
                    let hit = ui.interact(r, ui.make_persistent_id(("lesson", i)), Sense::click());
                    if lesson_row(ui, hit, lesson, &progress, selected) {
                        open = Some(i);
                    }
                }
                if review && !progress.note.trim().is_empty() {
                    Frame::new()
                        .inner_margin(Margin {
                            left: 78,
                            right: 24,
                            top: 0,
                            bottom: 14,
                        })
                        .show(ui, |ui| {
                            ui.add(
                                Label::new(txt(progress.note, 14., colors.accent))
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                }
                if index + 1 < ids.len() {
                    let y = ui.cursor().top();
                    let inset = r.shrink(14.);
                    ui.painter()
                        .hline(inset.x_range(), y, Stroke::new(1.0_f32, colors.line));
                }
                entrance.finish(ui, span);
            }
        });
        if let Some(i) = open {
            if course {
                self.nav.selected_result = Some(i);
            }
            self.nav.send(Intent::Open(i));
        }
    }
}

fn empty_icon(ui: &mut Ui, search: bool) {
    let colors = palette(ui.ctx());
    ui.add_space(12.);
    let (r, _) = ui.allocate_exact_size(vec2(70., 62.), Sense::hover());
    let p = ui.painter();
    let center = r.center();
    p.circle_filled(center, 28., colors.selected);
    let stroke = Stroke::new(2.0_f32, colors.accent);
    if search {
        p.circle_stroke(center - Vec2::splat(3.), 10., stroke);
        p.line_segment(
            [center + Vec2::splat(4.), center + Vec2::splat(12.)],
            stroke,
        );
        p.hline(center.x - 7. ..=center.x + 1., center.y - 3., stroke);
    } else {
        p.rect_stroke(
            Rect::from_center_size(center, vec2(21., 26.)),
            4.,
            stroke,
            StrokeKind::Middle,
        );
        p.hline(center.x - 5. ..=center.x + 5., center.y - 5., stroke);
        p.hline(center.x - 5. ..=center.x + 2., center.y + 2., stroke);
    }
}

fn search_field(
    ui: &mut Ui,
    search: &mut String,
    focus: bool,
    ime_frame: bool,
) -> (Option<SearchKey>, bool) {
    let colors = palette(ui.ctx());
    let id = Id::new("search");
    if focus {
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(search.chars().count()),
        )));
        state.store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }
    let key = if !ime_frame && ui.memory(|m| m.has_focus(id) && m.top_modal_layer().is_none()) {
        ui.input_mut(|i| {
            [
                (Key::ArrowUp, SearchKey::Previous),
                (Key::ArrowDown, SearchKey::Next),
                (Key::Enter, SearchKey::Open),
            ]
            .into_iter()
            .find_map(|(key, action)| i.consume_key(Modifiers::NONE, key).then_some(action))
        })
    } else {
        None
    };
    let response = ui.add(
        TextEdit::singleline(search)
            .id(id)
            .desired_width(242.)
            .background_color(colors.panel)
            .hint_text(txt("搜索知识点、课程或代码…", 14., colors.muted))
            .margin(Margin::symmetric(36, 10)),
    );
    let mut changed = response.changed();
    let p = ui.painter();
    let c = response.rect.left_center() - vec2(18., 1.);
    let focus_t = toggle_amount(ui.ctx(), id.with("focused"), response.has_focus(), 0.14);
    let stroke = Stroke::new(1.6_f32, blend(colors.muted, colors.accent, focus_t));
    p.circle_stroke(c, 5.5, stroke);
    p.line_segment([c + vec2(4., 4.), c + vec2(8., 8.)], stroke);
    if !search.is_empty() {
        let center = response.rect.right_center() + vec2(18., 0.);
        let clear = ui.interact(
            Rect::from_center_size(center, Vec2::splat(26.)),
            response.id.with("clear"),
            Sense::click(),
        );
        let hover = hover_amount(&clear);
        p.circle_filled(center, 11., colors.line.gamma_multiply(hover));
        p.text(
            center,
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(21.),
            blend(colors.muted, colors.text, hover),
        );
        if clear
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("清空搜索")
            .clicked()
        {
            search.clear();
            changed = true;
            response.request_focus();
        }
    }
    (key, changed)
}

fn lesson_row(
    ui: &Ui,
    hit: Response,
    lesson: &Lesson,
    progress: &Progress,
    selected: bool,
) -> bool {
    let colors = palette(ui.ctx());
    let p = ui.painter();
    let r = hit.rect;
    let hover = hover_amount(&hit);
    let status = if progress.review() {
        colors.gold
    } else if progress.passed {
        colors.accent
    } else if progress.visited {
        colors.blue
    } else {
        colors.muted
    };
    let active = toggle_amount(ui.ctx(), hit.id.with("chosen"), selected, 0.12);
    p.rect_filled(
        r,
        8.,
        blend(
            blend(colors.panel, colors.raised, hover),
            colors.selected,
            0.68 * active,
        ),
    );
    if active > 0. {
        p.rect_filled(
            Rect::from_center_size(r.left_center() + vec2(2., 0.), vec2(3., 24. * active)),
            1.5,
            colors.accent.gamma_multiply(active),
        );
    }
    let left = r.left_center();
    p.text(
        left + vec2(14., 0.),
        Align2::LEFT_CENTER,
        lesson.id(),
        FontId::monospace(14.),
        blend(colors.muted, colors.accent, hover),
    );
    let mut truncated = false;
    for (value, size, y, color) in [
        (&lesson.title, 16., -23., colors.text),
        (&lesson.goal, 13., 3., colors.muted),
    ] {
        let mut job =
            text::LayoutJob::simple_singleline(value.clone(), FontId::proportional(size), color);
        job.wrap = text::TextWrapping::truncate_at_width((r.width() - 200.).max(24.));
        let galley = p.layout_job(job);
        truncated |= galley.elided;
        p.galley(left + vec2(78., y), galley, color);
    }
    let right = r.right_center();
    p.text(
        right - vec2(44., 0.),
        Align2::RIGHT_CENTER,
        progress.status(),
        FontId::proportional(13.),
        status,
    );
    let c = right - vec2(22. - 3. * hover, 0.);
    p.add(Shape::line(
        vec![c - vec2(3., 5.), c + vec2(2., 0.), c + vec2(-3., 5.)],
        Stroke::new(1.6_f32, blend(colors.muted, colors.accent, hover)),
    ));
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &lesson.title));
    let hit = hit.on_hover_cursor(CursorIcon::PointingHand);
    let clicked = hit.clicked();
    if truncated {
        hit.on_hover_ui(|ui| {
            ui.label(&lesson.title);
            caption(ui, &lesson.goal);
        });
    }
    clicked
}
