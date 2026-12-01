//! Resolve only windows belonging to the notifying client. Run on a worker on explicit click.
use crate::messenger::{self,Messenger,Unread};
use windows::{core::{Interface,HSTRING,VARIANT},Win32::{Foundation::{BOOL,HWND,LPARAM},System::Com::*,UI::{Accessibility::*,Shell::*,WindowsAndMessaging::*}}};

#[path="client_banner.rs"] pub(crate) mod client_banner;
struct Search {client:Messenger, paths:Vec<String>, pid:u32, windows:Vec<HWND>}
unsafe extern "system" fn collect(hwnd:HWND,param:LPARAM)->BOOL {
    let s=&mut *(param.0 as *mut Search);
    if IsWindowVisible(hwnd).as_bool() && s.windows.len()<24 {
        let mut pid=0;GetWindowThreadProcessId(hwnd,Some(&mut pid));
        if (s.pid==0||pid==s.pid)&&messenger::windows::pid_matches(pid,&s.paths){
            s.windows.push(hwnd);
        }
    }
    BOOL(1)
}
unsafe fn show(hwnd:HWND)->bool{
    if IsIconic(hwnd).as_bool(){let _=ShowWindowAsync(hwnd,SW_RESTORE);}
    else if !IsWindowVisible(hwnd).as_bool(){let _=ShowWindowAsync(hwnd,SW_SHOW);}
    SetForegroundWindow(hwnd).as_bool()||GetForegroundWindow()==hwnd
}
unsafe fn select_chat(s:&Search,chat:&str)->bool{
    if chat.is_empty()||s.windows.is_empty(){return false;}
    if s.windows.iter().any(|w|messenger::windows::window_pid(*w)!=messenger::windows::window_pid(s.windows[0])) {return false;}
    let mut exact=Vec::new();
    for &w in &s.windows{
        let mut text=[0u16;512];let n=GetWindowTextW(w,&mut text);
        if n>0 && String::from_utf16_lossy(&text[..n as usize]).trim()==chat {exact.push(w);}
    }
    if exact.len()==1 {return show(exact[0]);}
    // List-item accessibility names are exposed by some WeChat/QQ/Feishu builds.
    // Restrict to one account and one exact, actionable conversation row.
    let Ok(uia):Result<IUIAutomation,_>=CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER)else{return false};
    let Ok(filter)=uia.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_ListItemControlTypeId.0))else{return false};
    let mut candidate=None;
    for &hwnd in &s.windows{
        let Ok(root)=uia.ElementFromHandle(hwnd)else{continue};
        let Ok(list)=root.FindAll(TreeScope_Descendants,&filter)else{continue};
        for i in 0..list.Length().unwrap_or(0).min(200) {
            let Ok(el)=list.GetElement(i)else{continue};
            let Ok(name)=el.CurrentName()else{continue};let label=name.to_string();
            let matches=if let Some(id)=chat.strip_prefix('\0'){
                el.CurrentAutomationId().is_ok_and(|key|key.to_string()==id)
            }else{label.lines().next().map(str::trim)==Some(chat)};
            if !matches{continue;}
            if candidate.is_some(){return false;}
            candidate=Some((hwnd,el));
        }
    }
    if let Some((hwnd,el))=candidate{
        if let Ok(sel)=el.GetCurrentPattern(UIA_SelectionItemPatternId).and_then(|p|p.cast::<IUIAutomationSelectionItemPattern>()){
            if sel.Select().is_ok(){return show(hwnd);}
        }
        if let Ok(action)=el.GetCurrentPattern(UIA_InvokePatternId).and_then(|p|p.cast::<IUIAutomationInvokePattern>()){
            if action.Invoke().is_ok(){return show(hwnd);}
        }
    }
    false
}
unsafe fn after_restore(s:&mut Search,chat:&str)->bool{
    if chat.is_empty(){return false;}
    for delay in [90,220,400]{
        std::thread::sleep(std::time::Duration::from_millis(delay));
        s.windows.clear();
        let _=EnumWindows(Some(collect),LPARAM(s as *mut Search as isize));
        if select_chat(s,chat){return true;}
    }
    false
}
pub(crate) fn process_identity(pid:u32)->Option<u64>{unsafe{
    use windows::core::Owned;
    use windows::Win32::System::Threading::{OpenProcess,PROCESS_QUERY_LIMITED_INFORMATION};
    if pid==0{return None;}
    let handle=Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,false,pid).ok()?);
    messenger::windows::process_started(*handle)
}}

