use crate::{agent_bridge::{Agent,Stage},app::{App,Cmd},capsule_desk::{Connection,View,Target},paint::Card,theme};
use eframe::egui::{self,Color32,RichText,ScrollArea};
use std::time::Instant;

pub(crate) const HEADER:f32=30.0;
pub(crate) const MESSAGE_BANNER:(f32,f32)=(380.0,60.0);
const ACCENT:Color32=Color32::from_rgb(140,192,252);
const GREEN:Color32=Color32::from_rgb(112,218,170);
const AMBER:Color32=Color32::from_rgb(246,182,108);
const PINK:Color32=Color32::from_rgb(231,163,205);
const TABS:[&str;12]=["music-2","timer","heart-pulse","folder-input","list-checks","mail","gauge","calendar-days","cloud-sun","activity","bluetooth","coins"];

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
    icon(c,key,x+4.0,8.0,15.0,if active{tint}else{theme::WHITE});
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
fn connect_button(ui:&mut egui::Ui,label:&str)->egui::Response {
    ui.scope(|ui|{
        ui.spacing_mut().button_padding=egui::vec2(11.0,4.0);
        ui.add(egui::Button::new(RichText::new(label).size(12.0).strong().color(Color32::from_rgb(18,39,58)))
            .min_size(egui::vec2(0.0,26.0)).fill(ACCENT).corner_radius(8.0))
    }).inner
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
fn message_tint(source:&str)->Color32{
    let s=source.to_lowercase();
    let rgb=if s.contains("企业微信")||s.contains("wecom"){[76,153,248]}
        else if s.contains("微信")||s.contains("wechat"){[49,199,115]}
        else if s.contains("飞书")||s.contains("lark")||s.contains("feishu"){[85,140,255]}
        else if s.contains("钉钉")||s.contains("ding"){[72,158,255]}
        else if s.contains("qq"){[64,185,239]}else if s.contains("gmail"){[235,105,83]}
        else if s.contains("邮箱")||s.contains("邮件")||s.contains("mail")||s.contains("outlook"){[91,165,243]}
        else{[163,173,202]};
    Color32::from_rgb(rgb[0],rgb[1],rgb[2])
}
fn stage_color(s:Stage)->Color32{
    match s {Stage::Running=>GREEN,Stage::Waiting=>PINK,Stage::Approval=>AMBER,Stage::Failed=>theme::RED_TOP,_=>theme::GRAY}
}
fn account_readout(ui:&mut egui::Ui,label:&str,value:&str,color:Color32)->egui::Response{
    let (rect,mark)=ui.allocate_exact_size(egui::vec2(6.0,14.0),egui::Sense::hover());
    ui.painter().circle_filled(rect.center(),2.6,color);
    let name=ui.label(small(label,theme::GRAY));
    let amount=ui.label(small(value,theme::WHITE).strong());
    ui.add_space(4.0);
    mark.union(name).union(amount)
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
    pub(crate) fn tool_connection_action(&mut self,agent:Agent,state:Connection) {
        if matches!(state,Connection::Manual|Connection::Unreadable){self.open_agent_guide();}
        else {self.desk.connect_agent(agent,state!=Connection::Configured);}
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
        #[cfg(all(windows,not(test)))]
        self.desk.poll_local(ctx,&self.settings.dabai,env.screen_locked);
        if !quiet && self.jimeng_on_bar() && self.dabai.jimeng.last.is_none_or(|at|at.elapsed()>=std::time::Duration::from_secs(300)){self.refresh_jimeng(ctx);}
        let previous_approval=self.desk.approval;
        self.desk.poll_enabled(quiet,&self.settings.dabai);
        if !self.settings.dabai.agent && self.desk.view==View::Agent{self.desk.view=View::Messages;self.desk.selected=None;}
        if let Some((_,until))=self.dabai.peek {
            if env.t>=until||quiet||!self.settings.notifications{self.dabai.peek=None;self.desk.message_focus=None;}
            else{ctx.request_repaint_after(std::time::Duration::from_secs_f64(until-env.t));}
        }
        if !self.settings.notification_preview{self.desk.redact();}
        let alert=self.desk.activity_alert.take();
        let prefs=&self.settings.dabai;
        let agent_popup=matches!(alert,Some(Stage::Waiting|Stage::Approval))&&prefs.popup_wait
            || matches!(alert,Some(Stage::Complete|Stage::Failed))&&prefs.popup_done;
        if quiet||!self.settings.notifications||!prefs.agent||!prefs.reply_popup{
            self.desk.reply_queue.clear();
        }
        if quiet{self.desk.reveal_reply=false;}
        let can_show_reply=!self.settings_open && !self.is_editing() && self.desk.approvals.is_empty()
            && self.desk.pending.is_none() && self.desk.message_focus.is_none()
            && (!self.open || self.desk.reply_selected.is_none() || self.desk.view!=View::Agent);
        if !quiet && prefs.agent && prefs.agent_sound && matches!(alert,Some(Stage::Running|Stage::Waiting|Stage::Complete|Stage::Failed|Stage::Approval)){
            #[cfg(all(windows,not(test)))] crate::tray::play_health_sound();
        }
        if can_show_reply && !self.desk.reply_queue.is_empty(){
            let id=self.desk.reply_queue.pop_front().unwrap();
            if self.desk.replies.iter().any(|r|r.id==id&&prefs.enabled(r.agent)){
                self.dabai.hidden=false;self.dabai.peek=None;self.desk.select_reply(id);self.reveal_unread();
                self.forced_open_until=self.t+6.0;
            }
        }else if !quiet && prefs.agent && !self.open && self.desk.pending.is_none() && self.desk.message_focus.is_none()
            && (agent_popup || (prefs.popup_wait && previous_approval.is_none() && self.desk.approval.is_some())){
            self.desk.view=View::Agent;self.desk.reply_selected=None;self.desk.setup=false;self.desk.overflow=false;self.reveal_unread();
        }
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
                    self.dabai.hidden=false;self.dabai.peek=Some((id,env.t+5.5));self.dabai.reaction=Some((25,env.t+7.0));
                    ctx.request_repaint_after(std::time::Duration::from_millis(5500));
                }
            }else{ctx.request_repaint_after(when.saturating_duration_since(Instant::now()));}
        }
    }
    pub(crate) fn draw_message_peek(&mut self,c:&Card,cmds:&mut Vec<Cmd>){
        use crate::{paint::H,theme::W};
        let Some(msg)=self.dabai.peek.and_then(|(id,_)|self.desk.inbox.iter().find(|m|m.id==id)).cloned() else{return;};
        let (width,height)=MESSAGE_BANNER;
        let mid=height/2.0;
        let with_pet=self.settings.pet && !self.side();
        let icon_x=if with_pet{63.0}else{26.0};
        if with_pet {
            let ink=self.island_palette().is_some_and(|p|p.ink[0]<128);
            crate::dabai_face::paint(&c.shifted(0.0,mid-15.5).scaled(26.0,15.5,0.82),26.0,25,self.t,ink);
        }
        match &msg.target {
            Target::Windows{client:Some(client),..}=>crate::extras::messenger_icon(&c.scaled(icon_x,mid,1.22),icon_x,mid,*client),
            Target::Mail(..)=>icon(c,"mail",icon_x-9.0,mid-9.0,18.0,ACCENT),
            _=>icon(c,"messages-square",icon_x-9.0,mid-9.0,18.0,message_tint(&msg.source)),
        }
        if msg.unread {c.circle(icon_x+10.0,mid-10.0,2.7,theme::RED_TOP);}
        let text_x=icon_x+21.0;
        let actions_x=width-123.0;
        let text_w=actions_x-text_x-10.0;
        let title=if self.settings.notification_preview && !msg.sender.is_empty(){format!("{} · {}",msg.source,msg.sender)}else{msg.source.clone()};
        let generic=format!("有新消息 · 请到{}查看",msg.source);
        let text=if self.settings.notification_preview{msg.body.lines().find(|s|!s.trim().is_empty()).unwrap_or(&generic)}else{&generic};
        c.centered_text(text_x,mid-8.5,&c.fit(&title,12.5,W::Semibold,text_w),12.5,W::Semibold,theme::WHITE,H::Left);
        c.centered_text(text_x,mid+9.0,&c.fit(text,11.5,W::Regular,text_w),11.5,W::Regular,theme::GRAY,H::Left);
        let body=c.hit(6.0,3.0,actions_x-10.0,height-6.0,("peek-read",msg.id)).on_hover_text("在岛上阅读").on_hover_cursor(egui::CursorIcon::PointingHand);
        let button=|x:f32,label:&str,id:&str|{
            let (r,card)=crate::paint::capsule(c,x,mid-12.0,52.0,24.0,(id,msg.id),theme::BTN,theme::BTN_HOVER);
            r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,label));
            card.centered_text(x+26.0,mid,label,11.5,W::Semibold,theme::WHITE,H::Center);
            r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };
        let open=button(actions_x,"查看","peek-open");
        let close=button(actions_x+59.0,"关闭","peek-close");
        if open || close || body.clicked(){
            self.dabai.peek=None;self.desk.message_focus=None;self.hover_lock=true;
            if open{self.activate_message(msg,cmds,c.ui.ctx());}
            else if body.clicked(){self.desk.select_message(msg.id);self.desk.mark_read(msg.id);self.reveal_unread();}
        }
    }
    pub(crate) fn tab_color(&self,tab:&crate::dabai::Tab)->Color32{
        use crate::dabai::Tab;
        match tab {
            Tab::Agent=>ACCENT,Tab::Messages=>GREEN,Tab::Clipboard=>Color32::from_rgb(225,172,121),
            Tab::Page(0)=>Color32::from_rgb(242,137,174),Tab::Page(1)=>theme::RED_TOP,
            Tab::Page(2)=>if self.sit_mode{theme::SIT_GREEN}else{theme::BLUE},
            Tab::Page(3)=>Color32::from_rgb(241,202,118),Tab::Page(4)=>theme::GREEN,
            Tab::Page(6)=>self.quota_page_tint(),Tab::Page(7)=>crate::calendar_ui::CALENDAR_ACCENT,
            Tab::Page(8) if self.weather.solar_open=>theme::YELLOW,
            Tab::Page(11)=>crate::payroll::ACCENT,Tab::Page(8|10)=>theme::CYAN,Tab::Page(9)=>crate::performance_ui::CPU_COLOR,_=>theme::WHITE,
        }
    }
    pub(crate) fn tab_icon(&self,tab:&crate::dabai::Tab)->&'static str{use crate::dabai::Tab::*;match tab{Agent=>"bot",Messages=>"messages-square",Clipboard=>"clipboard-list",Page(i)=>page_icon(self,*i)}}
    pub(crate) fn desk_header(&mut self,c:&Card){
        use crate::dabai::Tab;
        let tabs=self.toolbar(false);
        let slots=if !self.settings.show_page_shortcuts{0}else if tabs.len()<=14{tabs.len()}else{12};
        for (i,tab) in tabs.iter().take(slots).enumerate(){
            let visible=tabs.len().min(slots)+usize::from(tabs.len()>slots);
            let pitch=(342.0/visible.max(1) as f32).min(32.0);
            let x=18.0+i as f32*pitch;
            let active=match tab{Tab::Agent=>self.desk.view==View::Agent,Tab::Messages=>self.desk.view==View::Messages || self.desk.view==View::Original && self.page()==5,
                Tab::Clipboard=>self.desk.view==View::Original&&self.page()==3&&self.shelf_tab==1,
                Tab::Page(p)=>self.desk.view==View::Original&&self.page()==*p&&(*p!=3||self.shelf_tab==0)};
            if icon_button(c,self.tab_icon(tab),self.tab_name(tab),("desk-tab",self.tab_key(tab)),x,active,self.tab_color(tab)){self.choose_tab(tab);}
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
            let icon=egui::Image::from_bytes(format!("bytes://desk-grid/{name}.svg"),bytes).fit_to_exact_size(egui::vec2(14.0,14.0)).tint(self.tab_color(&tab));
            if ui.add(egui::Button::image_and_text(icon,small(self.tab_name(&tab),theme::WHITE)).corner_radius(6.0)).clicked(){self.choose_tab(&tab);}
        }});});
    }
    pub(crate) fn draw_agent(&mut self,c:&Card){
        let height=self.desk.height(self.settings.notification_preview);
        if self.desk.connections.is_none(){self.desk.detect_connections();}
        let connections=self.desk.connections.clone().unwrap_or_default();
        if self.desk.setup{
            let mut ui=region(c,"desk-setup",38.0,height-10.0);
            ui.horizontal(|ui|{
                ui.label(heading("工具连接"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if chip(ui,"返回会话",false).clicked(){self.desk.setup=false;}
                    if chip(ui,"重新检测",false).clicked(){self.desk.detect_connections();self.desk.connection_feedback.clear();}
                });
            });
            ui.add_space(4.0);
            ScrollArea::vertical().id_salt("agent-connections").show(&mut ui,|ui|{
                if connections.iter().any(|(agent,state)|state.connectable()&&self.settings.dabai.enabled(*agent)){
                    if connect_button(ui,"连接已检测工具").clicked(){self.desk.connect_detected(&self.settings.dabai);}
                    ui.add_space(2.0);
                }
                for &(agent,state) in &connections {
                    let enabled=self.settings.dabai.enabled(agent);
                    let label=if enabled{self.desk.receipt(agent,state)}else{"已关闭"};
                    let tint=if !enabled{theme::GRAY}else if self.desk.local_sources.contains(&agent)||self.desk.hook_sources.contains(&agent){GREEN}
                        else if matches!(state,Connection::Partial|Connection::Unreadable){AMBER}else{theme::GRAY};
                    ui.push_id(agent.key(),|ui|ui.horizontal(|ui|{
                        ui.set_min_height(26.0);
                        ui.label(heading(agent.name()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                            if chip(ui,state.action(),state.connectable()).clicked(){self.tool_connection_action(agent,state);}
                            ui.label(small(label,tint));
                        });
                    }));
                    ui.separator();
                }
                let hint=if !self.desk.connection_feedback.is_empty(){&self.desk.connection_feedback}
                    else if self.settings.dabai.local_activity{"Codex、Claude Code 和 WorkBuddy 的本机回复会自动出现。在岛上审批 Codex 请求需在 Codex 中确认 Hooks。"}
                    else{"连接后，新开一个工具会话即可在岛上看到状态。"};
                wrap(ui,hint,11.0,theme::GRAY);
            });
            return;
        }
        let mut ui=region(c,"desk-agent",38.0,height-8.0);
        if self.desk.approvals.is_empty(){
            if let Some(r)=self.desk.replies.iter().find(|r|Some(r.id)==self.desk.reply_selected && self.settings.dabai.enabled(r.agent)){
                let visible=self.settings.notification_preview||self.desk.reveal_reply;
                let mut back=false;let mut older=None;let mut newer=None;
                let mut same=self.desk.replies.iter().filter(|other|other.agent==r.agent&&other.session==r.session);
                let previous=same.clone().take_while(|other|other.id!=r.id).last().map(|r|r.id);
                let next=same.find(|other|other.id==r.id).and_then(|_|same.next()).map(|r|r.id);
                ui.horizontal(|ui|{
                    back=chip(ui,"‹ 会话",false).clicked();
                    ui.label(heading(r.agent.name()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        if let Some(id)=previous{if chip(ui,"较新",false).clicked(){newer=Some(id);}}
                        if let Some(id)=next{if chip(ui,"较早",false).clicked(){older=Some(id);}}
                    });
                });
                ui.add_space(4.0);
                let subtitle=if visible && !r.workspace.is_empty(){r.workspace.as_str()}else if visible && r.asks{"等你回复"}else{"AI 回复"};
                ui.label(small(subtitle,ACCENT));
                ui.separator();
                if visible{
                    ScrollArea::vertical().id_salt(("agent-reply",r.id)).show(&mut ui,|ui|{
                        ui.add(egui::Label::new(RichText::new(&r.text).size(13.0).color(theme::WHITE)).wrap().selectable(true));
                    });
                }else{
                    ui.label(heading("收到一条 AI 回复"));
                    if chip(&mut ui,"查看本条回复",false).clicked(){self.desk.reveal_reply=true;}
                }
                if back{self.desk.reply_selected=None;self.desk.reveal_reply=false;}
                if let Some(id)=older.or(newer){self.desk.select_reply(id);}
                return;
            }
        }
        let count=self.desk.sessions.iter().filter(|s|self.settings.dabai.enabled(s.event.agent)).count();
        let show_jimeng=self.settings.dabai.jimeng_enabled && !self.settings.dabai.hidden_agent_quotas.iter().any(|id|id=="@jimeng");
        let show_balances=self.settings.dabai.quota && (show_jimeng||self.quota.config.accounts.iter().any(|a|a.enabled&&!self.settings.dabai.hidden_agent_quotas.contains(&a.id)));
        ui.horizontal(|ui|{
            ui.label(heading("AI 会话").size(15.0));
            if count>0{
                let waiting=self.desk.sessions.iter().filter(|s|self.settings.dabai.enabled(s.event.agent)&&matches!(s.event.stage,Stage::Approval|Stage::Waiting)).count();
                ui.label(small(if waiting>0{format!("{waiting} 个待回应")}else{format!("最近 {count} 个")},theme::GRAY));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                if chip(ui,"接入工具",false).clicked(){self.desk.setup=true;self.desk.detect_connections();}
            });
        });
        ui.add_space(2.0);
        if show_balances {
            if show_jimeng && self.dabai.jimeng.last.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(300)){
                self.refresh_jimeng(ui.ctx());
            }
            ui.horizontal(|ui|{
                egui::ScrollArea::horizontal().id_salt("agent-account-strip").max_height(24.0).show(ui,|ui|{
                    ui.horizontal(|ui|{
                        for account in self.quota.config.accounts.iter().filter(|a|a.enabled && !self.settings.dabai.hidden_agent_quotas.contains(&a.id)) {
                            let snapshot=self.quota.rows.get(&account.id).and_then(|row|row.as_ref().ok());
                            let rings=snapshot.map(|s|s.rings()).unwrap_or_default();
                            let amount=snapshot.and_then(|s|s.credits.as_ref()).map(|cr|crate::jimeng::amount(cr.remaining))
                                .or_else(||self.quota.balance_text(&account.id)).or_else(||{
                                (!rings.is_empty()).then(||rings.iter().take(2).map(|w|w.value_text()).collect::<Vec<_>>().join(" / "))
                            }).unwrap_or_else(||"—".into());
                            let caption=if account.alias.trim().is_empty(){account.provider.name()}else{account.alias.as_str()};
                            let color=crate::quota_ui::accent_colors(&self.quota.config,account)[0];
                            account_readout(ui,caption,&amount,color).on_hover_text(if self.quota.stale.contains_key(&account.id){"上次可用读数"}else{account.provider.name()});
                        }
                        if show_jimeng{
                            let amount=self.dabai.jimeng.balance.map(crate::jimeng::amount).unwrap_or_else(||"—".into());
                            account_readout(ui,"即梦",&amount,crate::jimeng::BRAND);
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
        if count==0 {
            let detected:Vec<_>=connections.iter().filter(|(a,s)|s.connectable()&&self.settings.dabai.enabled(*a)).map(|(a,_)|a.name()).collect();
            let configured=connections.iter().any(|(a,s)|*s==Connection::Configured&&self.settings.dabai.enabled(*a));
            ui.separator();
            ui.add_space(5.0);
            if !detected.is_empty(){
                ui.label(heading("连接你的 AI 工具"));
                wrap(&mut ui,&format!("已检测到 {}",detected.join("、")),11.5,theme::GRAY);
                ui.add_space(3.0);
                if connect_button(&mut ui,"连接已检测工具").clicked(){self.desk.connect_detected(&self.settings.dabai);}
            }else if configured{
                ui.label(heading("等待新会话"));
                if self.desk.connection_feedback.is_empty(){
                    let hint=if self.settings.dabai.local_activity{"在 Codex 或 WorkBuddy 运行任务，岛上就会显示状态。"}else{"在已连接的工具中新开会话，运行进度会显示在这里。"};
                    wrap(&mut ui,hint,11.5,theme::GRAY);
                }
            }else{
                ui.label(heading("连接你的 AI 工具"));
                wrap(&mut ui,"选择常用的工具，即可在岛上查看会话进度。",11.5,theme::GRAY);
                if connect_button(&mut ui,"选择工具").clicked(){self.desk.setup=true;}
            }
            if !self.desk.connection_feedback.is_empty(){wrap(&mut ui,&self.desk.connection_feedback,11.0,ACCENT);}
        }else{
            let mut selected_reply=None;
            ScrollArea::vertical().id_salt("desk-sessions").show(&mut ui,|ui|{
                let mut rows:Vec<_>=self.desk.sessions.iter().filter(|s|self.settings.dabai.enabled(s.event.agent)).collect();
                if self.settings.dabai.first_seen_sort {rows.sort_by_key(|row|row.first);}else if self.settings.dabai.status_first {rows.sort_by_key(|row|match row.event.stage{Stage::Approval=>0,Stage::Waiting=>1,Stage::Running=>2,Stage::Ready=>3,_=>4});}
                let group=self.settings.dabai.group_sessions;
                let group_name=|row:&crate::capsule_desk::Session|match group{1=>row.event.agent.name().to_owned(),2=>if row.event.workspace.is_empty(){"其他项目".into()}else{row.event.workspace.clone()},_=>String::new()};
                if group!=0{rows.sort_by_key(|r|group_name(r));}
                let mut last=None;
                for row in rows{
                    if group!=0 {
                        let name=group_name(row);
                        if last.as_ref()!=Some(&name){ui.add_space(3.0);ui.label(small(&name,ACCENT));last=Some(name);}
                    }
                    let e=&row.event;let col=stage_color(e.stage);
                    let reply=self.desk.replies.iter().find(|r|r.agent==e.agent&&r.session==e.session);
                    let start_y=ui.cursor().min.y;
                    ui.horizontal(|ui|{
                        let (rect,_)=ui.allocate_exact_size(egui::vec2(7.0,12.0),egui::Sense::hover());ui.painter().circle_filled(rect.center(),2.6,col);
                        let name=if e.workspace.is_empty(){e.agent.name()}else{&e.workspace};
                        ui.allocate_ui_with_layout(egui::vec2((ui.available_width()-66.0).max(24.0),18.0),egui::Layout::left_to_right(egui::Align::Center),|ui|{
                            ui.add(egui::Label::new(heading(name)).truncate()).on_hover_text(&e.session);
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(small(e.stage.label(),col));});
                    });
                    ui.horizontal(|ui|{
                        ui.add_space(8.0);
                        let preview=self.settings.notification_preview;
                        let text=match reply {
                            Some(r) if preview=>r.summary.as_str(),Some(_)=>"收到一条 AI 回复",
                            None if preview&&!e.activity.is_empty()=>e.activity.as_str(),None=>e.stage.label(),
                        };
                        let detail=format!("{} · {}",e.agent.name(),text);
                        ui.add(egui::Label::new(small(&detail,if reply.is_some(){theme::WHITE}else{theme::GRAY})).truncate());
                    });
                    if let Some(r)=reply{
                        let bounds=egui::Rect::from_min_max(egui::pos2(ui.max_rect().left(),start_y),egui::pos2(ui.max_rect().right(),ui.min_rect().bottom()));
                        if ui.interact(bounds,ui.id().with(("session-reply",r.id)),egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("查看回复").clicked(){selected_reply=Some(r.id);}
                    }
                    ui.add_space(2.0);
                }
            });
            if let Some(id)=selected_reply{self.desk.select_reply(id);}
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
