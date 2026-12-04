use super::{quota, Account, Snapshot, State};
use eframe::egui;
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};

type Outcome = Result<Option<Snapshot>, String>;

pub(super) fn is_image(snapshot: &Snapshot) -> bool {
    snapshot.plan == "钱包截图"
}

fn choose_png() -> Result<Option<std::path::PathBuf>, String> {
    #[cfg(windows)]
    { crate::system::pick_png_for(crate::tr!("选择 WorkBuddy 积分钱包截图", "Choose a WorkBuddy wallet screenshot"))
        .map_err(|_| crate::tr!("无法打开截图选择窗口", "The image picker could not be opened").into()) }
    #[cfg(not(windows))]
    { Err(crate::tr!("需要 Windows 才能导入钱包截图", "Importing wallet images requires Windows").into()) }
}

pub(super) struct ImageImport {
    pub(super) id: String,
    selected: String,
    slot: Option<String>,
    active: Arc<AtomicBool>,
    inbox: mpsc::Receiver<Outcome>,
}
impl Drop for ImageImport {
    fn drop(&mut self) { self.active.store(false, Ordering::Release); }
}

impl State {
    pub(super) fn choose_wallet_image(&mut self, account: &Account, ctx: &egui::Context) {
        if self.workbuddy_image.is_some() || !quota::workbuddy::uses_display(account) { return; }
        let (tx, rx) = mpsc::channel();
        let active = Arc::new(AtomicBool::new(true));
        let working = Arc::clone(&active);
        let viewport = ctx.viewport_id();
        let repaint = ctx.clone();
        let worker = std::thread::Builder::new().name("wallet-image-picker".into()).spawn(move || {
            let result = (|| {
                let selected = choose_png()?;
                if !working.load(Ordering::Acquire) { return Ok(None); }
                selected.as_deref().map(quota::workbuddy::import_wallet_image).transpose()
            })();
            if tx.send(result).is_ok() {
                repaint.request_repaint_of(viewport);
                repaint.request_repaint_of(egui::ViewportId::ROOT);
            }
        });
        if worker.is_err() {
            self.note = crate::tr!("暂时无法启动截图读取", "The image reader could not start").into();
            return;
        }
        self.workbuddy_image = Some(ImageImport {
            id: account.id.clone(), selected: self.config.selected.clone(), slot: account.slot.clone(),
            active, inbox: rx,
        });
    }

