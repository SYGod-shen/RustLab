use egui::{RichText, Ui};
use rustlab_ui::{caption, palette};

pub(super) struct Lesson {
    pub title: &'static str,
    pub course: (u8, u8),
    pub question: &'static str,
    pub lines: &'static [&'static str],
    pub tracks: [&'static str; 3],
    pub frames: &'static [Frame],
    pub output: &'static str,
}

// One-based source line and three snapshots at each teaching checkpoint.
pub(super) struct Frame(pub usize, pub [&'static str; 3], pub &'static str);

impl Lesson {
    pub fn show(&self, ui: &mut Ui, step: usize) {
        let colors = palette(ui.ctx());
        let Frame(line, _, note) = self.frames[step];
        ui.strong(self.question);
        caption(ui, "预设示例 · 按列向右读，亮色列对应当前代码。");
        egui::ScrollArea::horizontal()
            .id_salt(self.title)
            .show(ui, |ui| {
                egui::Grid::new(self.title)
                    .spacing([12., 6.])
                    .show(ui, |ui| {
                        for row in 0..=3 {
                            if row == 0 {
                                ui.weak("步骤");
                            } else {
                                ui.strong(self.tracks[row - 1]);
                            }
                            for (i, Frame(_, state, _)) in self.frames.iter().enumerate() {
                                let label = if row == 0 {
                                    format!("{:02}", i + 1)
                                } else {
                                    state[row - 1].to_owned()
                                };
                                let mut text = RichText::new(label);
                                if i == step {
                                    text = text
                                        .strong()
                                        .color(colors.accent)
                                        .background_color(colors.selected);
                                } else if i > step {
                                    text = text.weak();
                                }
                                ui.label(text);
                            }
                            ui.end_row();
                        }
                    });
            });
        ui.separator();
        ui.label(note);
        super::code_lines(ui, self.lines, line - 1, false);
        if step + 1 == self.frames.len() {
            caption(ui, format!("预期输出 · {}", self.output));
        }
    }
}

pub(super) const LIFETIME: Lesson = Lesson {
    title: "生命周期",
    course: (3, 9),
    question: "r 离开内层作用域后，还能读取 s 吗？",
    lines: &[
        r#"let s = String::from("Hi");"#,
        "{",
        "    let r = &s;",
        r#"    println!("{r}");"#,
        "}",
        r#"println!("{s}");"#,
        "drop(s);",
    ],
    tracks: ["所有者 s", "引用 r", "缓冲区"],
    frames: &[
        Frame(
            1,
            ["有效", "未创建", "Hi"],
            "s 在外层创建，负责释放字符串。",
        ),
        Frame(
            3,
            ["有效", "共享", "Hi"],
            "r 的有效期不能超出 s 所拥有的数据的存活期。",
        ),
        Frame(
            4,
            ["有效", "最后读取", "Hi"],
            "这是 r 最后一次使用，借用可以在这里结束。",
        ),
        Frame(
            5,
            ["有效", "离开作用域", "Hi"],
            "右括号结束 r 的作用域，字符串仍属于 s。",
        ),
        Frame(
            6,
            ["读取", "—", "Hi"],
            "外层仍能读取 s。如果把 r 的读取移到这里，r 已不在作用域内。",
        ),
        Frame(
            7,
            ["已移走", "—", "已释放"],
            "drop 接收 s 的所有权，字符串缓冲区随之释放。",
        ),
    ],
    output: "Hi Hi",
};

#[cfg(test)]
mod tests {
    use crate::{TOPICS, Topic};

    #[test]
    fn presets_compile_and_produce_the_displayed_results() {
        for (index, topic) in TOPICS.iter().enumerate() {
            let Topic::Lesson(l) = topic else { continue };
            assert_eq!(super::super::topic_for(l.course.0, l.course.1), Some(index));
            assert!(l.frames.len() > 1);
            for super::Frame(line, state, note) in l.frames {
                assert!((1..=l.lines.len()).contains(line));
                assert!(!note.is_empty() && state.iter().all(|s| !s.is_empty()));
            }
            let dir = tempfile::tempdir().unwrap();
            let exe = dir
                .path()
                .join(format!("demo{}", std::env::consts::EXE_SUFFIX));
            let src = dir.path().join("demo.rs");
            std::fs::write(&src, format!("fn main() {{\n{}\n}}", l.lines.join("\n"))).unwrap();
            assert!(
                std::process::Command::new("rustc")
                    .arg("--edition=2024")
                    .arg(src)
                    .arg("-o")
                    .arg(&exe)
                    .status()
                    .unwrap()
                    .success(),
                "{}",
                l.title
            );
            let result = std::process::Command::new(exe).output().unwrap();
            assert!(result.status.success(), "{}", l.title);
            assert_eq!(
                String::from_utf8(result.stdout)
                    .unwrap()
                    .lines()
                    .collect::<Vec<_>>()
                    .join(" "),
                l.output,
                "{}",
                l.title
            );
        }
    }
}
