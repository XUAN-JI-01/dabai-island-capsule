//! Dàbái is drawn at the destination scale. The expressions share two
//! deformable eyes and their thin bridge, from the resident bar to Home.
use crate::{
    anim::{hash01, lerp, smoothstep},
    paint::Card,
};
use eframe::egui::{vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2};
use std::f32::consts::PI;
use std::time::Duration;

mod marks;

pub(crate) const ANGRY: usize = 6;
pub(crate) const DIZZY: usize = 30;
pub(crate) const BORED: usize = 31;

pub(crate) const NAMES: [&str; 32] = [
    "平静",
    "开心",
    "脸红",
    "眨眼",
    "心动",
    "注意",
    "生气",
    "哭泣",
    "担心",
    "惊喜",
    "思考",
    "灵感",
    "专注",
    "听歌",
    "打盹",
    "飞吻",
    "调皮",
    "用力",
    "害羞",
    "得意",
    "抱心",
    "受挫",
    "庆祝",
    "饼干",
    "礼物",
    "收到来信",
    "侧耳倾听",
    "搬运文件",
    "专注冲刺",
    "充电中",
    "晕乎乎",
    "无聊",
];

/// Radii, curvature of the eyelid, slope at the inside corner and eye level.
/// Changing curvature with the aperture makes a smile readable without props.
#[derive(Clone, Copy)]
struct Eye {
    width: f32,
    height: f32,
    curve: f32,
    tilt: f32,
    y: f32,
}

const fn eye(width: f32, height: f32, curve: f32, tilt: f32, y: f32) -> Eye {
    Eye { width, height, curve, tilt, y }
}

impl Eye {
    fn blend(self, to: Eye, mix: f32) -> Eye {
        eye(
            lerp(self.width, to.width, mix),
            lerp(self.height, to.height, mix),
            lerp(self.curve, to.curve, mix),
            lerp(self.tilt, to.tilt, mix),
            lerp(self.y, to.y, mix),
        )
    }
}

const OPEN: Eye = eye(7.8, 7.8, 0., 0., 0.);
const BRIGHT: Eye = eye(7.4, 9.6, 0., 0., -1.);
const BEAM: Eye = eye(8.9, 2.1, -5.7, 0.6, 1.3);
const SOFT: Eye = eye(7.8, 4.2, -2.1, 0.3, 0.8);
const WINK: Eye = eye(8.2, 1.7, -2.8, -0.6, 1.0);
const SLEEP: Eye = eye(8.5, 1.6, 3.2, 0.6, 1.7);
const WORRIED: Eye = eye(7.1, 5.2, 0.9, -2.8, 0.9);
const STEADY: Eye = eye(7.4, 5.7, -0.4, 1.8, 0.);
const SQUINT: Eye = eye(8.0, 1.95, -1.5, 3.4, 1.5);

#[derive(Clone, Copy)]
struct Expression {
    eyes: [Eye; 2],
    spread: f32,
    sag: f32,
}

const fn face(left: Eye, right: Eye, spread: f32, sag: f32) -> Expression {
    Expression { eyes: [left, right], spread, sag }
}

