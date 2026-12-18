//! Prepared diagrams illustrate semantic ownership, not physical addresses.
use egui::{
    Align2, Color32 as C, FontId, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use rustlab_ui::{blend, palette, primary, smooth, tab};

mod borrowing;
mod collections;
mod concurrency;
mod lesson;
mod ownership;
use lesson::Lesson;

enum Topic {
    Memory(&'static str, &'static [Step; 3]),
    Lesson(&'static Lesson),
}

impl Topic {
    fn title(&self) -> &str {
        match self {
            Self::Memory(title, _) => title,
            Self::Lesson(l) => l.title,
        }
    }
    fn last(&self) -> usize {
        match self {
            Self::Memory(_, steps) => steps.len() - 1,
            Self::Lesson(l) => l.frames.len() - 1,
        }
    }
}

pub fn course(topic: usize) -> Option<(u8, u8)> {
    match TOPICS.get(topic)? {
        Topic::Lesson(l) => Some(l.course),
        _ => None,
    }
}

pub fn topic_for(stage: u8, number: u8) -> Option<usize> {
    (0..TOPICS.len()).find(|&i| course(i) == Some((stage, number)))
}

// left and right column nodes, and the corresponding target indices.
type Step = (
    &'static str,
    &'static str,
    [&'static str; 2],
    [&'static str; 2],
    [i8; 2],
);
const TOPICS: &[Topic] = &[
    Topic::Memory(
        "栈与堆",
        &[
            (
                "let n = 4_u32;",
                "整数值可以直接保存在局部变量中。",
                ["n  =  4", ""],
                ["", ""],
                [-1, -1],
            ),
            (
                "let s = String::from(\"Rust\");",
                "String 保存指向堆缓冲区的指针、长度和容量。",
                ["n  =  4", "s   len 4"],
                ["R  u  s  t", ""],
                [-1, 0],
            ),
            (
                "let len = s.len();",
                "len 读取 UTF-8 字节数。读取长度不需要复制缓冲区。",
                ["len  =  4", "s   len 4"],
                ["R  u  s  t", ""],
                [-1, 0],
            ),
        ],
    ),
    Topic::Memory(
        "移动",
        &[
            (
                ownership::MOVE[0],
                "变量 a 拥有字符串，离开作用域时负责释放它。",
                ["a  ·  所有者", ""],
                ["R  u  s  t", ""],
                [0, -1],
            ),
            (
                ownership::MOVE[1],
                "所有权从 a 移到 b。堆上仍然只有一份数据。",
                ["a  ·  已失效", "b  ·  所有者"],
                ["R  u  s  t", ""],
                [-1, 0],
            ),
            (
                ownership::MOVE[2],
                "这一行不会运行：a 的所有权已转移，编译器报 E0382。",
                ["a  ·  已失效", "b  ·  所有者"],
                ["R  u  s  t", ""],
                [-1, 0],
            ),
        ],
    ),
    Topic::Memory(
        "复制与克隆",
        &[
            (
                "let x = 4; let y = x;",
                "整数实现了 Copy。赋值后 x 和 y 都可以继续使用。",
                ["x  =  4", "y  =  4"],
                ["", ""],
                [-1, -1],
            ),
            (
                "let a = String::from(\"Rust\");",
                "String 拥有缓冲区，赋值时默认移动。",
                ["a  ·  所有者", ""],
                ["Rust", ""],
                [0, -1],
            ),
            (
                "let b = a.clone();",
                "显式克隆 String 会复制字符串内容。修改 b 不会改变 a。",
                ["a  ·  原始", "b  ·  克隆"],
                ["Rust  ·  01", "Rust  ·  02"],
                [0, 1],
            ),
        ],
    ),
    Topic::Memory(
        "借用",
        &[
            (
                "let mut s = String::from(\"Hi\");",
                "s 拥有字符串，并允许修改。",
                ["s  ·  所有者", ""],
                ["H  i", ""],
                [0, -1],
            ),
            (
                "let r = &s; println!(\"{r}\");",
                "r 共享借用 s，在最后一次使用后借用可以结束。",
                ["s  ·  所有者", "r  ·  只读"],
                ["H  i", ""],
                [0, 0],
            ),
            (
                "let m = &mut s; m.push('!');",
                "现在可以独占地借用 s 进行修改。修改发生在同一个字符串上。",
                ["s  ·  所有者", "m  ·  可写"],
                ["H  i  !", ""],
                [0, 0],
            ),
        ],
    ),
    Topic::Lesson(&lesson::LIFETIME),
    Topic::Memory(
        "释放",
        &[
            (
                "{ let s = String::from(\"Hi\");",
                "创建局部字符串，s 负责管理其缓冲区。",
                ["s  ·  所有者", ""],
                ["H  i", ""],
                [0, -1],
            ),
            (
                "    println!(\"{s}\");",
                "打印宏借用字符串。打印完成后 s 仍拥有它。",
                ["s  ·  读取", ""],
                ["H  i", ""],
                [0, -1],
            ),
            (
                "} // 自动调用 Drop",
                "s 离开作用域，字符串缓冲区被释放，无需手动回收。",
                ["s  ·  已失效", ""],
                ["已释放", ""],
                [-1, -1],
            ),
        ],
    ),
    Topic::Memory(
        "Rc",
        &[
            (
                "let a = std::rc::Rc::new(4);",
                "Rc 允许单线程中多个所有者共享一份数据。",
                ["a  ·  Rc", ""],
                ["4   强引用 1", ""],
                [0, -1],
            ),
            (
                "let b = std::rc::Rc::clone(&a);",
                "克隆 Rc 只增加强引用计数，不复制内部的值。",
                ["a  ·  Rc", "b  ·  Rc"],
                ["4   强引用 2", ""],
                [0, 0],
            ),
            (
                "drop(a);",
                "释放 a 后，b 仍持有一个强引用。最后一个强引用消失时内部值才会释放。",
                ["a  ·  已失效", "b  ·  Rc"],
                ["4   强引用 1", ""],
                [-1, 0],
            ),
        ],
    ),
    Topic::Lesson(&collections::VECTOR),
    Topic::Lesson(&collections::MAP),
    Topic::Lesson(&collections::ITERATOR),
    Topic::Lesson(&concurrency::THREADS),
    Topic::Lesson(&concurrency::MUTEX),
];

const STEP_SECONDS: f64 = 3.2;
const MOVE_TOPIC: usize = 1;
const BORROW_TOPIC: usize = 3;

/// Explicit, single-pass playback. Leaving the lab, changing steps, or losing
/// focus stops the clock so a learner never misses a step in another window.
#[derive(Default)]
pub struct Playback {
    started: Option<f64>,
    elapsed: f64,
    ownership_example: ownership::Example,
    borrow_scenario: borrowing::Scenario,
}

impl Playback {
    pub fn playing(&self) -> bool {
        self.started.is_some()
    }

    pub fn pause(&mut self, now: f64) {
        if let Some(t) = self.started.take() {
            self.elapsed = (now - t).clamp(0., STEP_SECONDS);
        }
    }

    fn toggle(&mut self, now: f64, step: &mut usize, last: usize) {
        if self.playing() {
            self.pause(now);
        } else {
            if *step == last {
                *step = 0;
                self.elapsed = 0.;
            }
            self.started = Some(now - self.elapsed);
        }
    }

    fn advance(&mut self, now: f64, step: &mut usize, last: usize) {
        if let Some(started) = self.started
            && now - started >= STEP_SECONDS
        {
            *step = (*step + 1).min(last);
            self.started = (*step < last).then_some(now);
            self.elapsed = 0.;
        }
    }
}

pub fn show(ui: &mut Ui, topic: &mut usize, step: &mut usize, player: &mut Playback) {
    *topic = (*topic).min(TOPICS.len() - 1);
    *step = (*step).min(TOPICS[*topic].last());
    let previous = (*topic, *step);
    controls(ui, topic, step, player);
    match TOPICS[*topic] {
        Topic::Memory(..) => draw_step(ui, *topic, *step, previous),
        Topic::Lesson(l) => l.show(ui, *step),
    }
    if *topic == MOVE_TOPIC && *step == TOPICS[MOVE_TOPIC].last() {
        ownership::show_comparison(ui, &mut player.ownership_example);
    } else {
        player.ownership_example = ownership::Example::default();
    }
    if *topic == BORROW_TOPIC && *step == TOPICS[BORROW_TOPIC].last() {
        borrowing::show(ui, &mut player.borrow_scenario);
    } else {
        player.borrow_scenario = borrowing::Scenario::default();
    }
}

fn code_lines(ui: &mut Ui, lines: &[&str], active: usize, error: bool) {
    let colors = palette(ui.ctx());
    for (i, line) in lines.iter().enumerate() {
        let mut row = egui::RichText::new(format!("{:02}  {line}", i + 1)).monospace();
        row = if i != active {
            row.color(colors.text)
        } else if error {
            row.strong()
                .color(colors.red)
                .background_color(colors.editor)
        } else {
            row.strong()
                .color(colors.accent)
                .background_color(colors.selected)
        };
        ui.label(row);
    }
}

fn controls(ui: &mut Ui, topic: &mut usize, step: &mut usize, player: &mut Playback) {
    let previous = (*topic, *step);
    let now = ui.input(|i| i.time);
    let focused = ui.input(|i| i.focused)
        && !ui.memory(|m| m.any_popup_open() || m.top_modal_layer().is_some());
    if !focused {
        player.pause(now);
    }
    let mut toggle = false;
    let mut manual = false;
    let mut back = false;
    let mut next = false;
    if focused && !ui.ctx().wants_keyboard_input() {
        ui.input_mut(|i| {
            toggle = i.consume_key(Modifiers::NONE, Key::Space);
            back = i.consume_key(Modifiers::NONE, Key::ArrowLeft);
            next = i.consume_key(Modifiers::NONE, Key::ArrowRight);
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (i, title) in TOPICS.iter().enumerate() {
            if tab(ui, title.title(), *topic == i) && *topic != i {
                *topic = i;
                *step = 0;
                manual = true;
            }
        }
    });
    ui.separator();
    let last = TOPICS[*topic].last();
    ui.horizontal_wrapped(|ui| {
        let label = if player.playing() {
            "暂停演示"
        } else if *step == last {
            "重新播放"
        } else if player.elapsed > 0. {
            "继续播放"
        } else {
            "播放演示"
        };
        toggle |= primary(ui, label);
        back |= ui
            .add_enabled(*step > 0, egui::Button::new("上一步"))
            .clicked();
        for i in 0..=last {
            if tab(ui, &format!("{:02}", i + 1), i == *step) {
                *step = i;
                manual = true;
            }
        }
        next |= ui
            .add_enabled(*step < last, egui::Button::new("下一步"))
            .clicked();
        if tab(ui, "回到开头", false) {
            *step = 0;
            manual = true;
        }
    });
    if manual || back || next {
        *player = Playback::default();
        if back {
            *step = step.saturating_sub(1);
        } else if next {
            *step = (*step + 1).min(last);
        }
    } else if toggle {
        player.toggle(now, step, last);
    } else {
        player.advance(now, step, last);
    }
    if previous != (*topic, *step) || toggle || manual {
        ui.ctx().request_repaint();
    }
    timeline(ui, *step, last, player, now);
}

fn timeline(ui: &mut Ui, step: usize, last: usize, player: &Playback, now: f64) {
    let colors = palette(ui.ctx());
    let animation = ui.style().animation_time > 0.;
    let mut fraction = player.elapsed / STEP_SECONDS;
    if let Some(t) = player.started {
        fraction = (now - t) / STEP_SECONDS;
        if animation {
            ui.ctx().request_repaint();
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    (t + STEP_SECONDS - now).max(0.),
                ));
        }
    }
    let (track, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.), Sense::hover());
    let progress = (step as f32 + if animation { fraction as f32 } else { 0. }) / last as f32;
    let progress = rustlab_ui::animate_value(
        ui.ctx(),
        ui.id().with("playback-progress"),
        progress,
        if player.playing() { 0. } else { 0.24 },
    );
    ui.painter().rect_filled(track, 2., colors.line);
    if progress > 0. {
        let mut fill = track;
        fill.set_width(track.width() * progress.min(1.));
        ui.painter().rect_filled(fill, 2., colors.accent);
    }
}

fn draw_step(ui: &mut Ui, topic: usize, step: usize, previous: (usize, usize)) {
    let colors = palette(ui.ctx());
    let Topic::Memory(_, steps) = &TOPICS[topic] else {
        unreachable!()
    };
    let (code, explanation, left, right, links) = steps[step];
    let changed = previous != (topic, step);
    let progress = smooth(step_progress(ui, changed));
    let from_id = ui.id().with("previous-step");
    if changed {
        ui.ctx().data_mut(|d| d.insert_temp(from_id, previous));
    }
    let from = ui.ctx().data(|d| d.get_temp(from_id)).unwrap_or(previous);
    let (_, _, old_left, old_right, old_links) = match &TOPICS[from.0] {
        Topic::Memory(_, old) => old[from.1],
        Topic::Lesson(_) => steps[step],
    };
    let dormant = progress >= 1.;
    let pulse_strength = (std::f32::consts::PI * progress).sin().max(0.);
    ui.add_space(4.);
    if topic == MOVE_TOPIC {
        ownership::show_move(ui, step);
    } else {
        ui.label(
            egui::RichText::new(code)
                .monospace()
                .color(colors.accent)
                .size(16.),
        );
    }
    ui.add_space(4.);
    let width = ui.available_width().max(1.);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 192.), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 10., colors.editor);
    let x = |side: usize| rect.center().x + width.min(960.) * [-0.265, 0.265][side];
    let y = |i: usize| rect.top() + [72., 138.][i];
    let half = width.min(960.) * 0.183;
    for (j, (title, items, color)) in [
        ("栈   STACK", left, colors.blue),
        ("堆   HEAP", right, colors.accent),
    ]
    .iter()
    .enumerate()
    {
        p.text(
            pos2(x(j), rect.top() + 25.),
            Align2::CENTER_CENTER,
            *title,
            FontId::proportional(13.),
            *color,
        );
        if j == 1 && items.iter().all(|s| s.is_empty()) {
            p.text(
                pos2(x(j), y(0)),
                Align2::CENTER_CENTER,
                "无堆分配",
                FontId::proportional(14.),
                colors.muted,
            );
        }
        for (i, s) in items.iter().enumerate() {
            if s.is_empty() {
                continue;
            }
            let previous_item = if j == 0 { old_left[i] } else { old_right[i] };
            let changing = !dormant && (from.0 != topic || previous_item != *s);
            let lift = if changing && previous_item.is_empty() {
                6. * (1. - progress)
            } else {
                0.
            };
            let r = Rect::from_center_size(pos2(x(j), y(i) + lift), vec2(half * 2., 46.));
            let inactive = s.contains('已');
            let c = if inactive { colors.muted } else { *color };
            let tint = if inactive { 0.02 } else { 0.11 };
            let flash = if changing { pulse_strength } else { 0. };
            p.rect(
                r,
                8.,
                blend(colors.panel, c, tint + 0.115 * flash),
                Stroke::new(
                    1.0_f32,
                    c.gamma_multiply(if inactive { 0.14 } else { 0.42 + 0.38 * flash }),
                ),
                StrokeKind::Inside,
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                *s,
                FontId::monospace((width / 30.).clamp(11., 15.)),
                c,
            );
        }
    }
    for (i, target) in links.iter().enumerate() {
        if *target < 0 {
            continue;
        }
        // On a move, the buffer stays where it is while ownership changes.
        // Animate the source of the *single* link, never draw a second owner.
        let owner = if from.0 == topic && topic == MOVE_TOPIC && !dormant {
            old_links
                .iter()
                .position(|link| link == target)
                .unwrap_or(i)
        } else {
            i
        };
        let lift = if owner == i && old_left[i].is_empty() {
            6. * (1. - progress)
        } else {
            0.
        };
        let from = pos2(
            x(0) + half + 2.,
            egui::lerp(y(owner)..=y(i), progress) + lift,
        );
        let lift = if old_right[*target as usize].is_empty() {
            6. * (1. - progress)
        } else {
            0.
        };
        let to = pos2(x(1) - half - 3., y(*target as usize) + lift);
        let c = if i == 1 { colors.accent } else { colors.blue };
        let handle = vec2((to.x - from.x) * 0.48, 0.);
        let path = egui::epaint::CubicBezierShape::from_points_stroke(
            [from, from + handle, to - handle, to],
            false,
            C::TRANSPARENT,
            Stroke::new(1.6_f32, c),
        );
        let pulse = path.sample(progress);
        p.add(path);
        p.circle_filled(from, 3., c);
        p.line_segment([to - vec2(7., 4.), to], Stroke::new(1.6_f32, c));
        p.line_segment([to - vec2(7., -4.), to], Stroke::new(1.6_f32, c));
        if !dormant {
            p.circle_filled(pulse, 9., c.gamma_multiply(0.30 * pulse_strength));
            p.circle_filled(pulse, 3.5, C::WHITE.gamma_multiply(pulse_strength));
        }
    }
    ui.add_space(9.);
    ui.label(egui::RichText::new(explanation).size(15.));
}

