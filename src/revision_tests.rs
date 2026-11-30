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
    h.app.dabai.privacy.enabled(h.app.settings.dabai.privacy_mask(),&h.ctx);
    h.app.dabai.privacy.bits.store(crate::privacy_activity::CAMERA|crate::privacy_activity::MICROPHONE|crate::privacy_activity::LOCATION,std::sync::atomic::Ordering::Release);
    let render=|h:&mut H,raster:&mut crate::preview_raster::Raster,events:Vec<egui::Event>,cursor:Option<Pos2>,file:Option<&str>|{
        h.t+=1.0/60.0;let mut geometry=None;
        let out=h.ctx.run(egui::RawInput{time:Some(h.t),screen_rect:Some(win),events,focused:true,..Default::default()},|ctx|{
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx,|ui|{
                geometry=Some(h.app.frame(ui,win,&Env{t:h.t,cursor,clock:"17:49:00".into(),today:"2026-11-30".into(),date:"11月30日 周一".into(),..Default::default()}));
            });
        });
        if file==Some("release-circles.png"){
            let colors=[(252,77,91),(61,211,122),(255,168,61),(78,167,255)];
            let points=colors.map(|(r,g,b)|out.shapes.iter().find_map(|item|match &item.shape{
                egui::Shape::Circle(dot) if dot.fill==egui::Color32::from_rgb(r,g,b) && dot.radius<3.0 && item.clip_rect.contains(dot.center)=>Some(dot.center),
                _=>None,
            }).expect("active signal must be painted inside its clip"));
            assert!(points.windows(2).all(|pair|(pair[1].y-pair[0].y).abs()<0.1 && pair[1].x>pair[0].x));
        }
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
#[test]
fn capsule_desk_foreground_matches_visible_pages_and_explicit_messages() {
    use crate::dabai::Tab;
    let _lock=ENV_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let mut h=H::new();
    for (exe,title,tab) in [("WeChat.exe","",Tab::Messages),("spotify.exe","",Tab::Page(0)),
        ("msedge.exe","即梦 AI",Tab::Page(6)),("WindowsTerminal.exe","Claude Code",Tab::Agent),
        ("explorer.exe","Downloads",Tab::Page(3))] {
        assert_eq!(App::foreground_tab(exe,title),Some(tab));
    }
    assert_eq!(App::foreground_tab("notepad.exe","notes"),None);
    h.app.settings.visible_pages[0]=true;
    h.app.dabai.foreground=Some(Tab::Page(0));
    h.app.open_context_page();
    assert_eq!(h.app.desk.view,View::Original); assert_eq!(h.app.page,0);
    h.app.dabai.foreground=None;h.app.open_context_page();
    assert_eq!(h.app.dabai.last_tab,Some(Tab::Page(0)));
    h.app.dabai.foreground=Some(Tab::Agent);
    h.app.desk.add("飞书","测试","消息",target(),false,true);
    let id=h.app.desk.inbox[0].id;h.app.desk.message_focus=Some(id);h.app.open_context_page();
    assert_eq!(h.app.desk.selected,Some(id));assert_eq!(h.app.desk.view,View::Messages);
}

#[test]
fn capsule_desk_indicators_share_centerline_and_keep_content_clear() {
    use crate::{activity_indicators::lights,model::Dock,privacy_activity::{CAMERA,MICROPHONE,LOCATION}};
    let mut settings=crate::dabai::Preferences::default();
    let screen=Rect::from_min_size(Pos2::ZERO,egui::vec2(450.0,300.0));
    let body=Rect::from_min_size(egui::pos2(100.0,0.0),egui::vec2(180.0,32.0));
    assert_eq!(settings.privacy_mask(),CAMERA|MICROPHONE|LOCATION);
    settings.mic_light=false;
    let points=lights(body,screen,Dock::Top,false,true,false,settings.privacy_mask());
    assert_eq!(points.len(),2);
    assert!(points.iter().all(|p| (p.bounds.center().y-body.center().y).abs()<0.01 && !p.bounds.intersects(body)));
    assert!(!points[0].bounds.intersects(points[1].bounds));
    settings.privacy_lights=false;
    assert_eq!(lights(body,screen,Dock::Top,false,true,true,settings.privacy_mask()).len(),1);
}

#[test]
fn capsule_desk_quota_strip_reacts_to_add_hide_remove_without_restart() {
    let _lock=ENV_LOCK.lock().unwrap_or_else(|e|e.into_inner());
    let mut h=H::new();h.app.settings.dabai.agent=true;h.app.settings.dabai.quota=true;
    h.app.dabai.foreground=Some(crate::dabai::Tab::Agent);
    h.hover(Pos2::new(WIN_W/2.0,12.0),1.0);
    h.app.quota.config.accounts.clear();
    let id=h.app.quota.config.connect_workbuddy("demo".into(),"测试余额".into());
    let visible=|h:&H|h.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t) if t.galley.text().contains("测试余额")));
    h.frame(vec![]);assert!(visible(&h));
    h.app.settings.dabai.hidden_agent_quotas.push(id.clone());h.app.settings.save();
    h.frame(vec![]);assert!(!visible(&h));
    assert!(crate::model::Settings::load().dabai.hidden_agent_quotas.contains(&id));
    h.app.settings.dabai.hidden_agent_quotas.clear();h.frame(vec![]);assert!(visible(&h));
    h.app.quota.config.accounts.retain(|a|a.id!=id);h.frame(vec![]);assert!(!visible(&h));
}
