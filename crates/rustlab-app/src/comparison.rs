//! Compare the open buffer with an immutable project snapshot. The diff
//! never becomes the editor's source, even if an autosave occurs while open.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Same,
    Added,
    Removed,
}

struct Row {
    before: Option<usize>,
    after: Option<usize>,
    destination: usize,
    kind: Kind,
    text: String,
}

#[derive(Default)]
struct Diff {
    rows: Vec<Row>,
    starts: Vec<usize>,
    added: usize,
    removed: usize,
    columns: usize,
}

impl Diff {
    fn build(before: &str, after: &str) -> Self {
        let a: Vec<_> = before.split_inclusive('\n').collect();
        let b: Vec<_> = after.split_inclusive('\n').collect();
        let prefix = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
        let suffix = a[prefix..]
            .iter()
            .rev()
            .zip(b[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let n = a.len() - prefix - suffix;
        let m = b.len() - prefix - suffix;
        // Bound memory on large or generated files. A very large unmatched
        // middle is shown as a single replacement, preserving all lines.
        let exact = (m + 1).saturating_mul(n + 1) <= 2_000_000;
        let mut table = if exact {
            vec![0u32; (n + 1) * (m + 1)]
        } else {
            vec![]
        };
        let idx = |i: usize, j: usize| i * (m + 1) + j;
        if exact {
            for i in (0..n).rev() {
                for j in (0..m).rev() {
                    table[idx(i, j)] = if a[prefix + i] == b[prefix + j] {
                        1 + table[idx(i + 1, j + 1)]
                    } else {
                        table[idx(i + 1, j)].max(table[idx(i, j + 1)])
                    };
                }
            }
        }
        let mut result = Self::default();
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            let same = i < prefix
                || (i >= a.len() - suffix && j >= b.len() - suffix)
                || (exact && i < a.len() - suffix && j < b.len() - suffix && a[i] == b[j]);
            let kind = if same {
                Kind::Same
            } else if i < a.len() - suffix
                && (j >= b.len() - suffix
                    || !exact
                    || table[idx(i + 1 - prefix, j - prefix)]
                        >= table[idx(i - prefix, j + 1 - prefix)])
            {
                Kind::Removed
            } else {
                Kind::Added
            };
            if kind != Kind::Same && result.rows.last().is_none_or(|r| r.kind == Kind::Same) {
                result.starts.push(result.rows.len());
            }
            let content = if kind == Kind::Removed { a[i] } else { b[j] };
            let mut text = content.trim_end_matches(['\r', '\n']).to_owned();
            if !content.ends_with('\n') && kind != Kind::Same {
                text.push_str("   · 文件末尾无换行");
            }
            result.columns = result.columns.max(
                text.chars()
                    .map(|c| {
                        if c == '\t' {
                            4
                        } else if c.is_ascii() {
                            1
                        } else {
                            2
                        }
                    })
                    .sum(),
            );
            result.rows.push(Row {
                before: (kind != Kind::Added).then_some(i + 1),
                after: (kind != Kind::Removed).then_some(j + 1),
                destination: (j + 1).min(b.len().max(1)),
                kind,
                text,
            });
            if kind == Kind::Added {
                result.added += 1;
            } else {
                i += 1;
            }
            if kind == Kind::Removed {
                result.removed += 1;
            } else {
                j += 1;
            }
        }
        result
    }
}

pub(super) struct Comparison {
    snapshots: Vec<(i64, String)>,
    base: usize,
    diff: Diff,
    selected: usize,
    reveal: bool,
}
impl Comparison {
    fn new(work: &Work, db: &Store) -> Result<Self> {
        let mut snapshots = db.history(&work.key)?;
        snapshots.reverse();
        ensure!(!snapshots.is_empty(), "当前项目还没有可对比的快照");
        let mut view = Self {
            snapshots,
            base: 0,
            diff: Diff::default(),
            selected: 0,
            reveal: true,
        };
        view.load(0, work, db)?;
        Ok(view)
    }
    fn load(&mut self, base: usize, work: &Work, db: &Store) -> Result<()> {
        let files = db.recover(&work.key, self.snapshots[base].0)?;
        let left = files.get(&work.file).map(String::as_str).unwrap_or("");
        self.diff = Diff::build(left, &work.files[&work.file]);
        self.base = base;
        self.selected = 0;
        self.reveal = true;
        Ok(())
    }
    fn title(&self, index: usize) -> String {
        if index == 0 {
            "初始版本".into()
        } else {
            self.snapshots[index].1.clone()
        }
    }
}

impl App {
    pub(super) fn compare(&mut self) {
        if self.comparison.take().is_none() {
            self.attempt(|s| {
                s.comparison = Some(Comparison::new(&s.work, &s.db)?);
                Ok(())
            });
        } else {
            self.work.editor.focus();
        }
    }

