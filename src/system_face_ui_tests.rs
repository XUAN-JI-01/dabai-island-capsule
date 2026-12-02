#[test]
fn capsule_desk_v302_notice_actual_system_input_beats_ai_and_charging() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = H::new();
    h.power = (None, true); // A desktop on mains has no charging battery.
    h.frame(vec![]);
    assert_eq!(h.app.face_index(), 0);
    h.power = (Some(71), true);
    h.frame(vec![]);
    assert_eq!(h.app.face_index(), 29);
    h.app.desk.receive(event(Agent::Codex, "foreground", Stage::Running, "工作中").0, false);
    h.frame(vec![]);
    assert_eq!(h.app.face_index(), 11);

    for (title, body, expected) in [
        ("键盘输入语言", "中文", "思考"), ("键盘输入语言", "英语", "眨眼"),
        ("大写锁定", "已开启", "注意"), ("大写锁定", "已关闭", "眨眼"),
        ("小键盘锁定", "已开启", "专注"), ("小键盘锁定", "已关闭", "得意"),
        ("系统音量", "音量 31%", "侧耳倾听"), ("系统音量", "音量 86%", "用力"),
        ("系统音量", "已静音", "打盹"),
    ] {
        h.app.alert(title, body, 5, false);
        h.frame(vec![]);
        assert_eq!(h.app.notice.as_ref().unwrap().body, body);
        assert_eq!(crate::dabai_face::NAMES[h.app.pet.dabai_face], expected);
        assert!(h.app.alerts.is_empty(), "rapid input must show the current event");
    }
    // Dragging the volume slider on the capsule unmutes before Windows echoes
    // the new volume. The eyes and slider should agree on that very frame.
    h.app.volume_ui = Some((42, false));
    h.frame(vec![]);
    assert_eq!(h.app.pet.dabai_face, 26);
    h.t += 3.0;
    for _ in 0..70 { h.frame(vec![]); }
    assert_eq!(h.app.pet.dabai_face, 11, "restore the running AI session");
}

#[test]
fn capsule_desk_v302_notice_queue_preferences_and_music_recovery() {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = H::new();
    h.media = crate::smtc::NowPlaying { title:"Track".into(), artist:"Artist".into(), playing:true,
        duration:120., ..Default::default() };
    h.app.settings.island_lyrics = true;
    for _ in 0..30 { h.frame(vec![]); } // The resident bar starts at zero opacity.
    assert_eq!(h.app.pet.dabai_face, 13);
    h.app.alert("待办到时间了", "确认日程", 4, false);
    h.app.alert("系统音量", "音量 40%", 5, false);
    h.app.alert("键盘输入语言", "中文", 5, false);
    h.frame(vec![]);
    assert_eq!(h.app.pet.dabai_face, 28, "queued language must not overrule the current task reminder");
    assert_eq!(h.app.alerts.len(), 1, "the stale volume change must not reappear after the newer input");
    h.t += 8.5;
    h.frame(vec![]);
    assert_eq!(h.app.pet.dabai_face, 10);
    h.app.settings.input_language_hud = false;
    h.frame(vec![]);
    assert!(h.app.notice.is_none() && h.app.hud_notice.is_none());
    assert_eq!(h.app.pet.dabai_face, 13);
    h.app.settings.system_hud = false;
    h.app.alert("大写锁定", "已开启", 5, false);
    h.frame(vec![]);
    assert_eq!(h.app.pet.dabai_face, 13);
    h.app.settings.system_hud = true;
    for (title, body, expected) in [
        ("电源已连接", "当前电量 71%", 29),
        ("已切换电池供电", "当前电量 70%", 12),
        ("网络连接", "以太网 · 网络已断开", 8),
        ("网络连接", "Wi-Fi · 网络已连接", 1),
    ] {
        h.app.alert(title, body, 5, false);
        h.frame(vec![]);
        assert_eq!(h.app.pet.dabai_face, expected, "{title} {body}");
        h.t += 3.0;
        for _ in 0..65 { h.frame(vec![]); }
        assert_eq!(h.app.pet.dabai_face, 13);
    }
    h.app.settings.notifications = false;
    h.app.alert("系统音量", "已静音", 5, false);
    h.frame(vec![]);
    assert!(h.app.notice.is_none());
    assert_eq!(h.app.pet.dabai_face, 13);
}

#[test]
fn capsule_desk_v302_notice_eyes_are_painted_inside_the_banner_on_all_docks() {
    use crate::model::{Dock, IslandShape};
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for dock in [Dock::Top, Dock::Bottom, Dock::Left, Dock::Right] {
        let mut h = H::new();
        h.app.settings.dock = dock;
        h.app.settings.island_shape = IslandShape::Pill;
        h.app.settings.resident_order = vec![
            crate::bar_layout::ResidentItem::Builtin(crate::bar_layout::CLOCK),
            crate::bar_layout::ResidentItem::Builtin(crate::bar_layout::PET),
        ];
        let frame = |h: &mut H| if dock.is_side() { side_frame(h, None); } else { h.frame(vec![]); };
        for _ in 0..40 { frame(&mut h); }
        h.app.alert("系统音量", "已静音", 5, false);
        for _ in 0..65 { frame(&mut h); }
        let size = if dock.is_side() {
            egui::vec2(crate::side_dock::SIDE_W, crate::side_dock::SIDE_H)
        } else { egui::vec2(WIN_W, WIN_H) };
        let panel = h.app.island_rect(Rect::from_min_size(Pos2::ZERO, size), h.app.w.pos, h.app.h.pos);
        let slot = Rect::from_min_size(panel.min, egui::vec2(44., panel.height()));
        let eyes = h.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Mesh(m)
            if m.texture_id == egui::TextureId::default() && m.indices.len() > 64
            && slot.contains_rect(s.shape.visual_bounding_rect()))).count();
        assert!(eyes >= 2, "{dock:?} should paint both vector eyes inside the leading slot {slot:?}, found {eyes}");
        assert_eq!(h.app.pet.dabai_face, 14);
    }
}
