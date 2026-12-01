//! Shared Windows personalization for Settings and the Classic island.
use eframe::egui::{self,Color32};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum SettingsTheme { #[default] System, Light, Dark }
impl SettingsTheme {
    pub fn key(self)->&'static str {match self {Self::System=>"system",Self::Light=>"light",Self::Dark=>"dark"}}
    pub fn parse(value:&str)->Self {match value {"light"=>Self::Light,"dark"=>Self::Dark,_=>Self::System}}
    pub fn dark(self,system_dark:bool)->bool {match self {Self::System=>system_dark,Self::Light=>false,Self::Dark=>true}}
}

#[derive(Clone,Copy,Debug)]
pub(crate) struct WindowsColors {pub dark:bool, light_accent:Color32, dark_accent:Color32}
impl Default for WindowsColors {
    fn default()->Self{Self{dark:true,light_accent:Color32::from_rgb(0,90,158),dark_accent:Color32::from_rgb(114,188,239)}}
}
impl WindowsColors {pub fn accent(self,dark:bool)->Color32{if dark{self.dark_accent}else{self.light_accent}}}
pub(crate) fn windows_colors(ctx:&egui::Context)->WindowsColors {
    let id=egui::Id::new("dabai-personalization");
    if let Some((at,colors))=ctx.data(|d|d.get_temp::<(std::time::Instant,WindowsColors)>(id)) {
        if at.elapsed()<std::time::Duration::from_secs(1){return colors;}
    }
    #[cfg(windows)]
    let dark={
        use windows::{core::w,Win32::System::Registry::*};
        let mut value=1u32;let mut size=4u32;
        unsafe { let _=RegGetValueW(HKEY_CURRENT_USER,w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),RRF_RT_REG_DWORD,None,Some((&mut value as *mut u32).cast()),Some(&mut size)); }
        value==0
    };
    #[cfg(not(windows))]
    let dark=ctx.input(|i|i.raw.system_theme)==Some(egui::Theme::Dark);
    let mut colors=WindowsColors{dark,..Default::default()};
    #[cfg(windows)]
    {
        use windows::{core::w,Win32::System::Registry::*};
        use windows::UI::ViewManagement::{UIColorType,UISettings};
        // The shell DWM value also works when WinRT activation is unavailable.
        let mut value=0u32;let mut size=4u32;
        if unsafe{RegGetValueW(HKEY_CURRENT_USER,w!("Software\\Microsoft\\Windows\\DWM"),w!("AccentColor"),RRF_RT_REG_DWORD,None,Some((&mut value as *mut u32).cast()),Some(&mut size))}.is_ok(){
            let [r,g,b,_]=value.to_le_bytes();
            let lighten=|v:u8|v.saturating_add(((255-v) as f32*0.22) as u8);
            colors.light_accent=Color32::from_rgb((r as f32*0.8) as u8,(g as f32*0.8) as u8,(b as f32*0.8) as u8);
            colors.dark_accent=Color32::from_rgb(lighten(r),lighten(g),lighten(b));
        }
        if let Ok(ui)=UISettings::new(){
            let read=|kind|ui.GetColorValue(kind).ok().map(|c|Color32::from_rgb(c.R,c.G,c.B));
            if let Some(c)=read(UIColorType::AccentDark1){colors.light_accent=c;}
            if let Some(c)=read(UIColorType::AccentLight1){colors.dark_accent=c;}
        }
    }
    ctx.data_mut(|d|d.insert_temp(id,(std::time::Instant::now(),colors)));
    colors
}
pub fn system_dark(ctx:&egui::Context)->bool{windows_colors(ctx).dark}
pub(crate) fn accent(ctx:&egui::Context)->Color32{windows_colors(ctx).accent(ctx.style().visuals.dark_mode)}

pub fn color(ctx:&egui::Context,dark:Color32,light:Color32)->Color32 {
    if ctx.style().visuals.dark_mode {dark}else{light}
}

/// Fixed navigation backdrop. The single mesh has no timer or blur pass.
pub(crate) fn paint_sidebar(ui: &egui::Ui) {
    let bounds = ui.max_rect().expand2(egui::vec2(10.0, 12.0));
    let (base, tint) = if ui.visuals().dark_mode {
        ([29.0,29.0,32.0], [28.0,43.0,69.0])
    } else {
        ([238.0,240.0,244.0], [215.0,230.0,249.0])
    };
    let mut mesh = egui::Mesh::default();
    const N: u32 = 6;
    for row in 0..=N {
        for col in 0..=N {
            let x = col as f32 / N as f32;
            let y = row as f32 / N as f32;
            let glow = (-1.15 * (x - 0.10).powi(2) - 1.70 * (y - 0.24).powi(2)).exp();
            let c = |i:usize| (base[i] + (tint[i] - base[i]) * glow) as u8;
            mesh.colored_vertex(bounds.lerp_inside(egui::vec2(x,y)), Color32::from_rgb(c(0),c(1),c(2)));
            if row > 0 && col > 0 {
                let d = row * (N + 1) + col;
                mesh.add_triangle(d - N - 2, d - N - 1, d);
                mesh.add_triangle(d - N - 2, d, d - 1);
            }
        }
    }
    ui.painter().with_clip_rect(bounds).add(egui::Shape::mesh(mesh));
}
