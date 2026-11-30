use crate::{agent_bridge::{Agent,Stage},app::{App,Cmd},capsule_desk::{View,Target},paint::Card,theme};
use eframe::egui::{self,Color32,RichText,ScrollArea};
use std::time::Instant;

pub(crate) const HEADER:f32=30.0;
const ACCENT:Color32=Color32::from_rgb(140,192,252);
const GREEN:Color32=Color32::from_rgb(112,218,170);
const AMBER:Color32=Color32::from_rgb(246,182,108);
const PINK:Color32=Color32::from_rgb(231,163,205);
const TABS:[&str;11]=["music-2","timer","heart-pulse","folder-input","list-checks","mail","gauge","calendar-days","cloud-sun","activity","bluetooth"];

pub(crate) fn icon(c:&Card,key:&str,x:f32,y:f32,size:f32,color:Color32){
    let (name,bytes)=crate::desk_icons::svg(key);
    let r=c.rect(x,y,size,size);let px=(r.width()*c.ui.ctx().pixels_per_point()).ceil() as u32;
    let img=egui::Image::from_bytes(format!("bytes://desk/{name}-{px}.svg"),bytes);
    if let Ok(egui::load::TexturePoll::Ready{texture})=img.fit_to_exact_size(r.size()).load_for_size(c.ui.ctx(),r.size()){
        crate::skin_paint::mark_monochrome(texture.id);
        c.painter.image(texture.id,r,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.0,1.0)),color);
    }
}
fn icon_button(c:&Card,key:&str,label:&str,id:impl std::hash::Hash,x:f32,active:bool,tint:Color32)->bool{
    let b=c.hit(x,4.0,23.0,23.0,id).on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand);
    if active||b.hovered(){c.fill(x,4.0,23.0,23.0,7.0,Color32::from_white_alpha(if active{32}else{18}));}
    icon(c,key,x+4.0,8.0,15.0,if active{tint}else{theme::GRAY});
    c.live&&b.clicked()
}
fn region(c:&Card,id:impl std::hash::Hash,top:f32,bottom:f32)->egui::Ui{
    let rect=c.rect(20.0,top,379.0,(bottom-top).max(1.0));
    let mut ui=egui::Ui::new(c.ui.ctx().clone(),egui::Id::new(id),egui::UiBuilder::new().max_rect(rect).layer_id(c.painter.layer_id()).style(c.ui.style().clone()));
    ui.set_clip_rect(rect.intersect(c.painter.clip_rect()));ui.set_opacity(c.painter.opacity());
    if !c.live {ui.disable();}
    ui.spacing_mut().item_spacing=egui::vec2(6.0,4.0);
    ui
}
fn small(text:impl Into<String>,color:Color32)->RichText{RichText::new(text.into()).size(11.0).color(color)}
fn heading(text:impl Into<String>)->RichText{RichText::new(text.into()).size(13.5).strong().color(theme::WHITE)}
fn chip(ui:&mut egui::Ui,text:&str,selected:bool)->egui::Response{
    ui.add(egui::Button::new(small(text,if selected{theme::WHITE}else{theme::GRAY})).corner_radius(6.0)
        .stroke(egui::Stroke::NONE).fill(Color32::from_white_alpha(if selected{29}else{9})))
}
fn wrap(ui:&mut egui::Ui,text:&str,size:f32,col:Color32){
    ui.add(egui::Label::new(RichText::new(text).size(size).color(col)).wrap());
}
fn request_text(details:&str)->String{
    if let Ok(serde_json::Value::Object(args))=serde_json::from_str(details){
        if args.len()==1{
            if let Some(command)=args.get("command").and_then(|v|v.as_str()){
                if !command.is_empty()&&command.chars().all(|ch|!ch.is_control()||matches!(ch,'\n'|'\t')){
                    return command.to_owned();
                }
            }
        }
    }
    details.to_owned()
}
fn stage_color(s:Stage)->Color32{
    match s {Stage::Running=>GREEN,Stage::Waiting=>PINK,Stage::Approval=>AMBER,Stage::Failed=>theme::RED_TOP,_=>theme::GRAY}
}
fn quota_ring(ui:&mut egui::Ui,remaining:Option<f32>,color:Color32){
    let (rect,_)=ui.allocate_exact_size(egui::vec2(14.0,16.0),egui::Sense::hover());
    let center=rect.center();
    ui.painter().circle_stroke(center,5.3,egui::Stroke::new(1.6,Color32::from_white_alpha(55)));
    if let Some(remaining)=remaining{
        let arc=std::f32::consts::TAU*(remaining/100.0).clamp(0.0,1.0);
        let points=(0..=24).map(|i|center+egui::Vec2::angled(-std::f32::consts::FRAC_PI_2+arc*i as f32/24.0)*5.3).collect();
        ui.painter().add(egui::Shape::line(points,egui::Stroke::new(1.8,color)));
    }else{ui.painter().circle_filled(center,1.5,color);}
}
fn page_icon(app:&App,page:usize)->&'static str{
    if let Some(key)=TABS.get(page){return key;}
    let name=app.navigation_page_name(page);
    if name.contains("便签")||name.contains("备忘"){"notebook-pen"}
    else if name.contains("时钟"){"clock-3"}else if name.contains("日子"){"calendar-heart"}
    else if name.contains("工资")||name.contains("金价"){"coins"}else if name.contains("Codex"){"terminal"}else{"blocks"}
}
impl App {
    pub(crate) fn open_agent_guide(&mut self){
        if let Some(p)=std::env::current_exe().ok().and_then(|e|e.parent().map(|dir|dir.join("会话与消息.md"))).filter(|p|p.is_file()){
            self.pending.push(Cmd::Open(p));
        }else{self.pending.push(Cmd::OpenUrl("https://github.com/XUAN-JI-01/dabai-island-capsule/blob/main/integrations/doubao/README.md".into()));}
    }
    pub(crate) fn show_latest_message(&mut self,source:crate::messenger::Messenger){
        self.dabai.peek=None;
        if let Some(id)=self.desk.inbox.iter().find(|m|m.source==source.name()).map(|m|m.id){self.desk.select_message(id);}
        else{self.desk.view=View::Messages;self.desk.selected=None;}
        self.desk.message_focus=None;self.reveal_unread();
    }
    #[cfg(windows)]
    pub fn start_agent_listener(&mut self,ctx:&egui::Context){self.desk.receiver=Some(crate::agent_bridge::listen(ctx.clone()));}