// The order is persisted in reactions and used by the gallery and activity cues.
const EXPRESSIONS: [Expression; NAMES.len()] = [
    face(OPEN, OPEN, 24.0, 0.),      // calm: two equal dots on one straight line
    face(BEAM, BEAM, 24.0, 2.4),     // happy
    face(SOFT, SOFT, 22.5, 2.2),     // blushing
    face(OPEN, WINK, 24.0, 1.3),     // wink
    face(eye(8.7, 7.6, 0., 0., 0.), eye(8.7, 7.6, 0., 0., 0.), 23.7, 1.9), // in love
    face(BRIGHT, OPEN, 25.0, 0.2),   // alert
    face(eye(7.3, 4.6, 0.4, 4.0, 0.), eye(7.3, 4.6, 0.4, 4.0, 0.), 22.4, 0.),
    face(WORRIED, WORRIED, 23.3, -1.0), // crying
    face(OPEN, WORRIED, 23.2, -1.1),    // worried
    face(eye(7.7, 10.3, 0., 0., -1.2), eye(7.7, 10.3, 0., 0., -1.2), 25.4, 0.),
    face(SOFT, eye(6.9, 7.8, 0., -1.2, -1.8), 23.5, 0.6), // thinking
    face(BRIGHT, eye(7.5, 6.8, -1.4, 0., 0.), 24., 1.5),  // idea
    face(STEADY, STEADY, 22.6, 0.2),                      // focus
    face(eye(7.5, 7.2, -0.3, 0., 0.), eye(7.5, 7.2, -0.3, 0., 0.), 21.2, 0.2), // music
    face(SLEEP, SLEEP, 23.2, 1.2),                        // sleepy
    face(WINK, SOFT, 23.8, 3.0),                          // kiss
    face(BEAM, eye(7.0, 6.7, -1.5, -0.4, -0.9), 24., 2.8), // cheeky
    face(SQUINT, SQUINT, 22., 0.),                        // bracing
    face(eye(7.5, 2.2, 2.4, -0.8, 0.8), SOFT, 21.9, 1.9), // bashful
    face(WINK, STEADY, 23.5, 3.8),                        // pleased
    face(BEAM, BEAM, 22.8, 2.6),                          // hugging a heart
    face(WORRIED, SLEEP, 23.4, -1.6),                     // disappointed
    face(BEAM, WINK, 24.6, 2.5),                          // celebrating
    face(SOFT, BEAM, 22.4, 2.6),                          // cookie
    face(BEAM, SOFT, 23.0, 2.2),                          // present
    face(OPEN, eye(6.8, 8.9, 0., -0.5, -0.7), 24.2, 1.1), // mail
    face(SOFT, BRIGHT, 23.6, 0.8),                        // listening
    face(STEADY, SOFT, 22.8, 1.3),                        // carrying a folder
    face(STEADY, BRIGHT, 23.0, 0.2),                      // focus sprint
    face(OPEN, SOFT, 23.8, 2.1),                          // charging
    face(eye(7.3, 5.4, 0.5, -1.8, 2.4), eye(7.5, 6.3, -1.0, 2.0, -2.0), 23.1, 0.6), // dizzy
    face(eye(8.0, 2.8, 0.1, 0.4, 1.8), eye(7.7, 3.3, -0.3, -0.5, 1.4), 23.8, 1.1), // bored
];

struct LidFrame {
    amount: f32,
    active: bool,
    next: Duration,
}

/// Sample wall time, so a late frame or a long absence never queues missed blinks.
fn blink_clock(time: f64, napping: bool) -> LidFrame {
    let (period, attack, hold, release) = if napping {
        (14.0, 0.18, 0.14, 0.26)
    } else {
        (4.4, 0.085, 0.055, 0.155)
    };
    let onset = |cycle: u64| {
        let offset = f64::from(hash01(cycle.wrapping_add(11)));
        if napping { 2.0 + 2.5 * offset } else { 1.05 + 1.35 * offset }
    };
    let time = time.max(0.);
    let cycle = (time / period).floor() as u64;
    let phase = time.rem_euclid(period);
    let end = attack + hold + release;
    let start = onset(cycle);
    let second = !napping && hash01(cycle.wrapping_add(123)) > 0.83 && phase >= start + end;
    let elapsed = phase - start - if second { 0.45 } else { 0. };
    let active = (0.0..end).contains(&elapsed);
    let (amount, delay) = if elapsed < 0. {
        (0., -elapsed)
    } else if elapsed < attack {
        (smoothstep(0., attack as f32, elapsed as f32), (attack - elapsed).min(0.025))
    } else if elapsed < attack + hold {
        (1., attack + hold - elapsed)
    } else if active {
        (1. - smoothstep((attack + hold) as f32, end as f32, elapsed as f32), (end - elapsed).min(0.025))
    } else {
        (0., period - phase + onset(cycle.wrapping_add(1)))
    };
    LidFrame { amount: if second { amount * 0.86 } else { amount }, active, next: Duration::from_secs_f64(delay.max(0.001)) }
}

#[derive(Clone, Copy, Default)]
struct Gesture {
    look: Vec2,
    press: f32,
    blink: f32,
    peek: f32,
    listening: Option<crate::pet::MusicEyes>,
}

struct Canvas<'a> {
    painter: &'a Painter,
    center: Pos2,
    scale: f32,
    dark_ink: bool,
    gesture: Gesture,
}