// Only main windows may be shown when the user clicks an application-only notification.
// A toast renderer, tray host, popup or utility window is never itself a candidate.
unsafe extern "system" fn collect_main(hwnd:HWND,param:LPARAM)->BOOL {
    let s=&mut *(param.0 as *mut Search);
    let pid=messenger::windows::window_pid(hwnd);
    if (s.pid==0||pid==s.pid) && GetWindow(hwnd,GW_OWNER).is_err()
        && messenger::windows::client_main_frame(s.client,&messenger::windows::class_name(hwnd),GetWindowLongW(hwnd,GWL_STYLE) as u32,GetWindowLongW(hwnd,GWL_EXSTYLE) as u32)
        && messenger::windows::pid_matches(pid,&s.paths){s.windows.push(hwnd);}
    BOOL(1)
}

fn valid_app_id(id:&str)->bool{
    !id.trim().is_empty() && id.len()<512 && !id.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'"'|'?'|'*'|'<'|'>'|'|'))
}
unsafe fn activate_id(id:&str)->bool{
    if !valid_app_id(id){return false;}
    if let Ok(manager)=CoCreateInstance::<_,IApplicationActivationManager>(&ApplicationActivationManager,None,CLSCTX_INPROC_SERVER){
        if manager.ActivateApplication(&HSTRING::from(id),None,AO_NONE).is_ok(){return true;}
    }
    // AppsFolder also resolves Win32 start-menu registrations that the packaged-app
    // activation manager does not activate. Pass a shell item, never a command line.
    let item=HSTRING::from(format!(r"shell:AppsFolder\{id}"));
    let mut pidl=std::ptr::null_mut();
    if SHParseDisplayName(&item,None,&mut pidl,0,None).is_err()||pidl.is_null(){return false;}
    let mut args=SHELLEXECUTEINFOW{cbSize:std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask:SEE_MASK_IDLIST|SEE_MASK_FLAG_NO_UI,lpIDList:pidl.cast(),nShow:SW_SHOWNORMAL.0,..Default::default()};
    let result=ShellExecuteExW(&mut args).is_ok();
    CoTaskMemFree(Some(pidl.cast()));result
}

