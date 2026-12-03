//! Stored V3.0.5 snapshots may carry points. Current website-only accounts skip these on load.
use serde::{Deserialize, Serialize};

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

/// Old UI fixtures model a points-shaped balance independently of account connections.
#[cfg(test)]
pub fn parse(value: &serde_json::Value) -> Result<super::Snapshot, String> {
    let data = &value["data"];
    let amount = |v: &serde_json::Value| {
        v.as_f64()
            .or_else(|| v.as_str()?.parse::<f64>().ok())
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    let mut remaining = 0.0;
    for row in data["Packages"]
        .as_array()
        .ok_or("fixture missing points")?
    {
        remaining += amount(&row["CycleRemainCapacity"]).ok_or("invalid points fixture")?;
    }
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