impl Canvas<'_> {
    fn pos(&self, x: f32, y: f32) -> Pos2 {
        let Gesture { look, press, .. } = self.gesture;
        self.center
            + vec2(
                x * (1. + 0.115 * press) + y * press * (0.10 + 0.27 * look.x),
                y * (1. - 0.31 * press) + 1.7 * press,
            ) * self.scale
    }

    fn ink(&self) -> Color32 {
        if self.dark_ink {
            Color32::from_rgb(29, 36, 40)
        } else {
            Color32::from_rgb(248, 253, 250)
        }
    }

    fn rose(&self) -> Color32 {
        if self.dark_ink {
            Color32::from_rgb(174, 57, 87)
        } else {
            Color32::from_rgb(255, 157, 174)
        }
    }
}

/// A closed lid may be concave. Triangulate between the two eyelids along
/// their width instead of fanning from the centre. Give the exterior its
/// own pixel-sized antialias band; changing the window scale never resamples art.
fn eye_shape(c: &Canvas<'_>, side: f32, eye: Eye, spread: f32, heart: f32) {
    let blink = c.gesture.blink;
    let width = eye.width * (1. + 0.07 * blink);
    let resting_height = lerp(eye.height, eye.height.max(OPEN.height * 0.72), c.gesture.peek);
    let height = lerp(resting_height, 1.35, blink);
    let curve = lerp(eye.curve, 1.3, blink);
    let tilt = -side * eye.tilt + side * c.gesture.press * 1.8;
    let center = side * spread;
    let love = heart * (1. - blink);
    let ppp = c.painter.pixels_per_point();
    // Include a sample at the midline for the cleft and point of a heart.
    let samples = 2 * (5. * (c.scale * ppp).sqrt()).ceil().clamp(6., 18.) as usize;
    let mut contour = Vec::with_capacity(2 * samples);
    for i in 0..2 * samples {
        let top = i <= samples;
        let index = if top { i } else { 2 * samples - i };
        let angle = PI * index as f32 / samples as f32;
        let u = -angle.cos();
        let cap = angle.sin().max(0.);
        let base = eye.y + tilt * u + curve * (1. - u * u);
        let mut edge = if top { -cap } else { cap };
        if love > 0. {
            let lobe = (1. - (2. * u.abs() - 1.).powi(2)).max(0.).sqrt();
            let valentine = if top { -0.14 * cap - 0.95 * lobe } else { 1.17 * (1. - u.abs()) };
            edge = lerp(edge, valentine, love);
        }
        contour.push(c.pos(center + u * width, base + height * edge));
    }

    let upper = c.ink().lerp_to_gamma(c.rose(), heart);
    let lower = if c.dark_ink { Color32::from_rgb(21, 39, 47) } else { Color32::from_rgb(223, 245, 240) };
    let lower = lower.lerp_to_gamma(c.rose(), heart);
    let glow = !c.dark_ink && c.scale * ppp >= 0.43;
    let fringe = if glow {
        Color32::from_rgba_unmultiplied(162, 228, 224, 22)
            .lerp_to_gamma(Color32::from_rgba_unmultiplied(255, 173, 186, 22), heart)
    } else {
        Color32::TRANSPARENT
    };
    let rings = if glow { 3 } else { 2 };
    let count = contour.len();
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(count * rings);
    mesh.indices.reserve(6 * (samples + count * (rings - 1)));
    for (i, point) in contour.iter().enumerate() {
        let tangent = contour[(i + 1) % count] - contour[(i + count - 1) % count];
        let outward = vec2(tangent.y, -tangent.x).normalized();
        mesh.colored_vertex(*point, if i < samples { upper } else { lower });
        mesh.colored_vertex(*point + outward * (0.8 / ppp), fringe);
        if glow {
            mesh.colored_vertex(*point + outward * (0.8 / ppp + 1.4 * c.scale), Color32::TRANSPARENT);
        }
    }
    let top = |i: usize| (i * rings) as u32;
    let bottom = |i: usize| top((count - i) % count);
    for i in 0..samples {
        if i > 0 {
            mesh.add_triangle(top(i), bottom(i + 1), bottom(i));
        }
        if i + 1 < samples {
            mesh.add_triangle(top(i), top(i + 1), bottom(i + 1));
        }
    }
    for i in 0..count {
        let current = top(i);
        let next = top((i + 1) % count);
        for ring in 0..rings as u32 - 1 {
            mesh.add_triangle(current + ring, current + ring + 1, next + ring + 1);
            mesh.add_triangle(current + ring, next + ring + 1, next + ring);
        }
    }
    c.painter.add(Shape::mesh(mesh));
}

