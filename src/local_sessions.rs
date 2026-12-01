//! Read activity from desktop clients that can run without invoking a user hook.
//! Lifecycle and visible assistant replies reach the UI. Observations cannot answer approvals.
#[path="agent_reply_files.rs"]
mod reply_files;
use crate::agent_bridge::{Agent, Event, Stage};
use std::{
    collections::HashMap,
    ffi::{c_char, c_int, c_void, CStr, CString},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    ptr,
    sync::mpsc,
    time::Duration,
};

pub(crate) struct Observation {
    pub event: Event,
    pub at: i64,
    pub notify: bool,
}

#[link(name = "winsqlite3", kind = "raw-dylib")]
extern "C" {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_exec(
        db: *mut c_void,
        sql: *const c_char,
        row: Option<
            unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int,
        >,
        data: *mut c_void,
        error: *mut *mut c_char,
    ) -> c_int;
}

fn metadata<const N:usize>(path: &Path, sql: &CStr) -> Option<Vec<[String; N]>> {
    let mut rows = Vec::new();
    if !path.is_file() {
        return Some(rows);
    }
    let Ok(name) = CString::new(path.to_string_lossy().as_bytes()) else {
        return Some(rows);
    };
    unsafe extern "C" fn row<const N:usize>(
        data: *mut c_void,
        n: c_int,
        values: *mut *mut c_char,
        _: *mut *mut c_char,
    ) -> c_int {
        if n == N as c_int && !values.is_null() {
            let values = unsafe { std::slice::from_raw_parts(values, N) };
            let strings = std::array::from_fn(|i| {
                if values[i].is_null() {
                    String::new()
                } else {
                    unsafe { CStr::from_ptr(values[i]) }
                        .to_string_lossy()
                        .into_owned()
                }
            });
            unsafe { &mut *data.cast::<Vec<[String; N]>>() }.push(strings);
        }
        0
    }
    let ok = unsafe {
        let mut db = ptr::null_mut();
        let opened = sqlite3_open_v2(name.as_ptr(), &mut db, 1, ptr::null()) == 0;
        let ok = opened && sqlite3_exec(
                db,
                sql.as_ptr(),
                Some(row::<N>),
                (&mut rows as *mut Vec<[String; N]>).cast(),
                ptr::null_mut(),
            ) == 0;
        if !db.is_null() {
            sqlite3_close(db);
        }
        ok
    };
    ok.then_some(rows)
}

fn workspace(cwd: &str) -> String {
    cwd.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect()
}

fn event(agent: Agent, id: &str, cwd: &str, stage: Stage) -> Event {
    Event {
        agent,
        session: id.into(),
        workspace: workspace(cwd),
        origin: crate::agent_conversation::Origin::new(cwd,""),
        stage,
        activity: stage.label().into(),
        details: String::new(),
        reply: None,
    }
}

fn workbuddy_stage(value: &str) -> Option<Stage> {
    Some(match value {
        "running" | "in_progress" | "processing" | "working" | "streaming" | "executing" => {
            Stage::Running
        }
        "waiting" | "waiting_for_user" | "awaiting_input" | "waiting_for_input"
        | "pending_approval" | "awaiting_approval" | "requires_action" => Stage::Waiting,
        "completed" | "complete" | "finished" | "success" | "done" => Stage::Complete,
        "failed" | "error" | "cancelled" | "canceled" | "interrupted" | "aborted" => Stage::Failed,
        "idle" | "ready" | "created" | "pending" => Stage::Ready,
        _ => return None,
    })
}