// Replay a single pulse after a user step. The entire connection stays visible
// throughout the animation, including the first frame and reduced-motion mode.
fn step_progress(ui: &Ui, changed: bool) -> f32 {
    if ui.style().animation_time == 0. {
        return 1.;
    }
    let id = ui.id().with("memory-step");
    if changed {
        ui.ctx().request_repaint();
        ui.ctx().animate_bool_with_time(id, false, 0.)
    } else {
        ui.ctx().animate_bool_with_time(id, true, 0.38)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_can_pause_resume_and_replay_once_without_skipping() {
        let mut p = Playback::default();
        let mut step = 0;
        p.toggle(0., &mut step, 2);
        p.pause(2.);
        assert!(!p.playing());
        p.advance(20., &mut step, 2);
        assert_eq!(step, 0);
        p.toggle(21., &mut step, 2);
        p.advance(22., &mut step, 2);
        assert_eq!(step, 0);
        p.advance(22.3, &mut step, 2);
        assert_eq!(step, 1);
        p.advance(25.6, &mut step, 2);
        assert_eq!(step, 2);
        assert!(!p.playing());
        p.toggle(26., &mut step, 2);
        assert_eq!(step, 0);
        assert!(p.playing());
        p.advance(80., &mut step, 2);
        assert_eq!(step, 1);
    }

    #[test]
    fn motion_only_runs_after_a_step_and_respects_reduced_motion() {
        let ctx = egui::Context::default();
        let frame = |changed: bool, enabled: bool| {
            let mut progress = 0.;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if !enabled {
                        ui.style_mut().animation_time = 0.;
                    }
                    progress = step_progress(ui, changed);
                });
            });
            progress
        };
        assert_eq!(frame(false, true), 1.);
        assert_eq!(frame(true, true), 0.);
        let next = frame(false, true);
        assert!(next > 0. && next < 1.);
        for _ in 0..30 {
            frame(false, true);
        }
        assert_eq!(frame(false, true), 1.);
        assert_eq!(frame(true, false), 1.);
    }

    #[test]
    fn every_step_has_explanation_and_valid_edges() {
        for item in TOPICS {
            let Topic::Memory(_, topic) = item else {
                continue;
            };
            for &(code, explanation, left, right, links) in *topic {
                assert!(!code.is_empty() && !explanation.is_empty());
                for (node, target) in left.iter().zip(links) {
                    if target >= 0 {
                        assert!(!node.is_empty() && !node.contains("失效"));
                        assert!(!right[target as usize].is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn renders_and_recovers_after_invalid_navigation() {
        let ctx = egui::Context::default();
        let (mut topic, mut step) = (usize::MAX, usize::MAX);
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(500.);
                show(ui, &mut topic, &mut step, &mut Playback::default());
            });
        });
        assert_eq!(
            (topic, step),
            (TOPICS.len() - 1, TOPICS.last().unwrap().last())
        );
        assert!(!output.shapes.is_empty());
    }
}
