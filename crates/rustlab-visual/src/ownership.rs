use egui::{RichText, Ui};
use rustlab_ui::{caption, palette, tab};

pub(super) const MOVE: [&str; 3] = [
    r#"let a = String::from("Rust");"#,
    "let b = a;",
    r#"println!("{a}");"#,
];
const BORROW: [&str; 3] = [MOVE[0], "let b = &a;", r#"println!("{a} / {b}");"#];
const CLONE: [&str; 3] = [MOVE[0], "let b = a.clone();", BORROW[2]];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Example {
    #[default]
    Move,
    Borrow,
    Clone,
}

impl Example {
    fn lines(self) -> &'static [&'static str; 3] {
        match self {
            Self::Move => &MOVE,
            Self::Borrow => &BORROW,
            Self::Clone => &CLONE,
        }
    }

    fn outcome(self) -> &'static str {
        match self {
            Self::Move => "E0382：所有权已移到 b，不能再读取 a。",
            Self::Borrow => "预期输出：Rust / Rust。a 仍是所有者，b 只读借用同一份数据。",
            Self::Clone => "预期输出：Rust / Rust。a 和 b 各拥有一份字符串，互不影响。",
        }
    }
}

fn code(ui: &mut Ui, example: Example, active: usize, error: bool) {
    let colors = palette(ui.ctx());
    for (i, line) in example.lines().iter().enumerate() {
        let mut row = RichText::new(format!("{:02}  {line}", i + 1)).monospace();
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

pub(super) fn show_move(ui: &mut Ui, step: usize) {
    caption(
        ui,
        "跟随步骤查看这段代码。遇到编译错误时，示意图只说明所有权状态。",
    );
    code(ui, Example::Move, step, step == 2);
}

pub(super) fn show_comparison(ui: &mut Ui, selected: &mut Example) {
    ui.separator();
    ui.label(RichText::new("引导练习：怎样让 a 仍然可用？").strong());
    caption(
        ui,
        "先想一想：只想读取时，是否需要复制字符串？选择方案对照预设示例。",
    );
    ui.horizontal_wrapped(|ui| {
        for (example, label) in [
            (Example::Move, "原始代码"),
            (Example::Borrow, "改用借用"),
            (Example::Clone, "改用克隆"),
        ] {
            if tab(ui, label, *selected == example) {
                *selected = example;
            }
        }
    });
    if *selected != Example::Move {
        code(ui, *selected, 1, false);
        caption(
            ui,
            if *selected == Example::Borrow {
                "a（拥有）与 b（借用） → 同一个缓冲区"
            } else {
                "a → 原缓冲区；b → 独立副本"
            },
        );
    }
    let colors = palette(ui.ctx());
    let outcome_color = if *selected == Example::Move {
        colors.red
    } else {
        colors.text
    };
    ui.label(RichText::new(selected.outcome()).color(outcome_color));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_and_recovery_examples_have_distinct_outcomes() {
        assert_eq!(Example::Move.lines()[1], "let b = a;");
        assert!(Example::Move.outcome().contains("E0382"));
        for (example, change) in [
            (Example::Borrow, "let b = &a;"),
            (Example::Clone, "let b = a.clone();"),
        ] {
            assert_eq!(example.lines()[0], Example::Move.lines()[0]);
            assert_eq!(example.lines()[1], change);
            assert!(example.outcome().contains("Rust / Rust"));
        }
    }

    #[test]
    fn renders_each_repair_with_the_expected_feedback() {
        use egui::{Context, Event, RawInput};
        for mut selected in [Example::Move, Example::Borrow, Example::Clone] {
            let expected = selected;
            let ctx = Context::default();
            let output = ctx.run(
                RawInput {
                    events: vec![Event::PointerGone],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(360.);
                        show_move(ui, 2);
                        show_comparison(ui, &mut selected);
                    });
                },
            );
            assert_eq!(selected, expected);
            assert!(!output.shapes.is_empty());
        }
    }
}
