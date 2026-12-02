use super::*;
use crate::{
    bar_layout as bar,
    bt::{BatteryReading, BatterySource, Device, DeviceKind},
    quota::{Account, Provider, Snapshot},
};

#[cfg(windows)]
#[path = "resident_spacing_tests/windows_gpu.rs"]
mod windows_gpu;

#[test]
fn capsule_desk_resident_visible_edges_at_three_windows_scales() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for scale in [1., 1.25, 1.5] {
        let mut h = H::new();
        h.app.settings.skin = crate::model::Skin::Classic;
        h.app.settings.settings_theme = crate::settings_theme::SettingsTheme::Dark;
        h.app.settings.island_shape = crate::model::IslandShape::Pill;
        h.app.settings.pet = true;
        h.app.settings.show_clock = true;
        h.app.settings.show_bluetooth = true;
        // Crossing 100% and the low-battery threshold must exercise the resident
        // geometry itself, outside the separate transient charge notification.
        h.app.settings.bluetooth_battery_notifications = false;
        h.app.settings.bluetooth_notifications = false;
        h.app.settings.show_battery = false;
        h.app.settings.visible_pages[6] = true;
        h.app.settings.visible_pages[crate::app::BLUETOOTH_PAGE] = true;
        h.app.settings.visible_pages[crate::app::PAYROLL_PAGE] = true;
        h.app.settings.dabai.jimeng_enabled = true;
        h.app.settings.dabai.jimeng_pinned = true;
        h.app.dabai.jimeng.last = Some(std::time::Instant::now());
        h.app.dabai.jimeng.balance = Some(948.);
        h.app.settings.resident_order = [
            bar::PET,
            bar::QUOTA,
            bar::BLUETOOTH,
            bar::BATTERY,
            bar::WEATHER,
            bar::MUSIC,
            bar::FOCUS,
            bar::PERFORMANCE,
            bar::CLOCK,
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        h.app.settings.dabai.payroll=serde_json::from_value(serde_json::json!({
            "enabled":true,"pin":true,"monthly":7200,"start":"00:00","end":"23:59","days":[true,true,true,true,true,true,true],"breaks":[],"remind":false
        })).unwrap();
        for provider in [Provider::Codex, Provider::WorkBuddy] {
            let id = provider.display_name().to_owned();
            h.app.quota.config.accounts.push(Account {
                id: id.clone(),
                provider,
                alias: id.clone(),
                source: Default::default(),
                slot: None,
                enabled: true,
                pinned: true,
            });
            let value = if provider == Provider::Codex {
                Snapshot {
                    windows: vec![crate::quota::Window {
                        label: "本周".into(),
                        seconds: Some(604800),
                        remaining: 100.,
                        reset: None,
                        amount: None,
                    }],
                    ..Default::default()
                }
            } else {
                crate::quota::workbuddy::parse(&serde_json::json!({"code":0,"data":{"Packages":[{"CycleRemainCapacity":3331.61}]}})).unwrap()
            };
            h.app.quota.rows.insert(id, Ok(value));
        }
        let mut mouse = Device {
            id: "fixture-mouse".into(),
            name: "测试鼠标".into(),
            battery: Some(71),
            kind: DeviceKind::Mouse,
            reading: Some(BatteryReading::new(
                71,
                BatterySource::Gatt,
                std::time::Instant::now(),
                Some(true),
            )),
            ..Default::default()
        };
        let win = Rect::from_min_size(Pos2::ZERO, egui::vec2(WIN_W, WIN_H));
        let mut pixels =
            crate::preview_raster::Raster::new((WIN_W * scale) as usize, (WIN_H * scale) as usize);
        #[cfg(windows)]
        let mut gpu =
            std::env::var_os("CAPSULE_NATIVE_SPACING").map(|_| windows_gpu::Screenshot::new());
        let mut native_image: Option<image::RgbaImage> = None;
        let mut rect = Rect::NOTHING;
        let balances = [949., 1000., 3331., 99999., 109900., 983123., 0.];
        let hits = [
            egui::Id::new(("card", true, "dabai-pet-touch")),
            egui::Id::new(("card", true, ("quota-pin", "Codex"))),
            egui::Id::new(("card", true, ("quota-pin", "WorkBuddy"))),
            egui::Id::new(("card", true, "jimeng-pin")),
            egui::Id::new(("card", true, ("wireless-resident", "fixture-mouse"))),
            egui::Id::new(("card", true, "payroll-pin")),
        ];
        let mut anchors = None;
        for i in 0..80 + balances.len() {
            if i >= 80 {
                let next = balances[i - 80];
                h.app.dabai.jimeng.balance = Some(next);
                let wallet=crate::quota::workbuddy::parse(&serde_json::json!({"code":0,"data":{"Packages":[{"CycleRemainCapacity":next}]}})).unwrap();
                h.app.quota.rows.insert("WorkBuddy".into(), Ok(wallet));
                let percent = [99, 100, 98, 42, 7, 1, 83][i - 80];
                mouse.battery = Some(percent);
                mouse.reading = Some(BatteryReading::new(
                    percent,
                    BatterySource::Gatt,
                    std::time::Instant::now(),
                    Some(true),
                ));
            }
            let t = i as f64 / 60.;
            let mut raw = egui::RawInput {
                screen_rect: Some(win),
                time: Some(t),
                ..Default::default()
            };
            raw.viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let env = Env {
                t,
                clock: "18:05:12".into(),
                today: "2026-12-02".into(),
                bt: vec![mouse.clone()],
                bt_ready: true,
                ..Default::default()
            };
            let frame = h.ctx.run(raw, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        rect = h.app.frame(ui, win, &env).hit;
                    });
            });
            pixels.update_textures(&frame.textures_delta);
            #[cfg(windows)]
            if let Some(gpu) = gpu.as_mut() {
                gpu.upload(&frame.textures_delta);
            }
            if i == 79 {
                let jobs = h.ctx.tessellate(frame.shapes, scale);
                pixels.draw(&jobs, scale);
                #[cfg(windows)]
                if let Some(gpu) = gpu.as_mut() {
                    native_image = Some(gpu.read(&jobs, pixels.w as u32, pixels.h as u32, scale));
                }
            }
            if i >= 79 {
                let targets = hits.map(|hit| {
                    let target = h
                        .ctx
                        .read_response(hit)
                        .expect("resident click target")
                        .interact_rect;
                    (
                        (target.center().x * scale).round() as i32,
                        (target.width() * scale).round() as i32,
                    )
                });
                assert!(
                    targets.windows(2).all(|pair| pair[0].0 < pair[1].0),
                    "custom order must govern painted targets"
                );
                let positions = (h.app.resident.target.x.clone(), targets);
                if let Some(first) = &anchors {
                    assert_eq!(
                        first, &positions,
                        "changing a number shifted a neighbour @ {scale}"
                    );
                } else {
                    anchors = Some(positions);
                }
            }
        }
        let mut bytes = Vec::new();
        pixels.to_rgba8(&mut bytes);
        let image = native_image.unwrap_or_else(|| {
            image::RgbaImage::from_raw(pixels.w as u32, pixels.h as u32, bytes).unwrap()
        });
        if let Some(dir) = std::env::var_os("CAPSULE_DESK_SHOTS") {
            let p = std::path::Path::new(&dir)
                .join(format!("resident-spacing-{}.png", (scale * 100.) as u32));
            image::imageops::crop_imm(&image, 0, 0, image.width(), (52. * scale) as u32)
                .to_image()
                .save(p)
                .unwrap();
        }
        let slots = [
            bar::PET,
            bar::QUOTA,
            bar::quota_slot(1),
            bar::quota_slot(2),
            bar::BLUETOOTH,
            bar::PAYROLL,
            bar::CLOCK,
        ];
        let layout = h.app.resident.current();
        let centers: Vec<_> = slots
            .iter()
            .map(|&n| rect.center().x + layout.x[n].expect("visible item") * h.app.resident_fit())
            .collect();
        let fit = h.app.resident_fit();
        let boundary = |i: usize| {
            (centers[i] + 0.5 * layout.widths[slots[i]] * fit + centers[i + 1]
                - 0.5 * layout.widths[slots[i + 1]] * fit)
                * 0.5
        };
        let mut visible = Vec::new();
        for i in 0..centers.len() {
            let left = if i == 0 {
                rect.left() + 7.
            } else {
                boundary(i - 1)
            };
            let right = if i + 1 == centers.len() {
                rect.right() - 7.
            } else {
                boundary(i)
            };
            let mut ink = Rect::NOTHING;
            for y in
                ((rect.center().y - 10.) * scale) as u32..=((rect.center().y + 10.) * scale) as u32
            {
                for x in (left * scale).round() as u32..(right * scale).round() as u32 {
                    let [red, green, blue, _] = image.get_pixel(x, y).0;
                    if red.max(green).max(blue) > 136 {
                        ink.extend_with(egui::pos2(x as f32, y as f32));
                    }
                }
            }
            assert!(
                ink.is_positive(),
                "missing painted slot {i} @ {scale} in {rect:?}"
            );
            visible.push(ink);
        }
        let gaps: Vec<_> = visible
            .windows(2)
            .map(|p| (p[1].left() - p[0].right() - 1.) as i32)
            .collect();
        let midlines: Vec<_> = visible.iter().map(|v| v.center().y).collect();
        eprintln!("{}% gaps={gaps:?} centers={midlines:?}", scale * 100.);
        let lo = *gaps.iter().min().unwrap() as f32;
        let hi = *gaps.iter().max().unwrap() as f32;
        assert!(
            lo >= 10. * scale && hi <= 15. * scale + 1. && hi - lo <= 2.5 * scale + 0.5,
            "painted inter-group spacing {gaps:?} @ {scale}"
        );
        let top = midlines.iter().copied().fold(f32::INFINITY, f32::min);
        let bottom = midlines.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            bottom - top <= 1.5 * scale + 0.5,
            "painted centerlines {midlines:?} @ {scale}"
        );
    }
}
