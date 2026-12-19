use super::*;
use files::Returned;
use model::{List, title};

fn tasks(list: &List) -> String {
    if list.is_empty() {
        return "空清单 []".into();
    }
    list.iter()
        .map(|(name, done)| {
            format!(
                "{} · {}",
                title(name),
                if *done { "已完成" } else { "待办" }
            )
        })
        .collect::<Vec<_>>()
        .join("    ")
}

fn returned(result: &Returned) -> String {
    match result {
        Ok(list) => tasks(list),
        Err(kind) => format!("Err({kind})"),
    }
}

fn content(file: &Snapshot) -> String {
    match file {
        Snapshot::Missing => "不存在".into(),
        Snapshot::Unreadable(reason) => format!("无法读取 · {reason}"),
        Snapshot::Bytes(raw) if raw.is_empty() => "空文件 · 0 字节".into(),
        Snapshot::Bytes(raw) => file.items().map_or_else(
            || format!("无效清单 · {} 字节", raw.len()),
            |list| tasks(&list),
        ),
    }
}

fn amount(file: &Snapshot) -> String {
    match file {
        Snapshot::Missing => "无文件".into(),
        Snapshot::Unreadable(_) => "未核实".into(),
        Snapshot::Bytes(raw) => format!("{} 字节", raw.len()),
    }
}

struct Card {
    name: &'static str,
    ink: Color32,
    badge: String,
    top: String,
    bottom: String,
    flags: [bool; 2],
}

pub(super) fn cards(
    ui: &mut Ui,
    scene: Scenario,
    step: usize,
    report: Option<&Report>,
    pending: bool,
    small: bool,
    progress: f32,
) {
    let c = palette(ui.ctx());
    let actual = report.and_then(|r| r.actual.get(step));
    let diff = report.and_then(|r| r.differences.get(step));
    let bad = diff.is_some_and(|d| d.any());
    let preview;
    let expected = if let Some(r) = report {
        &r.expected[step]
    } else {
        preview = scene.expected(step);
        &preview
    };
    let action = match (scene, step) {
        (Scenario::Corrupt, _) => "追加丙 · 待办",
        (_, 1) => "追加甲 · 已完成",
        (_, 2) => "追加乙 · 待办",
        _ => "只读 · None",
    };
    let initial = scene.initial();
    let before = actual.map(|a| &a.before).or_else(|| {
        if step == 0 && report.is_none() {
            Some(&initial)
        } else {
            None
        }
    });
    let wanted_file = match (scene, step) {
        (Scenario::Corrupt, _) => format!("保留原始 {}", amount(&initial)),
        (_, 0) => "不存在".into(),
        _ => returned(expected),
    };
    let missing = if pending {
        "正在运行…"
    } else {
        report.map_or("运行后在这里对照", |r| r.missing(step))
    };
    let panels = [
        Card {
            name: if report.is_none() && step > 0 {
                "预计调用前"
            } else {
                "调用前"
            },
            ink: c.muted,
            badge: before.map_or_else(String::new, amount),
            top: action.into(),
            bottom: match before {
                Some(file) => content(file),
                None if report.is_some() => "无本步记录".into(),
                None if step == 1 => "不存在".into(),
                None => returned(&scene.expected(step - 1)),
            },
            flags: [false; 2],
        },
        Card {
            name: "预期结果",
            ink: c.blue,
            badge: match (scene, step) {
                (Scenario::Corrupt, _) | (_, 3) => "字节不变",
                (_, 0) => "不创建",
                (_, 1) => "新建",
                _ => "追加",
            }
            .into(),
            top: returned(expected),
            bottom: wanted_file,
            flags: [false; 2],
        },
        Card {
            name: "你的结果",
            ink: if bad { c.red } else { c.accent },
            badge: actual.map_or_else(String::new, |a| amount(&a.after)),
            top: actual.map_or_else(|| missing.into(), |a| returned(&a.returned)),
            bottom: actual.map_or_else(
                || "—".into(),
                |a| {
                    if scene == Scenario::Corrupt && a.before == a.after {
                        "原字节未变".into()
                    } else {
                        content(&a.after)
                    }
                },
            ),
            flags: diff.map_or([false; 2], |d| [d.returned, d.file]),
        },
    ];
    if small {
        for (i, card) in panels.iter().enumerate() {
            ui.push_id(i, |ui| card.draw(ui, i, true, progress));
        }
    } else {
        ui.columns(3, |cols| {
            for (i, card) in panels.iter().enumerate() {
                card.draw(&mut cols[i], i, false, progress);
            }
        });
    }
}

