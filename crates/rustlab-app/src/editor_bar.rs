use super::*;
use EditorAction::*;

pub(super) const MENU: &[(&str, EditorAction)] = &[
    ("查找    Ctrl + F", Find),
    ("替换    Ctrl + H", Replace),
    ("转到行    Ctrl + G", GoTo),
    ("撤销    Ctrl + Z", Undo),
    ("重做    Ctrl + Y", Redo),
    ("切换注释    Ctrl + /", Comment),
    ("选择下一个相同项    Ctrl + D", SelectNext),
    ("选择全部相同项    Ctrl + Shift + L", SelectAllOccurrences),
    ("切换代码折叠    Ctrl + Shift + [", Fold),
    ("展开全部    Ctrl + Shift + ]", Unfold),
    ("代码补全    F2", Complete),
    ("参数提示    Ctrl + Shift + 空格", Signature),
];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tool {
    Back,
    Forward,
    Search,
    Format,
    Compare,
}

fn icon(ui: &mut Ui, tool: Tool, label: &str, active: bool, enabled: bool) -> bool {
    let colors = palette(ui.ctx());
    let (_, r) = ui.allocate_space(vec2(28., 28.));
    let hit = ui.interact(
        r,
        ui.make_persistent_id(tool),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    hit.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let hover = if enabled { hover_amount(&hit) } else { 0. };
    let p = ui.painter();
    let color = if !enabled {
        colors.muted.gamma_multiply(0.42)
    } else if active {
        colors.accent
    } else {
        blend(colors.muted, colors.text, hover)
    };
    p.rect_filled(
        r,
        7.,
        if active {
            colors.selected
        } else {
            colors.raised.gamma_multiply(hover)
        },
    );
    let center = r.center();
    let point = |x: f32, y: f32| center + vec2(x, y);
    let stroke = Stroke::new(1.55_f32, color);
    let line = |v: &[(f32, f32)]| {
        p.add(Shape::line(
            v.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    match tool {
        Tool::Search => {
            p.circle_stroke(point(-1.5, -1.5), 5.6, stroke);
            line(&[(2.5, 2.5), (7., 7.)]);
        }
        Tool::Compare => {
            p.rect_stroke(
                Rect::from_center_size(center, vec2(16., 14.)),
                3.,
                stroke,
                StrokeKind::Middle,
            );
            line(&[(0., -7.), (0., 7.)]);
            line(&[(-6., -2.), (-2., -2.)]);
            line(&[(2., 2.), (6., 2.)]);
        }
        Tool::Format => {
            for (n, (start, end)) in [(-7., 7.), (-3., 5.), (-3., 7.), (-7., 2.)]
                .into_iter()
                .enumerate()
            {
                let y = 4. * n as f32 - 6.;
                line(&[(start, y), (end, y)]);
            }
        }
        Tool::Back | Tool::Forward => {
            let d = if tool == Tool::Back { 1. } else { -1. };
            line(&[(-2. * d, -7.), (-7. * d, -2.), (-2. * d, 3.)]);
            line(&[
                (-7. * d, -2.),
                (2. * d, -2.),
                (5. * d, -1.),
                (7. * d, 2.),
                (7. * d, 6.),
            ]);
        }
    }
    let hit = hit.on_hover_text(label);
    enabled && hit.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

impl App {
    pub(super) fn editor_bar(&mut self, ui: &mut Ui, full: bool, busy: bool) {
        let editing = self.comparison.is_none()
            && !matches!(self.run.job, Some((Action::Test | Action::Format, _)));
        ui.separator();
        if full {
            if icon(
                ui,
                Tool::Back,
                "撤销    Ctrl + Z",
                false,
                editing && self.work.editor.can_undo(),
            ) {
                self.work.editor.request(Undo);
            }
            if icon(
                ui,
                Tool::Forward,
                "重做    Ctrl + Y",
                false,
                editing && self.work.editor.can_redo(),
            ) {
                self.work.editor.request(Redo);
            }
        }
        if icon(
            ui,
            Tool::Search,
            "查找    Ctrl + F   ·   替换    Ctrl + H",
            editing && self.work.editor.is_searching(),
            editing,
        ) {
            self.work.editor.toggle_search();
        }
        if full
            && icon(
                ui,
                Tool::Format,
                "格式化项目    Alt + Shift + F",
                false,
                editing && !busy,
            )
        {
            self.launch(Action::Format);
        }
        if icon(
            ui,
            Tool::Compare,
            "对比版本    Ctrl + Shift + D",
            self.comparison.is_some(),
            !busy,
        ) {
            self.compare();
        }
    }
}
