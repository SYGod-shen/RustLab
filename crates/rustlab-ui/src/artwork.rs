//! Projected glass tiles for the home banner. Only the geometry moves, never the layout.
use egui::{Color32 as C, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, vec2};

pub fn artwork(ui: &Ui, r: Rect, reveal: f32) {
    if !r.is_positive() || !ui.is_rect_visible(r) {
        return;
    }
    let (open, hover) = if super::motion_enabled(ui.ctx()) {
        let hover = super::toggle_amount(
            ui.ctx(),
            ui.id().with("glass-stack"),
            ui.rect_contains_pointer(r),
            0.26,
        );
        (reveal.clamp(0., 1.), hover)
    } else {
        (1., 0.)
    };
    let colors = super::palette(ui.ctx());
    let scene = Scene {
        colors,
        p: ui.painter_at(r),
        center: r.center(),
        scale: (r.width() / 316.).min(r.height() / 242.) * (0.94 + 0.06 * open),
    };
    let middle = 24. - 20. * open - 4. * hover;
    let lid = 5. - 49. * open - 9. * hover;
    use super::Accent::*;
    let faces = match colors.hue {
        Iris => [
            [0x5768de, 0x5f52e1, 0x7e6df0, 0x22206f],
            [0x66a0ff, 0x5f6fff, 0x997aff, 0x302da4],
            [0x6bb1ff, 0x6c5df8, 0xb98eff, 0x9997ff],
        ],
        Ice => [
            [0x3174d1, 0x2f60bf, 0x4686e4, 0x103376],
            [0x4da9ff, 0x2775e9, 0x62b5fa, 0x264dc0],
            [0x8bddff, 0x2b72ec, 0x76c2ff, 0x4db5f4],
        ],
        Rust => [
            [0xcc5031, 0xb63922, 0xee7248, 0x742938],
            [0xff915b, 0xe8532b, 0xff926c, 0x9a2730],
            [0xffc587, 0xef5929, 0xff9676, 0xffac52],
        ],
    };
    let glow = if colors.light { 0.18 } else { 0.4 };
    scene.glow(
        scene.center,
        vec2(155., 118.),
        rgb(faces[1][1]).gamma_multiply(glow),
    );
    scene.glow(
        scene.at(0., 61.),
        vec2(130., 56.),
        scene
            .shadow()
            .gamma_multiply(if colors.light { 0.3 } else { 0.85 }),
    );
    scene.circuits((r.width() / scene.scale * 0.5 - 10.).min(196.), hover);
    for ((y, w), face) in [(44., 114.), (middle, 106.), (lid, 98.)]
        .into_iter()
        .zip(faces)
    {
        scene.tile(y, w, face.map(rgb));
    }
    scene.code(lid);
}

