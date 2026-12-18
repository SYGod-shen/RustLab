use egui::{RichText, Ui};
use rustlab_ui::{caption, palette, tab};

use super::code_lines;

const START: &str = r#"let mut s = String::from("Hi");"#;
const READ: &str = "let r = &s;";
const WRITE: &str = "let m = &mut s;";
const CHANGE: &str = "m.push('!');";
const READ_R: &str = r#"println!("{r}");"#;
const READ_S: &str = r#"println!("{s}");"#;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Scenario {
    #[default]
    Shared,
    Conflict,
    Sequential,
}

impl Scenario {
    fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Shared => &[
                r#"let s = String::from("Hi");"#,
                READ,
                "let q = &s;",
                r#"println!("{r} / {q}");"#,
            ],
            Self::Conflict => &[START, READ, WRITE, CHANGE, READ_R],
            Self::Sequential => &[START, READ, READ_R, WRITE, CHANGE, READ_S],
        }
    }

    fn result(self) -> &'static str {
        match self {
            Self::Shared => "预期输出：Hi / Hi。两个只读引用可以同时借用同一个字符串。",
            Self::Conflict => "E0502：后面还要读取 r，所以此处不能同时可变借用 s。",
            Self::Sequential => {
                "预期先输出 Hi，再输出 Hi!。r 最后一次使用后，不需要加括号也能开始可变借用。"
            }
        }
    }

    fn timeline(self) -> &'static str {
        match self {
            Self::Shared => "共享 r + 共享 q → 同时读取",
            Self::Conflict => "共享 r 尚未结束 → 请求可变借用 → 冲突",
            Self::Sequential => "共享 r → 最后一次读取 → 可变 m → 修改",
        }
    }
}

pub(super) fn show(ui: &mut Ui, scenario: &mut Scenario) {
    ui.separator();
    ui.label(RichText::new("引导练习：共享借用还没结束，能修改 s 吗？").strong());
    caption(
        ui,
        "先预测能不能编译，再切换方案。下方是预设示例，不会修改你的课程代码。",
    );
    ui.horizontal_wrapped(|ui| {
        for (choice, label) in [
            (Scenario::Shared, "同时读取"),
            (Scenario::Conflict, "读写冲突"),
            (Scenario::Sequential, "先读后改"),
        ] {
            if tab(ui, label, *scenario == choice) {
                *scenario = choice;
            }
        }
    });
    let active = match scenario {
        Scenario::Shared | Scenario::Conflict => 2,
        Scenario::Sequential => 3,
    };
    let conflict = *scenario == Scenario::Conflict;
    code_lines(ui, scenario.lines(), active, conflict);
    caption(ui, scenario.timeline());
    let colors = palette(ui.ctx());
    ui.label(RichText::new(scenario.result()).color(if conflict {
        colors.red
    } else {
        colors.text
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_moves_the_last_read_before_the_same_mutable_borrow() {
        let bad = Scenario::Conflict.lines();
        let fixed = Scenario::Sequential.lines();
        assert_eq!(&bad[..2], &fixed[..2]);
        assert_eq!(bad[4], fixed[2]);
        assert_eq!(&bad[2..4], &fixed[3..5]);
        assert_eq!(fixed[5], READ_S);
        assert!(Scenario::Conflict.result().starts_with("E0502"));
        assert!(Scenario::Shared.result().contains("Hi / Hi"));
        assert!(Scenario::Sequential.result().contains("Hi!"));
    }
}