impl Card {
    fn draw(&self, ui: &mut Ui, slot: usize, small: bool, progress: f32) {
        let c = palette(ui.ctx());
        let border = if self.flags.contains(&true) {
            blend(c.line, c.red, 0.75)
        } else {
            c.line
        };
        let delay = slot as f32 * 0.18;
        let t = smooth((progress - delay) / 0.64);
        // Keep the hit boxes stationary. A short highlight follows the data
        // from the input to the expected outcome and finally to the real file.
        let pulse = 4. * t * (1. - t);
        let width = ui.available_width();
        let frame = Frame::new()
            .fill(blend(c.panel, self.ink, 0.075 * pulse))
            .stroke(Stroke::new(1.0_f32, blend(border, self.ink, 0.7 * pulse)))
            .corner_radius(if small { 7. } else { 11. })
            .inner_margin(if small {
                Margin::symmetric(8, 3)
            } else {
                Margin::symmetric(10, 7)
            });
        frame.show(ui, |ui| {
            ui.set_width((width - frame.total_margin().sum().x).max(1.));
            ui.spacing_mut().item_spacing = vec2(4., 4.);
            let top_label = if slot == 0 { "操作" } else { "返回" };
            if small {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 22.;
                    ui.allocate_ui(vec2(78., 22.), |ui| {
                        ui.set_min_width(78.);
                        let label = ui.label(txt(self.name, 13., self.ink).strong());
                        if !self.badge.is_empty() {
                            label.on_hover_text(&self.badge);
                        }
                    });
                    let w = (ui.available_width() - 16.) * 0.5;
                    ui.allocate_ui(vec2(w, 22.), |ui| {
                        ui.set_min_width(w);
                        field(ui, top_label, &self.top, self.flags[0], true);
                    });
                    ui.separator();
                    field(ui, "文件", &self.bottom, self.flags[1], true);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(txt(self.name, 15., self.ink).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(txt(&self.badge, 12., c.muted));
                    });
                });
                for (i, (label, value)) in [(top_label, &self.top), ("文件", &self.bottom)]
                    .into_iter()
                    .enumerate()
                {
                    let bg = if self.flags[i] {
                        blend(c.panel, c.red, 0.13)
                    } else {
                        c.raised
                    };
                    Frame::new()
                        .fill(bg)
                        .corner_radius(6.)
                        .inner_margin(Margin::symmetric(7, 3))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().interact_size.y = 25.;
                                field(ui, label, value, self.flags[i], false);
                            });
                        });
                }
            }
        });
    }
}

fn field(ui: &mut Ui, label: &str, value: &str, bad: bool, small: bool) {
    let c = palette(ui.ctx());
    ui.label(txt(label, 12., if bad { c.red } else { c.muted }));
    ui.add_space(if small { 2. } else { 4. });
    ui.add(
        Label::new(txt(
            value,
            if small { 13. } else { 14. },
            if bad { c.red } else { c.text },
        ))
        .truncate(),
    )
    .on_hover_text(value);
}

fn changes(before: &Snapshot, after: &Snapshot) -> String {
    match (before, after) {
        (Snapshot::Unreadable(_), _) | (_, Snapshot::Unreadable(_)) => "无法核对文件字节".into(),
        (Snapshot::Missing, Snapshot::Missing) => "两次观察都没有文件".into(),
        (Snapshot::Missing, _) => "创建了文件".into(),
        (_, Snapshot::Missing) => "删除了文件".into(),
        (Snapshot::Bytes(a), Snapshot::Bytes(b)) => {
            let index = a
                .iter()
                .zip(b)
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len()));
            if index == a.len() && index == b.len() {
                return format!("{} 字节完全相同", a.len());
            }
            let hex = |s: &[u8]| {
                s.get(index)
                    .map_or_else(|| "文件结束".into(), |v| format!("0x{v:02X}"))
            };
            format!("第 {} 个字节不同   {} → {}", index + 1, hex(a), hex(b))
        }
    }
}

