use super::{quota, App, Cmd, Provider, Snapshot};
impl App {
    pub(crate) fn quota_close_connection(&mut self) {
        let state = &mut self.quota;
        state.connect_open = false;
        state.connect_target.take();
        state.api_connecting.take();
        state.deepseek_connecting.take();
        state.workbuddy_connecting.take();
        state.relay_user_token = false;
        for field in [
            &mut state.api_key,
            &mut state.deepseek_key,
            &mut state.relay_access_token,
            &mut state.relay_user_id,
            &mut state.relay_script,
            &mut state.kimi_handshake,
        ] {
            field.clear();
        }
    }
    fn accepted_account(&mut self, id: String, snapshot: Snapshot, note: String) {
        self.quota.busy.remove(&id);
        self.quota.stale.remove(&id);
        self.quota.rows.insert(id, Ok(snapshot));
        self.quota.save_snapshots();
        self.quota.connect_target = None;
        self.quota.note = note;
        self.pending.push(Cmd::QuotaConnected);
    }
    pub(crate) fn quota_tick(&mut self) {
        if !self.settings_open || !self.quota.connect_open {
            if self.quota.request_pending() {
                self.quota_close_connection();
            }
            return;
        }
        if let Some(result) = self.quota.workbuddy_connecting.as_mut().and_then(|c| c.poll()) {
            self.quota.workbuddy_connecting.take();
            self.finish_workbuddy_authorization(result);
        }
        if let Some(reply) = self.quota.api_connecting.as_ref().and_then(|q| q.poll()) {
            self.quota.api_connecting.take();
            let commit = reply.and_then(|draft| draft.finish()).and_then(|verified| {
                let mut candidate = self.quota.config.clone();
                let row = candidate.connect_api(&verified, self.quota.connect_target.as_deref())?;
                candidate.save_checked()?;
                self.quota.config = candidate;
                Ok((row, verified.snapshot))
            });
            match commit {
                Ok((id, reading)) => self.accepted_account(
                    id,
                    reading,
                    crate::tr!(
                        "已连接；数据以服务端返回为准",
                        "Connected. Values come from the server."
                    )
                    .into(),
                ),
                Err(error) => self.quota.note = error,
            }
            if let Err(problem) = quota::api::cleanup_pending(&self.quota.config) {
                self.quota.note.push_str("；");
                self.quota.note.push_str(&problem);
            }
        }
        if let Some(reply) = self
            .quota
            .deepseek_connecting
            .as_ref()
            .and_then(|c| c.poll())
        {
            self.quota.deepseek_connecting.take();
            match reply.and_then(|draft| {
                draft.finish(&mut self.quota.config, self.quota.connect_target.as_deref())
            }) {
                Ok(done) => {
                    let mut note = crate::tr!("DeepSeek 已连接", "DeepSeek connected").to_owned();
                    if let Some(reason) = done.cleanup_warning {
                        note.push_str("；");
                        note.push_str(&reason);
                    }
                    self.accepted_account(done.id, done.snapshot, note);
                }
                Err(reason) => self.quota.note = reason,
            }
        }
    }
    pub(crate) fn finish_workbuddy_authorization(&mut self, result: Result<quota::workbuddy::Connected, String>) {
        let connected = match result {
            Ok(value) => value,
            Err(reason) => { self.quota.note = reason; return; }
        };
        let mut candidate = self.quota.config.clone();
        let bound = if let Some(id) = self.quota.connect_target.as_deref() {
            candidate.bind_workbuddy(id, connected.slot.clone(), connected.label)
        } else {
            Ok(candidate.connect_workbuddy(connected.slot.clone(), connected.label))
        };
        match bound.and_then(|id| candidate.save_checked().map(|()| id)) {
            Ok(id) => {
                self.quota.config = candidate;
                self.quota.detail_account = Some(id.clone());
                self.accepted_account(id, connected.snapshot, crate::tr!("WorkBuddy 已连接", "WorkBuddy connected").into());
                self.quota_close_connection();
            }
            Err(reason) => {
                self.quota.note = reason;
                // A just-issued credential may precede a failed settings write. Never
                // remove a slot still used by any saved or paused account.
                if !workbuddy_slot_in_use(&self.quota.config, &connected.slot) {
                    let detached = quota::Account {
                        id: String::new(), alias: String::new(), provider: Provider::WorkBuddy,
                        source: Default::default(), slot: Some(connected.slot), enabled: false, pinned: false,
                    };
                    if let Err(error) = quota::forget_legacy_account(&detached) {
                        self.quota.note.push_str(" · ");
                        self.quota.note.push_str(&error);
                    }
                }
            }
        }
    }
    pub(super) fn quota_remove_account(&mut self, id: &str) {
        let Some(prior) = self
            .quota
            .config
            .accounts
            .iter()
            .find(|a| a.id == id)
            .cloned()
        else {
            return;
        };
        let mut next = self.quota.config.clone();
        next.remove_source(id);
        next.colors.remove(id);
        next.relay_icons.remove(id);
        if next.selected == id {
            next.selected = next
                .accounts
                .iter()
                .find(|a| a.enabled)
                .map(|a| a.id.clone())
                .unwrap_or_default();
        }
        if prior.provider.api_key() {
            if let Some(slot) = prior.slot.as_deref() {
                if let Err(reason) = quota::api::queue_cleanup(slot) {
                    self.quota.note = reason;
                    return;
                }
            }
        }
        if let Err(reason) = next.save_checked() {
            self.quota.note = reason;
            return;
        }
        self.quota.config = next;
        self.quota.rows.remove(id);
        self.quota.stale.remove(id);
        self.quota.busy.remove(id);
        self.quota.save_snapshots();
        let cleanup = match prior.provider {
            Provider::WorkBuddy => {
                if prior.slot.as_deref().is_some_and(|slot| workbuddy_slot_in_use(&self.quota.config, slot)) {
                    Ok(())
                } else {
                    quota::forget_legacy_account(&prior)
                }
            }
            Provider::Kimi => {
                quota::kimi_session::forget(&prior);
                Ok(())
            }
            Provider::DeepSeek => quota::deepseek::forget_detached(&self.quota.config, &prior),
            _ if prior.provider.api_key() => quota::api::cleanup_pending(&self.quota.config),
            _ if prior.official_usage_page().is_some() => quota::forget_legacy_account(&prior),
            _ => Ok(()),
        };
        self.quota.note = cleanup
            .err()
            .unwrap_or_else(|| crate::tr!("账号已移除", "Account removed").into());
    }
}

fn workbuddy_slot_in_use(config: &quota::Config, slot: &str) -> bool {
    config.accounts.iter().any(|a| a.provider == Provider::WorkBuddy
        && a.slot.as_deref().is_some_and(|used| used.eq_ignore_ascii_case(slot)))
}
