//! Background maintenance: roll the aggregates forward and drop expired raw
//! events.
//!
//! One pass is [`run_once`], the long-running worker is [`spawn`]. They are kept
//! separate so a pass can be driven deterministically in tests with an explicit
//! clock instead of the wall clock, and so the retention rule is testable
//! without a running server.
//!
//! Retention is never the administrator's job: the worker runs on its own from
//! the moment the server starts, so expired raw data disappears whether or not
//! anyone logs in.

use std::time::Duration;

use rusqlite::Connection;

use crate::error::ApiResult;
use crate::state::SharedState;

use super::{aggregate, retention_cutoff, store};

/// How many recent days a pass rebuilds. Rebuilding is idempotent, so a small
/// overlapping window heals a day whose events arrived late.
pub const ROLLUP_DAYS: i64 = 7;

/// How often the worker runs.
pub const INTERVAL: Duration = Duration::from_secs(3_600);

/// What one maintenance pass did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MaintenanceReport {
    /// Days whose aggregates were rebuilt.
    pub days_rolled_up: usize,
    /// Expired raw events removed.
    pub events_purged: usize,
}

/// Run one maintenance pass at the instant `now_ms`.
///
/// Aggregation runs before deletion so a day is never lost between the two
/// steps: the rollup reads raw events, and only afterwards are the ones outside
/// the retention window deleted.
pub fn run_once(conn: &Connection, rollup_days: i64, now_ms: i64) -> ApiResult<MaintenanceReport> {
    let days_rolled_up = aggregate::rollup_recent(conn, rollup_days, now_ms)?;
    let events_purged = store::delete_events_before(conn, retention_cutoff(now_ms))?;
    Ok(MaintenanceReport {
        days_rolled_up,
        events_purged,
    })
}

/// Spawn the maintenance worker.
///
/// It runs one pass immediately and then every [`INTERVAL`]. A failure is logged
/// and does not stop the loop, because maintenance is best-effort and must never
/// take the process down.
pub fn spawn(state: SharedState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            match state
                .db
                .with(|conn| run_once(conn, ROLLUP_DAYS, crate::config::now_ms()))
            {
                Ok(report) => tracing::info!(
                    days_rolled_up = report.days_rolled_up,
                    events_purged = report.events_purged,
                    "analytics maintenance pass complete"
                ),
                Err(err) => tracing::warn!("analytics maintenance failed: {err}"),
            }
            tokio::time::sleep(INTERVAL).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::events;
    use crate::analytics::MS_PER_DAY;
    use crate::db::Db;

    fn event(kind: &str) -> events::ValidatedEvent {
        events::validate(
            &events::EventInput {
                event_id: uuid::Uuid::new_v4().to_string(),
                kind: kind.into(),
                occurred_at: 0,
                installation_id: "99999999-8888-4777-8666-555555555555".into(),
                app_version: "0.1.0".into(),
                platform: "macos".into(),
                os_version: "14.5".into(),
                release_channel: "stable".into(),
                schema_version: events::SCHEMA_VERSION,
                properties: Default::default(),
            },
            0,
        )
        .unwrap()
    }

    #[test]
    fn pass_purges_expired_events_and_rolls_up() {
        let db = Db::open_in_memory().unwrap();
        let now = 1_700_000_000_000;
        let expired = now - 100 * MS_PER_DAY;
        let fresh = now - MS_PER_DAY;

        db.with(|conn| {
            store::insert_event(conn, &event("application_started"), expired)?;
            store::insert_event(conn, &event("application_started"), fresh)?;
            Ok(())
        })
        .unwrap();

        let report = db.with(|conn| run_once(conn, 2, now)).unwrap();
        assert_eq!(report.days_rolled_up, 2);
        assert_eq!(report.events_purged, 1);
        assert_eq!(db.with(store::count_events).unwrap(), 1);

        let day = crate::analytics::day_string(fresh);
        let active = db
            .with(|conn| crate::analytics::dashboard::active_total(conn, &day))
            .unwrap();
        assert_eq!(active, 1);
    }

    #[test]
    fn pass_keeps_events_inside_the_window() {
        let db = Db::open_in_memory().unwrap();
        let now = 1_700_000_000_000;
        db.with(|conn| store::insert_event(conn, &event("application_started"), now))
            .unwrap();
        let report = db.with(|conn| run_once(conn, 1, now)).unwrap();
        assert_eq!(report.events_purged, 0);
        assert_eq!(db.with(store::count_events).unwrap(), 1);
    }
}
