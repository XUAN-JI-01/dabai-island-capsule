#[test]
fn capsule_desk_release_source_circles_and_privacy_grip() {
    let _lock=ENV_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let mut h=H::new();
    h.app.settings.island_shape=crate::model::IslandShape::Pill;
    h.app.settings.skin=crate::model::Skin::GlassDark;
    h.app.settings.settings_theme=crate::settings_theme::SettingsTheme::Dark;
    h.app.settings.notifications=true;
    let mut raster=crate::preview_raster::Raster::new(WIN_W as usize,WIN_H as usize);
    let win=Rect::from_min_size(Pos2::ZERO,Vec2::new(WIN_W,WIN_H));
    for (client,name) in [(crate::messenger::Messenger::Wechat,"微信"),(crate::messenger::Messenger::Qq,"QQ"),(crate::messenger::Messenger::Wechat,"微信")] {
        h.app.desk.add(name,"示例联系人","测试通知",Target::Windows{client:Some(client),unread:None,app_id:String::new(),chat:String::new()},false,true);
    }
    h.app.desk.add("邮件","示例发件人","测试邮件",Target::Mail("demo".into(),1),false,true);
    h.app.desk.pending=None;
    assert_eq!(h.app.desk.unread_sources().iter().map(|s|s.count).collect::<Vec<_>>(),[2,1,1]);
    h.app.dabai.privacy.bits.store(crate::privacy_activity::CAMERA|crate::privacy_activity::MICROPHONE|crate::privacy_activity::LOCATION,std::sync::atomic::Ordering::Release);
    let render=|h:&mut H,raster:&mut crate::preview_raster::Raster,events:Vec<egui::Event>,cursor:Option<Pos2>,file:Option<&str>|{
        h.t+=1.0/60.0;let mut geometry=None;
        let out=h.ctx.run(egui::RawInput{time:Some(h.t),screen_rect:Some(win),events,focused:true,..Default::default()},|ctx|{
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx,|ui|{
                geometry=Some(h.app.frame(ui,win,&Env{t:h.t,cursor,clock:"17:49:00".into(),today:"2026-11-30".into(),date:"11月30日 周一".into(),..Default::default()}));
            });
        });
        raster.update_textures(&out.textures_delta);
        if let (Some(name),Some(dir))=(file,std::env::var_os("CAPSULE_DESK_SHOTS")){
            raster.buf.fill([0.;4]);raster.draw(&h.ctx.tessellate(out.shapes,1.0),1.0);
            let mut bytes=Vec::new();raster.to_rgba8(&mut bytes);
            image::save_buffer(std::path::Path::new(&dir).join(name),&bytes,WIN_W as u32,WIN_H as u32,image::ColorType::Rgba8).unwrap();
        }
        geometry.unwrap()
    };
    for _ in 0..100 {render(&mut h,&mut raster,vec![],None,None);}
    let out=render(&mut h,&mut raster,vec![],None,Some("release-circles.png"));
    assert_eq!(out.source_hits.len(),3);
    for (i,r) in out.source_hits.iter().enumerate() {
        assert!((r.width()-r.height()).abs()<0.01);
        for other in out.source_hits.iter().skip(i+1){assert!(!r.expand(2.0).intersects(*other));}
    }
    let point=out.source_hits[1].center();
    let button=|pressed|egui::Event::PointerButton{pos:point,button:egui::PointerButton::Primary,pressed,modifiers:Default::default()};
    render(&mut h,&mut raster,vec![egui::Event::PointerMoved(point),button(true)],Some(point),None);
    render(&mut h,&mut raster,vec![button(false)],Some(point),None);
    let selected=h.app.desk.selected.unwrap();
    assert_eq!(h.app.desk.inbox.iter().find(|m|m.id==selected).unwrap().source,"QQ");
    assert_eq!(h.app.desk.unread_sources().len(),2);
    h.app.settings.minimal=true;
    for _ in 0..430{render(&mut h,&mut raster,vec![],None,None);}
    let grip=render(&mut h,&mut raster,vec![],None,Some("release-grip.png"));
    assert!(grip.source_hits.is_empty());assert!(!h.app.open);
    let before=crate::activity_indicators::lights(grip.hit,win,crate::model::Dock::Top,true,true,true,7);
    assert_eq!(before.len(),4);
    h.app.desk.source=None;h.app.desk.read_filter();
    assert!(h.app.desk.unread_sources().is_empty());
    assert_eq!(crate::activity_indicators::lights(grip.hit,win,crate::model::Dock::Top,true,true,false,7).len(),3);
}

#[test]
fn capsule_desk_release_pages_in_native_renderer(){
    let _lock=ENV_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let mut h=H::new();h.app.settings.island_shape=crate::model::IslandShape::Pill;
    h.app.settings.skin=crate::model::Skin::GlassDark;h.app.settings.glass_blur=true;
    h.app.settings.settings_theme=crate::settings_theme::SettingsTheme::Dark;
    let mut raster=crate::preview_raster::Raster::new(WIN_W as usize,WIN_H as usize);
    h.app.settings.show_performance=true;
    h.app.settings.visible_pages[crate::app::PERFORMANCE_PAGE]=true;
    h.app.settings.dabai.jimeng_enabled=true;h.app.dabai.jimeng.last=Some(std::time::Instant::now());
    h.app.dabai.jimeng.selected=true;h.app.dabai.jimeng.balance=Some(2927.0);h.app.dabai.jimeng.checked="17:49".into();
    h.app.reveal_unread();
    for (page,file) in [(6,"release-quota.png"),(7,"release-calendar.png"),(9,"release-performance.png")]{
        h.app.show_page(page);capture(&mut h,&mut raster,file);
        assert_eq!(h.app.page(),page);
    }
    assert!(!h.app.toolbar(true).contains(&crate::dabai::Tab::Page(5)));
}
