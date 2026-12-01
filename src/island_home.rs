use crate::{app::{App, Cmd}, paint::{Card,H}, theme::{self,W}};
use eframe::egui::{self,Color32};
use serde::{Deserialize,Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone,Debug,Serialize,Deserialize)]
pub(crate) struct Shortcut { pub label:String, pub target:PathBuf }

pub(crate) fn defaults()->Vec<Shortcut>{
    let windows=std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(||PathBuf::from(r"C:\Windows"));
    [("计算器",r"System32\calc.exe"),("记事本",r"System32\notepad.exe"),("资源管理器","explorer.exe")]
        .into_iter().map(|(label,name)|Shortcut{label:label.into(),target:windows.join(name)}).collect()
}

#[derive(Default)]
pub(crate) struct State{
    pub editing:bool,
    page:usize,
    selected:Option<usize>,
    draft:String,
    feedback:String,
    near:bool,
    arrivals:u64,
}

impl App{
    /// React once on entry. A stationary pointer should never reshuffle expressions.
    pub(crate) fn face_proximity(&mut self,near:bool){
        if near&&!self.dabai.home.near && self.t>=self.dabai.pet_gesture_until {
            let n=self.dabai.home.arrivals.wrapping_add(1);
            self.dabai.home.arrivals=n;
            let gentle=[1,2,3,9,10,15,16,19];
            let seed=(self.t*1000.0) as u64 ^ n.wrapping_mul(0x9e3779b9);
            let i=(crate::anim::hash01(seed)*gentle.len() as f32) as usize;
            self.react_face(gentle[i.min(gentle.len()-1)]);
        }
        self.dabai.home.near=near;
    }
    pub(crate) fn draw_home(&mut self,c:&Card,cmds:&mut Vec<Cmd>){
        if self.dabai.home.editing {self.edit_shortcuts(c);return;}
        let mid=209.5;
        let eyes=c.hit_drag(mid-60.,44.,120.,91.,"home-dabai").on_hover_cursor(egui::CursorIcon::PointingHand);
        eyes.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,c.live,"与大白互动"));
        self.face_proximity(eyes.hovered()||eyes.is_pointer_button_down_on());
        if eyes.clicked(){self.touch_dabai(eyes.double_clicked());}
        let (_,press)=c.hover_t(&eyes);
        let face=self.face_index();
        let dark=self.island_palette().is_some_and(|p|p.ink[0]<128);
        let lift=if crate::bar_layout::animations_enabled(){press}else{0.};
        let bed=c.scaled(mid,89.,1.-0.045*lift);
        bed.fill(mid-54.,63.,108.,54.,26.,Color32::from_black_alpha(if dark{27}else{86}));
        bed.stroke(mid-54.,63.,108.,54.,26.,0.8,Color32::from_white_alpha(33));
        let canvas=bed.shifted(mid,89.).scaled(0.,0.,2.20).shifted(0.,-15.5);
        crate::dabai_face::interactive(&canvas,0.,face,self.t,dark,press);
        c.seg((44.,144.),(375.,144.),0.75,Color32::from_white_alpha(24));
        let count=self.settings.dabai.home_apps.len();
        if count==0{
            let add=c.hit(mid-58.,158.,116.,36.,"home-empty");
            c.centered_text(mid,176.,"＋ 添加快捷应用",13.,W::Semibold,theme::WHITE,H::Center);
            if add.clicked(){self.dabai.home.editing=true;}
            return;
        }
        let pages=count.div_ceil(5);
        self.dabai.home.page=self.dabai.home.page.min(pages-1);
        if pages>1{
            for (x,dir,label) in [(14.,-1,"‹"),(382.,1,"›")]{
                c.centered_text(x+10.,176.,label,18.,W::Semibold,theme::GRAY,H::Center);
                if c.hit(x,153.,21.,46.,("home-page",dir)).clicked(){self.dabai.home.page=(self.dabai.home.page as isize+dir).rem_euclid(pages as isize) as usize;}
            }
        }
        let apps=self.settings.dabai.home_apps.iter().skip(self.dabai.home.page*5).take(5).cloned().collect::<Vec<_>>();
        let start=mid-(apps.len() as f32-1.)*33.;
        for (i,app) in apps.iter().enumerate(){
            let x=start+66.*i as f32;
            let button=c.hit(x-29.,151.,58.,57.,("home-app",i)).on_hover_text(&app.label).on_hover_cursor(egui::CursorIcon::PointingHand);
            button.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,c.live,&app.label));
            let (hover,press)=c.hover_t(&button);
            let plate=c.scaled(x,177.,1.+hover*0.035-press*0.055);
            plate.fill(x-15.,153.,30.,30.,8.,Color32::from_white_alpha((15.+hover*16.) as u8));
            if !self.system_file_icon(&plate,&app.target,x,168.,22.) {
                shortcut_fallback(&plate,&app.target,x,168.);
            }
            c.centered_text(x,196.,&c.fit(&app.label,11.5,W::Regular,60.),11.5,W::Regular,theme::WHITE,H::Center);
            if button.clicked(){cmds.push(Cmd::Open(app.target.clone()));}
        }
    }
    fn edit_shortcuts(&mut self,c:&Card){
        let rect=c.rect(26.,39.,367.,171.);
        let mut ui=egui::Ui::new(c.ui.ctx().clone(),egui::Id::new("home-shortcuts-edit"),egui::UiBuilder::new().max_rect(rect).layer_id(c.painter.layer_id()));
        ui.set_clip_rect(rect.intersect(c.painter.clip_rect()));ui.set_opacity(c.painter.opacity());if !c.live{ui.disable();}
        ui.horizontal(|ui|{
            ui.strong("快捷应用");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                if ui.button("完成").clicked(){self.dabai.home.editing=false;}
                if ui.button("＋ 添加").clicked(){
                    #[cfg(windows)]
                    match crate::system::pick_files_for("选择应用或快捷方式",true){
                        Ok(files)=>{for path in files{self.add_home_app(path);} self.settings.save();}
                        Err(_)=>self.dabai.home.feedback="无法打开文件选择器".into(),
                    }
                }
            });
        });
        let mut move_to=None;let mut remove=None;let mut save=false;
        egui::ScrollArea::vertical().id_salt("home-app-list").max_height(117.).show(&mut ui,|ui|{
            let len=self.settings.dabai.home_apps.len();
            for (i,shortcut) in self.settings.dabai.home_apps.iter_mut().enumerate(){
                ui.push_id(i,|ui|ui.horizontal(|ui|{
                    if self.dabai.home.selected==Some(i){
                        let edit=ui.add(egui::TextEdit::singleline(&mut self.dabai.home.draft).desired_width(121.).char_limit(32));
                        if ui.small_button("保存").clicked()||edit.lost_focus()&&ui.input(|s|s.key_pressed(egui::Key::Enter)){
                            let label=self.dabai.home.draft.trim();
                            if !label.is_empty(){shortcut.label=label.into();save=true;}
                            self.dabai.home.selected=None;
                        }
                    }else if ui.selectable_label(false,&shortcut.label).on_hover_text("重命名").clicked(){
                        self.dabai.home.selected=Some(i);self.dabai.home.draft=shortcut.label.clone();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        if ui.small_button("移除").clicked(){remove=Some(i);}
                        if ui.add_enabled(i+1<len,egui::Button::new("→").small()).on_hover_text("右移").clicked(){move_to=Some((i,i+1));}
                        if ui.add_enabled(i>0,egui::Button::new("←").small()).on_hover_text("左移").clicked(){move_to=Some((i,i-1));}
                    });
                }));
            }
        });
        if let Some(i)=remove{self.settings.dabai.home_apps.remove(i);self.dabai.home.selected=None;save=true;}
        if let Some((a,b))=move_to{self.settings.dabai.home_apps.swap(a,b);self.dabai.home.selected=None;save=true;}
        if save{self.settings.save();}
        if !self.dabai.home.feedback.is_empty(){ui.weak(&self.dabai.home.feedback);}
    }
    fn add_home_app(&mut self,path:PathBuf){
        let allowed=path.extension().and_then(|e|e.to_str()).is_some_and(|e|["exe","lnk","appref-ms"].iter().any(|x|e.eq_ignore_ascii_case(x)));
        if !path.is_absolute()||!allowed{self.dabai.home.feedback="请选择应用程序或 Windows 快捷方式（.exe、.lnk）。".into();return;}
        if self.settings.dabai.home_apps.iter().any(|a|crate::avoidance::same_app(&a.target.to_string_lossy(),&path.to_string_lossy())){return;}
        let label=Path::new(&path).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.settings.dabai.home_apps.push(Shortcut{label,target:path});self.dabai.home.feedback.clear();
    }
}


/// Give a new or unavailable shortcut a recognizable shell glyph while Explorer loads its icon.
fn shortcut_fallback(c:&Card,path:&Path,x:f32,y:f32){
    let name=path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let (glyph,alternate)=match name.as_str(){
        "calc.exe"=>('\u{e8ef}',"gauge"),
        "notepad.exe"=>('\u{e70f}',"notebook-pen"),
        "explorer.exe"=>('\u{e8b7}',"folder-input"),
        _=>('\u{e8a5}',"panels-top-left"),
    };
    let font=egui::FontId::new(19.0*c.s,egui::FontFamily::Name("windows-ui-symbols".into()));
    if c.ui.fonts(|fonts|fonts.families().contains(&font.family)&&fonts.has_glyph(&font,glyph)) {
        c.painter.text(c.pos(x,y),egui::Align2::CENTER_CENTER,glyph,font,theme::WHITE);
    }else{
        crate::desk_ui::icon(c,alternate,x-9.,y-9.,18.,theme::WHITE);
    }
}
