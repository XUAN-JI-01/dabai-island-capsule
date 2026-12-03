//! Short-lived workers are independent per source. A new request replaces unstarted
//! work, keeping live account switches from accumulating whole refresh cycles.
use super::{fetch, http_agent, Account, Config, Provider, Snapshot};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

pub struct Event {
    pub id: String,
    pub result: Result<Snapshot, String>,
}
type Response = Result<Snapshot, String>;
type Reply = mpsc::Sender<(Account, Response)>;
type Failure = (String, u64);
type Shared = Arc<Mutex<Mailbox>>;
type Binding = (Provider, String, PathBuf, Option<String>);
#[derive(Default)]
struct Mailbox {
    running: bool,
    current: Option<Account>,
    queue: VecDeque<Account>,
    retry: HashMap<Binding, (Instant, String)>,
}
impl Mailbox {
    fn replace(&mut self, rows: Vec<Account>) {
        self.queue = rows
            .into_iter()
            .filter(|row| {
                !self
                    .current
                    .as_ref()
                    .is_some_and(|active| active.same_binding(row))
            })
            .collect();
    }
    fn prune(&mut self) {
        let now = Instant::now();
        self.retry.retain(|_, (until, _)| *until > now);
    }
}
// Several protocols can point to the same gateway. Keep its discovery and custom
// requests serial, without blocking independent official services.
fn route(provider: Provider) -> Provider {
    match provider {
        Provider::RelayGeneral | Provider::RelayCustom => Provider::NewApi,
        other => other,
    }
}
fn binding(row: &Account) -> Binding {
    (
        row.provider,
        row.id.clone(),
        row.source.clone(),
        row.slot.clone(),
    )
}
fn lock(boxed: &Shared) -> std::sync::MutexGuard<'_, Mailbox> {
    boxed.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Service {
    groups: HashMap<Provider, Shared>,
    reply: Reply,
    inbox: mpsc::Receiver<(Account, Response)>,
}
impl Service {
    pub fn start() -> Self {
        let (reply, inbox) = mpsc::channel();
        Self {
            groups: HashMap::new(),
            reply,
            inbox,
        }
    }
    pub fn refresh(&mut self, accounts: Vec<Account>) -> bool {
        self.refresh_with(accounts, fetch)
    }
    pub(super) fn refresh_with(
        &mut self,
        accounts: Vec<Account>,
        run: impl Fn(&ureq::Agent, &Account) -> Result<Snapshot, Failure> + Clone + Send + 'static,
    ) -> bool {
        let mut batches: HashMap<_, Vec<_>> = HashMap::new();
        for row in accounts.into_iter().filter(Account::can_refresh) {
            batches.entry(route(row.provider)).or_default().push(row);
        }
        self.groups.retain(|group, mailbox| {
            let mut state = lock(mailbox);
            state.prune();
            if batches.contains_key(group) {
                return true;
            }
            state.queue.clear();
            state.running || !state.retry.is_empty()
        });
        let mut scheduled = true;
        for (group, rows) in batches {
            let mailbox = self.groups.entry(group).or_default();
            {
                let mut state = lock(mailbox);
                state.replace(rows);
                if state.running || state.queue.is_empty() {
                    continue;
                }
                state.running = true;
            }
            let owning = Arc::clone(mailbox);
            let send = self.reply.clone();
            let run = run.clone();
            if std::thread::Builder::new()
                .name("capsule-usage".into())
                .spawn(move || drain(owning, send, run))
                .is_err()
            {
                let mut state = lock(mailbox);
                state.running = false;
                state.queue.clear();
                scheduled = false;
            }
        }
        scheduled
    }
    pub fn try_recv(&self, config: &Config) -> Option<Event> {
        for (finished, result) in self.inbox.try_iter() {
            if config.enabled
                && config
                    .accounts
                    .iter()
                    .any(|row| row.can_refresh() && row.same_binding(&finished))
            {
                return Some(Event {
                    id: finished.id,
                    result,
                });
            }
        }
        None
    }
    #[cfg(test)]
    pub(super) fn group_count(&self) -> usize {
        self.groups.len()
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        for mailbox in self.groups.values() {
            lock(mailbox).queue.clear();
        }
    }
}
fn drain(
    boxed: Shared,
    notify: Reply,
    run: impl Fn(&ureq::Agent, &Account) -> Result<Snapshot, Failure>,
) {
    let mut agent = None;
    loop {
        let (row, held) = {
            let mut state = lock(&boxed);
            state.current = None;
            let Some(row) = state.queue.pop_front() else {
                state.running = false;
                return;
            };
            state.current = Some(row.clone());
            let hold = if state.retry.is_empty() {
                None
            } else {
                state
                    .retry
                    .get(&binding(&row))
                    .filter(|(until, _)| *until > Instant::now())
                    .map(|(_, text)| text.clone())
            };
            (row, hold)
        };
        let result = match held {
            Some(why) => Err(why),
            None => {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(agent.get_or_insert_with(http_agent), &row)
                }))
                .unwrap_or_else(|_| Err(("额度来源暂时不可用".into(), 0)));
                outcome.map_err(|(why, seconds)| {
                    if seconds > 0 {
                        lock(&boxed).retry.insert(
                            binding(&row),
                            (
                                Instant::now() + Duration::from_secs(seconds.min(3600)),
                                why.clone(),
                            ),
                        );
                    }
                    why
                })
            }
        };
        lock(&boxed).current = None;
        if notify.send((row, result)).is_err() {
            let mut state = lock(&boxed);
            state.running = false;
            state.current = None;
            state.queue.clear();
            return;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    fn row(id: &str, provider: Provider) -> Account {
        Account {
            id: id.into(),
            provider,
            source: "test".into(),
            alias: id.into(),
            slot: None,
            enabled: true,
            pinned: false,
        }
    }
    fn take(service: &Service, config: &Config) -> Event {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(event) = service.try_recv(config) {
                return event;
            }
            assert!(Instant::now() < until, "missing fixture result");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn provider_queues_coalesce_without_cross_provider_waits() {
        let mut service = Service::start();
        let (entered, seen) = mpsc::channel();
        let (done, hold) = mpsc::channel();
        let hold = Arc::new(Mutex::new(hold));
        let query = move |_: &ureq::Agent, record: &Account| {
            entered
                .send((record.id.clone(), std::thread::current().id()))
                .unwrap();
            if record.id == "slow" {
                hold.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
            Ok(Snapshot::default())
        };
        let slow = row("slow", Provider::NewApi);
        let fast = row("fast", Provider::OpenCodeGo);
        let stale = row("unused", Provider::RelayGeneral);
        let next = row("new", Provider::RelayCustom);
        let mut disabled = row("disabled", Provider::Glm);
        disabled.enabled = false;
        assert!(service.refresh_with(vec![slow.clone(), fast, disabled], query.clone()));
        let mut first = HashMap::new();
        for _ in 0..2 {
            let (id, thread) = seen.recv_timeout(Duration::from_secs(5)).unwrap();
            first.insert(id, thread);
        }
        assert_ne!(first["slow"], first["fast"]);
        assert!(service.refresh_with(vec![slow, stale], query.clone()));
        assert!(service.refresh_with(vec![], query.clone()));
        assert!(service.refresh_with(vec![next], query));
        done.send(()).unwrap();
        assert_eq!(
            seen.recv_timeout(Duration::from_secs(5)).unwrap(),
            ("new".to_string(), first["slow"])
        );
        let until = Instant::now() + Duration::from_secs(5);
        while service.groups.values().any(|g| lock(g).running) {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        assert!(service.refresh_with(Vec::new(), |_, _| panic!("idle")));
        assert_eq!(service.group_count(), 0);
        assert!(seen.try_recv().is_err());
    }
    #[test]
    fn server_backoff_survives_disable_but_is_not_shared_across_credentials() {
        let mut service = Service::start();
        let calls = Arc::new(AtomicUsize::new(0));
        let counts = calls.clone();
        let query = move |_: &ureq::Agent, _: &Account| {
            counts.fetch_add(1, Ordering::SeqCst);
            Err(("限流中".into(), 600))
        };
        let mut config = Config {
            accounts: vec![row("one", Provider::NewApi)],
            ..Config::default()
        };
        service.refresh_with(config.accounts.clone(), query.clone());
        assert_eq!(take(&service, &config).result.unwrap_err(), "限流中");
        service.refresh_with(Vec::new(), query.clone());
        service.refresh_with(config.accounts.clone(), query.clone());
        assert_eq!(take(&service, &config).result.unwrap_err(), "限流中");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        config.accounts[0].slot = Some("other-binding".into());
        service.refresh_with(config.accounts.clone(), query);
        assert_eq!(take(&service, &config).result.unwrap_err(), "限流中");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
    #[test]
    fn late_result_from_replaced_key_is_discarded() {
        let service = Service::start();
        let old = row("same", Provider::Glm);
        let mut new = old.clone();
        new.slot = Some("new".into());
        service.reply.send((old, Err("stale".into()))).unwrap();
        service
            .reply
            .send((new.clone(), Err("current".into())))
            .unwrap();
        let config = Config {
            accounts: vec![new],
            ..Config::default()
        };
        assert_eq!(
            service.try_recv(&config).unwrap().result.unwrap_err(),
            "current"
        );
        assert!(service.try_recv(&config).is_none());
    }
}