fn rgb(hex: u32) -> C {
    C::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

struct Scene {
    colors: super::Palette,
    p: Painter,
    center: Pos2,
    scale: f32,
}

impl Scene {
    fn shadow(&self) -> C {
        match self.colors.hue {
            super::Accent::Iris => rgb(0x130f4d),
            super::Accent::Ice => rgb(0x051b52),
            super::Accent::Rust => rgb(0x501320),
        }
    }
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + vec2(x, y) * self.scale
    }

    fn glow(&self, c: Pos2, radius: Vec2, color: C) {
        let mut mesh = Mesh::default();
        mesh.colored_vertex(c, color);
        for i in 0..24 {
            let dir = Vec2::angled(std::f32::consts::TAU * i as f32 / 24.);
            mesh.colored_vertex(c + dir * radius * self.scale, C::TRANSPARENT);
            mesh.add_triangle(0, i + 1, (i + 1) % 24 + 1);
        }
        self.p.add(mesh);
    }

    fn circuits(&self, reach: f32, hover: f32) {
        let secondary = if self.colors.hue == super::Accent::Rust {
            self.colors.gold
        } else {
            self.colors.blue
        };
        for (side, color) in [(-1., secondary), (1., self.colors.accent)] {
            let at = |x, y| self.at(side * x, y);
            for (i, (x, y, end)) in [
                (111., -76., reach * 0.8),
                (130., -22., reach),
                (107., 16., reach * 0.94),
                (102., 93., reach * 0.82),
            ]
            .into_iter()
            .enumerate()
            {
                let offset = if side > 0. { 7. } else { 0. };
                let y = y + offset;
                let slope = if i.is_multiple_of(2) { 0.48 } else { -0.48 };
                let a = at(30., y + (x - 30.) * slope);
                let b = at(x, y);
                let c = at(end, y + (end - x) * slope);
                let d = c - vec2(0., 13. * self.scale);
                self.p.add(Shape::line(
                    vec![a, b, c, d],
                    Stroke::new(self.scale, color.gamma_multiply(0.35)),
                ));
                self.p
                    .circle_filled(c, 1.7 * self.scale, color.gamma_multiply(0.55));
                self.glow(d, Vec2::splat(10.), color.gamma_multiply(0.3));
                self.p.circle_filled(d, 2.4 * self.scale, color);
                if i % 2 == 1 {
                    self.p.circle_stroke(
                        d,
                        5. * self.scale,
                        Stroke::new(self.scale, color.gamma_multiply(0.5)),
                    );
                }
                if hover > 0. && hover < 1. {
                    let packet = c.lerp(b, hover);
                    let light = (hover * std::f32::consts::PI).sin();
                    self.glow(packet, Vec2::splat(8.), color.gamma_multiply(0.4 * light));
                    self.p
                        .circle_filled(packet, self.scale * 1.7, C::WHITE.gamma_multiply(light));
                }
            }
        }
    }

    fn tile(&self, y: f32, w: f32, colors: [C; 4]) {
        let center = self.at(0., y);
        let x = vec2(w * self.scale, 0.);
        let z = vec2(0., w * self.scale * 0.48);
        let down = vec2(0., 13. * self.scale);
        let corners = [-x, z, x, -z];
        let mut rim = Vec::with_capacity(36);
        let mut top = Mesh::default();
        top.colored_vertex(center, colors[1].lerp_to_gamma(colors[3], 0.48));
        for (i, &corner) in corners.iter().enumerate() {
            // A quadratic arc rounds the intersection of two straight edges.
            let start = (corners[(i + 3) % 4] - corner) * 0.16;
            let end = (corners[(i + 1) % 4] - corner) * 0.16;
            for j in 0..=8 {
                let t = j as f32 / 8.;
                let pt = center + corner + start * (1. - t).powi(2) + end * t * t;
                rim.push(pt);
                top.colored_vertex(pt, colors[i]);
            }
        }
        for i in 0..36 {
            top.add_triangle(0, i + 1, (i + 1) % 36 + 1);
        }

        // The visible half of the perimeter, from the left tangent to the right.
        let front = &rim[4..=22];
        let mut wall = Mesh::default();
        let dark = self.shadow();
        for (i, &pt) in front.iter().enumerate() {
            let highlight = (i as f32 - 9.).abs().min(3.) / 3.;
            let shade = if i < 9 { 0.47 } else { 0.69 };
            let color = colors[1].lerp_to_gamma(dark, shade * highlight);
            wall.colored_vertex(pt, color);
            wall.colored_vertex(pt + down, color.lerp_to_gamma(dark, 0.28));
            if i > 0 {
                let k = 2 * i as u32;
                wall.add_triangle(k - 2, k - 1, k);
                wall.add_triangle(k, k - 1, k + 1);
            }
        }
        self.p.add(wall);
        self.p.add(Shape::line(
            front.iter().map(|p| *p + down).collect(),
            Stroke::new(self.scale, colors[0]),
        ));
        self.p.add(top);
        self.p.add(Shape::closed_line(
            rim.iter().map(|p| center.lerp(*p, 0.9)).collect(),
            Stroke::new(self.scale, C::from_white_alpha(60)),
        ));
        self.p.add(Shape::closed_line(
            rim,
            Stroke::new(1.35 * self.scale, C::from_white_alpha(175)),
        ));

        for i in 0..3 {
            let x = w * 0.74 - 7. * i as f32;
            let led = self.at(-x, y + 6.5 + (w - x) * 0.48);
            self.glow(led, Vec2::splat(5.), colors[0].gamma_multiply(0.65));
            self.p.circle_filled(led, 1.45 * self.scale, C::WHITE);
        }
    }

    fn code(&self, y: f32) {
        // Offset strokes give the inlay a small, fixed extrusion above the glass.
        let symbol: &[&[(f32, f32)]] = &[
            &[(-19., -15.), (-35., 0.), (-19., 15.)],
            &[(7., -22.), (-7., 22.)],
            &[(19., -15.), (35., 0.), (19., 15.)],
        ];
        for (depth, color) in [
            (3., self.shadow().gamma_multiply(0.7)),
            (1.5, self.colors.hue.color(false)),
            (0., C::WHITE),
        ] {
            for line in symbol {
                let pts = line
                    .iter()
                    .map(|&(x, z)| {
                        self.at(1.1 * x - 0.65 * z, y + 0.26 * x + 0.69 * z + depth - 2.)
                    })
                    .collect();
                self.p
                    .add(Shape::line(pts, Stroke::new(6. * self.scale, color)));
            }
        }
    }
}
