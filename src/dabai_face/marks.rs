//! Small accents for context. The eye pair remains the visual anchor.
use super::Canvas;
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke};
use std::f32::consts::PI;

type Point = (f32, f32);

impl Canvas<'_> {
    fn stroke_width(&self, width: f32) -> f32 {
        (width * self.scale).max(0.72 / self.painter.pixels_per_point())
    }

    fn point(&self, p: Point) -> Pos2 {
        self.pos(p.0, p.1)
    }

    fn path(&self, points: &[Point], width: f32, color: Color32) {
        let coords: Vec<_> = points.iter().map(|&p| self.point(p)).collect();
        let width = self.stroke_width(width);
        if let (Some(first), Some(last)) = (coords.first(), coords.last()) {
            self.painter.circle_filled(*first, width / 2., color);
            self.painter.circle_filled(*last, width / 2., color);
        }
        self.painter.add(Shape::line(coords, Stroke::new(width, color)));
    }

    pub(super) fn quad(&self, start: Point, control: Point, end: Point, width: f32, color: Color32) {
        self.painter.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
            [self.point(start), self.point(control), self.point(end)],
            false,
            Color32::TRANSPARENT,
            Stroke::new(self.stroke_width(width), color),
        ));
    }

    fn dot(&self, point: Point, radius: f32, color: Color32) {
        self.painter.circle_filled(self.point(point), radius * self.scale, color);
    }

    fn plate(&self, a: Point, b: Point, radius: f32, color: Color32) {
        self.painter.rect_filled(Rect::from_two_pos(self.point(a), self.point(b)), radius * self.scale, color);
    }

    // All accent outlines used here are star-shaped around the supplied
    // interior point. A fan supports their concave lobes and tips. A thin
    // transparent rim antialiases the boundary without blurring the centre.
    fn stamp(&self, center: Point, outline: &[Point], color: Color32) {
        let points: Vec<_> = outline.iter().map(|&p| self.point(p)).collect();
        let mut mesh = Mesh::default();
        mesh.colored_vertex(self.point(center), color);
        let count = points.len();
        let winding: f32 =
            points.iter().zip(points.iter().cycle().skip(1)).map(|(a, b)| (a.x - b.x) * (a.y + b.y)).sum();
        for i in 0..count {
            let tangent = points[(i + 1) % count] - points[(i + count - 1) % count];
            let normal = egui::vec2(tangent.y, -tangent.x).normalized() * winding.signum();
            mesh.colored_vertex(points[i], color);
            mesh.colored_vertex(
                points[i] + normal * (0.75 / self.painter.pixels_per_point()),
                Color32::TRANSPARENT,
            );
        }
        for i in 0..count {
            let a = (1 + 2 * i) as u32;
            let b = (1 + 2 * ((i + 1) % count)) as u32;
            mesh.add_triangle(0, a, b);
            mesh.add_triangle(a, a + 1, b + 1);
            mesh.add_triangle(a, b + 1, b);
        }
        self.painter.add(Shape::mesh(mesh));
    }

    fn sparkle(&self, x: f32, y: f32, size: f32, color: Color32) {
        let minor = size * 0.26;
        self.stamp(
            (x, y),
            &[
                (x, y - size),
                (x + minor, y - minor),
                (x + size * 0.85, y),
                (x + minor, y + minor),
                (x, y + size),
                (x - minor, y + minor),
                (x - size * 0.85, y),
                (x - minor, y - minor),
            ],
            color,
        );
    }

    fn heart(&self, x: f32, y: f32, size: f32, color: Color32) {
        let radius = size * 0.5;
        let mut points = Vec::with_capacity(32);
        for n in 0..32 {
            let theta = PI * n as f32 / 16.;
            let u = theta.sin();
            // Full rounded lobes, short lower point and a softly cut notch.
            let px = u.powi(3);
            let py =
                (13. * theta.cos() - 5. * (2. * theta).cos() - 2. * (3. * theta).cos() - (4. * theta).cos()) / 16.;
            points.push((x + px * radius, y - py * radius));
        }
        self.stamp((x, y + size * 0.03), &points, color);
    }

    fn tear(&self, x: f32, y: f32, size: f32, color: Color32) {
        let points: Vec<_> = [
            (0., -1.),
            (0.33, -0.37),
            (0.61, 0.08),
            (0.63, 0.38),
            (0.50, 0.67),
            (0.23, 0.86),
            (-0.12, 0.88),
            (-0.43, 0.73),
            (-0.60, 0.43),
            (-0.56, 0.13),
            (-0.37, -0.31),
        ]
        .iter()
        .map(|&(dx, dy)| (x + dx * size, y + dy * size))
        .collect();
        self.stamp((x, y + size * 0.19), &points, color);
    }
}

