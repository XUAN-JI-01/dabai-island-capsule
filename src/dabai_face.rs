use eframe::egui::{self,Color32};
macro_rules! pair {
    ($n:literal) => {[
        [include_bytes!(concat!("../assets/dabai-faces/",$n,"-0.svg")).as_slice(), include_bytes!(concat!("../assets/dabai-faces/",$n,"-1.svg")).as_slice()],
        [include_bytes!(concat!("../assets/dabai-faces/",$n,"-0-ink.svg")).as_slice(), include_bytes!(concat!("../assets/dabai-faces/",$n,"-1-ink.svg")).as_slice()]
    ]};
}
const FACES:[[[&[u8];2];2];30]=[pair!("00"),pair!("01"),pair!("02"),pair!("03"),pair!("04"),pair!("05"),pair!("06"),pair!("07"),pair!("08"),pair!("09"),pair!("10"),pair!("11"),pair!("12"),pair!("13"),pair!("14"),pair!("15"),pair!("16"),pair!("17"),pair!("18"),pair!("19"),pair!("20"),pair!("21"),pair!("22"),pair!("23"),pair!("24"),pair!("25"),pair!("26"),pair!("27"),pair!("28"),pair!("29")];
pub(crate) const NAMES:[&str;30]=["平静","开心","脸红","眨眼","心动","注意","生气","哭泣","担心","惊喜","思考","灵感","专注","听歌","打盹","飞吻","调皮","用力","害羞","得意","抱心","受挫","庆祝","饼干","礼物","收到来信","侧耳倾听","搬运文件","专注冲刺","充电中"];
pub(crate) fn image(face:usize,blink:bool,dark_ink:bool)->egui::Image<'static>{
    let i=face.min(FACES.len()-1);let b=usize::from(blink);
    egui::Image::from_bytes(format!("bytes://dabai/face-{i}-{b}-{dark_ink}.svg"),FACES[i][usize::from(dark_ink)][b])
}

#[cfg(test)]
#[test]
fn capsule_desk_dabai_expression_artwork() {
    for (i,inks) in FACES.iter().enumerate(){for (dark,pair) in inks.iter().enumerate(){for (b,bytes) in pair.iter().enumerate(){
        let image=egui_extras::image::load_svg_bytes_with_size(bytes,Some(egui::load::SizeHint::Width(201))).unwrap();
        assert_eq!(image.size,[201,120]);assert_eq!(image.pixels[0].a(),0);
        assert_eq!(image.pixels[45*201+101].a(),0,"backplate on face {i}");
        assert!(image.pixels.iter().any(|px| px.a()>200));
        if i==0 && b==0 {
            let eye=image.pixels[63*201+66];
            assert_eq!(eye.a(),255); assert_eq!(eye.r()<64,dark==1);
        }
        if let Some(dir)=std::env::var_os("CAPSULE_DESK_SHOTS"){
            let rgba:Vec<_>=image.pixels.iter().flat_map(|c|c.to_srgba_unmultiplied()).collect();
            image::save_buffer(std::path::Path::new(&dir).join(format!("face-{i}-{b}{}.png",if dark==1{"-ink"}else{""})),&rgba,201,120,image::ColorType::Rgba8).unwrap();
        }
    }}}
}
pub(crate) fn paint(c:&crate::paint::Card,cx:f32,face:usize,t:f64,dark_ink:bool){
    render(c,cx,face,t,dark_ink,egui::Vec2::ZERO,0.0,false);
}
pub(crate) fn interactive(c:&crate::paint::Card,cx:f32,face:usize,t:f64,dark_ink:bool,press:f32){
    let direction=c.ui.ctx().input(|i|i.pointer.hover_pos()).map(|p|c.to_local(p)-egui::pos2(cx,15.5)).unwrap_or_default();
    let look=egui::vec2((direction.x/36.).clamp(-1.,1.),(direction.y/27.).clamp(-1.,1.));
    render(c,cx,face,t,dark_ink,look,press,true);
}
fn render(c:&crate::paint::Card,cx:f32,face:usize,t:f64,dark_ink:bool,look:egui::Vec2,press:f32,interactive:bool){
    let animate=crate::bar_layout::animations_enabled();
    let phase=if animate{t as f32}else{0.0};
    let pulse=(phase*if face==13{3.8}else{1.65}).sin();
    let lift=if matches!(face,1|3|11|13|22){pulse*0.7}else{pulse*0.24};
    let height=28.0+0.5*pulse;
    let r=c.rect(cx-23.5,15.5-height/2.0+lift,47.0,height);
    let blink_start=2.0+crate::anim::hash01((t/5.6).floor() as u64)*2.7;
    let blink_phase=(phase.rem_euclid(5.6)-blink_start)/0.18;
    let blink=animate && if face==14{phase.rem_euclid(6.0)>0.8}else{(0.0..1.0).contains(&blink_phase)};
    let im=image(face,blink,dark_ink);
    if let Ok(egui::load::TexturePoll::Ready{texture})=im.fit_to_exact_size(r.size()).load_for_size(c.ui.ctx(),r.size()){
        crate::skin_paint::mark_colored(texture.id);
        let press=if animate{press.clamp(0.,1.)}else{0.};
        let look=if interactive{look}else{egui::Vec2::ZERO};
        let center=r.center()+egui::vec2(look.x*1.9,look.y*1.25)*c.s;
        let size=egui::vec2(r.width()*(1.+0.14*press),r.height()*(1.-0.24*press));
        let bounds=egui::Rect::from_center_size(center,size);
        if interactive&&!blink{
            let tint=if dark_ink{[95,177,200]}else{[158,232,250]};
            for side in [-1.,1.]{
                let eye=center+egui::vec2(side*size.x*0.172,size.y*0.025);
                for (rad,alpha) in [(5.4,10),(4.1,19),(3.0,32)]{
                    c.painter.circle_filled(eye,rad*c.s,Color32::from_rgba_unmultiplied(tint[0],tint[1],tint[2],alpha));
                }
            }
        }
        let mut mesh=egui::Mesh::with_texture(texture.id);
        mesh.add_rect_with_uv(bounds,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.0,1.0)),Color32::WHITE);
        for vertex in &mut mesh.vertices{vertex.pos.x+=(vertex.pos.y-center.y)*press*(0.10+0.23*look.x);}
        c.painter.add(egui::Shape::mesh(mesh));
    }
}
