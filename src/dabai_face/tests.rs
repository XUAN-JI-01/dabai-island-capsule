use super::*;
use crate::preview_raster::Raster;
use eframe::egui::{self, pos2};
use image::RgbaImage;

fn render(size: Vec2, ppp: f32, from: usize, to: usize, mix: f32, dark: bool, gesture: Gesture) -> RgbaImage {
    let ctx = egui::Context::default();
    let rect = Rect::from_min_size(Pos2::ZERO, size);
    let mut input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
    input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(ppp);
    let frame = ctx.run(input, |ctx| {
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("face")));
        draw(&painter, rect, from, to, mix, dark, gesture);
    });
    rasterize(&ctx, frame, size, ppp)
}

fn rasterize(ctx: &egui::Context, frame: egui::FullOutput, size: Vec2, ppp: f32) -> RgbaImage {
    let primitives = ctx.tessellate(frame.shapes, ppp);
    for prim in &primitives {
        let egui::epaint::Primitive::Mesh(mesh) = &prim.primitive else { panic!("unexpected custom rendering") };
        assert_eq!(mesh.texture_id, egui::TextureId::default(), "a face must not sample a sprite sheet");
        assert!(mesh.is_valid() && mesh.vertices.iter().all(|v| v.pos.is_finite()));
    }
    let mut raster = Raster::new((size.x * ppp).round() as usize, (size.y * ppp).round() as usize);
    raster.update_textures(&frame.textures_delta);
    raster.draw(&primitives, ppp);
    RgbaImage::from_fn(raster.w as u32, raster.h as u32, |x, y| {
        let p = raster.buf[y as usize * raster.w + x as usize];
        let [r, g, b, a] = p.map(|v| (v.clamp(0., 1.) * 255.).round() as u8);
        image::Rgba(Color32::from_rgba_premultiplied(r, g, b, a).to_srgba_unmultiplied())
    })
}

fn solid_bounds(image: &RgbaImage) -> Rect {
    let mut bounds = Rect::NOTHING;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] >= 215 {
            bounds.extend_with(pos2(x as f32, y as f32));
        }
    }
    bounds
}

#[test]
fn capsule_desk_dabai_expression_artwork() {
    let gesture = Gesture::default();
    let size = vec2(200., 108.);
    let mut gallery = std::collections::HashSet::new();
    for face in 0..NAMES.len() {
        for dark in [false, true] {
            let image = render(size, 1., face, face, 1., dark, gesture);
            assert!(
                image.get_pixel(2, 2)[3] == 0 && image.get_pixel(100, 12)[3] == 0,
                "background behind {}",
                NAMES[face]
            );
            let eye_bottom = solid_bounds(&image);
            assert!(eye_bottom.width() > 85. && eye_bottom.height() > 6., "empty {}", NAMES[face]);
            if !dark {
                assert!(gallery.insert(image.as_raw().clone()), "duplicate {}", NAMES[face]);
            }
            if let Some(dir) = std::env::var_os("CAPSULE_DESK_SHOTS") {
                let suffix = if dark { "-ink" } else { "" };
                image.save(std::path::Path::new(&dir).join(format!("face-{face}-0{suffix}.png"))).unwrap();
            }
        }
    }
    let light = render(size, 1., 0, 0, 1., false, gesture);
    let ink = render(size, 1., 0, 0, 1., true, gesture);
    for x in [49, 151] {
        assert!(light.get_pixel(x, 54)[0] > 219 && light.get_pixel(x, 54)[3] > 248);
        assert!(ink.get_pixel(x, 54)[0] < 60 && ink.get_pixel(x, 54)[3] > 248);
    }
    assert!(light.get_pixel(100, 54)[3] > 210, "the neutral bridge must join the two round eyes at their centers");
}

#[test]
fn capsule_desk_dabai_payroll_eye_signature_at_real_size() {
    let size = vec2(38., 20.);
    let bounds = Rect::from_min_size(Pos2::ZERO, size);
    let rect = Rect::from_center_size(bounds.center(), vec2(34.6, 18.));
    for expression in [0, 3, 20, 17, 22, 14] {
        let ctx = egui::Context::default();
        let output = ctx.run(egui::RawInput { screen_rect: Some(bounds), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                on_progress(&Card::new(ui, Pos2::ZERO, bounds), rect, expression, expression, 1., 0.1, Vec2::ZERO);
            });
        });
        let eyes: Vec<_> = output.shapes.iter().filter_map(|s| match &s.shape {
            Shape::Mesh(mesh) => Some(mesh.vertices.iter().filter(|v| v.color.a() > 210)
                .fold(Rect::NOTHING, |bounds, v| bounds.union(Rect::from_min_max(v.pos, v.pos)))),
            _ => None,
        }).take(2).collect();
        let [left, right] = eyes.as_slice() else { panic!("missing the eye pair") };
        assert!((left.size() - right.size()).length() < 0.03 && (left.center().y - right.center().y).abs() < 0.03);
        if expression == 14 {
            assert!(left.height() < left.width() * 0.55);
        } else {
            assert!((left.width() - left.height()).abs() < 0.05 && left.width() > 5.,
                "the normal eye pair and greetings must retain equal round dark disks");
        }
        let line = output.shapes.iter().find_map(|s| match &s.shape {
            Shape::QuadraticBezier(line) => Some(line),
            _ => None,
        }).expect("a single connecting line");
        assert!(line.points.iter().all(|p| (p.y - left.center().y).abs() < 0.05));
        assert!(line.stroke.width <= 1.);
        let image = rasterize(&ctx, output, size, 1.);
        for eye in [left, right] {
            let px = image.get_pixel(eye.center().x as u32, eye.center().y as u32);
            assert!(px[0] < 60 && px[1] < 70 && px[3] > 220, "eye needs a dark solid core at 1x");
        }
        let join = image.get_pixel((size.x / 2.) as u32, (size.y / 2.) as u32);
        assert!(join[3] > 65 && join[0] < 85, "the inter-eye bridge must survive rasterization");
    }
}