    pub(super) fn poll_wallet_image(&mut self) {
        let Some(task) = self.workbuddy_image.as_ref() else { return };
        let current = task.selected == self.config.selected && self.config.accounts.iter().any(|row|
            row.id == task.id && row.slot == task.slot && quota::workbuddy::uses_display(row));
        if !current { self.workbuddy_image.take(); return; }
        let outcome = match task.inbox.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(crate::tr!("截图读取已中止", "Image reading stopped").into()),
        };
        let id = task.id.clone();
        self.workbuddy_image.take();
        match outcome {
            Ok(None) => {}
            Err(reason) => self.note = reason,
            Ok(Some(snapshot)) => {
                if !is_image(&snapshot) || snapshot.at <= 0 || !snapshot.credits.as_ref()
                    .is_some_and(|c| c.remaining.is_finite() && c.remaining >= 0.0) {
                    self.note = crate::tr!("截图中没有可用的积分读数", "No valid credit balance was found in the image").into();
                    return;
                }
                if self.rows.get(&id).and_then(|r| r.as_ref().ok()).is_some_and(|last|
                    last.at > snapshot.at || (last.at == snapshot.at && !is_image(last))) {
                    self.note = crate::tr!("截图没有更新，已保留现有读数", "The image is not newer. The existing reading was kept.").into();
                    return;
                }
                self.stale.remove(&id);
                self.rows.insert(id, Ok(snapshot));
                self.save_snapshots();
                self.note = crate::tr!("已导入截图读数，时间取自图片修改时间", "Image reading imported with the file’s modification time").into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::{Config, Event, Provider};

    fn wallet_account(id: &str) -> Account {
        Account { id: id.into(), provider: Provider::WorkBuddy, alias: id.into(),
            source: quota::workbuddy::DISPLAY_SOURCE.into(), slot: None, enabled: true, pinned: true }
    }
    fn credits(plan: &str, n: f64, at: i64) -> Snapshot {
        Snapshot { at, plan: plan.into(), credits: Some(quota::workbuddy::Credits { remaining: n, packages: Vec::new() }),
            ..Default::default() }
    }
    fn pending(state: &mut State, account: &Account) -> mpsc::Sender<Outcome> {
        let (tx, inbox) = mpsc::channel();
        state.workbuddy_image = Some(ImageImport { id: account.id.clone(), selected: state.config.selected.clone(),
            slot: account.slot.clone(), active: Arc::new(AtomicBool::new(true)), inbox });
        tx
    }
    fn current(state: &State, id: &str) -> (f64, i64, String) {
        let s = state.rows[id].as_ref().unwrap();
        (s.credits.as_ref().unwrap().remaining, s.at, s.plan.clone())
    }
    #[test]
    fn workbuddy_image_closes_or_fails_without_erasing_a_reading_and_live_updates_supersede_it() {
        let mut state = State::default();
        let account = wallet_account("first");
        state.config.accounts.push(account.clone());
        let original = (251.5, 1200, "钱包截图".to_owned());
        pending(&mut state, &account).send(Ok(Some(credits("钱包截图", 251.5, 1200)))).unwrap();
        state.poll_wallet_image();
        assert_eq!(current(&state,&account.id), original);
        assert!(state.note.contains("图片修改时间"));
        state.receive(Event { id: account.id.clone(), result: Err("请打开钱包".into()) });
        assert_eq!(current(&state,&account.id), original);
        assert_eq!(state.stale[&account.id], "请打开钱包");
        for outcome in [Ok(None), Err("无法识别".into()), Ok(Some(credits("钱包截图", 253., 1000)))] {
            pending(&mut state, &account).send(outcome).unwrap();
            state.poll_wallet_image();
            assert_eq!(current(&state,&account.id), original);
        }
        state.receive(Event { id: account.id.clone(), result: Ok(credits("WorkBuddy 客户端", 0., 1400)) });
        assert_eq!(current(&state,&account.id), (0., 1400, "WorkBuddy 客户端".into()));
        assert!(!state.stale.contains_key(&account.id));
        pending(&mut state, &account).send(Ok(Some(credits("钱包截图", 123., 1400)))).unwrap();
        state.poll_wallet_image();
        assert_eq!(current(&state,&account.id), (0., 1400, "WorkBuddy 客户端".into()));
    }
    #[test]
    fn workbuddy_image_ignores_delayed_results_after_switching_accounts_modes_bindings_or_removal() {
        for scenario in ["account","source","slot","removed"] {
            let account = wallet_account("first");
            let mut state = State::default();
            state.config.accounts = vec![account.clone(), wallet_account("second")];
            state.config.selected = account.id.clone();
            let sender = pending(&mut state, &account);
            let active = state.workbuddy_image.as_ref().unwrap().active.clone();
            match scenario {
                "account" => state.config.selected = "second".into(),
                "source" => state.config.accounts[0].source.clear(),
                "slot" => state.config.accounts[0].slot = Some("a".repeat(64)),
                _ => { state.config.accounts.remove(0); }
            }
            sender.send(Ok(Some(credits("钱包截图", 251., 1200)))).unwrap();
            state.poll_wallet_image();
            assert!(!active.load(Ordering::Acquire));
            assert!(state.rows.is_empty() && state.workbuddy_image.is_none(), "{scenario}");
        }
    }
    #[test]
    fn workbuddy_cache_restores_each_source_with_its_timestamp_and_rejects_a_different_slot() {
        let path = std::env::temp_dir().join(format!("wallet-sources-{}.json", std::process::id()));
        let mut display = wallet_account("existing");
        display.slot = Some("a".repeat(64));
        let mut authorized = display.clone();
        authorized.source.clear();
        let mut config = Config::default();
        config.accounts.push(authorized.clone());
        let mut state = State { cache_path: Some(path.clone()), config: config.clone(), ..Default::default() };
        state.receive(Event { id: display.id.clone(), result: Ok(credits("授权读数", 130., 900)) });
        config.accounts[0] = display.clone();
        state.change_workbuddy_readings(&config);
        state.config = config.clone();
        assert!(state.rows.is_empty());
        state.save_snapshots();
        let mut restored = State::restore(config.clone(),path.clone());
        assert!(restored.rows.is_empty() && restored.workbuddy_other.contains_key(&display.id));
        pending(&mut restored,&display).send(Ok(Some(credits("钱包截图", 148., 1200)))).unwrap();
        restored.poll_wallet_image();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains(".png"));
        let mut restored = State::restore(config.clone(),path.clone());
        assert_eq!(current(&restored,&display.id), (148.,1200,"钱包截图".into()));
        config.accounts[0] = authorized;
        restored.change_workbuddy_readings(&config);
        assert_eq!(current(&restored,&display.id), (130.,900,"授权读数".into()));
        config.accounts[0].slot = Some("b".repeat(64));
        let unrelated = State::restore(config,path.clone());
        assert!(unrelated.rows.is_empty() && unrelated.workbuddy_other.is_empty());
        std::fs::remove_file(path).unwrap();
    }
}