pub(super) fn draw(c: &Canvas<'_>, face: usize, opacity: f32) {
    if opacity <= 0.003 {
        return;
    }
    let tint = |light: [u8; 3], dark: [u8; 3]| {
        let [r, g, b] = if c.dark_ink { light } else { dark };
        Color32::from_rgb(r, g, b).gamma_multiply(opacity)
    };
    let rose = c.rose().gamma_multiply(opacity);
    let honey = tint([151, 91, 20], [255, 210, 134]);
    let rain = tint([28, 109, 146], [139, 220, 241]);
    let mint = tint([27, 120, 99], [144, 226, 199]);
    let pearl = c.ink().gamma_multiply(opacity);
    let inlay = tint([255, 250, 242], [52, 76, 81]);
    // Below the size of the resident avatar, a second glint or hatch turns
    // into a loose pixel. Keep the meaningful silhouette and drop that detail.
    let detail = c.scale * c.painter.pixels_per_point() >= 0.65;
    let blush = |amount: f32| {
        for side in [-1., 1.] {
            let x = side * 29.0;
            let color = rose.gamma_multiply(amount);
            c.path(&[(x - 1.9, 7.6), (x - 3.4, 10.4)], 2.25, color);
            if detail {
                c.path(&[(x + 2.0, 8.3), (x + 0.8, 10.8)], 1.65, color);
            }
        }
    };
    match face {
        1 => {
            if detail {
                c.sparkle(32., -10.6, 2.4, honey);
            }
        }
        2 => blush(1.),
        3 => c.sparkle(33.0, -9.2, 3.9, honey),
        5 => {
            c.path(&[(30., -13.), (32., -17.)], 2.15, honey);
            c.path(&[(34., -10.7), (38., -12.5)], 1.8, honey);
        }
        super::ANGRY => {
            c.quad((-30., -10.2), (-26., -9.6), (-20.1, -6.6), 1.85, rose);
            c.quad((30., -10.2), (26., -9.6), (20.1, -6.6), 1.85, rose);
        }
        7 => {
            c.tear(28., 10.2, 4.8, rain);
            if detail {
                c.dot((27.1, 11.9), 0.72, inlay);
            }
        }
        8 => c.tear(31., -9., 3.3, rain),
        9 => {
            for side in [-1., 1.] {
                c.sparkle(side * 25.4 - 0.8, -2., 3.1, inlay);
            }
        }
        10 => {
            c.dot((31., -10.3), 1.65, rain);
            c.dot((35., -14.4), 2.65, rain);
        }
        11 => {
            c.sparkle(30.8, -12.7, 5.5, honey);
            if detail {
                c.sparkle(37.8, -10.1, 2., honey);
            }
        }
        12 => c.quad((17.3, -7.7), (22.8, -9.0), (28., -8.5), 1.65, mint),
        13 => {
            c.quad((-39., 0.), (-39., -17.), (-21., -19.), 2.6, rain);
            c.quad((-21., -19.), (0., -26.), (21., -19.), 2.6, rain);
            c.quad((21., -19.), (39., -17.), (39., 0.), 2.6, rain);
            c.plate((-41.9, -3.), (-36.4, 7.2), 2.7, rain);
            c.plate((36.4, -3.), (41.9, 7.2), 2.7, rain);
        }
        14 => c.path(&[(28., -8.8), (33., -9.8), (29.4, -4.3), (34.2, -5.2)], 1.5, rain),
        15 => c.heart(32.8, -10.8, 9., rose),
        16 => {
            c.plate((-2.3, 4.7), (4., 10.9), 2.9, rose);
            if detail {
                c.quad((1.4, 5.4), (2.0, 6.4), (1.6, 7.8), 0.7, inlay);
            }
        }
        17 => {
            c.path(&[(-34., -6.7), (-37., -9.1)], 1.7, honey);
            c.path(&[(-32., -10.), (-33.7, -13.6)], 1.9, honey);
        }
        18 => blush(0.79),
        19 => c.sparkle(-30., -10., 2.9, mint),
        20 => {
            c.heart(0., 12.6, 14.4, rose);
            c.dot((-6.6, 14.6), 2.1, pearl);
            c.dot((6.6, 14.6), 2.1, pearl);
        }
        21 => {
            c.path(&[(28., -11.4), (31.7, -13.), (32., -10.6), (35.8, -12.7)], 1.6, rain);
        }
        22 => {
            c.sparkle(-31.4, -11.6, 3.8, honey);
            c.path(&[(30., -10.7), (32.4, -13.5)], 2.1, rose);
            if detail {
                c.dot((35.2, -8.), 1.35, mint);
            }
        }
        23 => {
            c.dot((0., 12.7), 6.8, honey);
            for (x, y) in [(-1.9, 9.8), (2.8, 12.), (-1., 15.)] {
                c.dot((x, y), 1.05, inlay);
            }
        }
        24 => {
            c.plate((-6.4, 9.1), (6.4, 18.0), 1.5, rose);
            c.plate((-7.6, 7.8), (7.6, 11.3), 1.0, rose);
            c.path(&[(0., 8.4), (0., 17.6)], 1.5, honey);
            c.quad((0., 8.), (-6.6, 7.8), (-4.7, 4.9), 1.35, honey);
            c.quad((-4.7, 4.9), (-2.2, 3.5), (0., 8.), 1.35, honey);
            c.quad((0., 8.), (2.1, 3.1), (4.7, 5.), 1.35, honey);
            c.quad((4.7, 5.), (5.8, 7.1), (0., 8.), 1.35, honey);
        }
        25 => {
            c.plate((26.8, -17.0), (39., -8.6), 1.7, mint);
            c.path(&[(28., -15.7), (32.9, -12.2), (37.8, -15.7)], 1.15, inlay);
        }
        26 => {
            c.quad((33., -5.), (36.8, -2.), (33., 1.), 1.8, mint);
            if detail {
                c.quad((36.7, -8.), (43.8, -2.), (36.7, 4.), 1.55, mint);
            }
        }
        27 => {
            c.plate((-8.5, 8.7), (-2., 15.0), 1.4, honey);
            c.plate((-8.5, 10.9), (8.5, 17.7), 1.6, honey);
            c.dot((-7.7, 14.6), 1.9, pearl);
            c.dot((7.7, 14.6), 1.9, pearl);
        }
        28 => {
            c.dot((32., -12.4), 4.9, honey);
            c.path(&[(30.6, -18.8), (33.4, -18.8)], 1.7, honey);
            c.path(&[(32., -15.), (32., -12.3), (34.1, -11.5)], 1.15, inlay);
        }
        29 => c.stamp(
            (31.8, -11.6),
            &[(34.6, -19.), (27.6, -10.7), (31.5, -10.7), (29.5, -5.3), (37., -14.), (33.1, -14.)],
            mint,
        ),
        super::DIZZY => {
            // A single level-changing orbit reads even when motion is reduced.
            c.quad((-17., -9.8), (-9., -17.6), (10., -15.9), 1.65, honey);
            c.quad((10., -15.9), (22., -14.5), (16., -10.4), 1.6, honey);
            c.sparkle(-17.5, -9.6, 2.7, honey);
            if detail { c.dot((20., -16.9), 1.15, mint); }
        }
        super::BORED => {
            // A quiet, level gaze and a trailing ellipsis, distinct from sleep.
            c.dot((31.4, -8.6), 1.65, rain);
            c.dot((35.9, -9.1), 1.32, rain);
            if detail { c.dot((39.7, -9.4), 1.02, rain); }
        }
        _ => {}
    }
}