#[test]
fn capsule_desk_dabai_face_moves_blinks_and_morphs_at_destination_scale() {
    let calm = Gesture::default();
    for size in [vec2(32., 19.), vec2(47., 28.), vec2(200., 108.)] {
        let at_one = render(size, 1., 0, 0, 1., false, calm);
        let at_two = render(size, 2., 0, 0, 1., false, calm);
        let width1 = solid_bounds(&at_one).width();
        let width2 = solid_bounds(&at_two).width();
        assert!((width2 * 0.5 - width1).abs() < 2., "scale drift at {size:?}");
    }
    let size = vec2(200., 108.);
    let bounds = |g| solid_bounds(&render(size, 1., 0, 0, 1., false, g));
    let open = bounds(calm);
    let closed = bounds(Gesture { blink: 1., ..calm });
    assert!(closed.height() < open.height() * 0.45);
    let pressing = bounds(Gesture { look: vec2(1., 0.5), press: 1., ..calm });
    assert!(pressing.width() > open.width() && pressing.height() < open.height());
    assert!(pressing.center().x > open.center().x + 3.);
    let mid = render(size, 1., 0, 1, 0.50, false, calm);
    let happy = render(size, 1., 0, 1, 1., false, calm);
    // Compare the left lid itself. A sparkle can sit above the eye line.
    let left_lid = |image: &RgbaImage| (0..image.height()).filter(|&y| image.get_pixel(48, y)[3] >= 215).count();
    let mid_height = left_lid(&mid);
    assert!(mid_height > left_lid(&happy) && (mid_height as f32) < open.height());
    assert_eq!(happy, render(size, 1., 1, 1, 1., false, calm));
}

#[test]
fn capsule_desk_dabai_face_schedules_only_visible_blink_frames() {
    let mut blinked = false;
    let mut asleep = 0;
    for n in 0..600 {
        let frame = blink_clock(n as f64 / 60., false);
        let lid = frame.amount;
        let next = frame.next.as_secs_f64();
        assert!((0.0..=1.).contains(&lid) && next.is_finite() && next > 0.);
        if lid > 0.95 {
            blinked = true;
        }
        if next > 0.25 {
            asleep += 1;
            assert_eq!(lid, 0.);
        }
    }
    assert!(blinked && asleep > 500);
}

#[test]
fn idle_blinks_survive_late_frames_and_long_uptimes() {
    for napping in [false, true] {
        let mut time = 86_400.0;
        let mut peaks = Vec::new();
        let mut peak = 0_f32;
        let mut frames = 0;
        while time < 86_580. {
            let frame = blink_clock(time, napping);
            if frame.active {
                peak = peak.max(frame.amount);
            } else if peak > 0. {
                peaks.push(peak);
                peak = 0.;
            }
            // An otherwise idle window can deliver each requested frame 32 ms late.
            time += frame.next.as_secs_f64() + 0.032;
            frames += 1;
        }
        if napping {
            assert!((12..=14).contains(&peaks.len()));
            assert!(peaks.iter().all(|p| *p > 0.98));
        } else {
            assert!((39..=42).contains(&peaks.iter().filter(|p| **p > 0.98).count()));
            assert!(peaks.iter().any(|p| (0.78..0.90).contains(p)), "occasional softer second blink");
        }
        assert!(frames < 520, "the face must sleep between gestures");
    }
}

#[test]
fn napping_eyes_peek_at_resident_and_home_scale() {
    for size in [vec2(47., 28.), vec2(200., 108.)] {
        let closed = render(size, 1., 14, 14, 1., false, Gesture::default());
        let peek = render(size, 1., 14, 14, 1., false, Gesture { peek: 1., ..Default::default() });
        let solid = |img: &RgbaImage, x| (0..img.height()).filter(|&y| img.get_pixel(x, y)[3] >= 160).count();
        for portion in [0.25, 0.75] {
            let x = (size.x * portion) as u32;
            assert!(solid(&peek, x) > solid(&closed, x), "both eyes should open at {size:?}");
        }
        let middle = (size.x * 0.5) as u32;
        assert!((0..closed.height()).any(|y| closed.get_pixel(middle,y)[3] > 60));
        assert!((0..closed.height()).all(|y| closed.get_pixel(middle,y) == peek.get_pixel(middle,y)),
            "the connecting line must not move during a sleepy peek");
    }
}

#[test]
fn capsule_desk_v303_gesture_faces_read_on_the_payroll_marker_at_one_x() {
    let size = vec2(38., 20.);
    let rect = Rect::from_min_size(Pos2::ZERO, size);
    let render = |id| {
        let ctx = egui::Context::default();
        let frame = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                // The reduced-motion pose should convey the entire expression in one frame.
                ui.style_mut().animation_time = 0.;
                on_progress(&Card::new(ui, Pos2::ZERO, rect), rect, id, id, 1., 0., Vec2::ZERO);
            });
        });
        rasterize(&ctx, frame, size, 1.)
    };
    let neutral = render(0);
    let mut previous = Vec::new();
    for id in [ANGRY, DIZZY, BORED, 14] {
        let portrait = render(id);
        let difference = |other: &RgbaImage| portrait.pixels().zip(other.pixels()).filter(|(a,b)| {
            a.0.iter().zip(&b.0).any(|(a,b)| a.abs_diff(*b)>26)
        }).count();
        assert!(difference(&neutral)>5 && previous.iter().all(|other| difference(other)>5), "unreadable {}", NAMES[id]);
        previous.push(portrait);
    }
}