    pub(super) fn show_comparison(&mut self, ui: &mut Ui, shortcuts: bool) {
        let Some(mut view) = self.comparison.take() else {
            return;
        };
        let colors = palette(ui.ctx());
        let mut close = shortcuts && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let mut jump = None;
        let mut previous = false;
        let mut next = false;
        let mut base = view.base;
        let wide = ui.available_width() > 550.;
        let count = view.diff.starts.len();
        if shortcuts && count > 0 {
            ui.input_mut(|i| {
                previous = i.consume_key(Modifiers::SHIFT, Key::F7);
                next = i.consume_key(Modifiers::NONE, Key::F7);
            });
        }
        Frame::new()
            .fill(colors.panel)
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(5., 5.);
                ui.spacing_mut().button_padding = vec2(6., 5.);
                ui.horizontal_wrapped(|ui| {
                    if wide {
                        ui.label(txt("对比版本", 14., colors.text));
                    }
                    let width =
                        (ui.available_width() - if wide { 377. } else { 222. }).clamp(90., 225.);
                    ComboBox::from_id_salt("diff-base")
                        .width(width)
                        .truncate()
                        .selected_text(view.title(base))
                        .show_ui(ui, |ui| {
                            for index in (0..view.snapshots.len()).rev() {
                                ui.selectable_value(&mut base, index, view.title(index));
                            }
                        });
                    if wide {
                        ui.label(txt("→  当前代码", 13., colors.muted));
                    }
                    ui.label(txt(format!("+{}", view.diff.added), 13., colors.blue).monospace());
                    ui.label(txt(format!("−{}", view.diff.removed), 13., colors.red).monospace());
                    if count > 0 {
                        previous |= tab_hint(ui, "↑", false, "上一处差异    Shift + F7");
                        ui.label(txt(
                            format!("{}/{}", view.selected + 1, count),
                            12.,
                            colors.muted,
                        ));
                        next |= tab_hint(ui, "↓", false, "下一处差异    F7");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close |= tab_hint(
                            ui,
                            if wide { "返回编辑" } else { "×" },
                            true,
                            "关闭对比    Esc",
                        );
                    });
                });
            });
        if base != view.base {
            self.attempt(|s| view.load(base, &s.work, &s.db));
        } else if count > 0 && (next || previous) {
            view.selected = if previous {
                (view.selected + count - 1) % count
            } else {
                (view.selected + 1) % count
            };
            view.reveal = true;
        }
        if view.diff.starts.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(28.);
                section(ui, "与所选版本一致");
                caption(ui, "可以切换快照，或返回编辑继续修改。");
                ui.add_space(12.);
                close |= primary(ui, "继续编辑");
            });
        } else {
            let reveal = std::mem::take(&mut view.reveal);
            let target = view.diff.starts[view.selected];
            let width = (view.diff.columns as f32 * 9.3 + 137.).max(ui.available_width());
            let page = ui.available_height();
            ScrollArea::both()
                .id_salt(("compare", &self.work.key, &self.work.file, view.base))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    for (index, line) in view.diff.rows.iter().enumerate() {
                        let (r, hit) = ui.allocate_exact_size(vec2(width, 25.), Sense::click());
                        if reveal && index == target {
                            let point = Rect::from_min_size(r.left_top(), vec2(10., page * 0.32));
                            ui.scroll_to_rect(point, Some(Align::Center));
                        }
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let (sign, col) = match line.kind {
                            Kind::Added => ("+", colors.blue),
                            Kind::Removed => ("−", colors.red),
                            Kind::Same => ("", colors.muted),
                        };
                        let p = ui.painter();
                        let hot = hover_amount(&hit);
                        if line.kind != Kind::Same || hot > 0. {
                            p.rect_filled(
                                r,
                                0.,
                                col.gamma_multiply(if line.kind == Kind::Same {
                                    hot * 0.08
                                } else {
                                    0.12 + hot * 0.1
                                }),
                            );
                        }
                        if index == target {
                            p.rect_filled(Rect::from_min_size(r.min, vec2(3., 25.)), 0., col);
                        }
                        let pt = |offset| r.left_center() + vec2(offset, 0.);
                        for (offset, number) in [(39., line.before), (79., line.after)] {
                            if let Some(number) = number {
                                p.text(
                                    pt(offset),
                                    Align2::RIGHT_CENTER,
                                    number,
                                    FontId::monospace(12.),
                                    colors.muted,
                                );
                            }
                        }
                        p.text(
                            pt(97.),
                            Align2::CENTER_CENTER,
                            sign,
                            FontId::monospace(15.),
                            col,
                        );
                        p.text(
                            pt(115.),
                            Align2::LEFT_CENTER,
                            &line.text,
                            FontId::monospace(14.),
                            if sign.is_empty() {
                                colors.text
                            } else {
                                blend(col, colors.text, 0.35)
                            },
                        );
                        if hit
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("跳到当前文件对应行")
                            .clicked()
                        {
                            jump = Some(line.destination);
                        }
                    }
                });
        }
        if close || jump.is_some() {
            if let Some(row) = jump {
                self.work.editor.jump(row, 1);
            } else {
                self.work.editor.focus();
            }
            ui.ctx().request_repaint();
        } else {
            self.comparison = Some(view);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligns_context_and_counts_insertions_deletions_and_blank_files() {
        let d = Diff::build("头\nold\n中\n尾\n", "头\nnew\n中\nplus\n尾\n");
        assert_eq!((d.added, d.removed, d.starts.len()), (2, 1, 2));
        assert_eq!(d.rows[1].destination, 2);
        assert_eq!((d.rows[3].before, d.rows[3].after), (Some(3), Some(3)));
        for (a, b, added, removed) in [
            ("", "", 0, 0),
            ("", "a", 1, 0),
            ("a", "", 0, 1),
            ("a\n", "a", 1, 1),
            ("a\nb\n", "b\n", 0, 1),
        ] {
            let d = Diff::build(a, b);
            assert_eq!((d.added, d.removed), (added, removed));
        }
    }
    #[test]
    fn large_diff_does_not_allocate_a_quadratic_table() {
        let d = Diff::build(&"before\n".repeat(2000), &"now\n".repeat(2000));
        assert_eq!((d.removed, d.added, d.starts.len()), (2000, 2000, 1));
    }
}
