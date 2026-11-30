use crate::{app::App,dabai::Tab,extras::{setting_row,settings_card,settings_hint,settings_label,settings_segmented}};
use eframe::egui;

impl App {
    pub(crate) fn agent_quota_controls(&mut self,ui:&mut egui::Ui) {
        let mut rows:Vec<_>=self.quota.config.accounts.iter().filter(|a|a.enabled).map(|a|(a.id.clone(),if a.alias.is_empty(){a.provider.name().to_owned()}else{a.alias.clone()})).collect();
        if self.settings.dabai.jimeng_enabled{rows.push(("@jimeng".into(),"即梦积分".into()));}
        let mut changed=false;
        for (id,label) in rows{
            let hidden=&mut self.settings.dabai.hidden_agent_quotas;
            let mut shown=!hidden.contains(&id);
            if ui.push_id(&id,|ui|ui.checkbox(&mut shown,label)).inner.changed(){
                hidden.retain(|key|key!=&id);if !shown{hidden.push(id);}changed=true;
            }
        }
        if changed{self.settings.save();ui.ctx().request_repaint_of(egui::ViewportId::ROOT);}
        if ui.button("添加或移除额度账户…").clicked(){self.open_feature_settings(6);ui.close_menu();}
    }
    pub(crate) fn agent_settings(&mut self,ui:&mut egui::Ui) {
        settings_card(ui,|ui|{
            setting_row(ui,"AI 状态感知","在岛上显示会话、待审批操作，让大白的表情随会话变化。",&mut self.settings.dabai.agent);
        });
        settings_label(ui,"会话来源");
        settings_card(ui,|ui|{
            ui.add_enabled_ui(self.settings.dabai.agent,|ui|{
                for agent in crate::agent_bridge::Agent::ALL{
                    ui.push_id(agent.name(),|ui|{
                        ui.horizontal(|ui|{
                            let toggle=match agent{crate::agent_bridge::Agent::Claude=>&mut self.settings.dabai.claude,crate::agent_bridge::Agent::Codex=>&mut self.settings.dabai.codex,crate::agent_bridge::Agent::Kimi=>&mut self.settings.dabai.kimi,crate::agent_bridge::Agent::WorkBuddy=>&mut self.settings.dabai.workbuddy,crate::agent_bridge::Agent::Doubao=>&mut self.settings.dabai.doubao};
                            ui.checkbox(toggle,agent.name());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                if agent==crate::agent_bridge::Agent::Doubao{
                                    if ui.small_button("方舟接入说明").clicked(){self.open_agent_guide();}
                                }else{
                                    for (label,on) in [("移除",false),("接入",true)]{if ui.small_button(label).clicked(){
                                        self.desk.feedback=crate::capsule_desk::configure(agent,on).unwrap_or_else(|e|e);
                                    }}
                                }
                            });
                        });
                    });ui.add_space(4.0);
                }
                if !self.desk.feedback.is_empty(){settings_hint(ui,&self.desk.feedback);}
            });
        });
        settings_label(ui,"岛上显示");
        settings_card(ui,|ui|{ui.add_enabled_ui(self.settings.dabai.agent,|ui|{
            setting_row(ui,"显示额度环","显示已接入来源最近一次可用的额度读数",&mut self.settings.dabai.quota);
            if self.settings.dabai.quota {self.agent_quota_controls(ui);}
            setting_row(ui,"需要回应的会话排在前面","关闭后按最近活动排序",&mut self.settings.dabai.status_first);
        });});
    }
    pub(crate) fn edge_settings(&mut self,ui:&mut egui::Ui){
        settings_label(ui,"隐私指示");
        settings_card(ui,|ui|{
            let p=&mut self.settings.dabai;
            setting_row(ui,"未读消息","红色",&mut p.unread_light);
            setting_row(ui,"显示权限指示点","跟随 Windows 上报的使用状态",&mut p.privacy_lights);
            ui.add_enabled_ui(p.privacy_lights,|ui|{
                setting_row(ui,"摄像头","绿色",&mut p.camera_light);
                setting_row(ui,"麦克风","橙色",&mut p.mic_light);
                setting_row(ui,"定位","蓝色",&mut p.location_light);
            });
        });
        settings_label(ui,"贴边隐藏");
        settings_card(ui,|ui|{
            settings_segmented(ui,&mut self.settings.dabai.auto_edge,&[(false,"永不自动贴边"),(true,"闲置时贴边")],92.0);
            if self.settings.dabai.auto_edge {
                ui.add_space(5.0);
                ui.horizontal(|ui|{ui.label("闲置时间");ui.add(egui::Slider::new(&mut self.settings.dabai.edge_delay,5..=300).suffix(" 秒"));});
                setting_row(ui,"仅点击唤出","开启后，经过屏幕边缘时继续保持收起",&mut self.settings.dabai.click_only);
                if !self.settings.dabai.click_only{ui.horizontal(|ui|{ui.label("悬停唤出");ui.add(egui::Slider::new(&mut self.settings.dabai.dwell,0.1..=2.0).fixed_decimals(2).suffix(" 秒"));});}
                ui.separator();settings_hint(ui,"以下活动期间保持显示");
                for (label,value) in [("AI 会话进行中",&mut self.settings.dabai.keep_agent),("媒体播放中",&mut self.settings.dabai.keep_music),
                    ("专注计时中",&mut self.settings.dabai.keep_timer)]{setting_row(ui,label,"",value);}
            }
        });
    }
    pub(crate) fn expression_gallery(&mut self,ui:&mut egui::Ui){
        settings_label(ui,"大白的表情");
        settings_card(ui,|ui|{
            let size=((ui.available_width()-24.0)/5.0).clamp(34.0,70.0);
            egui::Grid::new("dabai-expressions").num_columns(5).spacing([4.0,2.0]).show(ui,|ui|{
                for (i,name) in crate::dabai_face::NAMES.iter().enumerate(){
                    let chosen=self.dabai.reaction.is_some_and(|(face,until)|face==i&&until>self.t);
                    let blink=chosen&&ui.input(|s|s.time%1.8>1.62);
                    let art=crate::dabai_face::image(i,blink,!ui.visuals().dark_mode).fit_to_exact_size(egui::vec2(size,size*40.0/67.0));
                    if ui.add(egui::Button::image(art).frame(chosen)).on_hover_text(*name).clicked(){self.react_face(i);}
                    if chosen{ui.ctx().request_repaint_after(std::time::Duration::from_millis(105));}
                    if i%5==4 {ui.end_row();}
                }
            });
        });
    }
    pub(crate) fn toolbar_settings(&mut self,ui:&mut egui::Ui) {
        settings_hint(ui,"按住左侧手柄，拖到目标图标所在的行。松开后，岛上图标立即按新顺序排列。");
        setting_row(ui,"展开时显示功能图标","关闭后使用「更多功能」菜单切换页面",&mut self.settings.show_page_shortcuts);
        let tabs=self.toolbar(true);
        let mut reorder=None;let mut jump=None;
        let now=ui.input(|i|i.time);
        let (pos,pressed,released,down,escape)=ui.input(|i|(i.pointer.interact_pos(),i.pointer.primary_pressed(),i.pointer.primary_released(),i.pointer.primary_down(),i.key_pressed(egui::Key::Escape)));
        if escape{self.dabai.drag=None;}
        for (target,tab) in tabs.iter().enumerate() {
            let key=self.tab_key(tab);
            let row=ui.push_id(&key,|ui|ui.horizontal(|ui|{
                let (r,grip)=ui.allocate_exact_size(egui::vec2(24.0,34.0),egui::Sense::click_and_drag());
                let color=ui.visuals().weak_text_color();
                for x in [-2.2,2.2]{for y in [-4.2,0.0,4.2]{ui.painter().circle_filled(r.center()+egui::vec2(x,y),1.25,color);}}
                if pressed && pos.is_some_and(|p|grip.interact_rect.contains(p)){self.dabai.drag=Some((key.clone(),now));}
                grip.on_hover_text("按住拖动").on_hover_cursor(egui::CursorIcon::Grab);
                let label=self.tab_name(tab).to_owned();
                let (name,bytes)=crate::desk_icons::svg(self.tab_icon(tab));
                ui.add(egui::Image::from_bytes(format!("bytes://dabai/settings-{name}.svg"),bytes).fit_to_exact_size(egui::vec2(16.0,16.0)).tint(ui.visuals().text_color()));
                ui.label(label);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    match tab{
                        Tab::Agent=>{crate::extras::switch(ui,&mut self.settings.dabai.agent);}
                        Tab::Messages=>{crate::extras::switch(ui,&mut self.settings.notifications);ui.small("提醒");}
                        Tab::Clipboard=>{if crate::extras::switch(ui,&mut self.settings.clipboard_history)&&self.settings.clipboard_history&&!self.module_on(3){self.set_page_visible(3,true);}}
                        Tab::Page(i) if *i<self.settings.page_order.len()=>{
                            let mut on=self.module_on(*i);let initial=on;
                            ui.add_enabled_ui(!on||self.settings.visible_pages.iter().filter(|x|**x).count()>1,|ui|crate::extras::switch(ui,&mut on));
                            if on!=initial{self.set_page_visible(*i,on);}
                            if !on {let mut hide=self.settings.hidden_settings_pages[*i];if ui.checkbox(&mut hide,"隐藏设置").changed(){self.set_page_settings_hidden(*i,hide);}}
                        }
                        Tab::Page(_)=>{}
                    }
                    if ui.small_button("设置").clicked(){jump=Some(tab.clone());}
                });
            })).inner.response;
            if self.dabai.drag.as_ref().is_some_and(|(_,at)|now-at>=0.18)
                && pos.is_some_and(|p|ui.clip_rect().contains(p)&&row.rect.contains(p)){
                let accent=crate::settings_theme::accent(ui.ctx());
                ui.painter().hline(row.rect.x_range(),row.rect.center().y+if pos.unwrap().y<row.rect.center().y{-15.0}else{15.0},egui::Stroke::new(2.0,accent));
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if released {reorder=Some(target);}
            }
        }
        if self.dabai.drag.is_some()&&down {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(35));
            if let Some(pos)=pos.filter(|p|ui.clip_rect().x_range().contains(p.x)) {
                let clip=ui.clip_rect();
                if pos.y<clip.top()+24.0{ui.scroll_with_delta(egui::vec2(0.0,9.0));}
                else if pos.y>clip.bottom()-24.0{ui.scroll_with_delta(egui::vec2(0.0,-9.0));}
            }
        }
        if released||!down {
            if let (Some(to),Some((key,_)))=(reorder,self.dabai.drag.take()){
                if let Some(from)=tabs.iter().position(|tab|self.tab_key(tab)==key){self.move_toolbar(tabs,from,to);}
            }
        }
        if let Some(tab)=jump{match tab{Tab::Agent=>self.settings_tab=19,Tab::Messages=>self.settings_tab=6,Tab::Clipboard=>self.settings_tab=4,Tab::Page(i)=>self.open_feature_settings(i)}}
    }
    pub(crate) fn move_toolbar(&mut self,mut tabs:Vec<Tab>,from:usize,to:usize){
        if from==to||from>=tabs.len()||to>=tabs.len(){return;}
        let tab=tabs.remove(from);tabs.insert(to,tab);
        let order:Vec<_>=tabs.iter().map(|t|self.tab_key(t)).collect();
        let mut retained:Vec<_>=self.settings.dabai.toolbar.iter().filter(|k|!order.contains(k)).cloned().collect();
        self.settings.dabai.toolbar=order;self.settings.dabai.toolbar.append(&mut retained);
        let mut slot=0;
        let mut plugins=self.settings.plugin_page_order.clone();
        for t in tabs {if let Tab::Page(i)=t {
            if i<self.settings.page_order.len(){self.settings.page_order[slot]=i;slot+=1;}
            #[cfg(feature="sdk-js")]
            if let Some((id,_))=i.checked_sub(self.settings.page_order.len()).and_then(|n|self.status_pages.get(n)){
                plugins.retain(|(k,_)|k!=id);plugins.push((id.clone(),slot));
            }
        }}
        self.settings.plugin_page_order=plugins;
    }
}
