use crate::{app::App, capsule_desk::SourceBadge, model::Dock, paint::Card, privacy_activity::*};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

const UNREAD:Color32=Color32::from_rgb(252,77,91);
const GAP:f32=7.0;
const FOLDED:f32=28.0;
const EXPANDED:f32=31.0;

#[derive(Clone,Copy)]
pub(crate) struct Circle {pub bounds:Rect,pub index:usize,pub overflow:bool}
pub(crate) fn contains(bounds:Rect,p:Pos2)->bool {
    p.distance_sq(bounds.center())<=bounds.width().powi(2)*0.25
}

/// Allocate distinct circles on the free side of the real island. A second side, or a
/// lower row on constrained monitors, keeps the panel and its controls unobstructed.
pub(crate) fn circle_layout(body:Rect,screen:Rect,dock:Dock,expanded:bool,amount:f32,n:usize)->Vec<Circle>{
    if n==0 || amount<0.045{return Vec::new();}
    let side=matches!(dock,Dock::Left|Dock::Right);
    let full=if expanded{EXPANDED}else{FOLDED};
    let radius=full/2.0;
    let stride=full+GAP;
    let margin=screen.shrink(radius+1.0);
    if !margin.is_positive(){return Vec::new();}
    let mut slots=Vec::new();
    let mut push=|x:f32,y:f32|{
        let center=egui::pos2(x,y);
        if slots.len()<n && margin.contains(center){slots.push(center);}
    };
    if expanded {
        let down=dock!=Dock::Bottom;
        let y=if down{(body.top()+radius+4.0).max(margin.top())}else{(body.bottom()-radius-4.0).min(margin.bottom())};
        let right=body.right()+GAP+radius;
        let left=body.left()-GAP-radius;
        let xs=if dock==Dock::Right || right>margin.right(){[left,right]}else{[right,left]};
        for x in xs{for i in 0..=((screen.height()/stride) as usize){push(x,y+if down{1.0}else{-1.0}*i as f32*stride);}}
        if (left<margin.left() && right>margin.right()) || screen.height()<stride*2.0 {
            let below=body.bottom()+GAP+radius;
            let y=if below<=margin.bottom(){below}else{body.top()-GAP-radius};
            for i in 0..=((screen.width()/stride) as usize){push(margin.left()+i as f32*stride,y);}
        }
    }else if side{
        let x=body.center().x.clamp(margin.left(),margin.right());
        for sign in [1.0,-1.0]{
            let end=if sign>0.0{body.bottom()}else{body.top()};
            for i in 0..=((screen.height()/stride) as usize){push(x,end+sign*(GAP+radius+i as f32*stride));}
        }
    }else{
        let y=body.center().y.clamp(margin.top(),margin.bottom());
        for sign in [1.0,-1.0]{
            let end=if sign>0.0{body.right()}else{body.left()};
            for i in 0..=((screen.width()/stride) as usize){push(end+sign*(GAP+radius+i as f32*stride),y);}
        }
        if body.left()-GAP-radius<margin.left() && body.right()+GAP+radius>margin.right(){
            let y=if dock==Dock::Bottom{body.top()-GAP-radius}else{body.bottom()+GAP+radius};
            for i in 0..=((screen.width()/stride) as usize){push(margin.left()+i as f32*stride,y);}
        }
    }
    let visible=slots.len();
    slots.into_iter().enumerate().map(|(index,center)|Circle{
        bounds:Rect::from_center_size(center,Vec2::splat(full*amount)),index,
        overflow:visible<n && index+1==visible,
    }).collect()
}

