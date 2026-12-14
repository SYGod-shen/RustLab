//! Per-window colour roles used by the shell, code editor and diagrams.
use egui::{Color32, Context, CornerRadius, Id, Stroke, Theme, Visuals};

use super::blend;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accent {
    #[default]
    Iris,
    Ice,
    Rust,
}

impl Accent {
    pub const ALL: [Self; 3] = [Self::Iris, Self::Ice, Self::Rust];
    pub fn from_key(key: &str) -> Self {
        match key {
            "ice" => Self::Ice,
            "rust" => Self::Rust,
            _ => Self::Iris,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Iris => "iris",
            Self::Ice => "ice",
            Self::Rust => "rust",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Iris => "蓝紫",
            Self::Ice => "冰蓝",
            Self::Rust => "Rust 橙",
        }
    }

    pub fn color(self, light: bool) -> Color32 {
        match (self, light) {
            (Self::Iris, false) => rgb(0xaba8ff),
            (Self::Ice, false) => rgb(0x7ecaff),
            (Self::Rust, false) => rgb(0xffab78),
            (Self::Iris, true) => rgb(0x5445c8),
            (Self::Ice, true) => rgb(0x075fa8),
            (Self::Rust, true) => rgb(0xa73c0e),
        }
    }
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub light: bool,
    pub hue: Accent,
    pub bg: Color32,
    pub panel: Color32,
    pub editor: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selected: Color32,
    pub blue: Color32,
    pub gold: Color32,
    pub red: Color32,
    pub rail: Color32,
}

impl Default for Palette {
    fn default() -> Self {
        Self::new(false, Accent::Iris)
    }
}

impl Palette {
    pub fn new(light: bool, hue: Accent) -> Self {
        let accent = hue.color(light);
        let selected = match (light, hue) {
            (false, Accent::Iris) => rgb(0x323058),
            (false, Accent::Ice) => rgb(0x1c3b57),
            (false, Accent::Rust) => rgb(0x4d3029),
            (true, Accent::Iris) => rgb(0xebe9ff),
            (true, Accent::Ice) => rgb(0xe0efff),
            (true, Accent::Rust) => rgb(0xffe9da),
        };
        // Use a contrasting second colour for two-ended diagrams.
        let blue = match (light, hue) {
            (true, Accent::Ice) => rgb(0x6742b9),
            (true, _) => rgb(0x185ba6),
            (false, Accent::Ice) => rgb(0xc0abff),
            (false, _) => rgb(0x80b4ff),
        };
        if light {
            Self {
                light,
                hue,
                accent,
                selected,
                blue,
                bg: rgb(0xf4f5fa),
                panel: Color32::WHITE,
                editor: rgb(0xfcfcff),
                raised: rgb(0xebeef6),
                line: rgb(0xd8dce9),
                text: rgb(0x1c2034),
                muted: rgb(0x555f77),
                on_accent: Color32::WHITE,
                gold: rgb(0x8c4b09),
                red: rgb(0xba2346),
                rail: rgb(0xb0b7cc),
            }
        } else {
            Self {
                light,
                hue,
                accent,
                selected,
                blue,
                bg: rgb(0x101119),
                panel: rgb(0x1b1d2b),
                editor: rgb(0x14151f),
                raised: rgb(0x262939),
                line: rgb(0x313447),
                text: rgb(0xf2f3fc),
                muted: rgb(0xa7adc5),
                on_accent: rgb(0x101119),
                gold: rgb(0xf5b774),
                red: rgb(0xff909f),
                rail: rgb(0x444860),
            }
        }
    }

    pub fn install(self, ctx: &Context) {
        ctx.set_theme(if self.light {
            Theme::Light
        } else {
            Theme::Dark
        });
        let mut v = if self.light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.override_text_color = Some(self.text);
        v.panel_fill = self.bg;
        v.window_fill = self.panel;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.line);
        v.extreme_bg_color = self.editor;
        v.faint_bg_color = self.raised;
        v.hyperlink_color = self.accent;
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        v.warn_fg_color = self.gold;
        v.error_fg_color = self.red;
        v.selection.bg_fill = blend(
            self.selected,
            self.accent,
            if self.light { 0.12 } else { 0.18 },
        );
        v.selection.stroke = Stroke::new(1.0_f32, self.accent);
        for (w, fill) in [
            (&mut v.widgets.inactive, self.raised),
            (&mut v.widgets.hovered, self.line),
            (&mut v.widgets.active, self.selected),
            (&mut v.widgets.open, self.selected),
        ] {
            w.weak_bg_fill = fill;
            w.bg_fill = fill;
            w.fg_stroke.color = self.text;
            w.corner_radius = CornerRadius::same(8);
            w.expansion = 0.;
        }
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent.gamma_multiply(0.45));
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        v.window_stroke = Stroke::new(1.0_f32, self.line);
        v.text_cursor.stroke.color = self.accent;
        v.window_corner_radius = CornerRadius::same(12);
        ctx.set_visuals(v);
        ctx.data_mut(|d| d.insert_temp(Id::new("rustlab.palette"), self));
        ctx.request_repaint();
    }
}

pub fn palette(ctx: &Context) -> Palette {
    ctx.data(|d| d.get_temp(Id::new("rustlab.palette")))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let linear = |v: u8| {
            let v = v as f32 / 255.;
            if v < 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    #[test]
    fn contrast_and_theme_are_local_to_each_window() {
        let first = Context::default();
        let second = Context::default();
        for light in [false, true] {
            for accent in Accent::ALL {
                let p = Palette::new(light, accent);
                p.install(&first);
                assert_eq!(palette(&first), p);
                assert_eq!(palette(&second), Palette::default());
                let check = |a: Color32, b: Color32| {
                    let (x, y) = (luminance(a), luminance(b));
                    assert!(
                        (x.max(y) + 0.05) / (x.min(y) + 0.05) >= 4.5,
                        "{a:?} on {b:?}"
                    );
                };
                for bg in [p.panel, p.bg, p.editor] {
                    for fg in [p.text, p.muted, p.blue, p.gold, p.red, p.accent] {
                        check(fg, bg);
                    }
                }
                check(p.on_accent, p.accent);
                check(p.accent, p.selected);
            }
        }
    }
}
