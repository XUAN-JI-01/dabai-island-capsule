//! Interactive, resolution-independent portrait for the two workday scenes.
use crate::app::ShiftOccasion;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Paint, Path, PathBuilder, PixmapMut,
    Point, Rect, SpreadMode, Stroke, Transform,
};

type Ink = [u8; 3];
const WHITE: Ink = [255, 255, 252];
const COOL: Ink = [174, 195, 201];
const FACE: Ink = [32, 39, 43];
const MILK: Ink = [247, 249, 244];

struct Figure<'a> {
    canvas: PixmapMut<'a>,
    transform: Transform,
}

fn color(ink: Ink) -> Color {
    Color::from_rgba8(ink[0], ink[1], ink[2], 255)
}

impl Figure<'_> {
    fn surface(&mut self, path: &Path, from: Ink, to: Ink) {
        let bounds = path.bounds();
        let mut paint = Paint::default();
        paint.set_color(color(from));
        if from != to {
            if let Some(shader) = LinearGradient::new(
                Point::from_xy(bounds.left() + bounds.width() * 0.30, bounds.top()),
                Point::from_xy(bounds.left() + bounds.width() * 0.67, bounds.bottom()),
                vec![
                    GradientStop::new(0., color(from)),
                    GradientStop::new(
                        0.58,
                        Color::from_rgba8(
                            ((from[0] as u16 * 3 + to[0] as u16) / 4) as u8,
                            ((from[1] as u16 * 3 + to[1] as u16) / 4) as u8,
                            ((from[2] as u16 * 3 + to[2] as u16) / 4) as u8,
                            255,
                        ),
                    ),
                    GradientStop::new(1., color(to)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = shader;
            }
        }
        self.canvas
            .fill_path(path, &paint, FillRule::Winding, self.transform, None);
    }
    fn shape(&mut self, from: Ink, to: Ink, sketch: impl FnOnce(&mut PathBuilder)) {
        let mut p = PathBuilder::new();
        sketch(&mut p);
        p.close();
        if let Some(path) = p.finish() {
            self.surface(&path, from, to);
        }
    }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, top: Ink, bottom: Ink) {
        if let Some(rect) = Rect::from_xywh(x - rx, y - ry, rx * 2., ry * 2.) {
            if let Some(path) = PathBuilder::from_oval(rect) {
                self.surface(&path, top, bottom);
            }
        }
    }
    fn line(&mut self, ink: Ink, alpha: u8, width: f32, sketch: impl FnOnce(&mut PathBuilder)) {
        let mut p = PathBuilder::new();
        sketch(&mut p);
        let Some(path) = p.finish() else { return };
        let mut paint = Paint::default();
        paint.set_color_rgba8(ink[0], ink[1], ink[2], alpha);
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        self.canvas
            .stroke_path(&path, &paint, &stroke, self.transform, None);
    }

    fn feet_and_body(&mut self, breath: f32, lunch: bool) {
        self.shape([225, 236, 236], COOL, |p| {
            p.move_to(72., 168.);
            p.cubic_to(67., 183., 65., 206., 63., 218.);
            p.cubic_to(62., 228., 69., 233., 80., 231.);
            p.cubic_to(89., 231., 94., 223., 95., 214.);
            p.line_to(99., 179.);
        });
        self.shape(MILK, COOL, |p| {
            p.move_to(102., 178.);
            p.cubic_to(103., 197., 106., 220., 111., 228.);
            p.cubic_to(117., 236., 135., 233., 136., 224.);
            p.cubic_to(138., 217., 132., 190., 129., 172.);
        });
        // Broad, soft belly and narrow shoulders have a continuous tangent.
        self.shape(WHITE, [206, 219, 221], |p| {
            p.move_to(96., 59. + breath);
            p.cubic_to(117., 57. + breath, 131., 69., 137., 92.);
            p.cubic_to(144., 114., 155., 135., 157., 155.);
            p.cubic_to(160., 187., 141., 202., 107., 204.);
            p.cubic_to(80., 207., 49., 200., 44., 179.);
            p.cubic_to(37., 153., 50., 121., 56., 104.);
            p.cubic_to(64., 78., 69., 64., 88., 60. + breath);
        });
        self.line([156, 177, 181], 103, 0.9, |p| {
            p.move_to(49., 165.);
            p.cubic_to(64., 184., 114., 195., 150., 172.);
        });
        if !lunch {
            self.oval(
                119.,
                86. + breath,
                4.1,
                4.1,
                [196, 210, 211],
                [179, 198, 201],
            );
            self.oval(
                119.,
                85.8 + breath,
                3.3,
                3.3,
                [250, 251, 246],
                [216, 228, 226],
            );
            self.line([137, 157, 161], 138, 0.65, |p| {
                p.move_to(117., 86.);
                p.line_to(121., 86.);
            });
        }
    }

    fn waving(&mut self, phase: f32, reaction: f32) {
        self.shape(MILK, COOL, |p| {
            p.move_to(65., 78.);
            p.cubic_to(51., 76., 41., 99., 37., 116.);
            p.cubic_to(35., 132., 32., 146., 30., 154.);
            p.cubic_to(29., 163., 34., 169., 40., 167.);
            p.cubic_to(46., 168., 51., 160., 53., 151.);
            p.cubic_to(59., 137., 65., 123., 70., 111.);
            p.cubic_to(76., 96., 75., 83., 65., 78.);
        });
        // The raised palm and upper arm share one contour. The fingertips spread
        // a little on contact while the shoulder stays anchored to the torso.
        let dx = phase * 3. + reaction * 3.;
        let dy = -reaction * 8.;
        self.shape(WHITE, [188, 209, 211], |p| {
            p.move_to(130., 79.);
            p.cubic_to(142., 76., 151., 94., 155., 99.);
            p.cubic_to(162., 94., 164. + dx, 79. + dy, 165. + dx, 68. + dy);
            p.cubic_to(
                160. + dx,
                65. + dy,
                156. + dx,
                60. + dy,
                158. + dx,
                57. + dy,
            );
            p.cubic_to(
                160. + dx,
                54. + dy,
                164. + dx,
                58. + dy,
                167. + dx,
                60. + dy,
            );
            p.cubic_to(
                166. + dx,
                50. + dy,
                165. + dx,
                44. + dy,
                168. + dx,
                43. + dy,
            );
            p.cubic_to(
                171. + dx,
                42. + dy,
                172. + dx,
                50. + dy,
                173. + dx,
                55. + dy,
            );
            p.cubic_to(
                173. + dx,
                47. + dy,
                173. + dx,
                40. + dy,
                176. + dx,
                40. + dy,
            );
            p.cubic_to(
                180. + dx,
                40. + dy,
                178. + dx,
                51. + dy,
                179. + dx,
                55. + dy,
            );
            p.cubic_to(
                181. + dx,
                50. + dy,
                182. + dx,
                45. + dy,
                185. + dx,
                47. + dy,
            );
            p.cubic_to(
                187. + dx,
                49. + dy,
                184. + dx,
                56. + dy,
                184. + dx,
                61. + dy,
            );
            p.cubic_to(184. + dx, 76. + dy, 180., 95., 174., 109.);
            p.cubic_to(167., 128., 155., 138., 143., 129.);
            p.cubic_to(132., 122., 124., 106., 122., 97.);
            p.cubic_to(120., 89., 123., 82., 130., 79.);
        });
    }

    fn serve_lunch(&mut self, t: f32, reaction: f32, reduced: bool) {
        let lift = -reaction * 6.;
        let y = 133. + lift;
        self.shape([239, 163, 105], [173, 78, 53], |p| {
            p.move_to(62., y);
            p.cubic_to(64., y + 13., 75., y + 24., 89., y + 25.);
            p.line_to(107., y + 25.);
            p.cubic_to(122., y + 24., 135., y + 12., 136., y);
            p.line_to(62., y);
        });
        self.oval(99., y, 37., 7.4, [255, 223, 164], [248, 188, 124]);
        self.oval(99., y, 33.3, 4.8, [180, 103, 60], [232, 167, 95]);
        for (x, dy, r) in [(82., -0.7, 3.8), (98., 0.8, 3.1), (114., -1.6, 3.4)] {
            self.oval(x, y + dy, r, 1.5, [132, 166, 90], [70, 124, 81]);
        }
        self.line([248, 211, 169], 190, 1.3, |p| {
            p.move_to(69., y + 8.);
            p.cubic_to(84., y + 15., 115., y + 16., 129., y + 8.);
        });
        for (base, delta) in [(87., 0.), (99., 1.7), (110., 3.)] {
            let wave = if reduced { 0. } else { (t * 1.4 + delta).sin() };
            self.line([183, 169, 149], 146, 1.5, |p| {
                p.move_to(base, y - 8.);
                p.cubic_to(
                    base + 5. + wave,
                    y - 14.,
                    base - 5. + wave,
                    y - 16.,
                    base + wave,
                    y - 23.,
                );
            });
        }
        self.shape(WHITE, COOL, |p| {
            p.move_to(61., 82.);
            p.cubic_to(48., 78., 39., 100., 41., 116.);
            p.cubic_to(41., 130., 51., 144. + lift, 65., 146. + lift);
            p.cubic_to(75., 149. + lift, 81., 141. + lift, 78., 136. + lift);
            p.cubic_to(78., 133. + lift, 73., 132. + lift, 67., 131. + lift);
            p.cubic_to(60., 126., 59., 118., 63., 107.);
            p.cubic_to(68., 93., 69., 86., 61., 82.);
        });
        self.shape(WHITE, COOL, |p| {
            p.move_to(133., 82.);
            p.cubic_to(145., 79., 156., 98., 157., 112.);
            p.cubic_to(159., 127., 151., 141. + lift, 137., 146. + lift);
            p.cubic_to(129., 148. + lift, 123., 145. + lift, 122., 140. + lift);
            p.cubic_to(120., 136. + lift, 125., 133. + lift, 131., 132. + lift);
            p.cubic_to(140., 127. + lift, 141., 116., 135., 107.);
            p.cubic_to(128., 96., 124., 86., 133., 82.);
        });
    }

    fn face(&mut self, center: [f32; 2], gaze: [f32; 2], blink: f32) {
        let [x, y] = center;
        self.oval(x, y, 31.6, 20.5, WHITE, [220, 229, 228]);
        let look_x = x + gaze[0].clamp(-1., 1.) * 1.9;
        let look_y = y + gaze[1].clamp(-1., 1.) * 1.25 + 0.8;
        self.line(FACE, 255, 1.15, |p| {
            p.move_to(look_x - 12.2, look_y);
            p.cubic_to(
                look_x - 5.,
                look_y + 0.35,
                look_x + 6.,
                look_y + 0.35,
                look_x + 12.2,
                look_y,
            );
        });
        for off in [-12.5, 12.5] {
            self.oval(
                look_x + off,
                look_y,
                2.75,
                2.85 * (1. - blink * 0.82),
                FACE,
                FACE,
            );
        }
    }
}