    pub(crate) fn tick_desk(&mut self,ctx:&egui::Context,env:&crate::app::Env){
        let quiet=env.screen_locked||env.fullscreen_hidden;
        self.poll_jimeng();
        self.dabai.privacy.enabled(if env.screen_locked{0}else{self.settings.dabai.privacy_mask()},ctx);
        #[cfg(windows)]
        if self.settings.wechat_notifications && self.settings.notifications && !quiet {
            self.desk.poll_wechat(self.settings.notification_preview);
            if self.desk.previews.values().any(|(_,at,_)|at.is_some()){ctx.request_repaint_after(std::time::Duration::from_millis(200));}
        }else{self.desk.previews.clear();}
        let previous_approval=self.desk.approval;
        self.desk.poll_enabled(quiet,&self.settings.dabai);
        if !self.settings.dabai.agent && self.desk.view==View::Agent{self.desk.view=View::Messages;self.desk.selected=None;}
        if let Some((_,until))=self.dabai.peek {
            if env.t>=until||quiet||!self.settings.notifications{self.dabai.peek=None;self.desk.message_focus=None;}
            else{ctx.request_repaint_after(std::time::Duration::from_secs_f64(until-env.t));}
        }
        if !self.settings.notification_preview{self.desk.redact();}
        if quiet||!self.settings.notifications {
            self.desk.pending=None;self.desk.message_focus=None;return;
        }
        if let Some((id,when))=self.desk.pending {
            if when<=Instant::now() {
                self.desk.pending=None;
                self.desk.message_focus=Some(id);
                self.desk.feedback.clear();
                if self.open {
                    if !self.is_editing() && self.desk.approvals.is_empty(){self.desk.select_message(id);self.desk.message_focus=None;}
                    else{self.desk.message_focus=Some(id);}
                }else{
                    self.dabai.hidden=false;self.dabai.peek=Some((id,env.t+5.5));
                    ctx.request_repaint_after(std::time::Duration::from_millis(5500));
                }
            }else{ctx.request_repaint_after(when.saturating_duration_since(Instant::now()));}
        }else if previous_approval.is_none() && self.desk.approval.is_some() && !self.open && self.desk.message_focus.is_none(){
            self.desk.view=View::Agent;self.desk.setup=false;self.desk.overflow=false;self.reveal_unread();
        }
    }
    pub(crate) fn draw_message_peek(&mut self,c:&Card,cmds:&mut Vec<Cmd>){
        use crate::{paint::H,theme::W};
        let Some(msg)=self.dabai.peek.and_then(|(id,_)|self.desk.inbox.iter().find(|m|m.id==id)).cloned() else{return;};
        let text=if self.settings.notification_preview && !msg.body.is_empty(){msg.body.lines().next().unwrap_or("")}else{"你收到了一条新消息"};
        let title=if self.settings.notification_preview&&!msg.sender.is_empty(){format!("{} · {}",msg.source,msg.sender)}else{msg.source.clone()};
        icon(c,"messages-square",16.0,12.0,13.0,if msg.source=="微信"{GREEN}else{ACCENT});
        c.text(35.0,23.0,&c.fit(&title,12.0,W::Bold,162.0),12.0,W::Bold,theme::WHITE,H::Left);
        c.text(16.0,44.0,&c.fit(text,12.0,W::Regular,209.0),12.0,W::Regular,theme::GRAY,H::Left);
        let arrow=c.hit(205.0,4.0,35.0,30.0,("peek-open",msg.id)).on_hover_text("打开原会话").on_hover_cursor(egui::CursorIcon::PointingHand);
        if arrow.hovered(){c.fill(209.0,7.0,24.0,23.0,7.0,Color32::from_white_alpha(20));}
        icon(c,"arrow-up-right",215.0,12.0,14.0,theme::GRAY);
        let body=c.hit(4.0,3.0,199.0,50.0,("peek-read",msg.id)).on_hover_text("展开消息");
        if arrow.clicked(){self.dabai.peek=None;self.desk.message_focus=None;self.activate_message(msg,cmds,c.ui.ctx());}
        else if body.clicked(){self.dabai.peek=None;self.desk.message_focus=None;self.desk.select_message(msg.id);self.reveal_unread();}
    }
    pub(crate) fn tab_icon(&self,tab:&crate::dabai::Tab)->&'static str{use crate::dabai::Tab::*;match tab{Agent=>"bot",Messages=>"messages-square",Clipboard=>"clipboard-list",Page(i)=>page_icon(self,*i)}}
    pub(crate) fn desk_header(&mut self,c:&Card){
        use crate::dabai::Tab;
        let tabs=self.toolbar(false);
        let slots=if self.settings.show_page_shortcuts{12}else{0};
        for (i,tab) in tabs.iter().take(slots).enumerate(){
            let visible=tabs.len().min(slots)+usize::from(tabs.len()>slots);
            let pitch=(342.0/visible.max(1) as f32).min(32.0);
            let x=18.0+i as f32*pitch;
            let active=match tab{Tab::Agent=>self.desk.view==View::Agent,Tab::Messages=>self.desk.view==View::Messages || self.desk.view==View::Original && self.page()==5,
                Tab::Clipboard=>self.desk.view==View::Original&&self.page()==3&&self.shelf_tab==1,
                Tab::Page(p)=>self.desk.view==View::Original&&self.page()==*p&&(*p!=3||self.shelf_tab==0)};
            if icon_button(c,self.tab_icon(tab),self.tab_name(tab),("desk-tab",self.tab_key(tab)),x,active,if matches!(tab,Tab::Messages){PINK}else{ACCENT}){self.choose_tab(tab);}
            if matches!(tab,Tab::Messages)&&self.desk.inbox.iter().any(|m|m.unread){c.circle(x+19.0,8.0,2.2,Color32::from_rgb(252,77,91));}
            if matches!(tab,Tab::Agent)&&!self.desk.approvals.is_empty(){c.circle(x+19.0,8.0,2.2,AMBER);}
        }
        if tabs.len()>slots&&icon_button(c,"ellipsis","更多功能","desk-more",18.0+slots as f32*(342.0/(slots+1) as f32).min(32.0),self.desk.overflow,ACCENT){self.desk.overflow=!self.desk.overflow;}
        if self.desk.view!=View::Original && icon_button(c,"settings","设置","desk-settings",380.0,false,theme::GRAY){
            self.settings_tab=if self.desk.view==View::Messages{6}else{19};self.open_settings();
        }
        c.seg((365.0,7.0),(365.0,22.0),0.7,Color32::from_white_alpha(29));
        c.seg((20.0,29.0),(399.0,29.0),0.75,Color32::from_white_alpha(25));
    }
    pub(crate) fn desk_more(&mut self,c:&Card){
        let mut ui=region(c,"desk-all",38.0,190.0);ui.label(heading("全部功能"));ui.add_space(4.0);
        ScrollArea::vertical().id_salt("desk-feature-grid").show(&mut ui,|ui|{ui.horizontal_wrapped(|ui|{for tab in self.toolbar(false){
            let (name,bytes)=crate::desk_icons::svg(self.tab_icon(&tab));
            let icon=egui::Image::from_bytes(format!("bytes://desk-grid/{name}.svg"),bytes).fit_to_exact_size(egui::vec2(14.0,14.0)).tint(ACCENT);
            if ui.add(egui::Button::image_and_text(icon,small(self.tab_name(&tab),theme::WHITE)).corner_radius(6.0)).clicked(){self.choose_tab(&tab);}
        }});});
    }
    pub(crate) fn draw_agent(&mut self,c:&Card){
        let height=self.desk.height(self.settings.notification_preview);
        if self.desk.setup{
            let mut ui=region(c,"desk-setup",37.0,height-7.0);
            ui.horizontal(|ui|{ui.label(heading("工具接入"));if chip(ui,"返回会话",false).clicked(){self.desk.setup=false;}});
            wrap(&mut ui,"将事件接入当前用户的工具配置。重开工具后，在 /hooks 中确认。",11.5,theme::GRAY);
            for agent in Agent::ALL {ui.push_id(agent.name(),|ui|ui.horizontal(|ui|{
                ui.add_sized([102.0,24.0],egui::Label::new(heading(agent.name())));
                if agent==Agent::Doubao{if chip(ui,"方舟接入说明",false).clicked(){self.open_agent_guide();}return;}
                for (label,install) in [("接入",true),("移除",false)]{if chip(ui,label,install).clicked(){
                    self.desk.feedback=crate::capsule_desk::configure(agent,install).unwrap_or_else(|e|e);
                }}
            }));}
            if chip(&mut ui,"管理额度账号",false).clicked(){self.show_page(6);self.open_feature_settings(6);}
            if !self.desk.feedback.is_empty(){wrap(&mut ui,&self.desk.feedback,11.0,ACCENT);}
            return;
        }
        let mut ui=region(c,"desk-agent",36.0,height-8.0);
        if self.settings.dabai.quota {
            if self.settings.dabai.jimeng_enabled && !self.settings.dabai.hidden_agent_quotas.iter().any(|id|id=="@jimeng")
                && self.dabai.jimeng.last.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(300)){
                self.refresh_jimeng(ui.ctx());
            }
            ui.horizontal(|ui|{
                ui.menu_button("管理额度",|ui|{self.agent_quota_controls(ui);});
                egui::ScrollArea::horizontal().id_salt("agent-account-strip").max_height(24.0).show(ui,|ui|{
                    ui.horizontal(|ui|{
                        for account in self.quota.config.accounts.iter().filter(|a|a.enabled && !self.settings.dabai.hidden_agent_quotas.contains(&a.id)) {
                            let snapshot=self.quota.rows.get(&account.id).and_then(|row|row.as_ref().ok());
                            let rings=snapshot.map(|s|s.rings()).unwrap_or_default();
                            let amount=self.quota.balance_text(&account.id).or_else(||{
                                (!rings.is_empty()).then(||rings.iter().take(2).map(|w|w.value_text()).collect::<Vec<_>>().join(" / "))
                            }).unwrap_or_else(||"—".into());
                            let caption=if account.alias.trim().is_empty(){account.provider.name()}else{account.alias.as_str()};
                            let color=crate::quota_ui::accent_colors(&self.quota.config,account)[0];
                            quota_ring(ui,rings.first().map(|w|w.remaining),color);
                            ui.label(small(&format!("{caption} {amount}"),theme::WHITE)).on_hover_text(if self.quota.stale.contains_key(&account.id){"上次可用读数"}else{account.provider.name()});
                        }
                        if self.settings.dabai.jimeng_enabled && !self.settings.dabai.hidden_agent_quotas.iter().any(|id|id=="@jimeng"){
                            let amount=self.dabai.jimeng.balance.map(crate::jimeng::amount).unwrap_or_else(||"—".into());
                            ui.label(small(&format!("即梦 {amount}"),ACCENT));
                        }
                    });
                });
            });
        }
        ui.add_space(3.0);
        if !self.desk.approvals.is_empty(){
            let mut choice=None;let mut selected=self.desk.approval;
            let a=self.desk.approvals.iter().find(|a|Some(a.id)==selected).unwrap_or(&self.desk.approvals[0]);
            let id=a.id;let ev=&a.delivery.event;
            ui.horizontal(|ui|{ui.label(heading(format!("{} · {}",ev.agent.name(),ev.activity)));ui.label(small("请求本次授权",AMBER));});
            ui.label(small(format!("{} · {}",ev.workspace,ev.session),theme::GRAY));
            egui::Frame::new().fill(Color32::from_white_alpha(13)).corner_radius(7.0).inner_margin(7).show(&mut ui,|ui|{
                ui.set_width((ui.available_width()-1.0).max(20.0));
                ScrollArea::vertical().id_salt(("approval-details",id)).max_height(71.0).show(ui,|ui|{
                    ui.add(egui::Label::new(RichText::new(request_text(&ev.details)).monospace().size(12.0).color(theme::WHITE)).wrap());
                });
            });
            ui.horizontal(|ui|{
                if self.desk.approvals.len()>1&&chip(ui,&format!("切换请求 · {}",self.desk.approvals.len()),false).clicked(){
                    let index=self.desk.approvals.iter().position(|a|a.id==id).unwrap_or(0);selected=Some(self.desk.approvals[(index+1)%self.desk.approvals.len()].id);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.push_id(id,|ui|{
                    if ui.add(egui::Button::new(small("允许本次",Color32::from_rgb(14,45,34))).fill(GREEN).corner_radius(7.0)).clicked(){choice=Some(true);}
                    if chip(ui,"拒绝",false).clicked(){choice=Some(false);}
                });});
            });
            self.desk.approval=selected;
            if let Some(allow)=choice{self.desk.decide(id,allow);}
            ui.separator();
        }
        if self.settings.dabai.doubao {
            let desktop=self.desk.inbox.iter().find(|m|m.unread && !m.quiet && matches!(m.source.trim().to_ascii_lowercase().as_str(),"doubao"|"豆包"|"豆包电脑版")).map(|m|m.id);
            if let Some(id)=desktop{if chip(&mut ui,"豆包 · 查看桌面通知",false).clicked(){self.desk.select_message(id);self.desk.mark_read(id);}}
        }
        if !self.desk.sessions.iter().any(|s|self.settings.dabai.enabled(s.event.agent)){
            ui.label(heading("AI 会话"));ui.add_space(2.0);
            ui.horizontal(|ui|{ui.label(small("等待已接入的 AI 工具发来会话",theme::GRAY));if chip(ui,"接入工具",false).clicked(){self.desk.setup=true;}});
        }else{
            ScrollArea::vertical().id_salt("desk-sessions").show(&mut ui,|ui|{
                let mut rows:Vec<_>=self.desk.sessions.iter().filter(|s|self.settings.dabai.enabled(s.event.agent)).collect();
                if self.settings.dabai.status_first {rows.sort_by_key(|row|match row.event.stage{Stage::Approval=>0,Stage::Waiting=>1,Stage::Running=>2,Stage::Ready=>3,_=>4});}
                for row in rows{
                    let e=&row.event;let col=stage_color(e.stage);
                    let short=e.session.chars().rev().take(7).collect::<Vec<_>>().into_iter().rev().collect::<String>();
                    ui.horizontal(|ui|{
                        let (rect,_)=ui.allocate_exact_size(egui::vec2(7.0,12.0),egui::Sense::hover());ui.painter().circle_filled(rect.center(),2.6,col);
                        let name=if e.workspace.is_empty(){e.agent.name().into()}else{format!("{} · {}",e.workspace,e.agent.name())};
                        ui.add(egui::Label::new(heading(name)).truncate()).on_hover_text(&e.session);ui.label(small(&short,theme::DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(small(e.stage.label(),col));});
                    });
                    if !e.activity.is_empty(){ui.add(egui::Label::new(small(&e.activity,theme::GRAY)).truncate());}
                    ui.add_space(3.0);
                }
            });
        }
    }
    pub(crate) fn draw_messages(&mut self,c:&Card,cmds:&mut Vec<Cmd>){
        let preview=self.settings.notification_preview;
        let h=self.desk.height(preview);
        let mut ui=region(c,"desk-inbox",36.0,h-8.0);
        if let Some(msg)=self.desk.inbox.iter().find(|m|Some(m.id)==self.desk.selected).cloned(){
            let mut open=false;
            ui.horizontal(|ui|{
                if chip(ui,"‹ 消息",false).clicked(){self.desk.selected=None;self.desk.message_focus=None;if let Some(m)=self.desk.inbox.iter_mut().find(|m|m.id==msg.id){m.unread=false;}}
                ui.label(small(&msg.source,ACCENT));ui.label(small(&msg.time,theme::DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    let (_,bytes)=crate::desk_icons::svg("arrow-up-right");
                    let size=egui::vec2(15.0,15.0);
                    let arrow=egui::Image::from_bytes("bytes://desk/open-conversation.svg",bytes).fit_to_exact_size(size);
                    let button=ui.add(egui::Button::new("").frame(false).min_size(egui::vec2(25.0,22.0))).on_hover_text("打开原会话");
                    button.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,ui.is_enabled(),"打开原会话"));
                    if let Ok(egui::load::TexturePoll::Ready{texture})=arrow.load_for_size(ui.ctx(),size){
                        crate::skin_paint::mark_monochrome(texture.id);
                        ui.painter().image(texture.id,egui::Rect::from_center_size(button.rect.center(),size),egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.0,1.0)),theme::GRAY);
                    }
                    open=button.clicked();
                    if !msg.group.is_empty()&&preview{
                        let quiet=self.desk.muted.contains(&msg.group);
                        if chip(ui,if quiet{"已免打扰"}else{"免打扰"},quiet).on_hover_text("此会话只在通知标记为 @我 时提醒").clicked(){self.desk.toggle_mute(&msg.group);}
                    }
                });
            });
            ui.add_space(3.0);
            ui.add(egui::Label::new(heading(if preview&&!msg.sender.is_empty(){&msg.sender}else{"收到一条新消息"})).truncate());
            if preview&&!msg.body.is_empty(){
                let response=ScrollArea::vertical().id_salt(("message-text",msg.id)).max_height((h-137.0).max(26.0)).show(&mut ui,|ui|{
                    ui.add(egui::Label::new(RichText::new(msg.body.as_ref()).size(12.5).color(theme::GRAY)).wrap().sense(egui::Sense::click())).clicked()
                });open|=response.inner;
            }
            ui.horizontal(|ui|{
                if !self.desk.feedback.is_empty(){ui.add(egui::Label::new(small(&self.desk.feedback,theme::GRAY)).truncate());}
            });
            if open {self.activate_message(msg,cmds,c.ui.ctx());}
            return;
        }
        let mut sources:Vec<_>=self.desk.inbox.iter().map(|m|m.source.clone()).collect();sources.sort();sources.dedup();
        ui.horizontal(|ui|{
            let unread=self.desk.inbox.iter().any(|m|m.unread && self.desk.source.as_ref().is_none_or(|s|s==&m.source));
            if unread && chip(ui,if self.desk.source.is_some(){"此来源已读"}else{"全部已读"},false).clicked(){self.desk.read_filter();}
            ScrollArea::horizontal().id_salt("desk-sources").show(ui,|ui|{ui.horizontal(|ui|{
            if chip(ui,"邮箱",false).on_hover_text("打开收件箱和邮件账户").clicked(){self.show_page(5);}
            if chip(ui,"全部",self.desk.source.is_none()).clicked(){self.desk.source=None;}
            for source in sources{if chip(ui,&source,self.desk.source.as_ref()==Some(&source)).clicked(){self.desk.source=Some(source);}}
        });});});
        ui.add_space(3.0);
        if self.desk.inbox.is_empty(){
            ui.label(heading("尚无新消息"));
            ui.horizontal(|ui|{ui.label(small("在这里查看已连接应用的新通知。",theme::GRAY));
                if chip(ui,"通知设置",false).clicked(){self.settings_tab=6;self.open_settings();}
            });
            return;
        }
        let mut clicked=None;
        let mut launch=None;
        ScrollArea::vertical().id_salt("desk-inbox-list").show(&mut ui,|ui|{
            for m in self.desk.inbox.iter().filter(|m|self.desk.source.as_ref().is_none_or(|s|s==&m.source)){
                let card=egui::Frame::new().fill(Color32::from_white_alpha(14)).corner_radius(8.0).inner_margin(egui::Margin::symmetric(9,5)).show(ui,|ui|{
                    ui.set_min_width((ui.available_width()-2.0).max(10.0));
                    ui.horizontal(|ui|{ui.label(small(&m.source,if m.unread{ACCENT}else{theme::DIM}));
                        ui.add(egui::Label::new(heading(if preview&&!m.sender.is_empty(){m.sender.as_str()}else{"收到一条新消息"})).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                            if chip(ui,"阅读",false).on_hover_text("在岛上读全文").clicked(){clicked=Some(m.id);}
                            ui.label(small(&m.time,theme::DIM));
                        });});
                    if preview&&!m.body.is_empty(){ui.add(egui::Label::new(small(m.body.as_ref(),theme::GRAY)).truncate());}
                });
                let mut body=card.response.rect;body.set_right(body.right()-42.0);
                if ui.interact(body,ui.id().with(("message",m.id)),egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked(){launch=Some(m.clone());}
            }
        });
        if let Some(id)=clicked{self.desk.select_message(id);if let Some(m)=self.desk.inbox.iter_mut().find(|m|m.id==id){m.unread=false;}}
        if let Some(m)=launch{self.desk.select_message(m.id);self.activate_message(m,cmds,c.ui.ctx());}
    }
    fn activate_message(&mut self,m:crate::capsule_desk::Message,_cmds:&mut Vec<Cmd>,ctx:&egui::Context){
        if let Some(row)=self.desk.inbox.iter_mut().find(|r|r.id==m.id){row.unread=false;}self.desk.message_focus=None;
        match m.target{
            Target::Mail(account,uid)=>{
                if let Some(item)=self.mail.recent.iter().find(|i|i.uid==uid&&i.account==account).cloned(){self.show_page(5);self.mail_open(&item);}
                else{self.desk.feedback="该邮件已从收件箱移除".into();}
            }
            #[cfg(windows)]
            Target::Windows{app_id,client,unread,chat}=>{
                if self.desk.activation.is_some(){return;}
                self.desk.feedback="正在定位…".into();let (tx,rx)=std::sync::mpsc::channel();self.desk.activation=Some(rx);
                let ctx=ctx.clone();std::thread::spawn(move||{let _=tx.send(crate::conversation::open(&app_id,client,unread,m.process_start,&chat));ctx.request_repaint();});
            }
            #[cfg(not(windows))] _=>{}
        }
    }
}