fn rollout_stage(line: &[u8]) -> Option<(i64, Stage)> {
    #[derive(serde::Deserialize)]
    struct Envelope<'a> {
        timestamp: &'a str,
        #[serde(rename = "type")]
        kind: &'a str,
        #[serde(borrow)]
        payload: Payload<'a>,
    }
    #[derive(serde::Deserialize)]
    struct Payload<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
        name: Option<&'a str>,
    }
    let v: Envelope = serde_json::from_slice(line).ok()?;
    let stage = match (v.kind, v.payload.kind) {
        ("event_msg", "task_started" | "turn_started" | "user_message") => Stage::Running,
        ("event_msg", "task_complete" | "turn_complete" | "turn_completed") => Stage::Complete,
        ("event_msg", "turn_aborted" | "task_failed" | "error") => Stage::Failed,
        (
            "event_msg",
            "request_user_input" | "exec_approval_request" | "apply_patch_approval_request",
        ) => Stage::Waiting,
        ("response_item", "function_call")
            if v.payload.name.is_some_and(|s| {
                s == "request_user_input" || s.ends_with("__request_user_input")
            }) =>
        {
            Stage::Waiting
        }
        ("response_item", "function_call" | "function_call_output") => Stage::Running,
        _ => return None,
    };
    Some((
        chrono::DateTime::parse_from_rfc3339(v.timestamp)
            .ok()?
            .timestamp_millis(),
        stage,
    ))
}

fn codex_sessions(root: &Path, now: i64) -> Vec<[String; 6]> {
    let sql=c"SELECT id,cwd,rollout_path,updated_at FROM threads WHERE archived=0 AND updated_at >= strftime('%s','now')-86400 ORDER BY updated_at DESC LIMIT 24";
    let db=root.join("state_5.sqlite");
    let current=c"SELECT id,cwd,rollout_path,updated_at,coalesce(nullif(name,''),title,''),coalesce(originator,'') FROM threads WHERE archived=0 AND updated_at >= strftime('%s','now')-86400 ORDER BY updated_at DESC LIMIT 24";
    let older=c"SELECT id,cwd,rollout_path,updated_at,title,'' FROM threads WHERE archived=0 AND updated_at >= strftime('%s','now')-86400 ORDER BY updated_at DESC LIMIT 24";
    let mut rows=metadata::<6>(&db,current).or_else(|| metadata::<6>(&db,older))
        .unwrap_or_else(|| metadata::<4>(&db,sql).unwrap_or_default().into_iter()
            .map(|[id,cwd,file,at]| [id,cwd,file,at,String::new(),String::new()]).collect());
    // Some CLI installations have rollouts without a state database. A newly created
    // thread may also start writing its first events before the index is committed.
    let Some(day) = chrono::DateTime::from_timestamp_millis(now) else {
        return rows;
    };
    for date in [
        day.date_naive(),
        day.date_naive() - chrono::Duration::days(1),
    ] {
        let dir = root
            .join("sessions")
            .join(date.format("%Y/%m/%d").to_string());
        let Ok(files) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in files.flatten().take(256) {
            let file = entry.path();
            let Some(stem) = file
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| s.starts_with("rollout-"))
            else {
                continue;
            };
            let Some(id) = stem.get(stem.len().saturating_sub(36)..) else {
                continue;
            };
            if file.extension().is_none_or(|s| s != "jsonl")
                || id.len() != 36
                || !id.bytes().enumerate().all(|(i, b)| {
                    if [8, 13, 18, 23].contains(&i) {
                        b == b'-'
                    } else {
                        b.is_ascii_hexdigit()
                    }
                })
                || rows.iter().any(|r| r[0] == id)
            {
                continue;
            }
            let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let at = chrono::DateTime::<chrono::Utc>::from(modified).timestamp_millis();
            if now.saturating_sub(at) <= 86_400_000 {
                rows.push([
                    id.into(),
                    String::new(),
                    file.to_string_lossy().into_owned(),
                    (at / 1000).to_string(),String::new(),String::new(),
                ]);
            }
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r[3].parse::<i64>().unwrap_or_default()));
    rows.truncate(32);
    rows
}

