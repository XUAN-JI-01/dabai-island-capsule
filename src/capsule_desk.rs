use crate::{agent_bridge::{Agent,Delivery,Event,Stage},messenger::Unread};
use std::{collections::{HashSet,VecDeque},sync::{atomic::Ordering,mpsc},time::{Duration,Instant}};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) enum View { #[default] Agent, Messages, Original }
#[derive(Clone,Debug)]
pub(crate) enum Target {
    Windows { app_id:String, client:Option<crate::messenger::Messenger>, unread:Option<Unread>, chat:String },
    Mail(String,u32),
}
#[derive(Clone)]
pub(crate) struct Message {
    pub id:u64, pub source:String, pub sender:String, pub body:std::sync::Arc<str>, pub time:String, lines:usize,
    pub group:String, pub target:Target, pub unread:bool, pub generic:bool, pub arrived:Instant,
    pub quiet:bool, pub mentioned:bool, pub process_start:Option<u64>,
}
impl Message {
    fn source_key(&self)->&str {
        match &self.target {
            Target::Mail(..)=>"mail:internal",
            Target::Windows{client:Some(c),..}=>c.name(),
            Target::Windows{app_id,..} if !app_id.is_empty()=>app_id,
            _=>&self.source,
        }
    }
}
pub(crate) struct SourceBadge {
    pub key:String, pub name:String, pub client:Option<crate::messenger::Messenger>,
    pub mail:bool, pub count:usize, pub latest:u64,
}
pub(crate) struct Session {pub event:Event, pub seen:Instant}
pub(crate) struct Approval {pub id:u64,pub delivery:Delivery}
#[derive(Default)]
pub(crate) struct Desk {
    pub view:View, pub inbox:VecDeque<Message>, pub sessions:VecDeque<Session>, pub approvals:Vec<Approval>,
    pub selected:Option<u64>, pub source:Option<String>, pub approval:Option<u64>,
    pub setup:bool,pub feedback:String,pub overflow:bool,pub message_focus:Option<u64>,
    pub pending:Option<(u64,Instant)>,pub muted:HashSet<String>,
    pub receiver:Option<mpsc::Receiver<Delivery>>, pub activation:Option<mpsc::Receiver<String>>,
    #[cfg(windows)]
    pub previews:std::collections::HashMap<u32,(Unread,Option<Instant>,mpsc::Receiver<Option<crate::conversation::Previews>>)>,
    #[cfg(windows)]
    seen_wechat:std::collections::HashMap<u32,std::collections::HashMap<String,u64>>,
    serial:u64,
}
fn group_key(source:&str,sender:&str)->String {
    let mut value=source.to_owned();value.push('\0');value.push_str(sender);
    ring::digest::digest(&ring::digest::SHA256,value.as_bytes()).as_ref().iter().map(|b|format!("{b:02x}")).collect()
}
fn is_mention(body:&str)->bool {
    let first=body.trim_start();
    ["[有人@我]","[有人@你]","[有人@我了]","[有人@我了！]","[You were mentioned]","[Mentioned you]"].iter().any(|s|first.starts_with(s))
        || first.split_once('\n').is_some_and(|(title,_)|title.ends_with("提到了你")||title.ends_with(" mentioned you"))
}
impl Desk {
    pub fn load()->Self{
        let mut desk=Self::default();
        if !cfg!(test) {desk.muted=std::fs::read(crate::model::config_dir().join("muted-conversations.json")).ok()
            .and_then(|s|serde_json::from_slice(&s).ok()).unwrap_or_default();}
        desk
    }
    fn next(&mut self)->u64{self.serial+=1;self.serial}
    pub fn toggle_mute(&mut self,key:&str) {
        if !self.muted.remove(key){
            self.muted.insert(key.to_owned());
            for m in &mut self.inbox {if m.group==key && !m.mentioned{m.quiet=true;}}
        }
        if !cfg!(test) {if let Ok(data)=serde_json::to_vec(&self.muted){
            let _=crate::model::atomic_write(&crate::model::config_dir().join("muted-conversations.json"),&data);
        }}
    }
    pub fn add(&mut self,source:&str,sender:&str,body:&str,target:Target,generic:bool,preview:bool){
        self.add_message(source,sender,body,target,generic,preview,false)
    }
    fn add_message(&mut self,source:&str,sender:&str,body:&str,target:Target,generic:bool,preview:bool,marked_me:bool){
        let now=Instant::now();
        let group=if sender.is_empty(){String::new()}else{group_key(source,sender)};
        let mention=marked_me || is_mention(body)||is_mention(sender) || sender.ends_with("提到了你") || sender.ends_with(" mentioned you");
        // Only merge the alongside taskbar flash. Two identical real messages are distinct.
        let pid=|t:&Target|match t{Target::Windows{unread,..}=>unread.map_or(0,|u|u.pid),_=>0};
        if let Some(index)=self.inbox.iter().position(|m|m.source==source && (pid(&m.target)==0||pid(&target)==0||pid(&m.target)==pid(&target)) && m.generic!=generic && now.duration_since(m.arrived)<Duration::from_secs(3)){
            if generic {return;}
            let old=self.inbox.remove(index).unwrap();
            if self.pending.is_some_and(|(id,_)|id==old.id){self.pending=None;}
        }
        let source_key=format!("{}:",group_key(source,""));
        let group=if group.is_empty(){group}else{format!("{source_key}{group}")};
        let quiet=self.muted.contains(&group) && !mention
            || generic && self.muted.iter().any(|key|key.starts_with(&source_key));
        let id=self.next();
        let body=if preview{body}else{""};
        let lines=body.lines().map(|s|s.chars().count().max(1).div_ceil(28)).sum();
        #[cfg(windows)]
        let process_start=crate::conversation::process_identity(pid(&target));
        #[cfg(not(windows))]
        let process_start=None;
        self.inbox.push_front(Message{id,source:source.into(),sender:if preview{sender.into()}else{String::new()},
            body:body.into(),lines,time:chrono::Local::now().format("%H:%M").to_string(),
            group,target,unread:true,generic,arrived:now,quiet,mentioned:mention,process_start});
        self.inbox.truncate(80);
        if !quiet{self.pending=Some((id,now+if generic{Duration::from_millis(900)}else{Duration::ZERO}));}
    }
    #[cfg(windows)]
    pub fn start_wechat(&mut self,u:Unread){
        if u.pid==0||self.previews.contains_key(&u.pid)||self.previews.len()>=4{return;}
        let (tx,rx)=mpsc::channel();self.previews.insert(u.pid,(u,Some(Instant::now()),rx));
        std::thread::spawn(move||{let p=crate::conversation::wechat_previews(u);let _=tx.send(p);});
    }
    #[cfg(windows)]
    pub fn poll_wechat(&mut self,preview:bool){
        use std::hash::{Hash,Hasher};
        let mut ready=Vec::new();
        self.previews.retain(|_,(u,start,r)|match r.try_recv(){
            Ok(result)=>{if start.is_some()||result.is_some(){ready.push((*u,result));}false}
            Err(mpsc::TryRecvError::Empty)=>{
                if start.is_some_and(|at|at.elapsed()>=Duration::from_secs(2)){ready.push((*u,None));*start=None;}
                true
            },Err(_)=>false,
        });
        for (u,result) in ready{
            let mut generic=true;
            if let Some(p)=result{
                let mut next=std::collections::HashMap::new();
                let previous=self.seen_wechat.get(&u.pid);
                let mut candidates=Vec::new();
                for (name,body,quiet,mention,fresh,key) in p.rows{
                    let mut hash=std::collections::hash_map::DefaultHasher::new();body.hash(&mut hash);
                    let fingerprint=hash.finish();
                    if previous.map_or(fresh,|old|old.get(&key)!=Some(&fingerprint)){
                        candidates.push((name,body,quiet,key.clone(),mention));
                    }
                    next.insert(key,fingerprint);
                }
                let has_baseline=previous.is_some();
                self.seen_wechat.insert(u.pid,next);
                if candidates.len()==1 || has_baseline {
                    generic=candidates.is_empty();
                    for (name,body,quiet,key,mention) in candidates {
                        if quiet{continue;}
                        if self.inbox.iter().any(|m|m.source==u.source.name()&&!m.generic&&m.sender==name&&m.body.as_ref()==body&&m.arrived.elapsed()<Duration::from_secs(3)){continue;}
                        self.add_message(u.source.name(),&name,&body,Target::Windows{app_id:String::new(),client:Some(u.source),unread:Some(u),chat:format!("\0{key}")},false,preview,mention);
                    }
                }else if !candidates.is_empty() && candidates.iter().all(|r|r.2){generic=false;}
            }
            if generic{self.add(u.source.name(),"","",Target::Windows{app_id:String::new(),client:Some(u.source),unread:Some(u),chat:String::new()},true,preview);}
        }
    }
    pub fn select_message(&mut self,id:u64){
        if self.inbox.iter().any(|m|m.id==id) {self.view=View::Messages;self.selected=Some(id);self.source=None;self.overflow=false;}
    }
    pub fn unread_sources(&self)->Vec<SourceBadge>{
        let mut sources:Vec<SourceBadge>=Vec::new();
        for msg in self.inbox.iter().rev().filter(|m|m.unread && !m.quiet) {
            if let Some(s)=sources.iter_mut().find(|s|s.key==msg.source_key()){
                s.count+=1;s.latest=msg.id;continue;
            }
            let client=match &msg.target{Target::Windows{client,..}=>*client,_=>None};
            let mail=matches!(msg.target,Target::Mail(..))||msg.source.contains("邮件")||msg.source.to_ascii_lowercase().contains("outlook");
            sources.push(SourceBadge{key:msg.source_key().into(),name:msg.source.clone(),client,mail,count:1,latest:msg.id});
        }
        sources
    }
    pub fn mark_read(&mut self,id:u64){
        if let Some(m)=self.inbox.iter_mut().find(|m|m.id==id){m.unread=false;}
        if self.message_focus==Some(id){self.message_focus=None;}
        if self.pending.is_some_and(|(pending,_)|pending==id){self.pending=None;}
    }
    pub fn read_filter(&mut self){
        for m in &mut self.inbox{
            if self.source.as_ref().is_none_or(|name|name==&m.source){m.unread=false;}
        }
        if self.pending.is_some_and(|(id,_)|self.inbox.iter().any(|m|m.id==id&&!m.unread)){self.pending=None;}
        if self.message_focus.is_some_and(|id|self.inbox.iter().any(|m|m.id==id&&!m.unread)){self.message_focus=None;}
    }
    pub fn redact(&mut self) {
        for row in &mut self.inbox {row.sender.clear();if !row.body.is_empty(){row.body="".into();row.lines=0;}}
    }
    pub fn receive(&mut self,d:Delivery,locked:bool) {
        let event=d.event.clone();let id=self.next();
        self.sessions.retain(|s|!(s.event.agent==event.agent&&s.event.session==event.session));
        if matches!(event.stage,Stage::Closed|Stage::Failed|Stage::Complete){
            self.approvals.retain(|r|r.delivery.event.agent!=event.agent||r.delivery.event.session!=event.session);
        }
        self.sessions.push_front(Session{event,seen:Instant::now()}); self.sessions.truncate(128);
        if d.reply.is_some()&&!locked {
            self.approvals.push(Approval{id,delivery:d});
            if self.approval.is_none(){self.approval=Some(id);}
        }
    }
    #[cfg(test)]
    pub fn poll(&mut self,locked:bool){self.poll_enabled(locked,&Default::default());}
    pub fn poll_enabled(&mut self,locked:bool,prefs:&crate::dabai::Preferences){
        self.approvals.retain(|a|prefs.enabled(a.delivery.event.agent));
        while let Some(d)=self.receiver.as_ref().and_then(|rx|rx.try_recv().ok()){if prefs.enabled(d.event.agent){self.receive(d,locked);}}
        let now=Instant::now();
        self.approvals.retain(|a|!locked && a.delivery.expires>now && a.delivery.alive.load(Ordering::Acquire));
        if !self.approvals.iter().any(|a|Some(a.id)==self.approval){self.approval=self.approvals.first().map(|a|a.id);}
        for s in &mut self.sessions {
            if s.event.stage==Stage::Approval && !self.approvals.iter().any(|a|a.delivery.event.agent==s.event.agent&&a.delivery.event.session==s.event.session) {
                s.event.stage=Stage::Waiting;s.event.activity="请查看原会话".into();
            }
        }
        self.sessions.retain(|s|s.seen.elapsed()<Duration::from_secs(86400));
        if let Some(reply)=self.activation.as_ref().and_then(|r|r.try_recv().ok()){self.feedback=reply;self.activation=None;}
    }
    pub fn decide(&mut self,id:u64,allow:bool){
        let Some(index)=self.approvals.iter().position(|a|a.id==id)else{return};
        let a=self.approvals.remove(index);
        if a.delivery.expires<=Instant::now()||!a.delivery.alive.load(Ordering::Acquire){return;}
        if a.delivery.reply.as_ref().is_some_and(|tx|tx.try_send(if allow{1}else{2}).is_ok()){
            self.feedback=if allow{"已允许本次操作"}else{"已拒绝本次操作"}.into();
            if let Some(s)=self.sessions.iter_mut().find(|s|s.event.agent==a.delivery.event.agent && s.event.session==a.delivery.event.session) {
                s.event.stage=Stage::Running;s.event.activity=self.feedback.clone();
            }
        }
        self.approval=self.approvals.first().map(|a|a.id);
    }
    pub fn height(&self,preview:bool)->f32 {
        match self.view {
            View::Agent if self.setup=>290.0,
            View::Agent if !self.approvals.is_empty()=>246.0,
            View::Agent=> (115.0+36.0*self.sessions.len().max(1) as f32).clamp(155.0,302.0),
            View::Messages=>if let Some(m)=self.inbox.iter().find(|m|Some(m.id)==self.selected){
                let lines=if preview {m.lines as f32}else{1.0};
                (137.0+18.0*lines).clamp(155.0,330.0)
            }else{(90.0+48.0*self.inbox.len().max(1) as f32).clamp(145.0,322.0)},
            View::Original=>0.0,
        }
    }
}

pub(crate) fn configure(agent:Agent,install:bool)->Result<String,String>{
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let profile=std::env::var_os("USERPROFILE").ok_or("找不到用户配置目录")?;
    if agent==Agent::Kimi{return crate::agent_sources::kimi(std::path::Path::new(&profile),&exe,install);}
    if agent==Agent::Doubao{return Ok("在方舟 Responses 调用方转发生命周期事件，接入示例见「会话与消息.md」。".into());}
    let (root,file)=match agent{
        Agent::WorkBuddy=>(std::path::Path::new(&profile).join(".codebuddy"),"settings.json"),
        Agent::Kimi|Agent::Doubao=>unreachable!(),
        Agent::Claude=>(std::env::var_os("CLAUDE_CONFIG_DIR").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(&profile).join(".claude")),"settings.json"),
        Agent::Codex=>(std::env::var_os("CODEX_HOME").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(&profile).join(".codex")),"hooks.json"),
    };
    std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;
    let path=root.join(file);
    let old=match std::fs::read(&path){Ok(b)=>Some(b),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.to_string())};
    let mut doc:serde_json::Value=match &old{Some(b)=>serde_json::from_slice(b.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(b)).map_err(|_|"原有配置无法解析，已保留原文件")?,None=>serde_json::json!({})};
    let obj=doc.as_object_mut().ok_or("原有配置格式不兼容")?;
    let hooks=obj.entry("hooks").or_insert_with(||serde_json::json!({})).as_object_mut().ok_or("原有 hooks 格式不兼容")?;
    let exe=exe.to_str().ok_or("程序路径无法编码")?;
    let provider=agent.key();
    // Codex accepts a command string on Windows. Avoid shell expansion in unusual install paths.
    if exe.contains(['%','!','"','\n','\r','$','`']) {return Err("请将程序移至路径只含常规字符的目录再接入".into());}
    let command=format!("\"{}\" --agent-hook {provider}",exe.replace('\\',"/"));
    let common=["SessionStart","UserPromptSubmit","PreToolUse","PostToolUse","PermissionRequest","Stop","SessionEnd"];
    let extra=if agent!=Agent::Codex{"Notification"}else{"Interrupt"};
    for event in common.into_iter().chain([extra]){
        if !install&&!hooks.contains_key(event){continue;}
        let groups=hooks.entry(event).or_insert_with(||serde_json::json!([])).as_array_mut().ok_or("原有事件配置格式不兼容")?;
        for group in groups.iter_mut(){
            if let Some(handlers)=group.get_mut("hooks").and_then(|v|v.as_array_mut()){handlers.retain(|h|!((h["command"]==command)||(h["command"]==exe&&h["args"]==serde_json::json!(["--agent-hook",provider]))));}
        }
        groups.retain(|g|!g["hooks"].as_array().is_some_and(|arr|arr.is_empty()));
        if install{
            let timeout=if event=="PermissionRequest"{65}else{3};
            let h=if agent==Agent::Claude{serde_json::json!({"type":"command","command":exe,"args":["--agent-hook",provider],"timeout":timeout})}
                else{serde_json::json!({"type":"command","command":command,"commandWindows":command,"timeout":timeout})};
            let mut group=serde_json::json!({"hooks":[h]});
            if matches!(event,"PreToolUse"|"PostToolUse") {group["matcher"]=serde_json::json!("^(AskUserQuestion|request_user_input|RequestUserInput|mcp__[^ ]*__request_user_input)$");}
            groups.push(group);
        }
    }
    if std::fs::read(&path).ok()!=old{return Err("配置刚被其他程序修改，请重试".into());}
    let mut data=serde_json::to_vec_pretty(&doc).map_err(|e|e.to_string())?;data.push(b'\n');
    crate::model::atomic_write(&path,&data).map_err(|e|e.to_string())?;
    Ok(if install{"接入已写入。重开工具，在 /hooks 中确认。"}else{"已移除此版本的接入。重开工具后生效。"}.into())
}
