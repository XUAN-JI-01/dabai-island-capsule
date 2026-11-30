//! Read the signed-in Dreamina Canvas CLI account on demand. Keep only the reported balance.
use crate::{app::App,paint::{Card,H},theme::{self,W}};
use eframe::egui::{self,Color32};
use std::{path::{Path,PathBuf},sync::mpsc,time::{Duration,Instant}};

#[derive(Default)]
pub(crate) struct State {
    pub selected:bool, pub busy:Option<mpsc::Receiver<Result<f64,String>>>,
    pub balance:Option<f64>, pub checked:String, pub error:String, pub last:Option<Instant>,
}
fn find_cli(custom:&str)->Option<PathBuf>{
    fn usable(p:&Path)->bool {
        p.is_absolute() && p.file_name().is_some_and(|n|n.eq_ignore_ascii_case("dreamina-canvas.exe")||n.eq_ignore_ascii_case("dreamina-canvas-windows-amd64.exe")) && p.is_file()
    }
    if !custom.trim().is_empty(){let p=PathBuf::from(custom.trim().trim_matches('"'));return usable(&p).then_some(p);}
    let mut dirs:Vec<PathBuf>=std::env::var_os("PATH").map_or_else(Vec::new,|p|std::env::split_paths(&p).collect());
    if let Some(home)=std::env::var_os("USERPROFILE").map(PathBuf::from){
        dirs.extend([".local/bin",".dreamina/bin",".dreamina-canvas/bin","bin"].map(|p|home.join(p)));
    }
    dirs.into_iter().map(|p|p.join("dreamina-canvas.exe")).find(|p|usable(p))
}
fn credits(v:&serde_json::Value)->Option<f64>{
    for parent in [Some(v),v.get("data"),v.get("account"),v.pointer("/data/account"),v.pointer("/data/membership"),v.get("membership")] .into_iter().flatten() {
        for key in ["availableCredits","available_credits"] {
            if let Some(value)=parent.get(key){
                if let Some(n)=value.as_f64().or_else(||value.as_str()?.trim().parse::<f64>().ok()).filter(|n|n.is_finite()&&(0.0..=1e15).contains(n)){return Some(n);}
            }
        }
    }
    None
}
fn read_account(path:&Path)->Result<f64,String>{
    use std::{io::Read,process::{Command,Stdio}};
    let mut cmd=Command::new(path);
    #[cfg(windows)] {use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
    let mut child=cmd.args(["auth","account","--format","json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_|"即梦 CLI 启动失败，请重新选择程序。")?;
    let stdout=child.stdout.take().ok_or("无法读取 CLI 输出")?;
    let read=std::thread::spawn(move||{let mut b=Vec::new();stdout.take(1024*1024+1).read_to_end(&mut b).map(|_|b)});
    let deadline=Instant::now()+Duration::from_secs(12);
    loop{
        if let Ok(Some(status))=child.try_wait(){
            if !status.success(){return Err("请在即梦 CLI 中登录后重试，并确认网络可用。".into());}
            break;
        }
        if Instant::now()>=deadline{let _=child.kill();let _=child.wait();return Err("查询超时，可以稍后刷新。".into());}
        std::thread::sleep(Duration::from_millis(65));
    }
    let bytes=read.join().ok().and_then(Result::ok).filter(|b|b.len()<=1024*1024).ok_or("账户响应过大或不可读")?;
    let parsed=serde_json::from_slice(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&bytes)).map_err(|_|"即梦 CLI 未返回 JSON，请检查版本。")?;
    credits(&parsed).ok_or_else(||"此账户响应未提供可用积分。".into())
}
pub(crate) fn amount(n:f64)->String{
    let rounded=format!("{n:.2}");let trimmed=rounded.trim_end_matches('0').trim_end_matches('.');
    let (whole,fraction)=trimmed.split_once('.').unwrap_or((trimmed,""));let mut out=String::new();
    for (i,c) in whole.chars().enumerate(){if i!=0&&(whole.len()-i)%3==0{out.push(',');}out.push(c);}
    if !fraction.is_empty(){out.push('.');out.push_str(fraction);}out
}
pub(crate) fn summary(c:&Card,label:&str,value:&str,status:&str,lines:&[(String,String)],color:Color32){
    c.seg((219.0,66.0),(219.0,148.0),0.7,Color32::from_white_alpha(40));
    c.text(44.0,80.0,label,10.0,W::Regular,theme::GRAY,H::Left);
    let size=if value.chars().count()>10{18.0}else{27.0};
    c.text(43.0,113.0,&c.fit(value,size,W::Semibold,167.0),size,W::Semibold,theme::WHITE,H::Left);
    c.text(44.0,139.0,&c.fit(status,9.5,W::Regular,167.0),9.5,W::Regular,theme::DIM,H::Left);
    for (i,(k,v)) in lines.iter().take(3).enumerate(){
        let y=83.0+23.0*i as f32;
        c.circle(234.0,y-3.0,2.0,color);
        c.text(242.0,y,&c.fit(k,10.0,W::Regular,66.0),10.0,W::Regular,theme::GRAY,H::Left);
        c.text(373.0,y,&c.fit(v,10.5,W::Semibold,70.0),10.5,W::Semibold,theme::WHITE,H::Right);
    }
}
impl App {
    pub(crate) fn refresh_jimeng(&mut self,ctx:&egui::Context) {
        if self.dabai.jimeng.busy.is_some(){return;}
        self.dabai.jimeng.last=Some(Instant::now());
        let custom=self.settings.dabai.jimeng_cli.clone();let (tx,rx)=mpsc::channel();
        self.dabai.jimeng.busy=Some(rx);let ctx=ctx.clone();
        std::thread::spawn(move||{
            let value=find_cli(&custom).ok_or_else(||"找不到即梦 CLI，可在额度设置指定程序位置。".into()).and_then(|p|read_account(&p));
            let _=tx.send(value);ctx.request_repaint();
        });
    }
    pub(crate) fn poll_jimeng(&mut self){
        if let Some(result)=self.dabai.jimeng.busy.as_ref().and_then(|rx|rx.try_recv().ok()){
            let state=&mut self.dabai.jimeng;state.busy=None;
            match result{
                Ok(n)=>{state.balance=Some(n);state.error.clear();state.checked=chrono::Local::now().format("%H:%M").to_string();}
                Err(e)=>state.error=e,
            }
        }
    }
    pub(crate) fn jimeng_page(&mut self,c:&Card){
        let state=&self.dabai.jimeng;
        let value=state.balance.map(amount).unwrap_or_else(||"—".into());
        let status=if state.busy.is_some(){"正在查询".into()}else if !state.error.is_empty()&&state.balance.is_some(){format!("上次记录 · {}",state.checked)}else if state.balance.is_some(){format!("{} 更新",state.checked)}else{"即梦画布 CLI".into()};
        let label=if state.busy.is_some(){"查询中"}else if !self.settings.dabai.jimeng_enabled && state.balance.is_some(){"已暂停"}else if !state.error.is_empty(){"需处理"}else if state.balance.is_some(){"已连接"}else{"待连接"};
        summary(c,"可用积分",&value,&status,&[("账户来源".into(),"即梦画布".into()),("连接状态".into(),label.into())],Color32::from_rgb(79,200,177));
        let action=if self.settings.dabai.jimeng_enabled{"刷新积分"}else{"连接即梦"};
        if c.hit(232.0,119.0,65.0,22.0,"jimeng-connect").on_hover_text(&state.error).clicked(){
            self.settings.dabai.jimeng_enabled=true;self.settings.save();self.refresh_jimeng(c.ui.ctx());
        }
        c.text(240.0,134.0,action,10.0,W::Semibold,theme::WHITE,H::Left);
        if c.hit(305.0,119.0,62.0,22.0,"jimeng-settings").clicked(){self.settings_tab=11;self.open_settings();}
        c.text(316.0,134.0,"接入设置",10.0,W::Regular,theme::GRAY,H::Left);
        let error=&self.dabai.jimeng.error;if !error.is_empty(){c.text(44.0,162.0,&c.fit(error,9.5,W::Regular,325.0),9.5,W::Regular,theme::GRAY,H::Left);}
        if self.settings.dabai.jimeng_enabled && self.dabai.jimeng.last.is_none_or(|t|t.elapsed()>=Duration::from_secs(300)){self.refresh_jimeng(c.ui.ctx());}
    }
    pub(crate) fn jimeng_settings(&mut self,ui:&mut egui::Ui){
        crate::extras::settings_label(ui,"即梦积分");
        crate::extras::settings_card(ui,|ui|{
            crate::extras::setting_row(ui,"连接即梦画布","读取已登录的官方 CLI 账户，在额度页显示可用积分。",&mut self.settings.dabai.jimeng_enabled);
            ui.horizontal_wrapped(|ui|{
                if ui.button("选择 CLI 程序").clicked(){
                    #[cfg(windows)]
                    if let Ok(paths)=crate::system::pick_files_for("选择 dreamina-canvas.exe",false){if let Some(path)=paths.first(){
                        self.settings.dabai.jimeng_cli=path.to_string_lossy().into_owned();self.dabai.jimeng.balance=None;self.settings.dabai.jimeng_enabled=true;self.refresh_jimeng(ui.ctx());
                    }}
                }
                if ui.button("检查连接").clicked(){self.settings.dabai.jimeng_enabled=true;self.refresh_jimeng(ui.ctx());}
                if !self.settings.dabai.jimeng_cli.is_empty()&&ui.button("自动查找").clicked(){self.settings.dabai.jimeng_cli.clear();self.dabai.jimeng.last=None;}
            });
            if !self.settings.dabai.jimeng_cli.is_empty(){ui.label(&self.settings.dabai.jimeng_cli);}
            if !self.dabai.jimeng.error.is_empty(){ui.label(&self.dabai.jimeng.error);}
            else if let Some(n)=self.dabai.jimeng.balance{ui.label(format!("可用积分 {} · {} 更新",amount(n),self.dabai.jimeng.checked));}
        });
    }
}
#[cfg(test)]
#[test]
fn capsule_desk_jimeng_balance_formats_and_preserves_unknown(){
    assert_eq!(credits(&serde_json::json!({"data":{"account":{"availableCredits":0}}})),Some(0.));
    assert_eq!(credits(&serde_json::json!({"available_credits":"2927.5"})),Some(2927.5));
    assert_eq!(credits(&serde_json::json!({"creditsAmount":90})),None);
    assert_eq!(amount(194.00000003),"194");assert_eq!(amount(2927.5),"2,927.5");
}
#[cfg(test)]
#[test]
#[ignore="supply a synthetic Dreamina CLI fixture"]
fn jimeng_fixture_executable_roundtrip(){
    let path=std::env::var_os("DABAI_JIMENG_FIXTURE").map(PathBuf::from).expect("fixture path");
    let path=find_cli(&path.to_string_lossy()).unwrap();
    for (reply,expected) in [(r#"{"data":{"account":{"availableCredits":2927.5}}}"#,Some(2927.5)),(r#"{"available_credits":0}"#,Some(0.)),(r#"{"usedCredits":123}"#,None)]{
        std::env::set_var("DABAI_FIXTURE_REPLY",reply);
        assert_eq!(read_account(&path).ok(),expected);
    }
    std::env::remove_var("DABAI_FIXTURE_REPLY");
}