fn display(snapshot: &Snapshot) -> String {
    match snapshot {
        Snapshot::Bytes(b) if !b.is_empty() => match std::str::from_utf8(b) {
            Ok(text) if !text.trim().is_empty() && !text.contains('\0') => text.to_owned(),
            Ok(text) => format!("{text:?}"),
            Err(_) => b
                .iter()
                .map(|v| format!("{v:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
        },
        _ => content(snapshot),
    }
}

// Short malformed payloads fit side by side even at 120% UI scale. The
// first changed byte is marked, including changes past a common prefix.
fn byte_strip(ui: &mut Ui, file: &Snapshot, peer: &Snapshot) {
    let Snapshot::Bytes(bytes) = file else { return };
    if bytes.is_empty() || bytes.len() > 12 || std::str::from_utf8(bytes).is_err() {
        return;
    }
    let c = palette(ui.ctx());
    let other = match peer {
        Snapshot::Bytes(b) => b.as_slice(),
        _ => &[],
    };
    let diff = bytes
        .iter()
        .enumerate()
        .position(|(i, byte)| other.get(i) != Some(byte));
    ui.add_space(3.);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(3., 3.);
        for (i, b) in bytes.iter().enumerate() {
            let changed = diff == Some(i) && matches!(peer, Snapshot::Bytes(_));
            let (rect, response) = ui.allocate_exact_size(vec2(22., 22.), Sense::hover());
            let ink = if changed { c.accent } else { c.muted };
            let bg = if changed { c.selected } else { c.raised };
            ui.painter().rect_filled(rect, 4., bg);
            if changed {
                ui.painter()
                    .rect_stroke(rect, 4., Stroke::new(1.0_f32, ink), StrokeKind::Inside);
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                format!("{b:02X}"),
                FontId::monospace(12.),
                ink,
            );
            response.on_hover_text(format!("第 {} 个字节  ·  0x{b:02X}", i + 1));
        }
    });
}

pub(super) fn detail(ui: &mut Ui, obs: &Observation, small: bool) {
    let c = palette(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("taskflow.json", 13., c.accent).monospace());
        ui.label(txt(changes(&obs.before, &obs.after), 13., c.text));
    });
    ui.columns(2, |cols| {
        for (i, (caption, file)) in [("调用前", &obs.before), ("调用后", &obs.after)]
            .into_iter()
            .enumerate()
        {
            let ui = &mut cols[i];
            Frame::new()
                .fill(c.panel)
                .corner_radius(9.)
                .inner_margin(if small { 6 } else { 10 })
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.;
                    let is_binary =
                        matches!(file, Snapshot::Bytes(b) if std::str::from_utf8(b).is_err());
                    let suffix = if is_binary { " · 十六进制" } else { "" };
                    ui.label(txt(
                        format!("{caption}   /   {}{suffix}", amount(file)),
                        13.,
                        if i == 0 { c.muted } else { c.blue },
                    ));
                    ui.add(
                        Label::new(txt(display(file), 13., c.text).monospace())
                            .wrap()
                            .selectable(true),
                    );
                    byte_strip(ui, file, if i == 0 { &obs.after } else { &obs.before });
                });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_diff_distinguishes_truncation_missing_and_non_utf8() {
        let empty = Snapshot::Bytes(vec![]);
        let binary = Snapshot::Bytes(vec![0x7b, 0xff]);
        assert_eq!(changes(&empty, &Snapshot::Missing), "删除了文件");
        assert_eq!(changes(&empty, &empty), "0 字节完全相同");
        assert_eq!(display(&binary), "7B FF");
        assert_eq!(
            changes(&binary, &Snapshot::Bytes(vec![0x7b])),
            "第 2 个字节不同   0xFF → 文件结束"
        );
        assert_eq!(
            changes(&binary, &Snapshot::Bytes(vec![0x7b, 0x31])),
            "第 2 个字节不同   0xFF → 0x31"
        );
    }
}
