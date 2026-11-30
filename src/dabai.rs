use crate::{agent_bridge::{Agent, Stage}, app::App, capsule_desk::View};
use eframe::egui;
use serde::{Deserialize,Serialize};
use std::time::Duration;

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct Preferences {
    pub workbuddy:bool,pub kimi:bool,pub doubao:bool,pub jimeng_enabled:bool,pub jimeng_cli:String,
    pub agent:bool, pub claude:bool, pub codex:bool, pub quota:bool, pub status_first:bool,
    pub auto_edge:bool, pub edge_delay:u32, pub dwell:f32, pub click_only:bool,
    pub keep_agent:bool, pub keep_music:bool, pub keep_timer:bool, pub privacy_lights:bool,
    pub toolbar:Vec<String>,
}
impl Default for Preferences {
    fn default()->Self {Self{workbuddy:true,kimi:true,doubao:true,jimeng_enabled:false,jimeng_cli:String::new(),agent:true,claude:true,codex:true,quota:true,status_first:true,
        auto_edge:false,edge_delay:30,dwell:0.65,click_only:false,
        keep_agent:true,keep_music:true,keep_timer:true,privacy_lights:true,toolbar:Vec::new()}}
}
impl Preferences {
    pub fn enabled(&self,agent:Agent)->bool {self.agent && match agent {Agent::Claude=>self.claude,Agent::Codex=>self.codex,Agent::WorkBuddy=>self.workbuddy,Agent::Kimi=>self.kimi,Agent::Doubao=>self.doubao}}
}
#[derive(Default)]
pub(crate) struct Runtime {
    pub privacy:crate::privacy_activity::Watch,
    pub jimeng:crate::jimeng::State,
    pub colors:crate::settings_theme::WindowsColors, pub hidden:bool, pub last_touch:Option<f64>,
    pub peek:Option<(u64,f64)>, pub drag:Option<(String,f64)>,pub reaction:Option<(usize,f64)>,pub taps:usize,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) enum Tab { Agent, Messages, Clipboard, Page(usize) }
impl App {
    pub(crate) fn tab_key(&self,tab:&Tab)->String {
        match tab {Tab::Agent=>"agent".into(),Tab::Messages=>"messages".into(),Tab::Clipboard=>"clipboard".into(),
            Tab::Page(i)=>{
                #[cfg(feature="sdk-js")]
                if let Some((id,_))=i.checked_sub(crate::app::PAGE_NAMES.len()).and_then(|n|self.status_pages.get(n)){return format!("plugin:{id}");}
                format!("page:{i}")
            }}
    }
    pub(crate) fn toolbar(&self,all:bool)->Vec<Tab> {
        let mut tabs=Vec::new();
        if all||self.settings.dabai.agent{tabs.push(Tab::Agent);}
        tabs.push(Tab::Messages);
        let order=self.settings.page_order;
        let visible:Vec<usize>=self.navigation_pages().collect();
        if all {
            for i in order.into_iter().filter(|i|*i!=5) {tabs.push(Tab::Page(i));if i==3{tabs.push(Tab::Clipboard);}}
            for i in visible.into_iter().filter(|i|*i>=order.len()){tabs.push(Tab::Page(i));}
        }else{
            for i in visible.into_iter().filter(|i|*i!=5){tabs.push(Tab::Page(i));if i==3&&self.settings.clipboard_history{tabs.push(Tab::Clipboard);}}
        }
        tabs.sort_by_key(|tab|self.settings.dabai.toolbar.iter().position(|k|k==&self.tab_key(tab)).unwrap_or(usize::MAX));
        tabs
    }
    pub(crate) fn tab_name(&self,tab:&Tab)->&str {match tab{Tab::Agent=>"AI Agent",Tab::Messages=>"消息",Tab::Clipboard=>"剪贴板",Tab::Page(i)=>self.navigation_page_name(*i)}}
    pub(crate) fn choose_tab(&mut self,tab:&Tab) {
        self.desk.overflow=false;self.desk.setup=false;self.desk.selected=None;self.desk.message_focus=None;self.desk.feedback.clear();
        self.dabai.peek=None;
        match tab {Tab::Agent=>self.desk.view=View::Agent,Tab::Messages=>self.desk.view=View::Messages,Tab::Clipboard=>{self.show_page(3);self.shelf_tab=1;},
            Tab::Page(i)=>{self.show_page(*i);if *i==3{self.shelf_tab=0;}}}
    }
    pub(crate) fn idle_edge(&mut self,ctx:&egui::Context,inside:bool,t:f64,drag:bool) {
        let p=&self.settings.dabai;
        let active=self.desk.sessions.iter().any(|s|p.enabled(s.event.agent)&&matches!(s.event.stage,Stage::Running|Stage::Approval|Stage::Waiting));
        let hold=self.open||self.settings_open||drag||self.dragging_position()||self.dabai.peek.is_some()||self.notice.is_some()
            ||(p.keep_agent&&active)||(p.keep_timer&&self.pomo.running)||(p.keep_music&&self.media.playing);
        if !p.auto_edge||hold {self.dabai.hidden=false;self.dabai.last_touch=Some(t);return;}
        if inside&&!self.dabai.hidden{self.dabai.last_touch=Some(t);}
        let last=*self.dabai.last_touch.get_or_insert(t);
        let delay=if self.browser_at_top&&self.settings.browser_minimal{0.0}else{f64::from(p.edge_delay.clamp(5,600))};
        let remaining=last+delay-t;
        if remaining<=0.0 {self.dabai.hidden=true;}else{ctx.request_repaint_after(Duration::from_secs_f64(remaining));}
    }
    pub(crate) fn face_index(&self)->usize{
        use crate::pet::PetState::*;
        let prefs=&self.settings.dabai;
        if self.dabai.peek.is_some(){return 3;}
        if prefs.agent {
            if self.desk.approvals.iter().any(|a|prefs.enabled(a.delivery.event.agent)){return 5;}
            for (stage,face) in [(Stage::Waiting,10),(Stage::Running,11),(Stage::Failed,21),(Stage::Complete,22)] {
                if self.desk.sessions.iter().any(|s|prefs.enabled(s.event.agent)&&s.event.stage==stage
                    &&(!matches!(stage,Stage::Complete|Stage::Failed)||s.seen.elapsed()<Duration::from_secs(12))){return face;}
            }
        }
        if let Some((face,until))=self.dabai.reaction{if self.t<until{return face;}}
        match self.pet.state {Awake=>0,Curious=>3,Waking=>1,Happy=>2,Satisfied=>20,Music=>13,Worried=>8,Focused=>12,Dozing|Sleeping=>14}
    }
    pub(crate) fn react_face(&mut self,face:usize){self.dabai.reaction=Some((face,self.t+4.0));}
}
