#[test]
fn capsule_desk_home_face_contrast_and_size_at_native_dpi() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for (scale, backdrop, light) in [(1.0, 0.9, true), (1.25, 0.12, false), (2.0, 0.9, true)] {
        let mut h = H::new();
        h.app.settings.skin = crate::model::Skin::Liquid;
        h.app.settings.island_shape = crate::model::IslandShape::Pill;
        h.app.settings.dabai.home_enabled = true;
        h.app.show_page(1);
        h.app.choose_tab(&crate::dabai::Tab::Home);
        h.app.forced_open_until = 15.0;
        h.app.react_face(0);
        let win = Rect::from_min_size(Pos2::ZERO, egui::vec2(WIN_W, WIN_H));
        let w = (WIN_W * scale).ceil() as usize;
        let height = (WIN_H * scale).ceil() as usize;
        let mut image = crate::preview_raster::Raster::new(w, height);
        let mut shapes = vec![];
        for _ in 0..80 {
            h.t += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(win), time: Some(h.t), focused: true,
                viewports: std::iter::once((egui::ViewportId::ROOT, egui::ViewportInfo {
                    native_pixels_per_point: Some(scale), ..Default::default()
                })).collect(),
                ..Default::default()
            };
            let env = Env { t: h.t, clock: "09:41:00".into(), today: "2026-12-02".into(), date: "12月2日 周三".into(),
                backdrop: Some([backdrop; 3]), ..Default::default() };
            let out = h.ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                    h.app.frame(ui, win, &env);
                });
            });
            assert!((out.pixels_per_point - scale).abs() < 0.001);
            image.update_textures(&out.textures_delta);
            shapes = out.shapes;
        }
        image.buf.fill([backdrop, backdrop, backdrop, 1.0]);
        image.draw(&h.ctx.tessellate(shapes, scale), scale);
        let hit = h.ctx.read_response(egui::Id::new(("card-drag", true, "home-dabai")))
            .expect("Home face must have an interactive area").rect;
        let physical = |p: f32| (p * scale).round() as usize;
        let cx = hit.center().x;
        let cy = hit.center().y;
        let mut left = w;
        let mut right = 0;
        let mut core_pixels = 0;
        for y in physical(cy - 31.0)..physical(cy + 31.0) {
            let neutral = image.buf[y*w + physical(cx - 125.0)][1];
            for x in physical(cx - 100.0)..physical(cx + 100.0) {
                let delta = image.buf[y*w + x][1] - neutral;
                if (if light { -delta } else { delta }) > 0.29 {
                    left = left.min(x); right = right.max(x); core_pixels += 1;
                }
            }
        }
        assert!(core_pixels > (85.0 * scale * scale) as usize, "face lost contrast at {scale}× (light={light}, pixels={core_pixels})");
        assert!(right.saturating_sub(left) >= physical(84.0), "face too small at {scale}×: {left}..{right}");
        if let Some(dir) = std::env::var_os("CAPSULE_DESK_SHOTS") {
            let pixels = image::RgbaImage::from_raw(w as u32, height as u32, transparent_rgba(&image)).unwrap();
            let width = physical(crate::app::PW + 18.0);
            let crop = image::imageops::crop_imm(&pixels, ((w-width)/2) as u32, 0, width as u32, physical(h.app.expanded_height()+12.0) as u32).to_image();
            crop.save(std::path::Path::new(&dir).join(format!("v301-home-{}-{}.png", if light { "light" } else { "dark" }, (scale*100.0) as u32))).unwrap();
        }
    }
}