fn launch_installed(client:Messenger,paths:&[String])->bool{
    use std::path::{Path,PathBuf};
    use windows::{core::PCWSTR,Win32::System::Registry::{HKEY_CURRENT_USER,HKEY_LOCAL_MACHINE}};
    let adapter=client.adapter();
    let mut candidates:Vec<PathBuf>=paths.iter().map(PathBuf::from).filter(|p|p.is_absolute()).collect();
    for name in adapter.process_names {
        let key=HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}"));
        for root in [HKEY_CURRENT_USER,HKEY_LOCAL_MACHINE]{
            if let Some(path)=messenger::windows::registry_string(root,PCWSTR(key.as_ptr()),PCWSTR::null()){
                candidates.push(PathBuf::from(path.trim().trim_matches('"')));
            }
        }
    }
    let folders:&[&str]=match client{
        Messenger::Wechat=>&[r"Tencent\Weixin\Weixin.exe",r"Tencent\WeChat\WeChat.exe"],
        Messenger::Qq=>&[r"Tencent\QQNT\QQ.exe",r"Tencent\QQ\Bin\QQ.exe"],
        Messenger::WeCom=>&[r"WXWork\WXWork.exe",r"Tencent\WXWork\WXWork.exe"],
        Messenger::Feishu=>&[r"Feishu\Feishu.exe",r"Lark\Lark.exe"],
        Messenger::DingTalk=>&[r"DingDing\DingTalk.exe",r"DingTalk\DingTalk.exe"],
    };
    for var in ["ProgramFiles","ProgramFiles(x86)","LOCALAPPDATA"]{
        if let Some(root)=std::env::var_os(var){candidates.extend(folders.iter().map(|p|Path::new(&root).join(p)));}
    }
    let mut visited=std::collections::HashSet::new();
    candidates.into_iter().any(|p|{
        if !p.is_absolute() || !p.is_file(){return false;}
        let Ok(path)=p.canonicalize()else{return false;};
        if !visited.insert(path.clone()) || !path.file_name().is_some_and(|file|adapter.process_names.iter().any(|name|file.eq_ignore_ascii_case(name))){return false;}
        let Some(_lock)=messenger::trust::lock_signed_executable(&path,|signer|{
            let signer=signer.to_lowercase();adapter.publishers.iter().any(|name|signer.contains(name))
        })else{return false;};
        std::process::Command::new(&path).current_dir(path.parent().unwrap()).spawn().is_ok()
    })
}
fn same_instance(pid:u32,original:Option<u64>,current:Option<u64>)->bool{
    pid!=0 && original.is_some() && current==original
}
pub(crate) fn open(app_id:&str,client:Option<Messenger>,target:Option<Unread>,original:Option<u64>,chat:&str)->String {unsafe{
    if CoInitializeEx(None,COINIT_MULTITHREADED).is_err(){return "Windows 暂时无法打开来源应用".into();}
    struct Apartment;impl Drop for Apartment{fn drop(&mut self){unsafe{CoUninitialize();}}}
    let _apartment=Apartment;
    if let Some(client)=client{
        let pid=target.map_or(0,|u|u.pid);
        let verified=same_instance(pid,original,process_identity(pid));
        let mut s=Search{client,paths:messenger::windows::client_paths(client),pid:if verified{pid}else{0},windows:Vec::new()};
        if verified {
            let _=EnumWindows(Some(collect),LPARAM(&mut s as *mut Search as isize));
            if select_chat(&s,chat){return "已定位到原会话".into();}
        }
        if let Some(u)=target.filter(|_|verified){
            if messenger::windows::open_unread_with_paths(u,&s.paths).is_ok(){
                if after_restore(&mut s,chat){return "已定位到原会话".into();}
                return format!("已打开{}，请在应用内选择会话",s.client.name());
            }
        }
        s.windows.clear();
        let _=EnumWindows(Some(collect_main),LPARAM(&mut s as *mut Search as isize));
        if let [hwnd]=s.windows.as_slice(){
            let hwnd=*hwnd;
            let accounts=client.adapter().native.accounts.and_then(|list|list(&s.paths));
            let unique=pid==0 && accounts.as_ref().is_some_and(|items|items.len()==1 && items[0].unread.pid==messenger::windows::window_pid(hwnd));
            s.pid=messenger::windows::window_pid(hwnd);
            if show(hwnd) {
                if (verified||unique) && after_restore(&mut s,chat){return "已定位到原会话".into();}
                return format!("已打开{}，请在应用内选择会话",client.name());
            }
        }
        if activate_id(app_id)||launch_installed(client,&s.paths){
            if verified && after_restore(&mut s,chat){return "已定位到原会话".into();}
            return format!("已请求打开{}，请在客户端选择会话",client.name());
        }
        return format!("未能唤起{}，请确认客户端已安装并可从开始菜单打开",client.name());
    }
    if activate_id(app_id){return "已请求打开来源应用".into();}
    "Windows 未找到这条通知对应的应用入口".into()
}}

