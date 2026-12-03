use super::*;
use crate::quota::{Account, Event, Provider, Snapshot};

#[test]
fn official_accounts_ignore_late_data_and_keep_the_users_settings() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    for provider in [Provider::Doubao, Provider::GrokBot, Provider::Gemini, Provider::WorkBuddy] {
        let mut h = H::new();
        let account = Account {
            id: "previous-account".into(), provider, alias: "工作账号".into(),
            source: "fixture-only".into(), slot: Some("a".repeat(64)), enabled: true, pinned: true,
        };
        h.app.quota.config.accounts = vec![account.clone()];
        h.app.quota.config.selected = account.id.clone();
        h.app.quota.rows.clear();
        h.app.quota.receive(Event { id: account.id.clone(), result: Ok(Snapshot::default()) });
        assert!(!h.app.quota.rows.contains_key(&account.id));
        assert_eq!(h.app.quota.config.accounts, [account.clone()]);
        assert_eq!(h.app.quota.config.selected, account.id);
        assert!(provider.official_usage_page().is_some());
    }
}
