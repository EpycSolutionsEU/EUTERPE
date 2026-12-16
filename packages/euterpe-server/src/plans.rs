//! Product plans, feature keys and entitlement resolution.
//!
//! Entitlements are always derived on the server from the stored subscription;
//! the client only ever displays what this module decides. Feature keys are
//! plain strings so the set can grow without a schema change.

use rusqlite::Connection;

use crate::error::ApiResult;
use crate::models::{Entitlements, Plan};

/// The free plan id.
pub const PLAN_FREE: &str = "free";
/// The premium plan id.
pub const PLAN_PREMIUM: &str = "premium";

/// Cloud synchronisation of settings and profiles.
pub const FEATURE_CLOUD_SYNC: &str = "cloud.sync";
/// Unlimited saved mixer profiles (the free plan is capped).
pub const FEATURE_UNLIMITED_PROFILES: &str = "mixer.profiles.unlimited";
/// Unlimited paired remote devices (the free plan is capped).
pub const FEATURE_UNLIMITED_REMOTE: &str = "remote.devices.unlimited";
/// Advanced metering (history and detailed RMS/peak statistics).
pub const FEATURE_ADVANCED_METERING: &str = "metering.advanced";
/// Advanced routing matrix.
pub const FEATURE_ADVANCED_ROUTING: &str = "routing.advanced";
/// Access to the invoice archive and billing history.
pub const FEATURE_INVOICES: &str = "billing.invoices";

/// Insert the built-in plans when the table is empty.
pub fn seed_plans(conn: &Connection) -> ApiResult<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM plans", [], |row| row.get(0))?;
    if count > 0 {
        return Ok(());
    }
    let free = Plan {
        id: PLAN_FREE.into(),
        name: "Free".into(),
        price_cents: 0,
        currency: "EUR".into(),
        interval: "month".into(),
        features: vec![FEATURE_CLOUD_SYNC.into()],
    };
    let premium = Plan {
        id: PLAN_PREMIUM.into(),
        name: "Premium".into(),
        price_cents: 900,
        currency: "EUR".into(),
        interval: "month".into(),
        features: vec![
            FEATURE_CLOUD_SYNC.into(),
            FEATURE_UNLIMITED_PROFILES.into(),
            FEATURE_UNLIMITED_REMOTE.into(),
            FEATURE_ADVANCED_METERING.into(),
            FEATURE_ADVANCED_ROUTING.into(),
            FEATURE_INVOICES.into(),
        ],
    };
    insert_plan(conn, &free, 0)?;
    insert_plan(conn, &premium, 1)?;
    Ok(())
}

fn insert_plan(conn: &Connection, plan: &Plan, order: i64) -> ApiResult<()> {
    let features = serde_json::to_string(&plan.features)?;
    conn.execute(
        "INSERT INTO plans (id, name, price_cents, currency, interval, features, sort_order, active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
        rusqlite::params![
            plan.id,
            plan.name,
            plan.price_cents,
            plan.currency,
            plan.interval,
            features,
            order
        ],
    )?;
    Ok(())
}

/// Load a plan by id.
pub fn plan_by_id(conn: &Connection, id: &str) -> ApiResult<Option<Plan>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, price_cents, currency, interval, features FROM plans WHERE id = ?1",
    )?;
    let mut rows = stmt.query_map([id], row_to_plan)?;
    match rows.next() {
        Some(row) => Ok(Some(row?)),
        None => Ok(None),
    }
}

/// List every active plan, cheapest first.
pub fn list_plans(conn: &Connection) -> ApiResult<Vec<Plan>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, price_cents, currency, interval, features
         FROM plans WHERE active = 1 ORDER BY sort_order ASC, price_cents ASC",
    )?;
    let rows = stmt.query_map([], row_to_plan)?;
    let mut plans = Vec::new();
    for row in rows {
        plans.push(row?);
    }
    Ok(plans)
}

fn row_to_plan(row: &rusqlite::Row<'_>) -> rusqlite::Result<Plan> {
    let features: String = row.get(5)?;
    Ok(Plan {
        id: row.get(0)?,
        name: row.get(1)?,
        price_cents: row.get(2)?,
        currency: row.get(3)?,
        interval: row.get(4)?,
        features: serde_json::from_str(&features).unwrap_or_default(),
    })
}

/// Compute effective entitlements for a plan and subscription status.
///
/// `active` and `trialing` grant the plan in full. `past_due` keeps the plan
/// during the provider's retry window so a temporary payment failure does not
/// lock a paying user out. Anything else falls back to the free plan.
pub fn entitlements_for(plan: &Plan, status: &str, free: &Plan) -> Entitlements {
    let honoured = matches!(status, "active" | "trialing" | "past_due");
    let (effective, effective_status) = if honoured {
        (plan, status)
    } else {
        (free, if status == "none" { "none" } else { "canceled" })
    };
    Entitlements {
        plan_id: effective.id.clone(),
        plan_name: effective.name.clone(),
        status: effective_status.to_string(),
        features: effective.features.clone(),
        premium: effective.id != PLAN_FREE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(id: &str, features: Vec<&str>) -> Plan {
        Plan {
            id: id.into(),
            name: id.into(),
            price_cents: 0,
            currency: "EUR".into(),
            interval: "month".into(),
            features: features.into_iter().map(String::from).collect(),
        }
    }

    #[test]
    fn canceled_falls_back_to_free() {
        let free = plan(PLAN_FREE, vec![FEATURE_CLOUD_SYNC]);
        let premium = plan(PLAN_PREMIUM, vec![FEATURE_CLOUD_SYNC, FEATURE_INVOICES]);
        let entitlements = entitlements_for(&premium, "canceled", &free);
        assert!(!entitlements.premium);
        assert_eq!(entitlements.plan_id, PLAN_FREE);
    }

    #[test]
    fn past_due_keeps_premium() {
        let free = plan(PLAN_FREE, vec![]);
        let premium = plan(PLAN_PREMIUM, vec![FEATURE_INVOICES]);
        let entitlements = entitlements_for(&premium, "past_due", &free);
        assert!(entitlements.premium);
        assert_eq!(entitlements.status, "past_due");
    }
}