#[derive(Debug,Default)]
pub(crate) struct Previews {
    pub rows:Vec<(String,String,bool,bool,bool,String)>,
}
// Read only WeChat's published conversation-list items after its own taskbar alert.
// The chat transcript, private data files, and other processes are outside this query.
pub(crate) fn client_previews(unread:Unread)->Option<Previews>{unsafe{
    if !matches!(unread.source,Messenger::Wechat|Messenger::DingTalk)||unread.pid==0{return None;}
    if CoInitializeEx(None,COINIT_MULTITHREADED).is_err(){return None;}
    struct Apartment;impl Drop for Apartment{fn drop(&mut self){unsafe{CoUninitialize();}}}
    let _apartment=Apartment;
    let paths=messenger::windows::client_paths(unread.source);
    let mut s=Search{client:unread.source,paths,pid:unread.pid,windows:Vec::new()};
    let _=EnumWindows(Some(collect),LPARAM(&mut s as *mut Search as isize));
    let _=EnumWindows(Some(collect_main),LPARAM(&mut s as *mut Search as isize));
    s.windows.sort_by_key(|w|w.0 as usize);s.windows.dedup();
    let uia:IUIAutomation=CoCreateInstance(&CUIAutomation8,None,CLSCTX_INPROC_SERVER).ok()?;
    if let Ok(timed)=uia.cast::<IUIAutomation2>() {let _=timed.SetConnectionTimeout(500);let _=timed.SetTransactionTimeout(500);}
    for &hwnd in &s.windows {
        if let Some((name,body))=client_banner::read(&uia,hwnd,unread.source,true) {
            return Some(Previews{rows:vec![(name.clone(),body,false,false,true,format!("name:{name}"))]});
        }
    }
    let filter=uia.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_ListItemControlTypeId.0)).ok()?;
    let data=uia.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_DataItemControlTypeId.0)).ok()?;
    let session_class=uia.CreatePropertyCondition(UIA_ClassNamePropertyId,&VARIANT::from("mmui::ChatSessionItemView")).ok()?;
    let items=uia.CreateOrCondition(&filter,&data).ok()?;
    let filter=uia.CreateOrCondition(&items,&session_class).ok()?;
    let text_type=uia.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_TextControlTypeId.0)).ok()?;
    let mut rows=Vec::new();
    for hwnd in s.windows{
        let Ok(list)=uia.ElementFromHandle(hwnd).and_then(|root|root.FindAll(TreeScope_Descendants,&filter))else{continue};
        for i in 0..list.Length().unwrap_or(0).min(140){
            let Ok(el)=list.GetElement(i)else{continue};
            let Ok(key)=el.CurrentAutomationId()else{continue};let key=key.to_string();
            let session_item=key.starts_with("session_item_");
            if !session_item && !el.CurrentClassName().is_ok_and(|c|c.to_string()=="mmui::ChatSessionItemView")
                && !client_banner::in_conversation_list(&uia,&el,unread.source){continue;}
            let Ok(label)=el.CurrentName()else{continue};
            let mut label=label.to_string();
            if let Ok(help)=el.CurrentHelpText(){let help=help.to_string();if !help.trim().is_empty()&&help!=label{label.push('\n');label.push_str(&help);}}
            if let Ok(legacy)=el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId) {
                for field in [legacy.CurrentName(),legacy.CurrentDescription(),legacy.CurrentValue()].into_iter().flatten(){
                    let value=field.to_string();
                    if !value.trim().is_empty() && value.len()<8192 && !label.lines().any(|s|s==value){label.push('\n');label.push_str(&value);}
                }
            }
            let mut parsed=parse_unread_label(&label);
            if parsed.is_none(){
                if let Ok(children)=el.FindAll(TreeScope_Descendants,&text_type){
                    for n in 0..children.Length().unwrap_or(0).min(12){
                        if let Ok(value)=children.GetElement(n).and_then(|c|c.CurrentName()){
                            let value=value.to_string();
                            if !value.trim().is_empty()&&value.len()<=8192&&!label.lines().any(|s|s==value){label.push('\n');label.push_str(&value);}
                        }
                    }
                    parsed=parse_unread_label(&label);
                }
            }
            if let Some((name,body,quiet,mention,fresh))=parsed{
                let key=if session_item{key}else{format!("name:{name}")};
                if !rows.iter().any(|r:&(String,String,bool,bool,bool,String)|r.5==key){rows.push((name,body,quiet,mention,fresh,key));}
            }
        }
    }
    (!rows.is_empty()).then_some(Previews{rows})
}}
fn parse_unread_label(label:&str)->Option<(String,String,bool,bool,bool)> {
    let mut lines=label.lines().map(str::trim).filter(|s|!s.is_empty());
    let name=lines.next()?;
    let mut quiet=matches!(name,"折叠的聊天"|"折叠的群聊"|"Folded Chats");
    let mut mentioned=false;let mut unread=false;let mut fresh=false;
    let now=chrono::Local::now();
    let recent=[now.format("%H:%M").to_string(),(now-chrono::Duration::minutes(1)).format("%H:%M").to_string()];
    let mut body="";
    for line in lines{
        if matches!(line,"消息免打扰"|"免打扰"|"静音"|"Muted"|"Do Not Disturb"){quiet=true;continue;}
        if matches!(line,"已置顶"|"置顶聊天"|"Pinned"){continue;}
        if matches!(line,"刚刚"|"Just now")||recent.iter().any(|time|time==line){fresh=true;continue;}
        if chrono::NaiveTime::parse_from_str(line,"%H:%M").is_ok(){continue;}
        if line.parse::<u16>().is_ok_and(|v|v>0) && (!body.is_empty() || label.lines().count()>2){unread=true;continue;}
        if matches!(line,"昨天"|"前天"|"Yesterday"|"已读"|"Read"){continue;}
        if line.starts_with('[') {
            if let Some((count,s))=line[1..].split_once(']'){
                if count.trim_end_matches('条').trim().parse::<u32>().is_ok_and(|n|n>0){unread=true;if !s.trim().is_empty(){body=s.trim();}continue;}
            }
        }
        if ["条未读消息","条未读","条新消息"," unread messages"," unread message"," unread"].iter().any(|ending|line.strip_suffix(ending).is_some_and(|n|n.trim().parse::<u32>().is_ok_and(|n|n>0))){unread=true;continue;}
        if ["有人@我","@我","Mentioned you","@You"].contains(&line){mentioned=true;unread=true;continue;}
        if line.starts_with("[有人@我]")||line.starts_with("[@我]")||line.starts_with("[Mentioned you]"){mentioned=true;unread=true;}
        body=line;
    }
    ((unread||fresh)&&!body.is_empty()&&!crate::capsule_desk::placeholder(body)).then(||(name.into(),body.into(),quiet&&!mentioned,mentioned,fresh))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capsule_desk_activation_handles_tray_only_and_stale_identity(){unsafe{
        use windows::{core::w,Win32::{Foundation::HINSTANCE,System::LibraryLoader::GetModuleHandleW}};
        assert!(!same_instance(45,Some(1),Some(2)));assert!(!same_instance(0,None,None));
        assert!(same_instance(45,Some(8),Some(8)));
        assert!(valid_app_id("Tencent.Weixin"));assert!(valid_app_id("Bundle_a90!App"));
        assert!(!valid_app_id(r"C:\temp\other.exe"));assert!(!valid_app_id("shell:AppsFolder"));
        let instance=HINSTANCE(GetModuleHandleW(None).unwrap().0);
        let class=w!("QtDabaiTrayFixtureQWindowIcon");
        unsafe extern "system" fn fixture_proc(h:HWND,msg:u32,w:windows::Win32::Foundation::WPARAM,l:LPARAM)->windows::Win32::Foundation::LRESULT{DefWindowProcW(h,msg,w,l)}
        let wc=WNDCLASSW{hInstance:instance,lpszClassName:class,lpfnWndProc:Some(fixture_proc),..Default::default()};
        assert_ne!(RegisterClassW(&wc),0);
        let hwnd=CreateWindowExW(WINDOW_EX_STYLE(0),class,w!("Fixture"),WS_OVERLAPPEDWINDOW,0,0,400,350,None,None,instance,None).unwrap();
        let path=std::env::current_exe().unwrap().canonicalize().unwrap();
        let mut s=Search{client:Messenger::Wechat,paths:vec![messenger::windows::normalized(&path.to_string_lossy())],pid:std::process::id(),windows:Vec::new()};
        let _=collect(hwnd,LPARAM(&mut s as *mut Search as isize));assert!(s.windows.is_empty());
        let _=collect_main(hwnd,LPARAM(&mut s as *mut Search as isize));assert_eq!(s.windows,[hwnd]);
        let _=DestroyWindow(hwnd);let _=UnregisterClassW(class,instance);
    }}
    #[test]
    fn capsule_desk_wechat_muted_group_only_accepts_personal_mention(){
        let quiet=parse_unread_label("项目讨论\n消息免打扰\n1条未读\n刚刚\n[@所有人] 讨论开始").unwrap();
        assert!(quiet.2 && !quiet.3 && quiet.4);
        let mention=parse_unread_label("项目讨论\n消息免打扰\n有人@我\n刚刚\n林：请你确认").unwrap();
        assert!(!mention.2 && mention.3 && mention.1=="林：请你确认");
        assert!(parse_unread_label("项目讨论\n已置顶\n昨天\n上次摘要").is_none());
    }
}