pub(crate) struct Light {pub bounds:Rect,color:Color32,label:&'static str}
pub(crate) fn lights(body:Rect,screen:Rect,dock:Dock,minimal:bool,folded:bool,unread:bool,privacy:u8)->Vec<Light>{
    let signals=[
        (folded&&unread,UNREAD,"有未读消息"),
        (privacy&CAMERA!=0,Color32::from_rgb(61,211,122),"摄像头正在使用"),
        (privacy&MICROPHONE!=0,Color32::from_rgb(255,168,61),"麦克风正在使用"),
        (privacy&LOCATION!=0,Color32::from_rgb(78,167,255),"定位活动"),
    ];
    let side=matches!(dock,Dock::Left|Dock::Right);
    let radius=if minimal{2.7}else{2.6};
    let active=signals.iter().filter(|s|s.0).count();
    let span=active.saturating_sub(1) as f32*8.0;
    let clip=screen.shrink(radius+0.7);
    if !clip.is_positive(){return Vec::new();}
    let mut result=Vec::new();
    for (_,color,label) in signals.into_iter().filter(|s|s.0){
        let offset=result.len() as f32*8.0;
        let pos=if minimal && side{
            let first=(body.bottom()+6.0).min(clip.bottom()-span);
            egui::pos2(body.center().x,first+offset)
        }else if minimal{
            let first=(body.right()+6.0).min(clip.right()-span);
            egui::pos2(first+offset,body.center().y)
        }else if folded && side{
            let first=if body.top()-7.0-span>=clip.top(){body.top()-7.0-span}else{(body.bottom()+7.0).min(clip.bottom()-span)};
            egui::pos2(body.center().x,first+offset)
        }else if folded{
            let first=if body.left()-7.0-span>=clip.left(){body.left()-7.0-span}else{(body.right()+7.0).min(clip.right()-span)};
            egui::pos2(first+offset,body.center().y)
        }else{
            egui::pos2(body.center().x-span/2.0+offset,body.top()+4.5)
        };
        result.push(Light{bounds:Rect::from_center_size(clip.clamp(pos),Vec2::splat(radius*2.0)),color,label});
    }
    result
}
pub(crate) fn paint_lights(ui:&egui::Ui,painter:&egui::Painter,lights:&[Light]){
    for light in lights{
        let radius=light.bounds.width()/2.0;
        painter.circle(light.bounds.center(),radius,light.color,Stroke::new(0.75,Color32::from_black_alpha(124)));
        ui.interact(light.bounds,ui.id().with(("activity-light",light.label)),egui::Sense::hover()).on_hover_text(light.label);
    }
}
impl App {
    pub(crate) fn paint_source_circles(&mut self,ui:&egui::Ui,circles:&[Circle],sources:&[SourceBadge],light:bool){
        for circle in circles{
            let r=circle.bounds;
            let s=&sources[circle.index];
            let mid=r.center();let radius=r.width()/2.0;
            let label=if circle.overflow{format!("另有 {} 个未读来源",sources.len()-circle.index)}else{format!("{} · {} 条未读",s.name,s.count)};
            let button=ui.interact(r,ui.id().with(("source-circle",&s.key)),egui::Sense::click());
            button.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,&label));
            let hovering=button.hover_pos().is_some_and(|p|contains(r,p));
            let fill=if light{Color32::from_rgba_unmultiplied(247,248,250,244)}else{Color32::from_rgba_unmultiplied(25,28,32,243)};
            let rim=if light{Color32::from_black_alpha(35)}else{Color32::from_white_alpha(if hovering{70}else{37})};
            ui.painter().circle(mid,radius,fill,Stroke::new(0.8,rim));
            if hovering{ui.painter().circle_filled(mid,radius-1.0,Color32::from_white_alpha(14));}
            let scale=r.width()/FOLDED;
            let c=Card::new(ui,r.min,r).scaled(0.0,0.0,scale);
            let ink=if light{Color32::from_gray(43)}else{Color32::from_gray(237)};
            if circle.overflow{c.centered_text(14.0,14.0,&format!("+{}",sources.len()-circle.index),10.5,crate::theme::W::Bold,ink,crate::paint::H::Center);}
            else if let Some(client)=s.client{
                crate::extras::messenger_icon(&c.scaled(14.0,14.0,client.adapter().collapsed_icon_scale),14.0,14.0,client);
            }else if s.mail{
                crate::desk_ui::icon(&c,"mail",6.4,6.4,15.2,if light{Color32::from_rgb(25,103,172)}else{Color32::from_rgb(129,195,249)});
            }else{
                let initial=s.name.trim().chars().next().unwrap_or('•').to_string();
                c.centered_text(14.0,14.0,&initial,12.5,crate::theme::W::Bold,ink,crate::paint::H::Center);
            }
            if button.clicked() && button.interact_pointer_pos().is_none_or(|p|contains(r,p)){
                self.dabai.peek=None;self.desk.message_focus=None;
                if circle.overflow{
                    self.desk.view=crate::capsule_desk::View::Messages;self.desk.selected=None;self.desk.source=None;
                }else{
                    self.desk.select_message(s.latest);self.desk.mark_read(s.latest);
                }
                self.reveal_unread();
            }
            button.on_hover_text(label);
        }
    }
}
