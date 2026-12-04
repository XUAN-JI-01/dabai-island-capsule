use super::{accent_colors, quota, Account, App, Card, Cmd, State, H, W};
use crate::theme;
use eframe::egui;
use std::time::Duration;

pub(super) const USAGE_SITE: &str = "https://www.workbuddy.cn/profile/plans-usage";

impl State {
    pub(super) fn workbuddy_login_action(&self, account: &Account) -> Option<&'static str> {
        let slot = account.slot.as_deref().filter(|slot| quota::workbuddy::valid_slot(slot));
        if slot.is_none() {
            return Some(crate::tr!("连接账号", "Connect account"));
        }
        let error = self.stale.get(&account.id)
            .or_else(|| self.rows.get(&account.id).and_then(|r| r.as_ref().err()));
        error.filter(|e| e.as_str() == quota::workbuddy::LOGIN_REQUIRED)
            .map(|_| crate::tr!("重新授权", "Authorize again"))
    }
}

impl App {
    pub(super) fn workbuddy_authorization_form(&mut self, ui: &mut egui::Ui) {
        let state = &mut self.quota;
        if state.workbuddy_connecting.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(crate::tr!("请在浏览器中完成 WorkBuddy 授权", "Finish authorizing WorkBuddy in your browser"));
                if ui.button(crate::tr!("取消", "Cancel")).clicked() {
                    state.workbuddy_connecting.take();
                    state.note = crate::tr!("已取消此次授权", "Authorization canceled").into();
                }
            });
            ui.ctx().request_repaint_after(Duration::from_millis(150));
            return;
        }
        ui.label(crate::tr!(
            "在浏览器中授权灵动胶囊查询此账号的积分。连接后，岛上会定期更新余额。",
            "Authorize the island in your browser to check this account’s credits. Its balance will update on the island."
        ));
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::tr!("登录并授权", "Sign in and authorize")).clicked() {
                let expected = state.connect_target.as_deref()
                    .and_then(|id| state.config.accounts.iter().find(|a| a.id == id))
                    .and_then(|a| a.slot.as_deref())
                    .filter(|slot| quota::workbuddy::valid_slot(slot))
                    .map(str::to_owned);
                state.note.clear();
                state.workbuddy_connecting = Some(quota::workbuddy::Connect::start(state.alias.clone(), expected));
                ui.ctx().request_repaint();
            }
            if ui.button(crate::tr!("官方用量页", "Official usage")).clicked() {
                self.pending.push(Cmd::OpenUrl(USAGE_SITE.into()));
            }
        });
    }

    pub(super) fn workbuddy_credit_card(&mut self, c: &Card, index: usize) {
        let state = &self.quota;
        let account = &state.config.accounts[index];
        let reading = state.rows.get(&account.id);
        let credits = reading.and_then(|r| r.as_ref().ok()).and_then(|s| s.credits.as_ref());
        let needs_login = state.workbuddy_login_action(account);
        let issue = state.stale.get(&account.id)
            .or_else(|| reading.and_then(|r| r.as_ref().err()));
        let amount = credits.map(|r| crate::jimeng::amount(r.remaining)).unwrap_or_else(|| "—".into());
        let groups: Vec<_> = credits.into_iter().flat_map(|r| &r.packages).take(3)
            .map(|(name, n)| (name.clone(), crate::jimeng::amount(*n))).collect();
        let tint = accent_colors(&state.config, account)[1];
        let message = if let Some(reason) = issue {
            reason.as_str()
        } else if needs_login.is_some() {
            crate::tr!("授权后可查看该账号的积分", "Authorize to see this account’s credits")
        } else if credits.is_none() {
            crate::tr!("等待更新积分", "Waiting for credits")
        } else {
            ""
        };
        crate::jimeng::summary(c, crate::tr!("可用积分", "Available credits"), &amount, message, &groups, tint);

        let y = crate::jimeng::FOOTER_Y;
        let busy = state.busy.contains(&account.id);
        let primary = c.hit(225., y - 10., 74., 20., ("workbuddy-credit-action", &account.id));
        let settings = c.hit(303., y - 10., 66., 20., ("workbuddy-credit-settings", &account.id));
        let label = needs_login.unwrap_or_else(|| if busy {
            crate::tr!("更新中…", "Updating…")
        } else {
            crate::tr!("刷新积分", "Refresh")
        });
        c.centered_text(262., y, label, 10.5, W::Semibold, if primary.hovered() { tint } else { theme::WHITE }, H::Center);
        c.centered_text(368., y, crate::tr!("接入设置", "Settings"), 10.5, W::Regular, if settings.hovered() { theme::WHITE } else { theme::GRAY }, H::Right);
        if settings.clicked() || (primary.clicked() && needs_login.is_some()) {
            let id = account.id.clone();
            self.quota.detail_account = Some(id.clone());
            self.open_feature_settings(6);
            if primary.clicked() {
                self.quota_open_connection(Some(id));
            }
        } else if primary.clicked() && !busy {
            self.pending.push(Cmd::QuotaRefresh);
        }
    }
}
