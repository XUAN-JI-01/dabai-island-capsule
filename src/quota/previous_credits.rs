//! Personal WorkBuddy credit readings and island-owned account authorization.
use serde::{Deserialize, Serialize};
#[path = "workbuddy_auth.rs"]
mod auth;
pub use auth::{Connect, Connected, LOGIN_REQUIRED, valid_slot, forget_slot};

pub(super) fn fetch(agent: &ureq::Agent, account: &super::Account) -> Result<super::Snapshot, (String, u64)> {
    auth::fetch(agent, account)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Credits {
    pub remaining: f64,
    pub packages: Vec<(String, f64)>,
}

impl Credits {
    pub fn compact(&self) -> String {
        crate::quota_ui::resident_points(self.remaining)
    }

    pub fn full(&self) -> String {
        let amount = super::deepseek::two_decimals(self.remaining);
        amount
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

pub fn parse(value: &serde_json::Value) -> Result<super::Snapshot, String> {
    if value["code"].as_i64() != Some(0) {
        return Err("WorkBuddy 未返回有效的积分结果".into());
    }
    let data = &value["data"];
    let amount = |v: &serde_json::Value| {
        v.as_f64()
            .or_else(|| v.as_str()?.parse::<f64>().ok())
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    let remaining = if let Some(total) = data.get("TotalCredits") {
        amount(total).ok_or("WorkBuddy 返回的总积分无效")?
    } else {
        data["Packages"].as_array().ok_or("WorkBuddy 返回的数据缺少积分余额")?
            .iter().try_fold(0.0, |sum, row| {
                let next = sum + amount(&row["CycleRemainCapacity"]).ok_or("WorkBuddy 资源包余额无效")?;
                next.is_finite().then_some(next).ok_or("WorkBuddy 资源包余额超出范围")
            })?
    };
    let packages = data["CreditGroups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let name = match row["Kind"].as_str()? {
                "plan_base" => "套餐",
                "plan_bonus" => "加赠",
                "addon" => "加量包",
                "benefit" => "赠送",
                _ => return None,
            };
            Some((name.into(), amount(&row["CycleRemainCapacity"])?))
        })
        .collect();
    Ok(super::Snapshot {
        credits: Some(Credits {
            remaining,
            packages,
        }),
        plan: data["SubscriptionPackageName"]
            .as_str()
            .unwrap_or_default()
            .into(),
        at: chrono::Utc::now().timestamp(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn balance_accepts_total_and_older_packages_without_double_counting() {
        for (data, expected) in [
            (json!({"TotalCredits":"3521.60","Packages":[{"CycleRemainCapacity":"3500"}]}), 3521.6),
            (json!({"Packages":[{"CycleRemainCapacity":"30.5"},{"CycleRemainCapacity":5}]}), 35.5),
            (json!({"TotalCredits":"0"}), 0.0),
        ] {
            let points = parse(&json!({"code":0,"data":data})).unwrap().credits.unwrap();
            assert_eq!(points.remaining, expected);
        }
        for response in [
            json!({"code":401,"data":{"TotalCredits":0}}),
            json!({"code":0,"data":{}}),
            json!({"code":0,"data":{"TotalCredits":"NaN"}}),
            json!({"code":0,"data":{"Packages":[{"CycleRemainCapacity":-1}]}}),
        ] {
            assert!(parse(&response).is_err());
        }
    }

    #[test]
    #[ignore = "Needs an explicitly selected island profile with an authorized personal account"]
    fn live_workbuddy_balance_for_authorized_profile() {
        assert!(std::env::var_os("DAOZAI_DATA_DIR").is_some());
        let config = crate::quota::Config::load();
        let account = config.accounts.iter().find(|a| a.provider == crate::quota::Provider::WorkBuddy && a.enabled)
            .expect("No enabled WorkBuddy account in the selected island profile");
        let snapshot = crate::quota::fetch(&crate::quota::http_agent(), account)
            .unwrap_or_else(|(message, _)| panic!("{message}"));
        println!("WorkBuddy credits: {}", snapshot.credits.expect("Missing credit balance").full());
    }
}