#[derive(Default)]
pub(crate) struct Scan {
    claude_files:reply_files::Transcripts,
    buddy_files:reply_files::Transcripts,
    // Per file, start the next read at the end of the last complete line.
    cursors: HashMap<PathBuf, (u64, u64, Option<std::time::SystemTime>)>,
    work_times: HashMap<String, (i64, Stage)>,
}
impl Scan {
    pub(crate) fn read(
        &mut self,
        codex: Option<&Path>,
        buddy: Option<&Path>,
        now: i64,
        notify: bool,
    ) -> Vec<Observation> {
        let mut activity = Vec::new();
        if let Some(root) = buddy {
            self.buddy_files.read(root,Agent::WorkBuddy,now,notify,&mut activity);
            let sql=c"SELECT id,cwd,status,updated_at FROM sessions WHERE deleted_at IS NULL AND updated_at >= (strftime('%s','now')-86400)*1000 ORDER BY updated_at DESC LIMIT 32";
            let db=root.join("workbuddy.db");
            let titled=c"SELECT id,cwd,status,updated_at,coalesce(nullif(custom_title,''),title,'') FROM sessions WHERE deleted_at IS NULL AND updated_at >= (strftime('%s','now')-86400)*1000 ORDER BY updated_at DESC LIMIT 32";
            let rows=metadata::<5>(&db,titled).unwrap_or_else(|| {
                metadata::<4>(&db,sql).unwrap_or_default().into_iter()
                    .map(|[id,cwd,status,at]|[id,cwd,status,at,String::new()]).collect()
            });
            for [id, cwd, status, date, title] in rows {
                let (Some(stage), Ok(at)) = (workbuddy_stage(&status), date.parse::<i64>()) else {
                    continue;
                };
                if id.is_empty() || id.len() > 180 {
                    continue;
                }
                if self.work_times.insert(id.clone(), (at, stage)) == Some((at, stage)) {
                    continue;
                }
                activity.push(Observation {
                    event: {let mut e=event(Agent::WorkBuddy,&id,&cwd,stage);e.origin.set_title(&title,3);e},
                    at,
                    notify: notify && now.abs_diff(at) < 15_000,
                });
            }
            self.work_times
                .retain(|_, (t, _)| now.saturating_sub(*t) < 86_400_000);
        }
        if let Some(root) = codex {
            // The index includes active threads resumed today from earlier dates.
            let rows = codex_sessions(root, now);
            if let Ok(allowed) = root.join("sessions").canonicalize() {
                let mut keep = Vec::new();
                for [id, cwd, file, _, title, host] in rows {
                    if id.is_empty() || id.len() > 180 {
                        continue;
                    }
                    let path = Path::new(&file);
                    if path.extension().is_none_or(|e| e != "jsonl") {
                        continue;
                    }
                    let Ok(path) = path.canonicalize() else {
                        continue;
                    };
                    if !path.starts_with(&allowed) {
                        continue;
                    }
                    keep.push(path.clone());
                    let Ok(meta) = path.metadata() else {
                        continue;
                    };
                    let (len, modified) = (meta.len(), meta.modified().ok());
                    let prev = self.cursors.get(&path).copied();
                    if prev.is_some_and(|(_, size, mtime)| size == len && mtime == modified) {
                        continue;
                    }
                    let Ok(mut handle) = File::open(&path) else {
                        continue;
                    };
                    let mut origin=crate::agent_conversation::Origin::new(&cwd,&host);
                    origin.set_title(&title,3);
                    if origin.host.is_empty()||origin.cwd.is_empty()||origin.title.is_empty(){
                        crate::agent_conversation::rollout_origin(&mut origin,&mut handle);
                    }
                    let make_event=|stage|{let mut e=event(Agent::Codex,&id,&origin.cwd,stage);e.origin=origin.clone();e};
                    const LIMIT: u64 = 192 * 1024;
                    let saved = prev
                        .filter(|(_, size, _)| *size < len)
                        .map(|(off, _, _)| off)
                        .unwrap_or(0);
                    let from = saved.max(len.saturating_sub(LIMIT));
                    if handle.seek(SeekFrom::Start(from)).is_err() {
                        continue;
                    }
                    let mut bytes = Vec::new();
                    if handle.take(len - from).read_to_end(&mut bytes).is_err() {
                        continue;
                    }
                    let end = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
                    let skip = if from > saved {
                        bytes[..end]
                            .iter()
                            .position(|b| *b == b'\n')
                            .map_or(end, |i| i + 1)
                    } else {
                        0
                    };
                    self.cursors
                        .insert(path, (from + end as u64, len, modified));
                    let mut replies=Vec::new();
                    for line in bytes[skip..end].split(|&c|c==b'\n'){
                        if !line.windows(7).any(|s|s==b"message"){continue;}
                        let Ok(record)=serde_json::from_slice::<serde_json::Value>(line) else{continue};
                        let Some(reply)=crate::agent_reply::from_record(Agent::Codex,&record) else{continue};
                        let Some(at)=crate::agent_reply::timestamp(&record) else{continue};
                        if now.saturating_sub(at)>=86_400_000{continue;}
                        let mut e=make_event(Stage::Complete);e.reply=Some(reply);
                        replies.push(Observation{event:e,at,notify:notify && now.abs_diff(at)<120_000});
                    }
                    let skip=if notify{0}else{replies.len().saturating_sub(12)};activity.extend(replies.into_iter().skip(skip));
                    if let Some((at, stage)) = bytes[skip..end]
                        .rsplit(|b| *b == b'\n')
                        .find_map(rollout_stage)
                    {
                        if now.saturating_sub(at) < 86_400_000 {
                            activity.push(Observation {
                                event: make_event(stage),
                                at,
                                notify: notify && now.abs_diff(at) < 15_000,
                            });
                        }
                    }
                }
                self.cursors.retain(|key, _| keep.contains(key));
            }
        }
        activity.sort_by_key(|e| e.at);
        activity
    }
}