fn draw(painter: &Painter, rect: Rect, from: usize, to: usize, mix: f32, dark_ink: bool, gesture: Gesture) {
    if !rect.is_positive() || !painter.clip_rect().intersects(rect) || painter.opacity() <= 0.001 {
        return;
    }
    let from = from.min(EXPRESSIONS.len() - 1);
    let to = to.min(EXPRESSIONS.len() - 1);
    let mix = mix.clamp(0., 1.);
    let a = EXPRESSIONS[from];
    let b = EXPRESSIONS[to];
    let scale = (rect.width() / 92.).min(rect.height() / 50.);
    let music = lerp(u8::from(from == 13) as f32, u8::from(to == 13) as f32, mix);
    // Halfway between the headband crown and the earcups, in face units.
    let anchor = rect.center() + vec2(0., 8.0 * music * scale);
    let eye_shift = vec2(gesture.look.x * lerp(8.8, 5.6, music), gesture.look.y * 4.9);
    let c = Canvas {
        painter,
        center: anchor + eye_shift * scale,
        scale,
        dark_ink,
        gesture,
    };
    let eyes = std::array::from_fn::<_, 2, _>(|side| {
        let sample = |id: usize| {
            if id == 13 {
                if let Some(mood) = gesture.listening {
                    return EXPRESSIONS[mood.from].eyes[side].blend(EXPRESSIONS[mood.to].eyes[side], mood.amount);
                }
            }
            EXPRESSIONS[id].eyes[side]
        };
        sample(from).blend(sample(to), mix)
    });
    let spread = lerp(a.spread, b.spread, mix);
    let sag = lerp(a.sag, b.sag, mix);
    let heart = lerp(u8::from(from == 4) as f32, u8::from(to == 4) as f32, mix);
    let bridge = if dark_ink { Color32::from_rgb(57, 76, 82) } else { Color32::from_rgb(200, 224, 221) };
    // Meet each eye at its inside corner so even the thinnest smiling lid
    // stays physically connected to the bridge.
    let inset = 0.82;
    let join = |e: Eye| {
        e.y + inset * (e.tilt - gesture.press * 1.8) + lerp(e.curve, 1.3, gesture.blink) * (1. - inset * inset)
    };
    let y1 = join(eyes[0]);
    let y2 = join(eyes[1]);
    let join_width = inset * (1. + 0.07 * gesture.blink);
    let x1 = -spread + eyes[0].width * join_width;
    let x2 = spread - eyes[1].width * join_width;
    c.quad((x1, y1), ((x1 + x2) * 0.5, (y1 + y2) * 0.5 + sag * 2.), (x2, y2), 1.75, bridge);
    eye_shape(&c, -1., eyes[0], spread, heart);
    eye_shape(&c, 1., eyes[1], spread, heart);
    // The eyes track the pointer inside the headphones. The headband stays
    // put even as an expression eases in or the user looks across the desk.
    let head = Canvas { center: anchor, ..c };
    let detail = Canvas { center: anchor + eye_shift * (scale * 0.34), ..c };
    let accent = |face, opacity| marks::draw(if face == 13 { &head } else { &detail }, face, opacity);
    if from == to || mix >= 1. {
        accent(to, 1.);
    } else {
        accent(from, 1. - smoothstep(0., 0.48, mix));
        accent(to, smoothstep(0.42, 1., mix));
    }
}

pub(crate) fn preview(painter: &Painter, rect: Rect, face: usize, dark_ink: bool, blink: f32, pointer: Option<Pos2>) {
    let look = pointer.map_or(Vec2::ZERO, |p| crate::dabai_gestures::GazeWatch::at(rect, p).direction);
    draw(painter, rect, face, face, 1., dark_ink, Gesture { look, blink: blink.clamp(0., 1.), ..Default::default() });
}

fn scheduled_lids(c: &Card<'_>, time: f64, napping: bool) -> Gesture {
    if !c.live || c.face_pointer.is_some_and(|frame| !frame.face_visible) {
        return Gesture::default();
    }
    let lids = blink_clock(time, napping);
    if let Some(frame) = c.face_pointer {
        frame.blinking.set(frame.blinking.get() || lids.active);
        frame.next_blink.set(frame.next_blink.get().min(lids.next));
    } else {
        c.ui.ctx().request_repaint_after(lids.next);
    }
    if napping { Gesture { peek: lids.amount, ..Default::default() } }
    else { Gesture { blink: lids.amount, ..Default::default() } }
}