/// Draws into a tightly packed straight-alpha RGBA surface. Pointer motion is
/// normalized by the window adapter before reaching the drawing code.
pub(crate) fn draw(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    scene: ShiftOccasion,
    seconds: f32,
    gaze: [f32; 2],
    reaction: f32,
    reduced_motion: bool,
) {
    let (Ok(w), Ok(h)) = (u32::try_from(width), u32::try_from(height)) else {
        return;
    };
    let Some(mut canvas) = PixmapMut::from_bytes(pixels, w, h) else {
        return;
    };
    canvas.fill(Color::TRANSPARENT);
    let scale = (w as f32 / 200.).min(h as f32 / 250.);
    let transform = Transform::from_row(
        scale,
        0.,
        0.,
        scale,
        (w as f32 - 200. * scale) * 0.5,
        (h as f32 - 250. * scale) * 0.5,
    );
    let mut fig = Figure { canvas, transform };
    let t = if reduced_motion || !seconds.is_finite() {
        0.
    } else {
        seconds.max(0.)
    };
    let reaction = if !reaction.is_finite() {
        0.
    } else if reduced_motion {
        u8::from(reaction > 0.05) as f32
    } else {
        reaction.clamp(0., 1.)
    };
    let gaze = if reduced_motion {
        [0., 0.]
    } else {
        gaze.map(|v| if v.is_finite() { v } else { 0. })
    };
    let breath = (t * 1.65).sin() * 0.86;
    let lunch = scene == ShiftOccasion::Lunch;
    fig.feet_and_body(breath, lunch);
    if lunch {
        fig.serve_lunch(t, reaction, reduced_motion);
    } else {
        fig.waving((t * 3.).sin(), reaction);
    }
    let nod = if lunch {
        reaction * 2.6
    } else {
        -reaction * 1.0
    };
    let blink = (1. - ((t.rem_euclid(4.3) - 3.05) / 0.105).abs()).clamp(0., 1.);
    fig.face([99. + gaze[0] * 0.85, 49. + breath + nod], gaze, blink);
    // tiny-skia paints premultiplied RGBA. The layered-window compositor
    // expects straight colors here and applies output opacity once at upload.
    for texel in fig.canvas.data_mut().chunks_exact_mut(4) {
        let a = u32::from(texel[3]);
        if (1..255).contains(&a) {
            for c in &mut texel[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(
        scene: ShiftOccasion,
        time: f32,
        look: [f32; 2],
        reaction: f32,
        reduced: bool,
    ) -> Vec<u8> {
        let mut rgba = vec![0; 320 * 400 * 4];
        draw(&mut rgba, 320, 400, scene, time, look, reaction, reduced);
        rgba
    }

    #[test]
    fn portraits_have_a_transparent_silhouette_two_eyes_and_an_interactive_pose() {
        for (scene, file) in [
            (ShiftOccasion::Lunch, "lunch"),
            (ShiftOccasion::OffWork, "offwork"),
        ] {
            let idle = render(scene, 0., [0., 0.], 0., false);
            let look = render(scene, 0., [1., 0.], 0., false);
            let tap = render(scene, 0., [0., 0.], 1., false);
            assert_eq!(&idle[..4], &[0; 4]);
            let alpha = |x: usize, y: usize| idle[4 * (320 * y + x) + 3];
            assert_eq!(alpha(150, 205), 255);
            assert_eq!(alpha(8, 180), 0);
            for ex in [138, 178] {
                let i = 4 * (80 * 320 + ex);
                assert!(
                    idle[i..i + 3].iter().all(|c| *c < 65),
                    "missing round eye at {ex}"
                );
            }
            assert_ne!(idle, look);
            assert_ne!(idle, tap);
            assert_eq!(
                render(scene, 0., [0., 0.], 0., true),
                render(scene, 5., [1., 1.], 0., true)
            );
            if let Some(out) = std::env::var_os("DABAI_SCENE_REVIEW_DIR") {
                let out = std::path::PathBuf::from(out);
                for (suffix, pixels) in [("idle", idle), ("tap", tap)] {
                    image::RgbaImage::from_raw(320, 400, pixels)
                        .unwrap()
                        .save(out.join(format!("{file}-{suffix}.png")))
                        .unwrap();
                }
            }
        }
    }
}