pub(crate) struct Monitor {
    pub mask: (bool, bool, bool),
    pub events: mpsc::Receiver<Vec<Observation>>,
    _stop: mpsc::Sender<()>,
}
impl Monitor {
    pub fn start(mask: (bool, bool, bool), ctx: eframe::egui::Context) -> Self {
        let (stop, shutdown) = mpsc::channel();
        let (output, events) = mpsc::channel();
        std::thread::spawn(move || {
            let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
                return;
            };
            let codex = std::env::var_os("CODEX_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".codex"));
            let buddy=std::env::var_os("WORKBUDDY_CONFIG_DIR").filter(|v|!v.is_empty()).map(PathBuf::from).unwrap_or_else(||home.join(".workbuddy"));
            let claude=std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v|!v.is_empty()).map(PathBuf::from).unwrap_or_else(||home.join(".claude"));
            let mut scan = Scan::default();
            let mut notify = false;
            loop {
                let now=chrono::Utc::now().timestamp_millis();
                let mut next = scan.read(
                    mask.0.then_some(codex.as_path()),
                    mask.1.then_some(buddy.as_path()),
                    now,
                    notify,
                );
                if mask.2{scan.claude_files.read(&claude,Agent::Claude,now,notify,&mut next);next.sort_by_key(|o|o.at);}
                if !next.is_empty() {
                    if output.send(next).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
                notify = true;
                if !matches!(
                    shutdown.recv_timeout(Duration::from_secs(3)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
        Self {
            mask,
            events,
            _stop: stop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    #[test]
    fn capsule_desk_visible_replies_from_local_files_restore_silently_then_notify() {
        let now=chrono::Utc::now();
        let time=now.timestamp_millis();
        let root=std::env::temp_dir().join(format!("reply-fixture-{}-{time}",std::process::id()));
        let id="12345678-1234-1234-1234-123456789abc";
        let day=root.join("sessions").join(now.format("%Y/%m/%d").to_string());
        let project=root.join("projects").join("example");
        for dir in [&day,&project]{fs::create_dir_all(dir).unwrap();}
        let codex=day.join(format!("rollout-test-{id}.jsonl"));
        let buddy=project.join(format!("{id}.jsonl"));
        let row=|body:&str|serde_json::json!({"timestamp":now.to_rfc3339(),"type":"event_msg","payload":{"type":"agent_message","message":body,"phase":"final_answer"}}).to_string();
        fs::write(&codex,format!("{}\n",row("历史回复"))).unwrap();
        fs::write(&buddy,b"").unwrap();
        let mut scan=Scan::default();
        let history=scan.read(Some(&root),Some(&root),time,false);
        assert!(history.iter().any(|o|!o.notify && o.event.reply.as_ref().is_some_and(|r|r.text=="历史回复")));
        let live=serde_json::json!({"timestamp":time,"type":"message","sessionId":id,"id":"turn-1","role":"assistant","status":"completed","content":[{"type":"output_text","text":"积分已更新"},{"type":"reasoning","text":"私有内容"}]});
        fs::write(&buddy,live.to_string()).unwrap();
        assert!(scan.read(Some(&root),Some(&root),time+100,true).is_empty());
        writeln!(fs::OpenOptions::new().append(true).open(&buddy).unwrap()).unwrap();
        writeln!(fs::OpenOptions::new().append(true).open(&codex).unwrap(),"{}",row("新的完整答复")).unwrap();
        let batch=scan.read(Some(&root),Some(&root),time+300,true);
        for (agent,body) in [(Agent::Codex,"新的完整答复"),(Agent::WorkBuddy,"积分已更新")]{
            assert!(batch.iter().any(|o|o.notify && o.event.agent==agent && o.event.session==id && o.event.reply.as_ref().is_some_and(|r|r.text==body)));
        }
        assert!(scan.read(Some(&root),Some(&root),time+600,true).is_empty());
        let claude=serde_json::json!({"timestamp":now.to_rfc3339(),"sessionId":id,"type":"assistant","message":{"id":"turn","content":[{"type":"thinking","thinking":"内部内容"},{"type":"text","text":"这是给用户的答复。"}]}});
        fs::write(&buddy,format!("{claude}\n")).unwrap();
        let mut samples=Vec::new();
        scan.claude_files.read(&root,Agent::Claude,time+800,false,&mut samples);
        assert_eq!(samples[0].event.reply.as_ref().unwrap().text,"这是给用户的答复。");
        assert!(!samples[0].notify);
    }

    fn fixture_sql(path: &Path, sql: &str) {
        let filename = CString::new(path.to_str().unwrap()).unwrap();
        let sql = CString::new(sql).unwrap();
        unsafe {
            let mut db = ptr::null_mut();
            assert_eq!(
                sqlite3_open_v2(filename.as_ptr(), &mut db, 6, ptr::null()),
                0
            );
            let result = sqlite3_exec(db, sql.as_ptr(), None, ptr::null_mut(), ptr::null_mut());
            sqlite3_close(db);
            assert_eq!(result, 0);
        }
    }

    #[test]
    fn capsule_desk_two_clients_without_hooks_resume_without_replaying_alerts() {
        let clock = chrono::Utc::now();
        let at = clock.timestamp_millis();
        let root = std::env::temp_dir().join(format!("capsule-life-{}-{at}", std::process::id()));
        let day = root
            .join("sessions")
            .join(clock.format("%Y/%m/%d").to_string());
        fs::create_dir_all(&day).unwrap();
        let id = "87654321-4321-4321-9876-123456789abc";
        let rollout = day.join(format!("rollout-example-{id}.jsonl"));
        let line = |kind: &str, offset: i64| {
            serde_json::json!({"timestamp": (clock + chrono::Duration::milliseconds(offset)).to_rfc3339(),
                "type":"event_msg", "payload":{"type":kind, "message":"must never appear in metadata"}}).to_string()
        };
        fs::write(&rollout, format!("{}\n", line("task_started", 0))).unwrap();
        let index = root.join("state_5.sqlite");
        fixture_sql(
            &index,
            &format!(
                "CREATE TABLE threads(id,cwd,rollout_path,updated_at INTEGER,archived INTEGER);
            INSERT INTO threads VALUES('{id}','C:/Projects/Example','{}',{},0)",
                rollout.to_str().unwrap().replace('\'', "''"),
                at / 1000
            ),
        );
        let db = root.join("workbuddy.db");
        fixture_sql(
            &db,
            &format!(
                "CREATE TABLE sessions(id,cwd,status,updated_at INTEGER,deleted_at INTEGER);
            INSERT INTO sessions VALUES('buddy','C:/Projects/Example','running',{at},NULL);
            INSERT INTO sessions VALUES('deleted','C:/Projects/Example','completed',{at},1)"
            ),
        );

        let mut scan = Scan::default();
        let first = scan.read(Some(&root), Some(&root), at, false);
        assert_eq!(first.len(), 2);
        assert!(first.iter().all(|s| s.event.stage == Stage::Running
            && !s.notify
            && s.event.details.is_empty()
            && s.event.workspace == "Example"));
        assert!(scan.read(Some(&root), Some(&root), at, true).is_empty());
        let mut log = fs::OpenOptions::new().append(true).open(&rollout).unwrap();
        write!(log, "{}", line("exec_approval_request", 1)).unwrap();
        assert!(scan.read(Some(&root), None, at + 1, true).is_empty());
        writeln!(log).unwrap();
        fixture_sql(
            &db,
            &format!(
                "UPDATE sessions SET status='waiting_for_user',updated_at={} WHERE id='buddy'",
                at + 1
            ),
        );
        let waiting = scan.read(Some(&root), Some(&root), at + 1, true);
        assert_eq!(waiting.len(), 2);
        assert!(waiting
            .iter()
            .all(|s| s.notify && s.event.stage == Stage::Waiting && s.event.details.is_empty()));
        writeln!(log, "{}", line("task_complete", 2)).unwrap();
        fixture_sql(
            &db,
            &format!(
                "UPDATE sessions SET status='completed',updated_at={} WHERE id='buddy'",
                at + 2
            ),
        );
        for (codex, buddy, agent) in [
            (Some(root.as_path()), None, Agent::Codex),
            (None, Some(root.as_path()), Agent::WorkBuddy),
        ] {
            let done = scan.read(codex, buddy, at + 2, true);
            assert_eq!(done.len(), 1);
            assert!(
                done[0].notify
                    && done[0].event.agent == agent
                    && done[0].event.stage == Stage::Complete
            );
        }
        assert!(scan.read(Some(&root), Some(&root), at + 3, true).is_empty());
        drop(log);
        fs::remove_file(index).unwrap();
        let standalone = Scan::default().read(Some(&root), None, at + 4, false);
        assert_eq!(standalone.len(), 1);
        assert!(standalone[0].event.session == id && !standalone[0].notify);
    }

    #[test]
    #[ignore = "Read-only diagnostic for an installed client. Reports counts only."]
    fn capsule_desk_installed_local_sources() {
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let codex = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"));
        let buddy = home.join(".workbuddy");
        let observations = Scan::default().read(
            Some(&codex),
            Some(&buddy),
            chrono::Utc::now().timestamp_millis(),
            false,
        );
        for agent in [Agent::Codex, Agent::WorkBuddy] {
            let count = observations
                .iter()
                .filter(|s| s.event.agent == agent)
                .count();
            println!("Activity sources observed: {} {count}", agent.name());
        }
        assert!(observations
            .iter()
            .all(|s| !s.notify && s.event.details.is_empty()));
        if observations.is_empty() {
            return;
        }
        let ctx = eframe::egui::Context::default();
        let prefs = crate::dabai::Preferences::default();
        let mut desk = crate::capsule_desk::Desk::default();
        let end = std::time::Instant::now() + Duration::from_secs(6);
        while std::time::Instant::now() < end {
            desk.poll_local(&ctx, &prefs, false);
            if observations
                .iter()
                .all(|s| desk.local_sources.contains(&s.event.agent))
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(observations
            .iter()
            .all(|s| desk.local_sources.contains(&s.event.agent)));
        assert!(
            !desk.sessions.is_empty() && desk.approvals.is_empty() && desk.activity_alert.is_none()
        );
        println!("Account activity reached the session list with no startup notifications or approval prompts.");
    }
}