/// At just 38 points wide the eye pair is the character's identifying detail.
/// Translate it as one piece; only the shell squeezes or the lids blink.
pub(crate) fn on_progress(c: &Card<'_>, rect: Rect, from: usize, to: usize, mix: f32, time: f64, gaze: Vec2) {
    if !c.painter.clip_rect().intersects(rect) || c.painter.opacity() <= 0.001 { return; }
    let animate = c.live && crate::bar_layout::animations_enabled() && c.ui.style().animation_time > 0.;
    let mix = if animate { mix } else { 1. };
    let rest = lerp(u8::from(from == 14) as f32, u8::from(to == 14) as f32, mix);
    let miniature_eye = |id: usize, side: usize| match id {
        DIZZY | BORED => EXPRESSIONS[id].eyes[side],
        14 => Eye { height: 3.4, ..OPEN },
        _ => OPEN,
    };
    let left = miniature_eye(from, 0).blend(miniature_eye(to, 0), mix);
    let right = miniature_eye(from, 1).blend(miniature_eye(to, 1), mix);
    let scale = (rect.width() / 92.).min(rect.height() / 50.);
    let center = rect.center() + vec2(gaze.x * 6.0, gaze.y * 3.6) * scale;
    let canvas = Canvas {
        painter: &c.painter, center, scale, dark_ink: true,
        gesture: if animate { scheduled_lids(c, time, rest >= 0.999) } else { Gesture::default() },
    };
    let ctx = c.ui.ctx();
    let layer = c.painter.layer_id();
    let start = crate::skin_paint::shape_count(ctx, layer);
    canvas.quad((-24., left.y), (0., (left.y + right.y) / 2.), (24., right.y), 1.75, Color32::from_rgb(54, 61, 63));
    eye_shape(&canvas, -1., left, 24., 0.);
    eye_shape(&canvas, 1., right, 24., 0.);
    // Compact marks come from the same vector palette. Keep the two dark
    // disks readable at 1x even when the large portrait uses heart-shaped eyes.
    let accent = |id, opacity| match id {
        4 => marks::draw(&canvas, 15, opacity),
        22 => marks::draw(&canvas, 19, opacity),
        _ => marks::draw(&canvas, id, opacity),
    };
    if from == to || mix >= 1. { accent(to, 1.); } else {
        accent(from, 1. - smoothstep(0., 0.48, mix));
        accent(to, smoothstep(0.42, 1., mix));
    }
    crate::skin_paint::tone_since(ctx, layer, start, |color, _| color);
}

pub(crate) fn in_rect(
    c: &Card<'_>,
    rect: Rect,
    from: usize,
    face: usize,
    mix: f32,
    t: f64,
    dark_ink: bool,
    look: Vec2,
    press: f32,
    listening: Option<crate::pet::MusicEyes>,
) {
    if !c.painter.clip_rect().intersects(rect) || c.painter.opacity() <= 0.001 {
        return;
    }
    let animated = crate::bar_layout::animations_enabled() && c.ui.style().animation_time > 0.;
    let look = look.clamp(Vec2::splat(-1.), Vec2::splat(1.));
    let gesture = if animated {
        let lids = scheduled_lids(c, t, face == 14 && (mix >= 1. || from == face));
        Gesture { look, press: press.clamp(-0.15, 1.), listening, ..lids }
    } else {
        Gesture { look, ..Default::default() }
    };
    let ctx = c.ui.ctx();
    let layer = c.painter.layer_id();
    let start = crate::skin_paint::shape_count(ctx, layer);
    draw(&c.painter, rect, from, face, if animated { mix } else { 1. }, dark_ink, gesture);
    // These inks are selected for the actual background. Applying the general
    // skin mapping a second time would turn graphite eyes back into paper.
    crate::skin_paint::tone_since(ctx, layer, start, |color, _| color);
}

pub(crate) fn paint(c: &Card<'_>, cx: f32, face: usize, t: f64, dark_ink: bool) {
    in_rect(c, c.rect(cx - 23.5, 1., 47., 28.), face, face, 1., t, dark_ink, Vec2::ZERO, 0., None);
}

#[cfg(test)]
mod tests;
